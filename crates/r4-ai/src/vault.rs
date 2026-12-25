//! Backend-only encrypted secret vault for provider API keys.
//!
//! The secret is encrypted at rest with ChaCha20-Poly1305. The envelope key is
//! stored with owner-only permissions on Unix and wrapped with Windows DPAPI on
//! Windows. The SQLite database only ever stores a masked hint.

use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::Aead};
use rand::RngCore;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const SECRET_FILE_MAGIC: &[u8] = b"R4AI1";
const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 24;

/// Secret vault I/O or cryptographic failures (never includes secret bytes).
#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("accès au coffre de secrets impossible: {0}")]
    Io(String),
    #[error("format du coffre invalide: {0}")]
    Format(String),
    #[error("chiffrement ou déchiffrement du secret impossible")]
    Crypto,
    #[error("protection système de la clé du coffre impossible")]
    SystemProtection,
}

/// Encrypted vault stored next to the console data files.
#[derive(Debug, Clone)]
pub struct SecretVault {
    secret_path: PathBuf,
    key_path: PathBuf,
}

impl SecretVault {
    /// Create a vault handle rooted at `data_dir` (`ai-secret.bin` + `ai-vault.key`).
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        let data_dir = data_dir.as_ref();
        let secret_path = data_dir.join("ai-secret.bin");
        let key_path = data_dir.join("ai-vault.key");
        Self {
            secret_path,
            key_path,
        }
    }

    /// Whether an encrypted secret file currently exists.
    pub fn has_secret(&self) -> bool {
        self.secret_path.exists()
    }

    /// Encrypt and persist the provider API key, replacing any previous secret atomically.
    pub fn save_secret(&self, secret: &str) -> Result<(), VaultError> {
        let secret = secret.trim();
        if secret.is_empty() {
            return Err(VaultError::Io("clé vide refusée".to_owned()));
        }
        if secret.len() > 8_192 || secret.chars().any(char::is_control) {
            return Err(VaultError::Io(
                "clé API invalide (longueur ou caractères de contrôle)".to_owned(),
            ));
        }
        let key = self.load_or_create_key()?;
        let cipher = XChaCha20Poly1305::new_from_slice(&key).map_err(|_| VaultError::Crypto)?;
        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut nonce_bytes);
        let nonce = XNonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, secret.as_bytes())
            .map_err(|_| VaultError::Crypto)?;
        let mut payload =
            Vec::with_capacity(SECRET_FILE_MAGIC.len() + NONCE_LEN + ciphertext.len());
        payload.extend_from_slice(SECRET_FILE_MAGIC);
        payload.extend_from_slice(&nonce_bytes);
        payload.extend_from_slice(&ciphertext);
        write_private_atomic(&self.secret_path, &payload)
            .map_err(|error| VaultError::Io(error.to_string()))
    }

    /// Load and decrypt the provider API key, if present.
    pub fn load_secret(&self) -> Result<Option<String>, VaultError> {
        let payload = match fs::read(&self.secret_path) {
            Ok(payload) => payload,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(VaultError::Io(error.to_string())),
        };
        if payload.len() <= SECRET_FILE_MAGIC.len() + NONCE_LEN
            || !payload.starts_with(SECRET_FILE_MAGIC)
        {
            return Err(VaultError::Format(
                "en-tête ou longueur du coffre invalide".to_owned(),
            ));
        }
        let key = self.load_or_create_key()?;
        let cipher = XChaCha20Poly1305::new_from_slice(&key).map_err(|_| VaultError::Crypto)?;
        let nonce_start = SECRET_FILE_MAGIC.len();
        let nonce = XNonce::from_slice(&payload[nonce_start..nonce_start + NONCE_LEN]);
        let plaintext = cipher
            .decrypt(nonce, &payload[nonce_start + NONCE_LEN..])
            .map_err(|_| VaultError::Crypto)?;
        let secret = String::from_utf8(plaintext)
            .map_err(|_| VaultError::Format("secret non UTF-8".to_owned()))?;
        Ok(Some(secret))
    }

    /// Delete the encrypted secret file (idempotent).
    pub fn delete_secret(&self) -> Result<bool, VaultError> {
        match fs::remove_file(&self.secret_path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(VaultError::Io(error.to_string())),
        }
    }

    fn load_or_create_key(&self) -> Result<[u8; KEY_LEN], VaultError> {
        let wrapped = match fs::read(&self.key_path) {
            Ok(data) => data,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let mut key = [0u8; KEY_LEN];
                rand::rngs::OsRng.fill_bytes(&mut key);
                let stored = protect_key(&key)?;
                self.ensure_parent()?;
                write_private_atomic(&self.key_path, &stored)
                    .map_err(|error| VaultError::Io(error.to_string()))?;
                return Ok(key);
            }
            Err(error) => return Err(VaultError::Io(error.to_string())),
        };
        let key = unprotect_key(&wrapped)?;
        if key.len() != KEY_LEN {
            return Err(VaultError::Format(
                "longueur de clé de coffre invalide".to_owned(),
            ));
        }
        let mut output = [0u8; KEY_LEN];
        output.copy_from_slice(&key);
        Ok(output)
    }

    fn ensure_parent(&self) -> Result<(), VaultError> {
        if let Some(parent) = self.key_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|error| VaultError::Io(error.to_string()))?;
        }
        Ok(())
    }
}

fn write_private_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("secret.bin");
    let tmp_path = path.with_file_name(format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        rand::random::<u32>()
    ));
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp_path)?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        file.write_all(contents)?;
        file.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(contents)?;
        file.sync_all()?;
    }
    #[cfg(windows)]
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    if let Err(error) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(error);
    }
    Ok(())
}

#[cfg(windows)]
fn protect_key(key: &[u8]) -> Result<Vec<u8>, VaultError> {
    dpapi::protect(key).map_err(|_| VaultError::SystemProtection)
}

#[cfg(not(windows))]
fn protect_key(key: &[u8]) -> Result<Vec<u8>, VaultError> {
    Ok(key.to_vec())
}

#[cfg(windows)]
fn unprotect_key(data: &[u8]) -> Result<Vec<u8>, VaultError> {
    dpapi::unprotect(data).map_err(|_| VaultError::SystemProtection)
}

#[cfg(not(windows))]
fn unprotect_key(data: &[u8]) -> Result<Vec<u8>, VaultError> {
    Ok(data.to_vec())
}

#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(
            p_in: *const DataBlob,
            description: *const u16,
            entropy: *const DataBlob,
            reserved: *mut c_void,
            prompt: *const c_void,
            flags: u32,
            p_out: *mut DataBlob,
        ) -> i32;
        fn CryptUnprotectData(
            p_in: *const DataBlob,
            description: *mut *mut u16,
            entropy: *const DataBlob,
            reserved: *mut c_void,
            prompt: *const c_void,
            flags: u32,
            p_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(hmem: *mut c_void) -> *mut c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x01;

    pub fn protect(data: &[u8]) -> Result<Vec<u8>, ()> {
        let input = DataBlob {
            cb_data: u32::try_from(data.len()).map_err(|_| ())?,
            pb_data: data.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() || output.cb_data == 0 {
            return Err(());
        }
        let result =
            unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec() };
        unsafe {
            LocalFree(output.pb_data.cast());
        }
        Ok(result)
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, ()> {
        let input = DataBlob {
            cb_data: u32::try_from(data.len()).map_err(|_| ())?,
            pb_data: data.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() || output.cb_data == 0 {
            return Err(());
        }
        let result =
            unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec() };
        unsafe {
            LocalFree(output.pb_data.cast());
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_vault() -> (SecretVault, PathBuf) {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ro0t-vault-{unique}"));
        fs::create_dir_all(&dir).unwrap();
        (SecretVault::new(&dir), dir)
    }

    #[test]
    fn secret_roundtrips_encrypted_and_deletes() {
        let (vault, dir) = temp_vault();
        assert!(!vault.has_secret());
        assert_eq!(vault.load_secret().unwrap(), None);

        let secret = "nvapi-very-secret-value-0123456789";
        vault.save_secret(secret).unwrap();
        assert!(vault.has_secret());
        let raw = fs::read(dir.join("ai-secret.bin")).unwrap();
        assert!(
            !raw.windows(secret.len())
                .any(|window| window == secret.as_bytes())
        );
        assert!(!String::from_utf8_lossy(&raw).contains("nvapi-very-secret"));
        assert_eq!(vault.load_secret().unwrap().as_deref(), Some(secret));

        let replacement = "nvapi-replacement-key-9876543210";
        vault.save_secret(replacement).unwrap();
        assert_eq!(vault.load_secret().unwrap().as_deref(), Some(replacement));

        assert!(vault.delete_secret().unwrap());
        assert!(!vault.has_secret());
        assert_eq!(vault.load_secret().unwrap(), None);
        assert!(!vault.delete_secret().unwrap());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_empty_and_control_character_secrets() {
        let (vault, dir) = temp_vault();
        assert!(vault.save_secret("   ").is_err());
        assert!(vault.save_secret("bad\nkey").is_err());
        let _ = fs::remove_dir_all(dir);
    }
}

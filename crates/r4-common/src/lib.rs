//! Shared utilities and persistent TOML configuration for Ro0t_CLI.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Default NVIDIA OpenAI-compatible chat completions endpoint.
pub const DEFAULT_AI_ENDPOINT: &str = "https://integrate.api.nvidia.com/v1/chat/completions";
/// Default NVIDIA model identifier used when none is configured.
pub const DEFAULT_AI_MODEL: &str = "meta/llama-3.1-8b-instruct";
/// Minimum supported scan timeout in milliseconds.
pub const MIN_TIMEOUT_MS: u64 = 1;
/// Maximum supported scan timeout in milliseconds.
pub const MAX_TIMEOUT_MS: u64 = 30_000;
/// Maximum supported scan concurrency.
pub const MAX_CONCURRENCY: usize = 64;

/// Allowed configuration keys.
pub const CONFIG_KEYS: &[&str] = &[
    "default_profile",
    "default_timeout_ms",
    "default_concurrency",
    "ai_enabled",
    "ai_endpoint",
    "ai_model",
    "auto_update",
];

/// Persistent non-secret application settings stored as TOML.
///
/// API secrets (such as `NVIDIA_API_KEY`) are intentionally never stored here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    /// Default port-selection preset (`quick` or `standard`).
    pub default_profile: String,
    /// Default per-port timeout in milliseconds (`1..=30000`).
    pub default_timeout_ms: u64,
    /// Default concurrency limit (`1..=64`).
    pub default_concurrency: usize,
    /// Whether optional NVIDIA AI briefings are enabled.
    pub ai_enabled: bool,
    /// HTTPS (or localhost HTTP) endpoint for NVIDIA chat completions.
    pub ai_endpoint: String,
    /// Model name sent to the NVIDIA API.
    pub ai_model: String,
    /// Whether the npm launcher may install newer releases automatically at startup.
    pub auto_update: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            default_profile: "quick".to_owned(),
            default_timeout_ms: 800,
            default_concurrency: 16,
            ai_enabled: false,
            ai_endpoint: DEFAULT_AI_ENDPOINT.to_owned(),
            ai_model: DEFAULT_AI_MODEL.to_owned(),
            auto_update: true,
        }
    }
}

/// Errors raised when reading, validating, or saving configuration.
#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// A configuration key is not recognized.
    UnknownKey(String),
    /// A value is invalid for the given key.
    InvalidValue { key: String, reason: String },
    /// A TOML line could not be parsed.
    Parse { line: usize, message: String },
    /// Reading or writing the configuration file failed.
    Io(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownKey(key) => {
                write!(
                    formatter,
                    "clé de configuration inconnue: {key} (clés valides: {})",
                    CONFIG_KEYS.join(", ")
                )
            }
            Self::InvalidValue { key, reason } => {
                write!(formatter, "valeur invalide pour {key}: {reason}")
            }
            Self::Parse { line, message } => {
                write!(formatter, "erreur TOML ligne {line}: {message}")
            }
            Self::Io(message) => write!(
                formatter,
                "erreur d'accès au fichier de configuration: {message}"
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

impl AppConfig {
    /// Load configuration from `path`, returning defaults if the file does not exist.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match fs::read_to_string(path) {
            Ok(content) => Self::parse_toml(&content),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(ConfigError::Io(format!("{}: {error}", path.display()))),
        }
    }

    /// Persist configuration atomically to `path` (temp file + rename).
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|error| ConfigError::Io(format!("{}: {error}", parent.display())))?;
        }

        let content = self.to_toml();
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("config.toml");
        let tmp_path: PathBuf =
            path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));

        if let Err(error) = fs::write(&tmp_path, content.as_bytes()) {
            let _ = fs::remove_file(&tmp_path);
            return Err(ConfigError::Io(format!("{}: {error}", tmp_path.display())));
        }

        #[cfg(windows)]
        if path.exists() {
            let _ = fs::remove_file(path);
        }

        if let Err(error) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(ConfigError::Io(format!("{}: {error}", path.display())));
        }

        Ok(())
    }

    /// Parse the supported TOML subset into a validated [`AppConfig`].
    pub fn parse_toml(input: &str) -> Result<Self, ConfigError> {
        let mut config = Self::default();
        let mut section: Option<String> = None;

        for (index, raw_line) in input.lines().enumerate() {
            let line_number = index + 1;
            let trimmed = strip_comment(raw_line).trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let name = inner.trim();
                if name.is_empty() {
                    return Err(ConfigError::Parse {
                        line: line_number,
                        message: "nom de section vide".to_owned(),
                    });
                }
                section = Some(name.to_owned());
                continue;
            }

            let Some((raw_key, raw_value)) = trimmed.split_once('=') else {
                return Err(ConfigError::Parse {
                    line: line_number,
                    message: "paire clé = valeur attendue".to_owned(),
                });
            };
            let key = raw_key.trim();
            let value =
                unquote_toml_value(raw_value.trim()).map_err(|message| ConfigError::Parse {
                    line: line_number,
                    message,
                })?;
            let full_key = match section.as_deref() {
                Some("ai") if !key.starts_with("ai_") => format!("ai_{key}"),
                Some("scan") | None => key.to_owned(),
                Some(other) => format!("{other}_{key}"),
            };
            config.set_value(&full_key, &value)?;
        }

        Ok(config)
    }

    /// Render this configuration as clean, commented TOML.
    pub fn to_toml(&self) -> String {
        format!(
            "# Configuration locale Ro0t_CLI (aucune clé API n'est stockée ici)\n\
             # Utilisez la variable d'environnement NVIDIA_API_KEY pour l'intégration IA.\n\n\
             auto_update = {}\n\n\
             [scan]\n\
             default_profile = \"{}\"\n\
             default_timeout_ms = {}\n\
             default_concurrency = {}\n\n\
             [ai]\n\
             enabled = {}\n\
             endpoint = \"{}\"\n\
             model = \"{}\"\n",
            self.auto_update,
            escape_toml_string(&self.default_profile),
            self.default_timeout_ms,
            self.default_concurrency,
            self.ai_enabled,
            escape_toml_string(&self.ai_endpoint),
            escape_toml_string(&self.ai_model),
        )
    }

    /// Read a configuration value as text by key name.
    pub fn get_value(&self, key: &str) -> Result<String, ConfigError> {
        match key {
            "default_profile" => Ok(self.default_profile.clone()),
            "default_timeout_ms" => Ok(self.default_timeout_ms.to_string()),
            "default_concurrency" => Ok(self.default_concurrency.to_string()),
            "ai_enabled" => Ok(self.ai_enabled.to_string()),
            "ai_endpoint" => Ok(self.ai_endpoint.clone()),
            "ai_model" => Ok(self.ai_model.clone()),
            "auto_update" => Ok(self.auto_update.to_string()),
            other => Err(ConfigError::UnknownKey(other.to_owned())),
        }
    }

    /// Validate and update one configuration value.
    pub fn set_value(&mut self, key: &str, value: &str) -> Result<(), ConfigError> {
        let value = value.trim();
        match key {
            "default_profile" => {
                let normalized = value.to_ascii_lowercase();
                if !matches!(normalized.as_str(), "quick" | "standard") {
                    return Err(ConfigError::InvalidValue {
                        key: key.to_owned(),
                        reason: "valeurs autorisées: quick, standard".to_owned(),
                    });
                }
                self.default_profile = normalized;
            }
            "default_timeout_ms" => {
                let parsed: u64 = value.parse().map_err(|_| ConfigError::InvalidValue {
                    key: key.to_owned(),
                    reason: format!("entier attendu entre {MIN_TIMEOUT_MS} et {MAX_TIMEOUT_MS}"),
                })?;
                if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&parsed) {
                    return Err(ConfigError::InvalidValue {
                        key: key.to_owned(),
                        reason: format!(
                            "doit être compris entre {MIN_TIMEOUT_MS} et {MAX_TIMEOUT_MS}"
                        ),
                    });
                }
                self.default_timeout_ms = parsed;
            }
            "default_concurrency" => {
                let parsed: usize = value.parse().map_err(|_| ConfigError::InvalidValue {
                    key: key.to_owned(),
                    reason: format!("entier attendu entre 1 et {MAX_CONCURRENCY}"),
                })?;
                if !(1..=MAX_CONCURRENCY).contains(&parsed) {
                    return Err(ConfigError::InvalidValue {
                        key: key.to_owned(),
                        reason: format!("doit être compris entre 1 et {MAX_CONCURRENCY}"),
                    });
                }
                self.default_concurrency = parsed;
            }
            "ai_enabled" => {
                self.ai_enabled = parse_bool(value).ok_or_else(|| ConfigError::InvalidValue {
                    key: key.to_owned(),
                    reason: "booléen attendu: true ou false".to_owned(),
                })?;
            }
            "auto_update" => {
                self.auto_update = parse_bool(value).ok_or_else(|| ConfigError::InvalidValue {
                    key: key.to_owned(),
                    reason: "booléen attendu: true ou false".to_owned(),
                })?;
            }
            "ai_endpoint" => {
                if !is_safe_ai_endpoint(value) {
                    return Err(ConfigError::InvalidValue {
                        key: key.to_owned(),
                        reason: "doit être une URL https:// (ou http://localhost / http://127.0.0.1 / http://[::1])"
                            .to_owned(),
                    });
                }
                self.ai_endpoint = value.to_owned();
            }
            "ai_model" => {
                if value.is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
                    return Err(ConfigError::InvalidValue {
                        key: key.to_owned(),
                        reason: "nom de modèle non vide attendu (max 128 caractères)".to_owned(),
                    });
                }
                self.ai_model = value.to_owned();
            }
            other => return Err(ConfigError::UnknownKey(other.to_owned())),
        }
        Ok(())
    }

    /// Return all configuration entries in a deterministic display order.
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        vec![
            ("default_profile", self.default_profile.clone()),
            ("default_timeout_ms", self.default_timeout_ms.to_string()),
            ("default_concurrency", self.default_concurrency.to_string()),
            ("ai_enabled", self.ai_enabled.to_string()),
            ("ai_endpoint", self.ai_endpoint.clone()),
            ("ai_model", self.ai_model.clone()),
            ("auto_update", self.auto_update.to_string()),
        ]
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" | "oui" | "yes" => Some(true),
        "false" | "0" | "non" | "no" => Some(false),
        _ => None,
    }
}

/// Validate that an AI endpoint is HTTPS or loopback HTTP without credentials.
pub fn validate_ai_endpoint(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.len() > 512
        || trimmed
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err("URL vide ou caractères invalides".to_owned());
    }
    if is_safe_ai_endpoint(trimmed) {
        Ok(())
    } else {
        Err(
            "doit être une URL https:// (ou http://localhost / http://127.0.0.1 / http://[::1])"
                .to_owned(),
        )
    }
}

/// Normalize a chat-completions endpoint URL (trim whitespace and trailing `/`).
pub fn normalize_ai_endpoint(url: &str) -> Result<String, String> {
    let trimmed = url.trim().trim_end_matches('/').to_owned();
    validate_ai_endpoint(&trimmed)?;
    Ok(trimmed)
}

fn is_safe_ai_endpoint(url: &str) -> bool {
    if url.is_empty() || url.chars().any(|ch| ch.is_control() || ch.is_whitespace()) {
        return false;
    }
    if let Some(rest) = url.strip_prefix("https://") {
        return split_authority(rest)
            .is_some_and(|(host, port)| !host.is_empty() && port.is_none_or(valid_port));
    }
    if let Some(rest) = url.strip_prefix("http://") {
        let Some((host, port)) = split_authority(rest) else {
            return false;
        };
        let host = host.to_ascii_lowercase();
        let loopback = matches!(host.as_str(), "127.0.0.1" | "localhost" | "[::1]");
        return loopback && port.is_none_or(valid_port);
    }
    false
}

/// Split `rest` (everything after the scheme) into its host and optional port.
/// Returns `None` for empty authorities, userinfo (`@`), or malformed IPv6 literals.
fn split_authority(rest: &str) -> Option<(String, Option<&str>)> {
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    if let Some(inner) = authority.strip_prefix('[') {
        let close = inner.find(']')?;
        let after = &inner[close + 1..];
        let host = format!("[{}]", &inner[..close]);
        if after.is_empty() {
            return Some((host, None));
        }
        return Some((host, Some(after.strip_prefix(':')?)));
    }
    match authority.split_once(':') {
        Some((host, port)) if !host.is_empty() && !port.contains(':') => {
            Some((host.to_owned(), Some(port)))
        }
        Some(_) => None,
        None => Some((authority.to_owned(), None)),
    }
}

fn valid_port(port: &str) -> bool {
    !port.is_empty()
        && port.len() <= 5
        && port.chars().all(|ch| ch.is_ascii_digit())
        && port.parse::<u16>().is_ok_and(|value| value > 0)
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == '#' {
            return &line[..index];
        }
    }
    line
}

fn unquote_toml_value(raw: &str) -> Result<String, String> {
    if let Some(rest) = raw.strip_prefix('"') {
        let Some(inner) = rest.strip_suffix('"') else {
            return Err("chaîne entre guillemets non fermée".to_owned());
        };
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(other) => {
                        return Err(format!("séquence d'échappement non supportée: \\{other}"));
                    }
                    None => return Err("échappement incomplet en fin de chaîne".to_owned()),
                }
            } else {
                out.push(ch);
            }
        }
        Ok(out)
    } else if let Some(inner) = raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        Ok(inner.to_owned())
    } else {
        Ok(raw.to_owned())
    }
}

fn escape_toml_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn round_trips_config_through_toml_and_disk() {
        let mut config = AppConfig::default();
        config.set_value("default_profile", "standard").unwrap();
        config.set_value("default_timeout_ms", "1500").unwrap();
        config.set_value("default_concurrency", "32").unwrap();
        config.set_value("ai_enabled", "true").unwrap();
        config
            .set_value("ai_model", "nvidia/llama-3.1-nemotron-70b-instruct")
            .unwrap();

        let rendered = config.to_toml();
        assert_eq!(AppConfig::parse_toml(&rendered).unwrap(), config);

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("ro0t-config-{unique}.toml"));
        config.save(&path).unwrap();
        assert_eq!(AppConfig::load(&path).unwrap(), config);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn rejects_invalid_keys_values_and_unsafe_endpoints() {
        let mut config = AppConfig::default();
        assert!(matches!(
            config.set_value("api_key", "secret"),
            Err(ConfigError::UnknownKey(_))
        ));
        assert!(config.set_value("default_timeout_ms", "0").is_err());
        assert!(config.set_value("default_concurrency", "65").is_err());
        assert!(config.set_value("default_profile", "extreme").is_err());
        assert!(config.set_value("auto_update", "peut-être").is_err());
        for unsafe_endpoint in [
            "http://example.com/v1/chat/completions",
            "http://127.0.0.1.evil.example/v1",
            "http://localhost.evil.example/v1",
            "http://localhost@evil.example/v1",
            "http://[::1]evil.example/v1",
            "http://127.0.0.1:notaport/v1",
            "http://127.0.0.1:/v1",
            "https://",
            "https://user@example.com/v1",
            "https://example.com:99999/v1",
            "ftp://example.com/v1",
        ] {
            assert!(
                config.set_value("ai_endpoint", unsafe_endpoint).is_err(),
                "endpoint should be rejected: {unsafe_endpoint}"
            );
        }
        for safe_endpoint in [
            "http://127.0.0.1:8080/v1/chat/completions",
            "http://localhost:8080/v1",
            "http://[::1]:8080/v1",
            "http://LOCALHOST/v1",
            "https://integrate.api.nvidia.com/v1/chat/completions",
        ] {
            assert!(
                config.set_value("ai_endpoint", safe_endpoint).is_ok(),
                "endpoint should be accepted: {safe_endpoint}"
            );
        }
    }

    #[test]
    fn auto_update_defaults_on_and_round_trips() {
        let mut config = AppConfig::default();
        assert!(config.auto_update);
        assert_eq!(config.get_value("auto_update").unwrap(), "true");

        config.set_value("auto_update", "non").unwrap();
        assert!(!config.auto_update);
        assert_eq!(config.get_value("auto_update").unwrap(), "false");

        let rendered = config.to_toml();
        assert!(rendered.contains("auto_update = false"));
        assert_eq!(AppConfig::parse_toml(&rendered).unwrap(), config);

        let parsed = AppConfig::parse_toml("auto_update = false\n").unwrap();
        assert!(!parsed.auto_update);
        let parsed = AppConfig::parse_toml("auto_update = true\n").unwrap();
        assert!(parsed.auto_update);
    }

    #[test]
    fn ignores_comments_and_handles_missing_file_with_defaults() {
        let parsed = AppConfig::parse_toml(
            "# commentaire\n[scan]\ndefault_profile = \"standard\" # inline\n\n[ai]\nenabled = false\n",
        )
        .unwrap();
        assert_eq!(parsed.default_profile, "standard");
        assert!(!parsed.ai_enabled);
        assert!(parsed.auto_update);

        let missing = std::env::temp_dir().join("ro0t-definitely-missing-config-xyz.toml");
        assert_eq!(AppConfig::load(&missing).unwrap(), AppConfig::default());
    }
}

//! Runtime metadata file and local stop client for the console.

use serde::{Deserialize, Serialize};
use std::{fs, io, net::Ipv4Addr, path::Path, time::Duration};
use thiserror::Error;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use uuid::Uuid;

/// Default runtime file name stored next to the SQLite database.
pub const RUNTIME_FILE_NAME: &str = "console-runtime.json";

/// Metadata written by a running console instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeFile {
    pub instance_id: Uuid,
    pub pid: u32,
    pub port: u16,
    pub token: String,
    pub started_at_unix_ms: i64,
    pub version: String,
}

/// Errors while reading or writing the runtime metadata file.
#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("fichier d'exécution: {0}")]
    Io(#[from] io::Error),
    #[error("fichier d'exécution invalide: {0}")]
    Json(#[from] serde_json::Error),
}

impl RuntimeFile {
    /// Read runtime metadata from disk.
    pub fn read(path: &Path) -> Result<Self, RuntimeError> {
        let content = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&content)?)
    }

    pub(crate) fn write(&self, path: &Path) -> Result<(), RuntimeError> {
        let content = serde_json::to_vec_pretty(self)?;
        write_private_file(path, &content)?;
        Ok(())
    }
}

fn write_private_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        file.write_all(contents)?;
        file.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        fs::write(path, contents)?;
    }
    Ok(())
}

pub(crate) async fn runtime_instance_alive(runtime: &RuntimeFile) -> bool {
    match raw_http(
        runtime.port,
        "GET",
        "/api/v1/health",
        None,
        None,
        Duration::from_millis(800),
    )
    .await
    {
        Ok(response) => {
            response.status == 200
                && response.body.contains("ro0t-console")
                && response.body.contains(&runtime.instance_id.to_string())
        }
        Err(_) => false,
    }
}

pub(crate) fn remove_runtime_if_owned(path: &Path, instance_id: Uuid) {
    if let Ok(runtime) = RuntimeFile::read(path)
        && runtime.instance_id == instance_id
    {
        let _ = fs::remove_file(path);
    }
}

/// Return the live console instance described by `runtime_path`, if any.
///
/// A missing, unreadable, or stale runtime file is reported as `None`; the caller
/// can then start a fresh instance.
pub async fn running_instance(runtime_path: &Path) -> Result<Option<RuntimeFile>, RuntimeError> {
    let runtime = match RuntimeFile::read(runtime_path) {
        Ok(runtime) => runtime,
        Err(RuntimeError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    if runtime_instance_alive(&runtime).await {
        Ok(Some(runtime))
    } else {
        remove_runtime_if_owned(runtime_path, runtime.instance_id);
        Ok(None)
    }
}

/// Result of requesting the local console to stop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopOutcome {
    Stopped { port: u16, cancelled_jobs: usize },
    ActiveJobs { port: u16, count: usize },
}

/// Errors returned by the local stop client.
#[derive(Debug, Error)]
pub enum StopError {
    #[error("{0}")]
    NotRunning(String),
    #[error("jeton d'instance refusé par la console locale")]
    Unauthorized,
    #[error("réponse invalide de la console locale: {0}")]
    Protocol(String),
    #[error("fichier d'exécution invalide: {0}")]
    Runtime(String),
    #[error("erreur d'entrée/sortie: {0}")]
    Io(String),
}

struct RawResponse {
    status: u16,
    body: String,
}

/// Ask the console instance described by `runtime_path` to shut down cleanly.
pub async fn stop_running_instance(
    runtime_path: &Path,
    force: bool,
) -> Result<StopOutcome, StopError> {
    let runtime = match RuntimeFile::read(runtime_path) {
        Ok(runtime) => runtime,
        Err(RuntimeError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
            return Err(StopError::NotRunning(
                "aucune console locale en cours d'exécution".to_owned(),
            ));
        }
        Err(error) => return Err(StopError::Runtime(error.to_string())),
    };
    let port = runtime.port;

    let health = match raw_http(
        port,
        "GET",
        "/api/v1/health",
        None,
        None,
        Duration::from_secs(2),
    )
    .await
    {
        Ok(response) => response,
        Err(StopError::NotRunning(_)) => {
            remove_runtime_if_owned(runtime_path, runtime.instance_id);
            return Err(StopError::NotRunning(format!(
                "aucune console active sur le port {port}"
            )));
        }
        Err(error) => return Err(error),
    };
    if health.status != 200
        || !health.body.contains("ro0t-console")
        || !health.body.contains(&runtime.instance_id.to_string())
    {
        return Err(StopError::Protocol(format!(
            "l'instance sur le port {port} ne correspond pas à cette console Ro0t"
        )));
    }

    let body = if force {
        r#"{"force":true}"#
    } else {
        r#"{"force":false}"#
    };
    let response = raw_http(
        port,
        "POST",
        "/api/v1/system/shutdown",
        Some(&runtime.token),
        Some(body),
        Duration::from_secs(if force { 15 } else { 3 }),
    )
    .await?;

    match response.status {
        200 => {
            let value: serde_json::Value =
                serde_json::from_str(&response.body).unwrap_or(serde_json::Value::Null);
            let cancelled_jobs = value
                .get("cancelled_jobs")
                .and_then(serde_json::Value::as_u64)
                .and_then(|count| usize::try_from(count).ok())
                .unwrap_or(0);
            if !wait_until_stopped(port, Duration::from_secs(8)).await {
                return Err(StopError::Protocol(format!(
                    "le serveur du port {port} n'a pas confirmé son arrêt"
                )));
            }
            remove_runtime_if_owned(runtime_path, runtime.instance_id);
            Ok(StopOutcome::Stopped {
                port,
                cancelled_jobs,
            })
        }
        409 => {
            let value: serde_json::Value =
                serde_json::from_str(&response.body).unwrap_or(serde_json::Value::Null);
            let count = value
                .pointer("/error/active_jobs")
                .and_then(serde_json::Value::as_u64)
                .and_then(|count| usize::try_from(count).ok())
                .unwrap_or(1);
            Ok(StopOutcome::ActiveJobs { port, count })
        }
        401 => Err(StopError::Unauthorized),
        status => Err(StopError::Protocol(format!(
            "réponse inattendue de la console locale (HTTP {status})"
        ))),
    }
}

async fn raw_http(
    port: u16,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&str>,
    duration: Duration,
) -> Result<RawResponse, StopError> {
    let mut request =
        format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n");
    if let Some(token) = token {
        request.push_str(&format!("X-Ro0t-Token: {token}\r\n"));
    }
    if let Some(body) = body {
        request.push_str("Content-Type: application/json\r\n");
        request.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
        request.push_str(body);
    } else {
        request.push_str("\r\n");
    }

    let exchange = async {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
        stream.write_all(request.as_bytes()).await?;
        let mut buffer = Vec::new();
        stream.read_to_end(&mut buffer).await?;
        Ok::<_, io::Error>(buffer)
    };

    let buffer = match timeout(duration, exchange).await {
        Ok(Ok(buffer)) => buffer,
        Ok(Err(error))
            if matches!(
                error.kind(),
                io::ErrorKind::ConnectionRefused
                    | io::ErrorKind::ConnectionReset
                    | io::ErrorKind::TimedOut
            ) =>
        {
            return Err(StopError::NotRunning(format!(
                "aucune console active sur le port {port}"
            )));
        }
        Ok(Err(error)) => return Err(StopError::Io(error.to_string())),
        Err(_) => {
            return Err(StopError::Io(format!(
                "délai dépassé en contactant 127.0.0.1:{port}"
            )));
        }
    };

    let text = String::from_utf8_lossy(&buffer);
    let (head, raw_body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or_else(|| StopError::Protocol("réponse HTTP invalide".to_owned()))?;
    let body = if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        decode_chunked(raw_body)?
    } else {
        raw_body.to_owned()
    };
    Ok(RawResponse { status, body })
}

fn decode_chunked(body: &str) -> Result<String, StopError> {
    let mut output = String::new();
    let mut remaining = body;
    loop {
        let Some((size_line, after)) = remaining.split_once("\r\n") else {
            return Err(StopError::Protocol("réponse chunked invalide".to_owned()));
        };
        let size_text = size_line.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|_| StopError::Protocol("taille de chunk invalide".to_owned()))?;
        if size == 0 {
            break;
        }
        if after.len() < size || !after.is_char_boundary(size) {
            return Err(StopError::Protocol("chunk incomplet".to_owned()));
        }
        output.push_str(&after[..size]);
        remaining = after[size..].strip_prefix("\r\n").unwrap_or(&after[size..]);
    }
    Ok(output)
}

async fn wait_until_stopped(port: u16, duration: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + duration;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return false;
        }
        match timeout(
            remaining.min(Duration::from_secs(3)),
            TcpStream::connect((Ipv4Addr::LOCALHOST, port)),
        )
        .await
        {
            Ok(Err(error)) if error.kind() == io::ErrorKind::ConnectionRefused => return true,
            Ok(Ok(stream)) => drop(stream),
            _ => {}
        }
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

//! Embedded local web console for Ro0t Security Console.
//!
//! The server only binds `127.0.0.1`, validates Host/Origin, requires a
//! per-launch session token for API calls, and never exposes provider secrets.

mod api;
mod assets;
mod console_api;
mod error;
mod runtime;
mod state;
mod tray;
mod ws;

pub use runtime::{
    RUNTIME_FILE_NAME, RuntimeError, RuntimeFile, StopError, StopOutcome, running_instance,
    stop_running_instance,
};
pub use state::{AppState, WebOptions};
pub use tray::{
    AutostartStatus, TrayCommand, TrayEvent, TrayHandle, TrayOpenUrl, TraySnapshot, TrayState,
    autostart_status, run_tray, set_autostart_enabled, snapshot_state as tray_snapshot,
};

use axum::{
    Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderName, HeaderValue, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use r4_jobs::JobManager;
use r4_storage::{Database, StorageError};
use std::{
    collections::HashMap,
    io,
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    sync::{Arc, Mutex, atomic::AtomicBool},
};
use thiserror::Error;
use tokio::{net::TcpListener, sync::watch, task::JoinHandle};
use uuid::Uuid;

pub(crate) const CONSOLE_SERVICE_NAME: &str = "ro0t-console";
pub(crate) const TOKEN_HEADER: &str = "x-ro0t-token";
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ws://127.0.0.1:* ws://localhost:*; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'";
const PORT_FALLBACK_ATTEMPTS: u16 = 10;

/// Errors raised while launching or running the local console server.
#[derive(Debug, Error)]
pub enum WebError {
    #[error("impossible d'écouter sur 127.0.0.1:{port}: {source}")]
    Bind {
        port: u16,
        #[source]
        source: io::Error,
    },
    #[error("aucun port disponible sur 127.0.0.1 à partir de {requested}: {detail}")]
    NoPort { requested: u16, detail: String },
    #[error(
        "une console Ro0t est déjà en cours d'exécution sur 127.0.0.1:{port}; utilisez `ro0t stop` ou l'interface existante"
    )]
    AlreadyRunning { port: u16 },
    #[error("erreur d'entrée/sortie: {0}")]
    Io(#[from] io::Error),
    #[error("stockage local: {0}")]
    Storage(#[from] StorageError),
    #[error("gestion des tâches: {0}")]
    Jobs(#[from] r4_jobs::JobError),
    #[error(transparent)]
    Runtime(#[from] RuntimeError),
    #[error("serveur local: {0}")]
    Server(#[source] io::Error),
    #[error("tâche serveur interrompue: {0}")]
    Join(String),
}

/// Handle to a running local console server.
pub struct RunningServer {
    state: Arc<AppState>,
    server_task: JoinHandle<Result<(), io::Error>>,
}

impl RunningServer {
    /// Shared state, useful to trigger shutdown from a signal handler.
    pub fn state(&self) -> Arc<AppState> {
        self.state.clone()
    }

    /// Address the console is bound to (always loopback).
    pub fn addr(&self) -> SocketAddr {
        SocketAddr::from((Ipv4Addr::LOCALHOST, self.state.port))
    }

    /// Actual local port, which may differ from the requested port after fallback.
    pub fn port(&self) -> u16 {
        self.state.port
    }

    /// Per-launch session token.
    pub fn token(&self) -> &str {
        &self.state.token
    }

    /// Browser URL including the token in the URL fragment (never sent to the server).
    pub fn url_with_token(&self) -> String {
        format!(
            "http://127.0.0.1:{}/#ro0t_token={}",
            self.state.port, self.state.token
        )
    }

    /// Wait until the server stops and remove its runtime file.
    pub async fn wait(mut self) -> Result<(), WebError> {
        let result = (&mut self.server_task).await;
        runtime::remove_runtime_if_owned(&self.state.runtime_path, self.state.instance_id);
        match result {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(WebError::Server(error)),
            Err(error) => Err(WebError::Join(error.to_string())),
        }
    }
}

/// Launch the local console and write its runtime metadata file.
pub async fn launch(options: WebOptions) -> Result<RunningServer, WebError> {
    for path in [
        &options.db_path,
        &options.config_path,
        &options.runtime_path,
    ] {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
    }

    if let Ok(existing) = RuntimeFile::read(&options.runtime_path)
        && runtime::runtime_instance_alive(&existing).await
    {
        return Err(WebError::AlreadyRunning {
            port: existing.port,
        });
    }

    let listener = bind_loopback(options.port).await?;
    let port = listener.local_addr()?.port();
    let database = Database::open(&options.db_path)?;
    let db = Arc::new(Mutex::new(database));
    let jobs = JobManager::new(db.clone())?;
    let (shutdown_tx, _) = watch::channel(false);
    let instance_id = Uuid::new_v4();
    let token = state::generate_token();
    let started_at_unix_ms = state::now_unix_ms();
    let data_dir = options
        .db_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let state = Arc::new(AppState {
        jobs,
        db,
        db_path: options.db_path.clone(),
        config_path: options.config_path.clone(),
        config_lock: Mutex::new(()),
        runtime_path: options.runtime_path.clone(),
        instance_id,
        token: token.clone(),
        port,
        version: options.version.clone(),
        started_at_unix_ms,
        shutdown_tx,
        shutting_down: AtomicBool::new(false),
        pending_plans: Mutex::new(HashMap::new()),
        vault: r4_ai::SecretVault::new(&data_dir),
        ai_client: r4_ai::AiClient::new(),
        nse_scripts_dir: options
            .nse_scripts_dir
            .clone()
            .or_else(r4_core::default_nse_scripts_dir),
        audit_path: data_dir.join("audit.jsonl"),
        ai_chat_lock: tokio::sync::Mutex::new(()),
    });
    let router = build_router(state.clone());
    let server_state = state.clone();
    let server_task = tokio::spawn(async move {
        let mut shutdown = server_state.shutdown_receiver();
        let signal = async move {
            loop {
                if *shutdown.borrow() {
                    break;
                }
                if shutdown.changed().await.is_err() {
                    break;
                }
            }
        };
        axum::serve(listener, router)
            .with_graceful_shutdown(signal)
            .await
    });

    let runtime = RuntimeFile {
        instance_id,
        pid: std::process::id(),
        port,
        token,
        started_at_unix_ms,
        version: options.version,
    };
    if let Err(error) = runtime.write(&options.runtime_path) {
        let _ = state.shutdown_tx.send(true);
        let _ = server_task.await;
        return Err(error.into());
    }

    Ok(RunningServer { state, server_task })
}

pub(crate) fn build_router(state: Arc<AppState>) -> Router {
    let guard_state = state.clone();
    Router::new()
        .route("/api/v1/health", get(api::health))
        .route("/api/v1/status", get(api::status))
        .route("/api/v1/capabilities", get(console_api::capabilities))
        .route(
            "/api/v1/network/interfaces",
            get(console_api::network_interfaces),
        )
        .route("/api/v1/hosts", get(console_api::list_hosts))
        .route("/api/v1/services", get(console_api::list_services))
        .route("/api/v1/audit", get(console_api::list_audit))
        .route(
            "/api/v1/service/autostart",
            get(console_api::autostart_status).put(console_api::set_autostart),
        )
        .route(
            "/api/v1/settings",
            get(api::get_settings).put(api::update_settings),
        )
        .route("/api/v1/storage", get(api::storage_info))
        .route("/api/v1/scan-plans", post(api::create_scan_plan))
        .route("/api/v1/jobs", get(api::list_jobs).post(api::create_job))
        .route("/api/v1/jobs/{id}", get(api::get_job))
        .route("/api/v1/jobs/{id}/cancel", post(api::cancel_job))
        .route("/api/v1/scans", get(console_api::list_scans))
        .route("/api/v1/scans/compare", get(console_api::compare_scans))
        .route(
            "/api/v1/scans/{id}",
            get(console_api::get_scan)
                .patch(console_api::patch_scan)
                .delete(console_api::delete_scan),
        )
        .route("/api/v1/reports/{id}", get(console_api::get_report))
        .route(
            "/api/v1/profiles",
            get(console_api::list_profiles).post(console_api::create_profile),
        )
        .route(
            "/api/v1/profiles/{id}",
            get(console_api::get_profile)
                .put(console_api::update_profile)
                .delete(console_api::delete_profile),
        )
        .route(
            "/api/v1/target-groups",
            get(console_api::list_target_groups).post(console_api::create_target_group),
        )
        .route(
            "/api/v1/target-groups/{id}",
            put(console_api::update_target_group).delete(console_api::delete_target_group),
        )
        .route(
            "/api/v1/nse/scripts",
            get(console_api::list_nse_scripts).post(console_api::save_nse_script),
        )
        .route(
            "/api/v1/nse/scripts/{id}",
            get(console_api::get_nse_script)
                .put(console_api::update_nse_script)
                .delete(console_api::delete_nse_script),
        )
        .route("/api/v1/nse/run", post(console_api::run_nse_script))
        .route("/api/v1/ai/status", get(console_api::ai_status))
        .route(
            "/api/v1/ai/provider",
            get(console_api::ai_provider).put(console_api::update_ai_provider),
        )
        .route(
            "/api/v1/ai/key",
            post(console_api::save_ai_key).delete(console_api::delete_ai_key),
        )
        .route("/api/v1/ai/test", post(console_api::test_ai_provider))
        .route("/api/v1/ai/models", get(console_api::ai_models))
        .route(
            "/api/v1/ai/conversations",
            get(console_api::list_conversations).post(console_api::create_conversation),
        )
        .route(
            "/api/v1/ai/conversations/{id}",
            get(console_api::get_conversation)
                .patch(console_api::rename_conversation)
                .delete(console_api::delete_conversation),
        )
        .route(
            "/api/v1/ai/conversations/{id}/messages",
            get(console_api::list_messages).post(console_api::send_message),
        )
        .route(
            "/api/v1/ai/data",
            axum::routing::delete(console_api::delete_ai_data),
        )
        .route("/api/v1/system/shutdown", post(api::shutdown))
        .route("/ws", get(ws::ws_handler))
        .route("/", get(assets::serve_index))
        .fallback(assets::spa_fallback)
        .layer(middleware::from_fn_with_state(guard_state, guard_request))
        .layer(DefaultBodyLimit::max(64 * 1_024))
        .with_state(state)
}

async fn guard_request(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .map(str::to_ascii_lowercase);
    if !host
        .as_deref()
        .is_some_and(|value| state.host_allowed(value))
    {
        return with_security_headers(
            error::ApiError::forbidden("invalid_host", "en-tête Host non autorisé").into_response(),
        );
    }
    if let Some(origin) = request.headers().get(header::ORIGIN) {
        let allowed = origin
            .to_str()
            .ok()
            .is_some_and(|value| state.origin_allowed(value));
        if !allowed {
            return with_security_headers(
                error::ApiError::forbidden("invalid_origin", "origine non autorisée")
                    .into_response(),
            );
        }
    }

    let path = request.uri().path().to_owned();
    if path.starts_with("/api/") && path != "/api/v1/health" {
        let candidate = request
            .headers()
            .get(TOKEN_HEADER)
            .and_then(|value| value.to_str().ok());
        if !candidate.is_some_and(|value| state.token_matches(value)) {
            return with_security_headers(error::ApiError::unauthorized().into_response());
        }
    }

    let response = next.run(request).await;
    with_security_headers(response)
}

fn with_security_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    if !headers.contains_key(header::CONTENT_SECURITY_POLICY) {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CONTENT_SECURITY_POLICY),
        );
    }
    if !headers.contains_key(header::CACHE_CONTROL) {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    response
}

async fn bind_loopback(requested: u16) -> Result<TcpListener, WebError> {
    if requested == 0 {
        return TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(|source| WebError::Bind { port: 0, source });
    }
    let mut last_error = None;
    for offset in 0..=PORT_FALLBACK_ATTEMPTS {
        let Some(port) = requested.checked_add(offset) else {
            break;
        };
        match TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
            Ok(listener) => return Ok(listener),
            Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
                last_error = Some(error);
            }
            Err(error) => {
                return Err(WebError::Bind {
                    port,
                    source: error,
                });
            }
        }
    }
    Err(WebError::NoPort {
        requested,
        detail: last_error
            .map(|error| error.to_string())
            .unwrap_or_else(|| "ports occupés".to_owned()),
    })
}

/// Returns whether a stale runtime file belongs to no live server on its recorded port.
pub fn runtime_is_stale(runtime: &RuntimeFile) -> bool {
    std::net::TcpStream::connect_timeout(
        &SocketAddr::from((Ipv4Addr::LOCALHOST, runtime.port)),
        std::time::Duration::from_millis(200),
    )
    .is_err()
}

/// Helper used by the CLI to compute a runtime path next to the database.
pub fn runtime_path_for_db(db_path: &Path) -> std::path::PathBuf {
    db_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(RUNTIME_FILE_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };

    struct TestEnv {
        dir: std::path::PathBuf,
        db_path: std::path::PathBuf,
        config_path: std::path::PathBuf,
        runtime_path: std::path::PathBuf,
    }

    impl TestEnv {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("ro0t-web-test-{}", Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            Self {
                db_path: dir.join("roothacker.db"),
                config_path: dir.join("config.toml"),
                runtime_path: dir.join(RUNTIME_FILE_NAME),
                dir,
            }
        }

        fn options(&self, port: u16) -> WebOptions {
            WebOptions {
                port,
                db_path: self.db_path.clone(),
                config_path: self.config_path.clone(),
                runtime_path: self.runtime_path.clone(),
                version: "test".to_owned(),
                nse_scripts_dir: Some(self.dir.join("nse")),
            }
        }
    }

    impl Drop for TestEnv {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    struct TestResponse {
        status: u16,
        headers: String,
        body: String,
    }

    async fn http_call(
        port: u16,
        method: &str,
        path: &str,
        token: Option<&str>,
        host: Option<&str>,
        origin: Option<&str>,
        body: Option<&str>,
    ) -> TestResponse {
        let host_header = host
            .map(str::to_owned)
            .unwrap_or_else(|| format!("127.0.0.1:{port}"));
        let mut request =
            format!("{method} {path} HTTP/1.1\r\nHost: {host_header}\r\nConnection: close\r\n");
        if let Some(token) = token {
            request.push_str(&format!("X-Ro0t-Token: {token}\r\n"));
        }
        if let Some(origin) = origin {
            request.push_str(&format!("Origin: {origin}\r\n"));
        }
        if let Some(body) = body {
            request.push_str("Content-Type: application/json\r\n");
            request.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
            request.push_str(body);
        } else {
            request.push_str("\r\n");
        }

        http_raw(port, &request).await
    }

    async fn http_raw(port: u16, request: &str) -> TestResponse {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut buffer = Vec::new();
        let mut chunk = [0_u8; 4096];
        loop {
            match tokio::time::timeout(Duration::from_millis(500), stream.read(&mut chunk)).await {
                Ok(Ok(0)) | Err(_) => break,
                Ok(Ok(read)) => buffer.extend_from_slice(&chunk[..read]),
                Ok(Err(error)) => panic!("read failed: {error}"),
            }
        }
        let text = String::from_utf8_lossy(&buffer).into_owned();
        let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
        let status = head
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|value| value.parse::<u16>().ok())
            .expect("valid HTTP status line");
        TestResponse {
            status,
            headers: head.to_ascii_lowercase(),
            body: body.to_owned(),
        }
    }

    async fn shutdown_server(port: u16, token: &str) -> TestResponse {
        http_call(
            port,
            "POST",
            "/api/v1/system/shutdown",
            Some(token),
            None,
            None,
            Some("{}"),
        )
        .await
    }

    #[tokio::test]
    async fn starts_on_loopback_serves_assets_and_stops_gracefully() {
        let env = TestEnv::new();
        let server = launch(env.options(0)).await.unwrap();
        let port = server.port();
        let token = server.token().to_owned();
        assert!(server.addr().ip().is_loopback());
        assert_eq!(server.addr().port(), port);
        assert!(env.runtime_path.exists());

        let health = http_call(port, "GET", "/api/v1/health", None, None, None, None).await;
        assert_eq!(health.status, 200);
        assert!(health.body.contains("ro0t-console"));
        assert!(
            health
                .headers
                .contains("content-security-policy: default-src 'self'")
        );

        let index = http_call(port, "GET", "/", None, None, None, None).await;
        assert_eq!(index.status, 200);
        assert!(index.headers.contains("content-type: text/html"));
        let spa = http_call(port, "GET", "/jobs", None, None, None, None).await;
        assert_eq!(spa.status, 200);
        assert!(spa.headers.contains("content-type: text/html"));
        let missing_asset =
            http_call(port, "GET", "/assets/unknown.js", None, None, None, None).await;
        assert_eq!(missing_asset.status, 404);

        let ws_bad = http_raw(
            port,
            &format!(
                "GET /ws?token=wrong HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
            ),
        )
        .await;
        assert_eq!(ws_bad.status, 401);

        let shutdown = shutdown_server(port, &token).await;
        assert_eq!(shutdown.status, 200, "{}", shutdown.body);
        assert!(shutdown.body.contains("\"stopping\":true"));
        server.wait().await.unwrap();
        assert!(!env.runtime_path.exists());
        assert!(
            TcpStream::connect((Ipv4Addr::LOCALHOST, port))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn enforces_auth_host_and_origin() {
        let env = TestEnv::new();
        let server = launch(env.options(0)).await.unwrap();
        let port = server.port();
        let token = server.token().to_owned();

        let missing = http_call(port, "GET", "/api/v1/status", None, None, None, None).await;
        assert_eq!(missing.status, 401);
        assert!(missing.body.contains("unauthorized"));
        let wrong = http_call(
            port,
            "GET",
            "/api/v1/status",
            Some("not-the-token"),
            None,
            None,
            None,
        )
        .await;
        assert_eq!(wrong.status, 401);
        let bad_host = http_call(
            port,
            "GET",
            "/api/v1/status",
            Some(&token),
            Some("evil.example"),
            None,
            None,
        )
        .await;
        assert_eq!(bad_host.status, 403);
        let bad_origin = http_call(
            port,
            "GET",
            "/api/v1/status",
            Some(&token),
            None,
            Some("http://evil.example"),
            None,
        )
        .await;
        assert_eq!(bad_origin.status, 403);
        let ok_origin = format!("http://127.0.0.1:{port}");
        let ok = http_call(
            port,
            "GET",
            "/api/v1/status",
            Some(&token),
            None,
            Some(&ok_origin),
            None,
        )
        .await;
        assert_eq!(ok.status, 200, "{}", ok.body);
        assert!(ok.body.contains("\"scan_policy\":\"loopback_only\""));
        assert!(!ok.body.contains(&token));

        let unknown = http_call(
            port,
            "GET",
            "/api/v1/unknown",
            Some(&token),
            None,
            None,
            None,
        )
        .await;
        assert_eq!(unknown.status, 404);

        let shutdown = shutdown_server(port, &token).await;
        assert_eq!(shutdown.status, 200);
        server.wait().await.unwrap();
    }

    #[tokio::test]
    async fn confirmed_plan_runs_job_and_exposes_scan_report() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let open_port = listener.local_addr().unwrap().port();
        let env = TestEnv::new();
        let server = launch(env.options(0)).await.unwrap();
        let port = server.port();
        let token = server.token().to_owned();

        let plan_body = format!(
            r#"{{"target":"127.0.0.1","profile":"custom","ports":"{open_port}","timeout_ms":300,"max_concurrency":2}}"#
        );
        let plan = http_call(
            port,
            "POST",
            "/api/v1/scan-plans",
            Some(&token),
            None,
            None,
            Some(&plan_body),
        )
        .await;
        assert_eq!(plan.status, 200, "{}", plan.body);
        let plan_json: serde_json::Value = serde_json::from_str(&plan.body).unwrap();
        assert_eq!(plan_json["plan"]["port_count"], 1);
        assert_eq!(plan_json["plan"]["policy"], "loopback_only");
        let confirmation = plan_json["confirmation_token"].as_str().unwrap().to_owned();

        let missing = http_call(
            port,
            "POST",
            "/api/v1/jobs",
            Some(&token),
            None,
            None,
            Some("{}"),
        )
        .await;
        assert!(missing.status >= 400);

        let create_body = format!(r#"{{"confirmation_token":"{confirmation}"}}"#);
        let created = http_call(
            port,
            "POST",
            "/api/v1/jobs",
            Some(&token),
            None,
            None,
            Some(&create_body),
        )
        .await;
        assert_eq!(created.status, 202, "{}", created.body);
        let job: serde_json::Value = serde_json::from_str(&created.body).unwrap();
        let job_id = job["id"].as_str().unwrap().to_owned();

        let reused = http_call(
            port,
            "POST",
            "/api/v1/jobs",
            Some(&token),
            None,
            None,
            Some(&create_body),
        )
        .await;
        assert_eq!(reused.status, 409);

        let mut finished = serde_json::Value::Null;
        for _ in 0..200 {
            let response = http_call(
                port,
                "GET",
                &format!("/api/v1/jobs/{job_id}"),
                Some(&token),
                None,
                None,
                None,
            )
            .await;
            assert_eq!(response.status, 200);
            let value: serde_json::Value = serde_json::from_str(&response.body).unwrap();
            if value["status"] == "completed" || value["status"] == "failed" {
                finished = value;
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert_eq!(finished["status"], "completed", "{finished}");
        let scan_id = finished["scan_id"].as_str().unwrap().to_owned();

        let scan = http_call(
            port,
            "GET",
            &format!("/api/v1/scans/{scan_id}"),
            Some(&token),
            None,
            None,
            None,
        )
        .await;
        assert_eq!(scan.status, 200);
        let scan_json: serde_json::Value = serde_json::from_str(&scan.body).unwrap();
        assert_eq!(scan_json["ports"][0]["status"], "Open");

        let scans = http_call(
            port,
            "GET",
            "/api/v1/scans?limit=10",
            Some(&token),
            None,
            None,
            None,
        )
        .await;
        assert_eq!(scans.status, 200);
        assert!(scans.body.contains(&scan_id));

        let report = http_call(
            port,
            "GET",
            &format!("/api/v1/reports/{scan_id}?format=text&download=true"),
            Some(&token),
            None,
            None,
            None,
        )
        .await;
        assert_eq!(report.status, 200);
        assert!(report.headers.contains("content-disposition: attachment"));

        let report_json = http_call(
            port,
            "GET",
            &format!("/api/v1/reports/{scan_id}?format=json"),
            Some(&token),
            None,
            None,
            None,
        )
        .await;
        assert_eq!(report_json.status, 200);
        assert!(
            report_json
                .headers
                .contains("content-type: application/json; charset=utf-8")
        );
        assert!(report_json.headers.contains("content-disposition: inline"));

        let report_html = http_call(
            port,
            "GET",
            &format!("/api/v1/reports/{scan_id}?format=html&download=true"),
            Some(&token),
            None,
            None,
            None,
        )
        .await;
        assert_eq!(report_html.status, 200);
        assert!(
            report_html
                .headers
                .contains("content-type: text/html; charset=utf-8")
        );
        assert!(
            report_html
                .headers
                .contains("content-disposition: attachment")
        );
        assert!(report_html.body.contains("<!doctype html>"));

        let shutdown = shutdown_server(port, &token).await;
        assert_eq!(shutdown.status, 200);
        server.wait().await.unwrap();
        drop(listener);
    }

    #[tokio::test]
    async fn rejects_non_loopback_plan_and_invalid_settings() {
        let env = TestEnv::new();
        let server = launch(env.options(0)).await.unwrap();
        let port = server.port();
        let token = server.token().to_owned();

        let blocked = http_call(
            port,
            "POST",
            "/api/v1/scan-plans",
            Some(&token),
            None,
            None,
            Some(r#"{"target":"192.168.1.10","profile":"quick"}"#),
        )
        .await;
        assert_eq!(blocked.status, 422);
        assert!(blocked.body.contains("target_not_allowed"));

        let bad_cross_origin = http_call(
            port,
            "POST",
            "/api/v1/scan-plans",
            Some(&token),
            None,
            Some("http://localhost.evil.test"),
            Some(r#"{"target":"127.0.0.1","profile":"quick"}"#),
        )
        .await;
        assert_eq!(bad_cross_origin.status, 403);

        let settings = http_call(
            port,
            "PUT",
            "/api/v1/settings",
            Some(&token),
            None,
            None,
            Some(r#"{"default_timeout_ms":450,"default_profile":"standard","auto_update":false}"#),
        )
        .await;
        assert_eq!(settings.status, 200, "{}", settings.body);
        assert!(settings.body.contains("\"default_timeout_ms\":450"));
        let invalid = http_call(
            port,
            "PUT",
            "/api/v1/settings",
            Some(&token),
            None,
            None,
            Some(r#"{"default_timeout_ms":0}"#),
        )
        .await;
        assert_eq!(invalid.status, 400);

        let storage = http_call(
            port,
            "GET",
            "/api/v1/storage",
            Some(&token),
            None,
            None,
            None,
        )
        .await;
        assert_eq!(storage.status, 200);
        assert!(storage.body.contains("\"schema_version\":3"));

        let shutdown = shutdown_server(port, &token).await;
        assert_eq!(shutdown.status, 200);
        server.wait().await.unwrap();
    }

    #[tokio::test]
    async fn uses_next_loopback_port_when_requested_port_is_busy() {
        let busy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let busy_port = busy.local_addr().unwrap().port();
        let env = TestEnv::new();
        let server = launch(env.options(busy_port)).await.unwrap();
        assert_ne!(server.port(), busy_port);
        assert!(server.addr().ip().is_loopback());
        let token = server.token().to_owned();
        let shutdown = shutdown_server(server.port(), &token).await;
        assert_eq!(shutdown.status, 200);
        server.wait().await.unwrap();
        drop(busy);
    }

    #[tokio::test]
    async fn stop_client_shuts_down_running_instance() {
        let env = TestEnv::new();
        let server = launch(env.options(0)).await.unwrap();
        let port = server.port();
        let outcome = stop_running_instance(&env.runtime_path, false)
            .await
            .unwrap();
        assert_eq!(
            outcome,
            StopOutcome::Stopped {
                port,
                cancelled_jobs: 0
            }
        );
        server.wait().await.unwrap();
        assert!(!env.runtime_path.exists());
        let again = stop_running_instance(&env.runtime_path, false).await;
        assert!(matches!(again, Err(StopError::NotRunning(_))));
    }

    #[tokio::test]
    async fn refuses_second_instance_until_first_is_stopped() {
        let env = TestEnv::new();
        let first = launch(env.options(0)).await.unwrap();
        let first_port = first.port();
        let first_token = first.token().to_owned();

        let second = launch(env.options(0)).await;
        assert!(
            matches!(second, Err(WebError::AlreadyRunning { port }) if port == first_port),
            "second launch must be rejected while the first console is alive"
        );

        let shutdown = shutdown_server(first_port, &first_token).await;
        assert_eq!(shutdown.status, 200, "{}", shutdown.body);
        first.wait().await.unwrap();

        let restarted = launch(env.options(0)).await.unwrap();
        let token = restarted.token().to_owned();
        let port = restarted.port();
        let shutdown = shutdown_server(port, &token).await;
        assert_eq!(shutdown.status, 200, "{}", shutdown.body);
        restarted.wait().await.unwrap();
    }

    #[tokio::test]
    async fn marks_unfinished_jobs_interrupted_on_startup() {
        use r4_storage::{JobRecord, JobStatus};

        let env = TestEnv::new();
        let now = state::now_unix_ms();
        let job_id = Uuid::new_v4();
        {
            let mut database = Database::open(&env.db_path).unwrap();
            database
                .insert_job(&JobRecord {
                    id: job_id,
                    kind: r4_jobs::JOB_KIND_TCP_SCAN.to_owned(),
                    status: JobStatus::Running,
                    progress_completed: 1,
                    progress_total: 4,
                    config: serde_json::json!({"target": "127.0.0.1"}),
                    result: None,
                    error: None,
                    scan_id: None,
                    created_at_unix_ms: now,
                    started_at_unix_ms: Some(now),
                    finished_at_unix_ms: None,
                    updated_at_unix_ms: now,
                })
                .unwrap();
        }

        let server = launch(env.options(0)).await.unwrap();
        let port = server.port();
        let token = server.token().to_owned();
        let response = http_call(
            port,
            "GET",
            &format!("/api/v1/jobs/{job_id}"),
            Some(&token),
            None,
            None,
            None,
        )
        .await;
        assert_eq!(response.status, 200, "{}", response.body);
        let job: serde_json::Value = serde_json::from_str(&response.body).unwrap();
        assert_eq!(job["status"], "interrupted");
        assert!(job["error"].is_string());

        let shutdown = shutdown_server(port, &token).await;
        assert_eq!(shutdown.status, 200);
        server.wait().await.unwrap();
    }
}

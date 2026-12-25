use r4_ai::{AiClient, SecretVault};
use r4_domain::console::ScanJobConfig;
use r4_jobs::{JobError, JobManager, TcpScanConfig};
use r4_storage::Database;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::watch;
use uuid::Uuid;

/// Console startup options supplied by the application layer.
#[derive(Debug, Clone)]
pub struct WebOptions {
    pub port: u16,
    pub db_path: PathBuf,
    pub config_path: PathBuf,
    pub runtime_path: PathBuf,
    pub version: String,
    /// Optional override for the custom NSE scripts directory (tests).
    pub nse_scripts_dir: Option<PathBuf>,
}

/// Validated configuration awaiting explicit user confirmation.
pub(crate) enum PendingScanConfig {
    Legacy(TcpScanConfig),
    Unified(Box<ScanJobConfig>),
}

pub(crate) struct PendingPlan {
    pub config: PendingScanConfig,
    pub created_at_unix_ms: i64,
    pub expires_at_unix_ms: i64,
}

/// Shared state for HTTP handlers, WebSocket streams, and shutdown control.
pub struct AppState {
    pub(crate) jobs: JobManager,
    pub(crate) db: Arc<Mutex<Database>>,
    pub(crate) db_path: PathBuf,
    pub(crate) config_path: PathBuf,
    pub(crate) config_lock: Mutex<()>,
    pub(crate) runtime_path: PathBuf,
    pub(crate) instance_id: Uuid,
    pub(crate) token: String,
    pub(crate) port: u16,
    pub(crate) version: String,
    pub(crate) started_at_unix_ms: i64,
    pub(crate) shutdown_tx: watch::Sender<bool>,
    pub(crate) shutting_down: AtomicBool,
    pub(crate) pending_plans: Mutex<HashMap<String, PendingPlan>>,
    pub(crate) vault: SecretVault,
    pub(crate) ai_client: AiClient,
    pub(crate) nse_scripts_dir: Option<PathBuf>,
    pub(crate) audit_path: PathBuf,
    pub(crate) ai_chat_lock: tokio::sync::Mutex<()>,
}

impl AppState {
    /// Subscribe to the broadcast shutdown signal.
    pub fn shutdown_receiver(&self) -> watch::Receiver<bool> {
        self.shutdown_tx.subscribe()
    }

    /// Whether a shutdown has already been requested.
    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::SeqCst)
    }

    /// Local port currently bound by this instance.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Unique identifier of this server process instance.
    pub fn instance_id(&self) -> Uuid {
        self.instance_id
    }

    /// Compare a candidate session token in constant time.
    pub fn token_matches(&self, candidate: &str) -> bool {
        constant_time_eq(candidate.as_bytes(), self.token.as_bytes())
    }

    /// Cancel active jobs (when forced) and schedule server shutdown.
    pub async fn shutdown_system(&self, force: bool) -> Result<usize, JobError> {
        let cancelled = self.jobs.shutdown(force).await?;
        self.signal_shutdown();
        Ok(cancelled)
    }

    pub(crate) fn signal_shutdown(&self) {
        if !self.shutting_down.swap(true, Ordering::SeqCst) {
            let shutdown_tx = self.shutdown_tx.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(120)).await;
                let _ = shutdown_tx.send(true);
            });
        }
    }

    pub(crate) fn host_allowed(&self, host: &str) -> bool {
        host.eq_ignore_ascii_case(&format!("127.0.0.1:{}", self.port))
            || host.eq_ignore_ascii_case(&format!("localhost:{}", self.port))
    }

    pub(crate) fn origin_allowed(&self, origin: &str) -> bool {
        origin.eq_ignore_ascii_case(&format!("http://127.0.0.1:{}", self.port))
            || origin.eq_ignore_ascii_case(&format!("http://localhost:{}", self.port))
    }

    pub(crate) fn db(&self) -> MutexGuard<'_, Database> {
        self.db
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn plans(&self) -> MutexGuard<'_, HashMap<String, PendingPlan>> {
        self.pending_plans
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn config_guard(&self) -> MutexGuard<'_, ()> {
        self.config_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub(crate) fn generate_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub(crate) fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (left_byte, right_byte) in left.iter().zip(right) {
        difference |= left_byte ^ right_byte;
    }
    difference == 0
}

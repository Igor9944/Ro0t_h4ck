//! SQLite persistence for observations produced by supported local scans.

use r4_domain::{PortResult, PortStatus, ScanLifecycle, ScanProfile};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, types::Type};
use serde::{Deserialize, Serialize};
use std::{io, net::IpAddr, path::Path, str::FromStr, time::Duration};
use thiserror::Error;
use uuid::Uuid;

const SCHEMA_VERSION: i64 = 3;
/// Maximum number of scans returned by a single history query.
pub const MAX_HISTORY_LIMIT: usize = 1_000;
/// Maximum number of console jobs returned by a single query.
pub const MAX_JOB_HISTORY: usize = 200;
const MAX_SCAN_PORTS: usize = 1_024;
const MAX_SCAN_CONCURRENCY: usize = 64;

const MIGRATION_1: &str = r#"
CREATE TABLE scan_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    target TEXT NOT NULL,
    profile TEXT NOT NULL CHECK (profile IN ('Quick', 'Standard', 'Custom')),
    timeout_ms INTEGER NOT NULL CHECK (timeout_ms BETWEEN 1 AND 30000),
    max_concurrency INTEGER NOT NULL CHECK (max_concurrency BETWEEN 1 AND 64),
    started_at_unix_ms INTEGER NOT NULL,
    finished_at_unix_ms INTEGER NOT NULL,
    elapsed_ms INTEGER NOT NULL CHECK (elapsed_ms >= 0),
    state TEXT NOT NULL CHECK (state IN ('Completed', 'Partial', 'Failed', 'Cancelled')),
    cancelled INTEGER NOT NULL CHECK (cancelled IN (0, 1))
);

CREATE INDEX idx_scan_sessions_started_at
    ON scan_sessions(started_at_unix_ms DESC);

CREATE TABLE selected_ports (
    scan_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    PRIMARY KEY (scan_id, port)
);

CREATE TABLE ports (
    scan_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
    target TEXT NOT NULL,
    port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    status TEXT NOT NULL CHECK (status IN ('Open', 'Closed', 'TimedOut', 'Unknown')),
    elapsed_ms INTEGER NOT NULL CHECK (elapsed_ms >= 0),
    PRIMARY KEY (scan_id, port)
);

CREATE INDEX idx_ports_scan_status ON ports(scan_id, status);
"#;

const MIGRATION_2: &str = r#"
CREATE TABLE console_jobs (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    status TEXT NOT NULL CHECK (
        status IN ('queued', 'running', 'cancelling', 'completed', 'failed', 'cancelled', 'interrupted')
    ),
    progress_completed INTEGER NOT NULL DEFAULT 0 CHECK (progress_completed >= 0),
    progress_total INTEGER NOT NULL DEFAULT 0 CHECK (progress_total >= 0),
    config_json TEXT NOT NULL,
    result_json TEXT,
    error TEXT,
    scan_id TEXT,
    created_at_unix_ms INTEGER NOT NULL,
    started_at_unix_ms INTEGER,
    finished_at_unix_ms INTEGER,
    updated_at_unix_ms INTEGER NOT NULL
);

CREATE INDEX idx_console_jobs_created_at
    ON console_jobs(created_at_unix_ms DESC, id DESC);
CREATE INDEX idx_console_jobs_status ON console_jobs(status);

CREATE TABLE console_preferences (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at_unix_ms INTEGER NOT NULL
);
"#;

const MIGRATION_3: &str = r#"
CREATE TABLE scan_results (
    id TEXT PRIMARY KEY NOT NULL,
    job_id TEXT,
    kind TEXT NOT NULL,
    state TEXT NOT NULL,
    cancelled INTEGER NOT NULL CHECK (cancelled IN (0, 1)),
    target_spec TEXT NOT NULL,
    policy TEXT NOT NULL,
    config_json TEXT NOT NULL,
    result_json TEXT NOT NULL,
    summary_json TEXT NOT NULL,
    host_count INTEGER NOT NULL DEFAULT 0 CHECK (host_count >= 0),
    open_port_count INTEGER NOT NULL DEFAULT 0 CHECK (open_port_count >= 0),
    service_count INTEGER NOT NULL DEFAULT 0 CHECK (service_count >= 0),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    label TEXT,
    started_at_unix_ms INTEGER NOT NULL,
    finished_at_unix_ms INTEGER NOT NULL,
    elapsed_ms INTEGER NOT NULL CHECK (elapsed_ms >= 0),
    created_at_unix_ms INTEGER NOT NULL,
    updated_at_unix_ms INTEGER NOT NULL
);

CREATE INDEX idx_scan_results_started_at
    ON scan_results(started_at_unix_ms DESC, id DESC);
CREATE INDEX idx_scan_results_kind ON scan_results(kind);
CREATE INDEX idx_scan_results_archived ON scan_results(archived);

CREATE TABLE scan_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    ports TEXT NOT NULL,
    protocol TEXT NOT NULL DEFAULT 'tcp',
    builtin INTEGER NOT NULL DEFAULT 0 CHECK (builtin IN (0, 1)),
    created_at_unix_ms INTEGER NOT NULL,
    updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE target_groups (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    targets TEXT NOT NULL,
    exclude_targets TEXT NOT NULL DEFAULT '',
    created_at_unix_ms INTEGER NOT NULL,
    updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE conversations (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    created_at_unix_ms INTEGER NOT NULL,
    updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE messages (
    id TEXT PRIMARY KEY NOT NULL,
    conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('system', 'user', 'assistant', 'error')),
    content TEXT NOT NULL,
    model TEXT,
    context_json TEXT,
    created_at_unix_ms INTEGER NOT NULL
);

CREATE INDEX idx_messages_conversation
    ON messages(conversation_id, created_at_unix_ms);

CREATE TABLE ai_providers (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    endpoint TEXT NOT NULL,
    model_mode TEXT NOT NULL CHECK (model_mode IN ('auto', 'manual')),
    model_selected TEXT,
    model_resolved TEXT,
    model_reason TEXT,
    key_hint TEXT,
    last_test_status TEXT,
    last_test_at_unix_ms INTEGER,
    last_test_message TEXT,
    models_json TEXT NOT NULL DEFAULT '[]',
    models_fetched_at_unix_ms INTEGER,
    updated_at_unix_ms INTEGER NOT NULL
);

INSERT INTO scan_profiles (id, name, description, ports, protocol, builtin, created_at_unix_ms, updated_at_unix_ms)
VALUES
    ('quick', 'Rapide', '8 ports web et administration les plus courants.', '22,80,443,3000,5000,8000,8080,8443', 'tcp', 1, 0, 0),
    ('standard', 'Standard', '20 ports TCP courants (web, messagerie, bases de données, accès distant).', '21,22,23,25,53,80,110,139,143,443,445,3306,3389,5432,5900,6379,8000,8080,8443,9000', 'tcp', 1, 0, 0),
    ('top100', 'Top 100', '100 ports TCP les plus fréquents.', 'top100', 'tcp', 1, 0, 0),
    ('full', 'Tous les ports TCP', 'Balayage des 65 535 ports TCP (long et bruyant).', 'all', 'tcp', 1, 0, 0),
    ('service', 'Services', 'Ports TCP courants avec empreintes de services.', '21,22,23,25,53,80,110,111,135,139,143,443,445,993,995,1433,1521,2049,2375,3306,3389,5432,5900,6379,8000,8080,8443,9000,9200,11211,27017', 'tcp', 1, 0, 0),
    ('discovery', 'Découverte', 'Sondes TCP légères pour identifier les hôtes actifs.', '22,80,443,445,3389,8080', 'tcp', 1, 0, 0);
"#;

/// Lifecycle state of a console background job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

impl JobStatus {
    /// Stable lowercase representation stored in SQLite and JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Cancelling => "cancelling",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }

    /// Parse a persisted status value.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "queued" => Some(Self::Queued),
            "running" => Some(Self::Running),
            "cancelling" => Some(Self::Cancelling),
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            "interrupted" => Some(Self::Interrupted),
            _ => None,
        }
    }

    /// Whether the job still holds a task slot or cancellation request.
    pub fn is_active(self) -> bool {
        matches!(self, Self::Queued | Self::Running | Self::Cancelling)
    }
}

/// One persistent console job (created by the local dashboard).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRecord {
    /// Stable job identifier.
    pub id: Uuid,
    /// Job kind (for example `tcp_scan`).
    pub kind: String,
    /// Current job status.
    pub status: JobStatus,
    /// Completed work units.
    pub progress_completed: usize,
    /// Total work units when known.
    pub progress_total: usize,
    /// Validated job configuration.
    pub config: serde_json::Value,
    /// Final structured result, when completed.
    pub result: Option<serde_json::Value>,
    /// Human-readable failure or interruption reason.
    pub error: Option<String>,
    /// Related scan identifier, when the job produced a scan.
    pub scan_id: Option<Uuid>,
    /// Creation timestamp (Unix milliseconds).
    pub created_at_unix_ms: i64,
    /// Execution start timestamp (Unix milliseconds).
    pub started_at_unix_ms: Option<i64>,
    /// Terminal timestamp (Unix milliseconds).
    pub finished_at_unix_ms: Option<i64>,
    /// Last persistence update timestamp (Unix milliseconds).
    pub updated_at_unix_ms: i64,
}

/// One persisted scan and its actual TCP observations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanRecord {
    /// Stable scan identifier.
    pub id: Uuid,
    /// Target IP address. Current persistence accepts loopback only.
    pub target: IpAddr,
    /// User-selected scan preset.
    pub profile: ScanProfile,
    /// Connection timeout in milliseconds.
    pub timeout_ms: u64,
    /// Maximum concurrent connection attempts.
    pub max_concurrency: usize,
    /// Ports selected in the plan, including ports not reached after cancellation.
    pub selected_ports: Vec<u16>,
    /// Unix timestamp in milliseconds.
    pub started_at_unix_ms: i64,
    /// Unix timestamp in milliseconds.
    pub finished_at_unix_ms: i64,
    /// Total scan duration in milliseconds.
    pub elapsed_ms: u64,
    /// Final lifecycle state.
    pub state: ScanLifecycle,
    /// Whether the scan was cancelled before all selected ports were checked.
    pub cancelled: bool,
    /// Port observations received from the engine.
    pub ports: Vec<PortResult>,
}

/// SQLite storage or record validation failure.
#[derive(Debug, Error)]
pub enum StorageError {
    /// SQLite operation failed.
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    /// The database was created by a newer application version.
    #[error("database schema version {found} is newer than supported version {supported}")]
    NewerSchema { found: i64, supported: i64 },
    /// A scan record violates application invariants.
    #[error("invalid scan record: {0}")]
    InvalidRecord(String),
    /// A job record violates application invariants.
    #[error("invalid job record: {0}")]
    InvalidJobRecord(String),
    /// The requested job does not exist.
    #[error("job not found: {0}")]
    JobNotFound(Uuid),
    /// History query count is outside the supported bound.
    #[error("history limit must be between 1 and {MAX_HISTORY_LIMIT}")]
    InvalidHistoryLimit,
    /// Job history limit is outside the supported bound.
    #[error("job history limit must be between 1 and {MAX_JOB_HISTORY}")]
    InvalidJobHistoryLimit,
}

/// Open a database and apply its versioned schema migrations.
pub struct Database {
    connection: Connection,
}

#[path = "console_store.rs"]
mod console_store;
pub use console_store::*;

impl Database {
    /// Open or create an on-disk database.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let connection = Connection::open(path)?;
        connection.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        Self::from_connection(connection)
    }

    /// Create an in-memory database for tests and ephemeral use.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(mut connection: Connection) -> Result<Self, StorageError> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", true)?;

        let mut version: i64 =
            connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(StorageError::NewerSchema {
                found: version,
                supported: SCHEMA_VERSION,
            });
        }

        if version < 1 {
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            transaction.execute_batch(MIGRATION_1)?;
            transaction.pragma_update(None, "user_version", 1)?;
            transaction.commit()?;
            version = 1;
        }

        if version < 2 {
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            transaction.execute_batch(MIGRATION_2)?;
            transaction.pragma_update(None, "user_version", 2)?;
            transaction.commit()?;
            version = 2;
        }

        if version < 3 {
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            transaction.execute_batch(MIGRATION_3)?;
            transaction.pragma_update(None, "user_version", 3)?;
            transaction.commit()?;
        }

        Ok(Self { connection })
    }

    /// Persist one completed or cancelled scan in a single transaction.
    pub fn save_scan(&mut self, scan: &ScanRecord) -> Result<(), StorageError> {
        validate_record(scan)?;

        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "INSERT INTO scan_sessions (
                 id, target, profile, timeout_ms, max_concurrency,
                 started_at_unix_ms, finished_at_unix_ms, elapsed_ms, state, cancelled
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                scan.id.to_string(),
                scan.target.to_string(),
                profile_name(scan.profile),
                to_i64(scan.timeout_ms, "timeout")?,
                to_i64(scan.max_concurrency as u64, "concurrency")?,
                scan.started_at_unix_ms,
                scan.finished_at_unix_ms,
                to_i64(scan.elapsed_ms, "elapsed time")?,
                lifecycle_name(scan.state).ok_or_else(|| {
                    StorageError::InvalidRecord("scan is not in a persistable state".to_owned())
                })?,
                scan.cancelled,
            ],
        )?;

        {
            let mut insert_port = transaction.prepare(
                "INSERT INTO ports (scan_id, target, port, status, elapsed_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            let scan_id = scan.id.to_string();
            for result in &scan.ports {
                insert_port.execute(rusqlite::params![
                    &scan_id,
                    result.target.to_string(),
                    result.port,
                    port_status_name(result.status),
                    to_i64(result.elapsed_ms, "port elapsed time")?,
                ])?;
            }
        }

        {
            let mut insert_selected = transaction
                .prepare("INSERT INTO selected_ports (scan_id, port) VALUES (?1, ?2)")?;
            let scan_id = scan.id.to_string();
            for port in &scan.selected_ports {
                insert_selected.execute(rusqlite::params![&scan_id, port])?;
            }
        }

        transaction.commit()?;
        Ok(())
    }

    /// Return the newest scan records, bounded to prevent unbounded reads.
    pub fn list_scans(&self, limit: usize) -> Result<Vec<ScanRecord>, StorageError> {
        if !(1..=MAX_HISTORY_LIMIT).contains(&limit) {
            return Err(StorageError::InvalidHistoryLimit);
        }

        let mut statement = self.connection.prepare(
            "SELECT id, target, profile, timeout_ms, max_concurrency,
                    started_at_unix_ms, finished_at_unix_ms, elapsed_ms, state, cancelled
             FROM scan_sessions
             ORDER BY started_at_unix_ms DESC, id DESC
             LIMIT ?1",
        )?;
        let rows = statement
            .query_map([limit as i64], scan_from_row)?
            .collect::<Result<Vec<_>, _>>()?;

        rows.into_iter()
            .map(|mut scan| {
                scan.ports = self.load_ports(scan.id)?;
                scan.selected_ports = self.load_selected_ports(scan.id)?;
                Ok(scan)
            })
            .collect()
    }

    /// Load one scan and its observations by identifier.
    pub fn get_scan(&self, id: Uuid) -> Result<Option<ScanRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, target, profile, timeout_ms, max_concurrency,
                    started_at_unix_ms, finished_at_unix_ms, elapsed_ms, state, cancelled
             FROM scan_sessions WHERE id = ?1",
        )?;
        let scan = statement
            .query_row([id.to_string()], scan_from_row)
            .optional()?;

        scan.map(|mut scan| {
            scan.ports = self.load_ports(scan.id)?;
            scan.selected_ports = self.load_selected_ports(scan.id)?;
            Ok(scan)
        })
        .transpose()
    }

    /// Return the current SQLite schema version.
    pub fn schema_version(&self) -> Result<i64, StorageError> {
        Ok(self
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))?)
    }

    /// Count all persisted scan sessions.
    pub fn count_scans(&self) -> Result<usize, StorageError> {
        let count: i64 =
            self.connection
                .query_row("SELECT COUNT(*) FROM scan_sessions", [], |row| row.get(0))?;
        usize::try_from(count)
            .map_err(|error| conversion_error(0, Type::Integer, error.to_string()))
            .map_err(StorageError::from)
    }

    /// Count all persisted console jobs.
    pub fn count_jobs(&self) -> Result<usize, StorageError> {
        let count: i64 =
            self.connection
                .query_row("SELECT COUNT(*) FROM console_jobs", [], |row| row.get(0))?;
        usize::try_from(count)
            .map_err(|error| conversion_error(0, Type::Integer, error.to_string()))
            .map_err(StorageError::from)
    }

    /// Insert a new console job.
    pub fn insert_job(&mut self, job: &JobRecord) -> Result<(), StorageError> {
        validate_job(job)?;
        let config_json = serde_json::to_string(&job.config).map_err(|error| {
            StorageError::InvalidJobRecord(format!("could not serialize config: {error}"))
        })?;
        let result_json = job
            .result
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|error| {
                StorageError::InvalidJobRecord(format!("could not serialize result: {error}"))
            })?;

        self.connection.execute(
            "INSERT INTO console_jobs (
                 id, kind, status, progress_completed, progress_total, config_json,
                 result_json, error, scan_id, created_at_unix_ms, started_at_unix_ms,
                 finished_at_unix_ms, updated_at_unix_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            rusqlite::params![
                job.id.to_string(),
                job.kind,
                job.status.as_str(),
                to_i64(job.progress_completed as u64, "job progress")?,
                to_i64(job.progress_total as u64, "job total")?,
                config_json,
                result_json,
                job.error,
                job.scan_id.map(|id| id.to_string()),
                job.created_at_unix_ms,
                job.started_at_unix_ms,
                job.finished_at_unix_ms,
                job.updated_at_unix_ms,
            ],
        )?;
        Ok(())
    }

    /// Update an existing console job.
    pub fn update_job(&mut self, job: &JobRecord) -> Result<(), StorageError> {
        validate_job(job)?;
        let config_json = serde_json::to_string(&job.config).map_err(|error| {
            StorageError::InvalidJobRecord(format!("could not serialize config: {error}"))
        })?;
        let result_json = job
            .result
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|error| {
                StorageError::InvalidJobRecord(format!("could not serialize result: {error}"))
            })?;

        let updated = self.connection.execute(
            "UPDATE console_jobs SET
                 kind = ?2, status = ?3, progress_completed = ?4, progress_total = ?5,
                 config_json = ?6, result_json = ?7, error = ?8, scan_id = ?9,
                 created_at_unix_ms = ?10, started_at_unix_ms = ?11,
                 finished_at_unix_ms = ?12, updated_at_unix_ms = ?13
             WHERE id = ?1",
            rusqlite::params![
                job.id.to_string(),
                job.kind,
                job.status.as_str(),
                to_i64(job.progress_completed as u64, "job progress")?,
                to_i64(job.progress_total as u64, "job total")?,
                config_json,
                result_json,
                job.error,
                job.scan_id.map(|id| id.to_string()),
                job.created_at_unix_ms,
                job.started_at_unix_ms,
                job.finished_at_unix_ms,
                job.updated_at_unix_ms,
            ],
        )?;
        if updated == 0 {
            return Err(StorageError::JobNotFound(job.id));
        }
        Ok(())
    }

    /// Load one console job.
    pub fn get_job(&self, id: Uuid) -> Result<Option<JobRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, kind, status, progress_completed, progress_total, config_json,
                    result_json, error, scan_id, created_at_unix_ms, started_at_unix_ms,
                    finished_at_unix_ms, updated_at_unix_ms
             FROM console_jobs WHERE id = ?1",
        )?;
        Ok(statement
            .query_row([id.to_string()], job_from_row)
            .optional()?)
    }

    /// Return the newest console jobs, bounded to prevent unbounded reads.
    pub fn list_jobs(&self, limit: usize) -> Result<Vec<JobRecord>, StorageError> {
        if !(1..=MAX_JOB_HISTORY).contains(&limit) {
            return Err(StorageError::InvalidJobHistoryLimit);
        }
        let mut statement = self.connection.prepare(
            "SELECT id, kind, status, progress_completed, progress_total, config_json,
                    result_json, error, scan_id, created_at_unix_ms, started_at_unix_ms,
                    finished_at_unix_ms, updated_at_unix_ms
             FROM console_jobs
             ORDER BY created_at_unix_ms DESC, id DESC
             LIMIT ?1",
        )?;
        let rows = statement
            .query_map([limit as i64], job_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Mark jobs left active by a previous process as interrupted.
    pub fn mark_interrupted_jobs(&mut self, now_unix_ms: i64) -> Result<usize, StorageError> {
        let updated = self.connection.execute(
            "UPDATE console_jobs SET
                 status = 'interrupted',
                 error = COALESCE(error, 'le serveur a redémarré avant la fin de la tâche'),
                 finished_at_unix_ms = COALESCE(finished_at_unix_ms, ?1),
                 updated_at_unix_ms = ?1
             WHERE status IN ('queued', 'running', 'cancelling')",
            [now_unix_ms],
        )?;
        Ok(updated)
    }

    /// Read one console preference.
    pub fn get_preference(&self, key: &str) -> Result<Option<String>, StorageError> {
        Ok(self
            .connection
            .query_row(
                "SELECT value FROM console_preferences WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Set one console preference.
    pub fn set_preference(
        &mut self,
        key: &str,
        value: &str,
        now_unix_ms: i64,
    ) -> Result<(), StorageError> {
        self.connection.execute(
            "INSERT INTO console_preferences (key, value, updated_at_unix_ms)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET
                 value = excluded.value,
                 updated_at_unix_ms = excluded.updated_at_unix_ms",
            rusqlite::params![key, value, now_unix_ms],
        )?;
        Ok(())
    }

    /// List all console preferences ordered by key.
    pub fn list_preferences(&self) -> Result<Vec<(String, String)>, StorageError> {
        let mut statement = self
            .connection
            .prepare("SELECT key, value FROM console_preferences ORDER BY key")?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn load_ports(&self, scan_id: Uuid) -> Result<Vec<PortResult>, StorageError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT target, port, status, elapsed_ms
             FROM ports WHERE scan_id = ?1 ORDER BY port",
        )?;
        statement
            .query_map([scan_id.to_string()], |row| {
                let target = parse_text(row, 0, IpAddr::from_str)?;
                let port = parse_port(row, 1)?;
                let status = parse_text(row, 2, parse_port_status)?;
                let elapsed_ms: i64 = row.get(3)?;
                let elapsed_ms = u64::try_from(elapsed_ms)
                    .map_err(|error| conversion_error(3, Type::Integer, error.to_string()))?;
                Ok(PortResult {
                    target,
                    port,
                    status,
                    elapsed_ms,
                })
            })?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    fn load_selected_ports(&self, scan_id: Uuid) -> Result<Vec<u16>, StorageError> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT port FROM selected_ports WHERE scan_id = ?1 ORDER BY port")?;
        statement
            .query_map([scan_id.to_string()], |row| parse_port(row, 0))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }
}

fn validate_record(scan: &ScanRecord) -> Result<(), StorageError> {
    if !scan.target.is_loopback() {
        return Err(StorageError::InvalidRecord(
            "only loopback observations may be persisted".to_owned(),
        ));
    }
    if scan.ports.len() > MAX_SCAN_PORTS {
        return Err(StorageError::InvalidRecord(
            "too many port observations".to_owned(),
        ));
    }
    if scan.selected_ports.is_empty() || scan.selected_ports.len() > MAX_SCAN_PORTS {
        return Err(StorageError::InvalidRecord(
            "selected ports are empty or exceed the supported limit".to_owned(),
        ));
    }
    let mut selected = std::collections::HashSet::with_capacity(scan.selected_ports.len());
    if scan
        .selected_ports
        .iter()
        .any(|port| *port == 0 || !selected.insert(*port))
    {
        return Err(StorageError::InvalidRecord(
            "selected ports must be unique nonzero ports".to_owned(),
        ));
    }
    if scan.timeout_ms == 0 || scan.timeout_ms > 30_000 {
        return Err(StorageError::InvalidRecord(
            "timeout is outside supported bounds".to_owned(),
        ));
    }
    if scan.max_concurrency == 0 || scan.max_concurrency > MAX_SCAN_CONCURRENCY {
        return Err(StorageError::InvalidRecord(
            "concurrency is outside supported bounds".to_owned(),
        ));
    }
    if scan.finished_at_unix_ms < scan.started_at_unix_ms {
        return Err(StorageError::InvalidRecord(
            "finish timestamp precedes start timestamp".to_owned(),
        ));
    }
    if !matches!(
        scan.state,
        ScanLifecycle::Completed
            | ScanLifecycle::Partial
            | ScanLifecycle::Failed
            | ScanLifecycle::Cancelled
    ) {
        return Err(StorageError::InvalidRecord(
            "scan is not in a terminal lifecycle state".to_owned(),
        ));
    }
    if scan.cancelled != (scan.state == ScanLifecycle::Cancelled) {
        return Err(StorageError::InvalidRecord(
            "cancellation flag does not match final state".to_owned(),
        ));
    }

    let mut ports = std::collections::HashSet::with_capacity(scan.ports.len());
    for result in &scan.ports {
        if result.target != scan.target
            || result.port == 0
            || !selected.contains(&result.port)
            || !ports.insert(result.port)
        {
            return Err(StorageError::InvalidRecord(
                "observed ports must match the target, be selected, and be unique/nonzero"
                    .to_owned(),
            ));
        }
    }

    Ok(())
}

fn validate_job(job: &JobRecord) -> Result<(), StorageError> {
    if job.kind.trim().is_empty() || job.kind.len() > 64 {
        return Err(StorageError::InvalidJobRecord(
            "job kind must be a short non-empty identifier".to_owned(),
        ));
    }
    if job.progress_total > 0 && job.progress_completed > job.progress_total {
        return Err(StorageError::InvalidJobRecord(
            "job progress exceeds total work units".to_owned(),
        ));
    }
    if let (Some(started), Some(finished)) = (job.started_at_unix_ms, job.finished_at_unix_ms)
        && finished < started
    {
        return Err(StorageError::InvalidJobRecord(
            "job finish timestamp precedes start timestamp".to_owned(),
        ));
    }
    if job.updated_at_unix_ms < job.created_at_unix_ms {
        return Err(StorageError::InvalidJobRecord(
            "job update timestamp precedes creation timestamp".to_owned(),
        ));
    }
    if job.status == JobStatus::Completed && job.result.is_none() {
        return Err(StorageError::InvalidJobRecord(
            "completed jobs require a result".to_owned(),
        ));
    }
    Ok(())
}

fn job_from_row(row: &Row<'_>) -> rusqlite::Result<JobRecord> {
    let id = parse_text(row, 0, Uuid::parse_str)?;
    let kind: String = row.get(1)?;
    let status = parse_text(row, 2, parse_job_status)?;
    let progress_completed = usize::try_from(parse_unsigned(row, 3)?)
        .map_err(|error| conversion_error(3, Type::Integer, error.to_string()))?;
    let progress_total = usize::try_from(parse_unsigned(row, 4)?)
        .map_err(|error| conversion_error(4, Type::Integer, error.to_string()))?;
    let config_text: String = row.get(5)?;
    let config = serde_json::from_str(&config_text)
        .map_err(|error| conversion_error(5, Type::Text, error.to_string()))?;
    let result_text: Option<String> = row.get(6)?;
    let result = result_text
        .map(|text| {
            serde_json::from_str(&text)
                .map_err(|error| conversion_error(6, Type::Text, error.to_string()))
        })
        .transpose()?;
    let error: Option<String> = row.get(7)?;
    let scan_id_text: Option<String> = row.get(8)?;
    let scan_id = scan_id_text
        .map(|text| {
            Uuid::parse_str(&text)
                .map_err(|error| conversion_error(8, Type::Text, error.to_string()))
        })
        .transpose()?;
    let created_at_unix_ms = row.get(9)?;
    let started_at_unix_ms = row.get(10)?;
    let finished_at_unix_ms = row.get(11)?;
    let updated_at_unix_ms = row.get(12)?;

    Ok(JobRecord {
        id,
        kind,
        status,
        progress_completed,
        progress_total,
        config,
        result,
        error,
        scan_id,
        created_at_unix_ms,
        started_at_unix_ms,
        finished_at_unix_ms,
        updated_at_unix_ms,
    })
}

fn parse_job_status(value: &str) -> Result<JobStatus, io::Error> {
    JobStatus::parse(value).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid job status: {value}"),
        )
    })
}

fn scan_from_row(row: &Row<'_>) -> rusqlite::Result<ScanRecord> {
    let id = parse_text(row, 0, Uuid::parse_str)?;
    let target = parse_text(row, 1, IpAddr::from_str)?;
    let profile = parse_text(row, 2, parse_profile)?;
    let timeout_ms = parse_unsigned(row, 3)?;
    let max_concurrency = parse_unsigned(row, 4)?;
    let started_at_unix_ms = row.get(5)?;
    let finished_at_unix_ms = row.get(6)?;
    let elapsed_ms = parse_unsigned(row, 7)?;
    let state = parse_text(row, 8, parse_lifecycle)?;
    let cancelled = row.get(9)?;

    Ok(ScanRecord {
        id,
        target,
        profile,
        timeout_ms,
        max_concurrency: usize::try_from(max_concurrency)
            .map_err(|error| conversion_error(4, Type::Integer, error.to_string()))?,
        selected_ports: Vec::new(),
        started_at_unix_ms,
        finished_at_unix_ms,
        elapsed_ms,
        state,
        cancelled,
        ports: Vec::new(),
    })
}

fn parse_unsigned(row: &Row<'_>, index: usize) -> rusqlite::Result<u64> {
    let value: i64 = row.get(index)?;
    u64::try_from(value).map_err(|error| conversion_error(index, Type::Integer, error.to_string()))
}

fn parse_port(row: &Row<'_>, index: usize) -> rusqlite::Result<u16> {
    let value: i64 = row.get(index)?;
    u16::try_from(value).map_err(|error| conversion_error(index, Type::Integer, error.to_string()))
}

fn parse_text<T, E: std::fmt::Display>(
    row: &Row<'_>,
    index: usize,
    parse: impl FnOnce(&str) -> Result<T, E>,
) -> rusqlite::Result<T> {
    let value: String = row.get(index)?;
    parse(&value).map_err(|error| conversion_error(index, Type::Text, error.to_string()))
}

fn conversion_error(index: usize, value_type: Type, message: String) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        index,
        value_type,
        Box::new(io::Error::new(io::ErrorKind::InvalidData, message)),
    )
}

fn profile_name(profile: ScanProfile) -> &'static str {
    match profile {
        ScanProfile::Quick => "Quick",
        ScanProfile::Standard => "Standard",
        ScanProfile::Custom => "Custom",
    }
}

fn parse_profile(value: &str) -> Result<ScanProfile, io::Error> {
    match value {
        "Quick" => Ok(ScanProfile::Quick),
        "Standard" => Ok(ScanProfile::Standard),
        "Custom" => Ok(ScanProfile::Custom),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid scan profile",
        )),
    }
}

fn lifecycle_name(lifecycle: ScanLifecycle) -> Option<&'static str> {
    match lifecycle {
        ScanLifecycle::Completed => Some("Completed"),
        ScanLifecycle::Partial => Some("Partial"),
        ScanLifecycle::Failed => Some("Failed"),
        ScanLifecycle::Cancelled => Some("Cancelled"),
        _ => None,
    }
}

fn parse_lifecycle(value: &str) -> Result<ScanLifecycle, io::Error> {
    match value {
        "Completed" => Ok(ScanLifecycle::Completed),
        "Partial" => Ok(ScanLifecycle::Partial),
        "Failed" => Ok(ScanLifecycle::Failed),
        "Cancelled" => Ok(ScanLifecycle::Cancelled),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid scan state",
        )),
    }
}

fn port_status_name(status: PortStatus) -> &'static str {
    match status {
        PortStatus::Open => "Open",
        PortStatus::Closed => "Closed",
        PortStatus::TimedOut => "TimedOut",
        PortStatus::Unknown => "Unknown",
    }
}

fn parse_port_status(value: &str) -> Result<PortStatus, io::Error> {
    match value {
        "Open" => Ok(PortStatus::Open),
        "Closed" => Ok(PortStatus::Closed),
        "TimedOut" => Ok(PortStatus::TimedOut),
        "Unknown" => Ok(PortStatus::Unknown),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid port status",
        )),
    }
}

fn to_i64(value: u64, field: &str) -> Result<i64, StorageError> {
    i64::try_from(value)
        .map_err(|_| StorageError::InvalidRecord(format!("{field} exceeds SQLite integer range")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::SystemTime};

    fn sample_scan() -> ScanRecord {
        ScanRecord {
            id: Uuid::new_v4(),
            target: IpAddr::from([127, 0, 0, 1]),
            profile: ScanProfile::Custom,
            timeout_ms: 500,
            max_concurrency: 2,
            selected_ports: vec![80, 8080],
            started_at_unix_ms: 1_000,
            finished_at_unix_ms: 1_250,
            elapsed_ms: 250,
            state: ScanLifecycle::Completed,
            cancelled: false,
            ports: vec![PortResult {
                target: IpAddr::from([127, 0, 0, 1]),
                port: 8080,
                status: PortStatus::Open,
                elapsed_ms: 2,
            }],
        }
    }

    #[test]
    fn migration_is_versioned_and_idempotent() {
        let database = Database::open_in_memory().unwrap();
        assert_eq!(database.schema_version().unwrap(), SCHEMA_VERSION);
        drop(database);
        let database = Database::open_in_memory().unwrap();
        assert_eq!(database.schema_version().unwrap(), SCHEMA_VERSION);
    }

    #[test]
    fn scan_and_observations_round_trip_through_sqlite() {
        let mut database = Database::open_in_memory().unwrap();
        let expected = sample_scan();
        database.save_scan(&expected).unwrap();

        assert_eq!(
            database.get_scan(expected.id).unwrap(),
            Some(expected.clone())
        );
        assert_eq!(database.list_scans(1).unwrap(), vec![expected]);
    }

    #[test]
    fn persistence_rejects_non_loopback_and_mismatched_results() {
        let mut database = Database::open_in_memory().unwrap();
        let mut scan = sample_scan();
        scan.target = "192.0.2.1".parse().unwrap();
        assert!(matches!(
            database.save_scan(&scan),
            Err(StorageError::InvalidRecord(_))
        ));

        let mut scan = sample_scan();
        scan.ports[0].target = "127.0.0.2".parse().unwrap();
        assert!(matches!(
            database.save_scan(&scan),
            Err(StorageError::InvalidRecord(_))
        ));

        let mut scan = sample_scan();
        scan.selected_ports = vec![80];
        assert!(matches!(
            database.save_scan(&scan),
            Err(StorageError::InvalidRecord(_))
        ));
    }

    #[test]
    fn file_database_survives_reopen() {
        let unique = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("ro0t-cli-{unique}.db"));
        let scan = sample_scan();
        {
            let mut database = Database::open(&path).unwrap();
            database.save_scan(&scan).unwrap();
        }
        {
            let database = Database::open(&path).unwrap();
            assert_eq!(database.get_scan(scan.id).unwrap(), Some(scan));
        }
        let _ = fs::remove_file(path);
    }

    #[test]
    fn history_limit_is_bounded() {
        let database = Database::open_in_memory().unwrap();
        assert!(matches!(
            database.list_scans(0),
            Err(StorageError::InvalidHistoryLimit)
        ));
        assert!(matches!(
            database.list_scans(MAX_HISTORY_LIMIT + 1),
            Err(StorageError::InvalidHistoryLimit)
        ));
    }

    fn sample_job(status: JobStatus) -> JobRecord {
        JobRecord {
            id: Uuid::new_v4(),
            kind: "tcp_scan".to_owned(),
            status,
            progress_completed: 0,
            progress_total: 2,
            config: serde_json::json!({"target": "127.0.0.1", "ports": [80, 443]}),
            result: None,
            error: None,
            scan_id: None,
            created_at_unix_ms: 1_000,
            started_at_unix_ms: None,
            finished_at_unix_ms: None,
            updated_at_unix_ms: 1_000,
        }
    }

    #[test]
    fn jobs_round_trip_and_recover_as_interrupted() {
        let mut database = Database::open_in_memory().unwrap();
        let mut job = sample_job(JobStatus::Queued);
        database.insert_job(&job).unwrap();
        assert_eq!(database.get_job(job.id).unwrap(), Some(job.clone()));

        job.status = JobStatus::Running;
        job.progress_completed = 1;
        job.started_at_unix_ms = Some(1_100);
        job.updated_at_unix_ms = 1_200;
        database.update_job(&job).unwrap();
        assert_eq!(database.list_jobs(10).unwrap(), vec![job.clone()]);

        assert_eq!(database.mark_interrupted_jobs(2_000).unwrap(), 1);
        let recovered = database.get_job(job.id).unwrap().unwrap();
        assert_eq!(recovered.status, JobStatus::Interrupted);
        assert!(recovered.error.is_some());
        assert_eq!(recovered.finished_at_unix_ms, Some(2_000));
    }

    #[test]
    fn completed_job_requires_result_and_round_trips() {
        let mut database = Database::open_in_memory().unwrap();
        let mut job = sample_job(JobStatus::Completed);
        assert!(matches!(
            database.insert_job(&job),
            Err(StorageError::InvalidJobRecord(_))
        ));
        job.result = Some(serde_json::json!({"open_ports": [80]}));
        job.progress_completed = 2;
        job.finished_at_unix_ms = Some(1_500);
        job.updated_at_unix_ms = 1_500;
        database.insert_job(&job).unwrap();
        assert_eq!(database.get_job(job.id).unwrap(), Some(job));
    }

    #[test]
    fn preferences_round_trip() {
        let mut database = Database::open_in_memory().unwrap();
        assert_eq!(database.get_preference("theme").unwrap(), None);
        database.set_preference("theme", "dark", 10).unwrap();
        database.set_preference("theme", "midnight", 20).unwrap();
        database.set_preference("last_page", "home", 30).unwrap();
        assert_eq!(
            database.get_preference("theme").unwrap().as_deref(),
            Some("midnight")
        );
        assert_eq!(
            database.list_preferences().unwrap(),
            vec![
                ("last_page".to_owned(), "home".to_owned()),
                ("theme".to_owned(), "midnight".to_owned())
            ]
        );
    }

    #[test]
    fn upgrades_existing_v1_database_without_losing_scans() {
        let unique = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("ro0t-cli-v1-{unique}.db"));
        let scan = sample_scan();
        {
            let connection = Connection::open(&path).unwrap();
            connection.execute_batch(MIGRATION_1).unwrap();
            connection.pragma_update(None, "user_version", 1).unwrap();
            connection
                .execute(
                    "INSERT INTO scan_sessions (
                         id, target, profile, timeout_ms, max_concurrency,
                         started_at_unix_ms, finished_at_unix_ms, elapsed_ms, state, cancelled
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    rusqlite::params![
                        scan.id.to_string(),
                        scan.target.to_string(),
                        profile_name(scan.profile),
                        scan.timeout_ms as i64,
                        scan.max_concurrency as i64,
                        scan.started_at_unix_ms,
                        scan.finished_at_unix_ms,
                        scan.elapsed_ms as i64,
                        lifecycle_name(scan.state).unwrap(),
                        scan.cancelled,
                    ],
                )
                .unwrap();
        }

        let mut database = Database::open(&path).unwrap();
        assert_eq!(database.schema_version().unwrap(), 3);
        let loaded = database.get_scan(scan.id).unwrap().unwrap();
        assert_eq!(loaded.id, scan.id);
        assert_eq!(loaded.target, scan.target);

        let job = sample_job(JobStatus::Queued);
        database.insert_job(&job).unwrap();
        assert_eq!(database.get_job(job.id).unwrap(), Some(job));

        drop(database);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("db-wal"));
        let _ = fs::remove_file(path.with_extension("db-shm"));
    }
}

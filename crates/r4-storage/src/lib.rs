//! SQLite persistence for observations produced by supported local scans.

use r4_domain::{PortResult, PortStatus, ScanLifecycle, ScanProfile};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, types::Type};
use serde::{Deserialize, Serialize};
use std::{io, net::IpAddr, path::Path, str::FromStr, time::Duration};
use thiserror::Error;
use uuid::Uuid;

const SCHEMA_VERSION: i64 = 1;
/// Maximum number of scans returned by a single history query.
pub const MAX_HISTORY_LIMIT: usize = 1_000;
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
    /// History query count is outside the supported bound.
    #[error("history limit must be between 1 and {MAX_HISTORY_LIMIT}")]
    InvalidHistoryLimit,
}

/// Open a database and apply its versioned schema migrations.
pub struct Database {
    connection: Connection,
}

impl Database {
    /// Open or create an on-disk database.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let connection = Connection::open(path)?;
        Self::from_connection(connection)
    }

    /// Create an in-memory database for tests and ephemeral use.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(mut connection: Connection) -> Result<Self, StorageError> {
        connection.busy_timeout(Duration::from_secs(3))?;
        connection.pragma_update(None, "foreign_keys", true)?;

        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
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
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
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
}

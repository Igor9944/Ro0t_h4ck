//! Extended persistence for structured scan results, profiles, target groups,
//! AI conversations, and provider metadata (schema v3).

use super::{Database, MAX_HISTORY_LIMIT, MAX_SCAN_CONCURRENCY, ScanRecord, StorageError};
use r4_domain::{
    HostAvailability, PortStatus, ScanLifecycle, ScanProfile,
    console::{
        ConsoleJobKind, HostScan, ObservedPortState, PortObservation, ScanJobConfig, ScanOutcome,
        ScanOutcomeState, ScanProtocol, TargetPolicy,
    },
};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{net::IpAddr, str::FromStr};
use uuid::Uuid;

/// Flattened history item persisted alongside a structured outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanSummaryData {
    pub kind: String,
    pub state: String,
    pub cancelled: bool,
    pub target: String,
    pub target_spec: String,
    pub profile: String,
    pub protocol: String,
    pub timeout_ms: u64,
    pub max_concurrency: usize,
    pub selected_ports_count: usize,
    pub observed_ports_count: usize,
    pub open_ports: Vec<u16>,
    pub open_count: usize,
    pub host_count: usize,
    pub active_host_count: usize,
    pub service_count: usize,
    pub policy: String,
}

impl ScanSummaryData {
    pub fn from_outcome(outcome: &ScanOutcome) -> Self {
        let target = if outcome.hosts.len() == 1 {
            outcome.hosts[0].ip.to_string()
        } else if let Some(first) = outcome.targets.first() {
            if outcome.targets.len() == 1 {
                first.to_string()
            } else {
                outcome.target_spec.clone()
            }
        } else {
            outcome.target_spec.clone()
        };
        Self {
            kind: outcome.kind.as_str().to_owned(),
            state: outcome.state.as_str().to_owned(),
            cancelled: outcome.cancelled,
            target,
            target_spec: outcome.target_spec.clone(),
            profile: outcome.config.profile.clone(),
            protocol: outcome.config.protocol.as_str().to_owned(),
            timeout_ms: outcome.config.timeout_ms,
            max_concurrency: outcome.config.max_concurrency,
            selected_ports_count: outcome.config.ports.len(),
            observed_ports_count: outcome.observed_port_count(),
            open_ports: outcome.open_ports_summary(),
            open_count: outcome.open_port_count(),
            host_count: outcome.host_count(),
            active_host_count: outcome.active_host_count(),
            service_count: outcome.service_count(),
            policy: outcome.policy.as_str().to_owned(),
        }
    }
}

/// One persisted structured scan result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredScanResult {
    pub id: Uuid,
    pub job_id: Option<Uuid>,
    pub outcome: ScanOutcome,
    pub archived: bool,
    pub label: Option<String>,
    pub created_at_unix_ms: i64,
    pub updated_at_unix_ms: i64,
}

/// History list row combining summary counters and archive metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanResultRow {
    pub id: Uuid,
    pub job_id: Option<Uuid>,
    pub kind: String,
    pub state: String,
    pub cancelled: bool,
    pub target: String,
    pub target_spec: String,
    pub profile: String,
    pub protocol: String,
    pub timeout_ms: u64,
    pub max_concurrency: usize,
    pub selected_ports_count: usize,
    pub observed_ports_count: usize,
    pub open_ports: Vec<u16>,
    pub open_count: usize,
    pub host_count: usize,
    pub active_host_count: usize,
    pub service_count: usize,
    pub policy: String,
    pub archived: bool,
    pub label: Option<String>,
    pub legacy: bool,
    pub started_at_unix_ms: i64,
    pub finished_at_unix_ms: i64,
    pub elapsed_ms: u64,
    pub created_at_unix_ms: i64,
    pub updated_at_unix_ms: i64,
}

impl ScanResultRow {
    #[allow(clippy::too_many_arguments)]
    fn from_summary(
        id: Uuid,
        job_id: Option<Uuid>,
        summary: ScanSummaryData,
        archived: bool,
        label: Option<String>,
        legacy: bool,
        started_at_unix_ms: i64,
        finished_at_unix_ms: i64,
        elapsed_ms: u64,
        created_at_unix_ms: i64,
        updated_at_unix_ms: i64,
    ) -> Self {
        Self {
            id,
            job_id,
            kind: summary.kind,
            state: summary.state,
            cancelled: summary.cancelled,
            target: summary.target,
            target_spec: summary.target_spec,
            profile: summary.profile,
            protocol: summary.protocol,
            timeout_ms: summary.timeout_ms,
            max_concurrency: summary.max_concurrency,
            selected_ports_count: summary.selected_ports_count,
            observed_ports_count: summary.observed_ports_count,
            open_ports: summary.open_ports,
            open_count: summary.open_count,
            host_count: summary.host_count,
            active_host_count: summary.active_host_count,
            service_count: summary.service_count,
            policy: summary.policy,
            archived,
            label,
            legacy,
            started_at_unix_ms,
            finished_at_unix_ms,
            elapsed_ms,
            created_at_unix_ms,
            updated_at_unix_ms,
        }
    }
}

/// Filters accepted by history listing.
#[derive(Debug, Clone, Default)]
pub struct ScanHistoryFilter {
    pub limit: usize,
    pub kind: Option<String>,
    pub state: Option<String>,
    pub query: Option<String>,
    pub archived: Option<bool>,
    pub from_unix_ms: Option<i64>,
    pub to_unix_ms: Option<i64>,
}

impl ScanHistoryFilter {
    fn matches(&self, row: &ScanResultRow) -> bool {
        if let Some(kind) = self
            .kind
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            && row.kind != kind
        {
            return false;
        }
        if let Some(state) = self
            .state
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            && !row.state.eq_ignore_ascii_case(state)
        {
            return false;
        }
        if let Some(archived) = self.archived
            && row.archived != archived
        {
            return false;
        }
        if let Some(from) = self.from_unix_ms
            && row.started_at_unix_ms < from
        {
            return false;
        }
        if let Some(to) = self.to_unix_ms
            && row.started_at_unix_ms > to
        {
            return false;
        }
        if let Some(query) = self
            .query
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let needle = query.to_ascii_lowercase();
            let ports = row
                .open_ports
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let haystack = format!(
                "{} {} {} {} {} {}",
                row.id,
                row.target,
                row.target_spec,
                row.kind,
                row.label.as_deref().unwrap_or_default(),
                ports
            )
            .to_ascii_lowercase();
            if !haystack.contains(&needle) {
                return false;
            }
        }
        true
    }
}

/// User-defined or built-in scan profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanProfileRecord {
    pub id: String,
    pub name: String,
    pub description: String,
    pub ports: String,
    pub protocol: String,
    pub builtin: bool,
    pub created_at_unix_ms: i64,
    pub updated_at_unix_ms: i64,
}

/// Saved group of target specifications.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetGroupRecord {
    pub id: Uuid,
    pub name: String,
    pub targets: String,
    pub exclude_targets: String,
    pub created_at_unix_ms: i64,
    pub updated_at_unix_ms: i64,
}

/// Local AI conversation metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationRecord {
    pub id: Uuid,
    pub title: String,
    pub created_at_unix_ms: i64,
    pub updated_at_unix_ms: i64,
    pub message_count: usize,
}

/// One locally persisted chat message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessageRecord {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub role: String,
    pub content: String,
    pub model: Option<String>,
    pub context: Option<serde_json::Value>,
    pub created_at_unix_ms: i64,
}

/// Persisted provider configuration (never contains the API key itself).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiProviderRecord {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub endpoint: String,
    pub model_mode: String,
    pub model_selected: Option<String>,
    pub model_resolved: Option<String>,
    pub model_reason: Option<String>,
    pub key_hint: Option<String>,
    pub last_test_status: Option<String>,
    pub last_test_at_unix_ms: Option<i64>,
    pub last_test_message: Option<String>,
    pub models: Vec<String>,
    pub models_fetched_at_unix_ms: Option<i64>,
    pub updated_at_unix_ms: i64,
}

/// Convert a legacy v2 scan record into the structured outcome model.
pub fn outcome_from_legacy(record: &ScanRecord) -> ScanOutcome {
    let mut host = HostScan::new(record.target);
    host.availability = if record
        .ports
        .iter()
        .any(|port| port.status == PortStatus::Open)
    {
        HostAvailability::Available
    } else {
        HostAvailability::NotObserved
    };
    host.tcp_ports = record
        .ports
        .iter()
        .map(|port| PortObservation {
            port: port.port,
            protocol: "tcp".to_owned(),
            state: ObservedPortState::from_legacy(port.status),
            reason: Some("legacy connect scan".to_owned()),
            elapsed_ms: port.elapsed_ms,
        })
        .collect();
    let policy = if record.target.is_loopback() {
        TargetPolicy::LoopbackOnly
    } else {
        TargetPolicy::AuthorizedPrivateLab
    };
    let profile = match record.profile {
        ScanProfile::Quick => "quick",
        ScanProfile::Standard => "standard",
        ScanProfile::Custom => "custom",
    }
    .to_owned();
    let config = ScanJobConfig {
        kind: ConsoleJobKind::TcpScan,
        target_spec: record.target.to_string(),
        targets: vec![record.target],
        exclude_targets: String::new(),
        policy,
        profile,
        ports: record.selected_ports.clone(),
        port_spec: "legacy".to_owned(),
        exclude_ports: String::new(),
        protocol: ScanProtocol::Tcp,
        timeout_ms: record.timeout_ms,
        max_concurrency: record.max_concurrency,
        retries: 0,
        delay_ms: 0,
        resolve_dns: false,
        service_detection: false,
        os_detection: false,
        scan_method: "connect".to_owned(),
        scripts: Vec::new(),
        script_categories: Vec::new(),
        script_args: String::new(),
        intensity: 3,
        source_ip: None,
    };
    let state = match record.state {
        ScanLifecycle::Completed => ScanOutcomeState::Completed,
        ScanLifecycle::Partial => ScanOutcomeState::Partial,
        ScanLifecycle::Cancelled => ScanOutcomeState::Cancelled,
        _ => ScanOutcomeState::Failed,
    };
    ScanOutcome {
        scan_id: record.id,
        job_id: Some(record.id),
        kind: ConsoleJobKind::TcpScan,
        state,
        cancelled: record.state == ScanLifecycle::Cancelled,
        target_spec: record.target.to_string(),
        targets: vec![record.target],
        policy,
        config,
        started_at_unix_ms: u64::try_from(record.started_at_unix_ms).unwrap_or_default(),
        finished_at_unix_ms: u64::try_from(record.finished_at_unix_ms).unwrap_or_default(),
        elapsed_ms: record.elapsed_ms,
        hosts: vec![host],
        warnings: vec!["résultat converti depuis l'ancien format v2".to_owned()],
        errors: Vec::new(),
    }
}

fn validate_outcome(outcome: &ScanOutcome) -> Result<(), StorageError> {
    if outcome.hosts.len() > 1024 {
        return Err(StorageError::InvalidRecord(
            "too many hosts in scan outcome".to_owned(),
        ));
    }
    if outcome.config.timeout_ms == 0 || outcome.config.timeout_ms > 30_000 {
        return Err(StorageError::InvalidRecord(
            "scan timeout is outside supported bounds".to_owned(),
        ));
    }
    if outcome.config.max_concurrency == 0 || outcome.config.max_concurrency > MAX_SCAN_CONCURRENCY
    {
        return Err(StorageError::InvalidRecord(
            "scan concurrency is outside supported bounds".to_owned(),
        ));
    }
    if outcome.finished_at_unix_ms < outcome.started_at_unix_ms {
        return Err(StorageError::InvalidRecord(
            "finish timestamp precedes start timestamp".to_owned(),
        ));
    }
    if outcome.cancelled != (outcome.state == ScanOutcomeState::Cancelled) {
        return Err(StorageError::InvalidRecord(
            "cancellation flag does not match final state".to_owned(),
        ));
    }
    Ok(())
}

fn insert_outcome(
    transaction: &Transaction<'_>,
    outcome: &ScanOutcome,
    job_id: Option<Uuid>,
    now_unix_ms: i64,
) -> Result<(), StorageError> {
    validate_outcome(outcome)?;
    let summary = ScanSummaryData::from_outcome(outcome);
    let config_json = serde_json::to_string(&outcome.config)
        .map_err(|error| StorageError::InvalidRecord(format!("config serialization: {error}")))?;
    let result_json = serde_json::to_string(outcome)
        .map_err(|error| StorageError::InvalidRecord(format!("result serialization: {error}")))?;
    let summary_json = serde_json::to_string(&summary)
        .map_err(|error| StorageError::InvalidRecord(format!("summary serialization: {error}")))?;
    transaction.execute(
        "INSERT INTO scan_results (
             id, job_id, kind, state, cancelled, target_spec, policy, config_json,
             result_json, summary_json, host_count, open_port_count, service_count,
             archived, label, started_at_unix_ms, finished_at_unix_ms, elapsed_ms,
             created_at_unix_ms, updated_at_unix_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 0, NULL, ?14, ?15, ?16, ?17, ?17)
         ON CONFLICT(id) DO UPDATE SET
             job_id = excluded.job_id,
             kind = excluded.kind,
             state = excluded.state,
             cancelled = excluded.cancelled,
             target_spec = excluded.target_spec,
             policy = excluded.policy,
             config_json = excluded.config_json,
             result_json = excluded.result_json,
             summary_json = excluded.summary_json,
             host_count = excluded.host_count,
             open_port_count = excluded.open_port_count,
             service_count = excluded.service_count,
             started_at_unix_ms = excluded.started_at_unix_ms,
             finished_at_unix_ms = excluded.finished_at_unix_ms,
             elapsed_ms = excluded.elapsed_ms,
             updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            outcome.scan_id.to_string(),
            job_id.map(|id| id.to_string()),
            outcome.kind.as_str(),
            outcome.state.as_str(),
            outcome.cancelled,
            outcome.target_spec,
            outcome.policy.as_str(),
            config_json,
            result_json,
            summary_json,
            outcome.host_count() as i64,
            outcome.open_port_count() as i64,
            outcome.service_count() as i64,
            i64::try_from(outcome.started_at_unix_ms).unwrap_or(i64::MAX),
            i64::try_from(outcome.finished_at_unix_ms).unwrap_or(i64::MAX),
            i64::try_from(outcome.elapsed_ms).unwrap_or(i64::MAX),
            now_unix_ms,
        ],
    )?;
    Ok(())
}

impl Database {
    /// Insert or replace a structured scan outcome.
    pub fn save_scan_result(
        &mut self,
        outcome: &ScanOutcome,
        job_id: Option<Uuid>,
        now_unix_ms: i64,
    ) -> Result<(), StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        insert_outcome(&transaction, outcome, job_id, now_unix_ms)?;
        transaction.commit()?;
        Ok(())
    }

    /// Load one structured scan result with its archive metadata.
    pub fn get_scan_result(&self, id: Uuid) -> Result<Option<StoredScanResult>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT job_id, result_json, archived, label, created_at_unix_ms, updated_at_unix_ms
             FROM scan_results WHERE id = ?1",
        )?;
        let row = statement
            .query_row([id.to_string()], |row| {
                let job_id: Option<String> = row.get(0)?;
                let result_json: String = row.get(1)?;
                let archived: bool = row.get(2)?;
                let label: Option<String> = row.get(3)?;
                let created_at_unix_ms: i64 = row.get(4)?;
                let updated_at_unix_ms: i64 = row.get(5)?;
                Ok((
                    job_id,
                    result_json,
                    archived,
                    label,
                    created_at_unix_ms,
                    updated_at_unix_ms,
                ))
            })
            .optional()?;
        let Some((job_id, result_json, archived, label, created_at_unix_ms, updated_at_unix_ms)) =
            row
        else {
            return Ok(None);
        };
        let outcome: ScanOutcome = serde_json::from_str(&result_json).map_err(|error| {
            StorageError::InvalidRecord(format!("stored scan result is invalid: {error}"))
        })?;
        let job_id = job_id
            .map(|value| {
                Uuid::parse_str(&value).map_err(|error| {
                    StorageError::InvalidRecord(format!("stored job id is invalid: {error}"))
                })
            })
            .transpose()?;
        Ok(Some(StoredScanResult {
            id,
            job_id,
            outcome,
            archived,
            label,
            created_at_unix_ms,
            updated_at_unix_ms,
        }))
    }

    /// List structured and legacy scan results matching the filter.
    pub fn list_scan_results(
        &self,
        filter: &ScanHistoryFilter,
    ) -> Result<Vec<ScanResultRow>, StorageError> {
        let limit = if filter.limit == 0 { 100 } else { filter.limit };
        if !(1..=MAX_HISTORY_LIMIT).contains(&limit) {
            return Err(StorageError::InvalidHistoryLimit);
        }

        let mut statement = self.connection.prepare(
            "SELECT id, job_id, summary_json, archived, label,
                    started_at_unix_ms, finished_at_unix_ms, elapsed_ms,
                    created_at_unix_ms, updated_at_unix_ms
             FROM scan_results
             ORDER BY started_at_unix_ms DESC, id DESC
             LIMIT ?1",
        )?;
        let raw_rows = statement
            .query_map([MAX_HISTORY_LIMIT as i64], |row| {
                let id_text: String = row.get(0)?;
                let job_id_text: Option<String> = row.get(1)?;
                let summary_json: String = row.get(2)?;
                let archived: bool = row.get(3)?;
                let label: Option<String> = row.get(4)?;
                let started_at_unix_ms: i64 = row.get(5)?;
                let finished_at_unix_ms: i64 = row.get(6)?;
                let elapsed_ms: i64 = row.get(7)?;
                let created_at_unix_ms: i64 = row.get(8)?;
                let updated_at_unix_ms: i64 = row.get(9)?;
                Ok((
                    id_text,
                    job_id_text,
                    summary_json,
                    archived,
                    label,
                    started_at_unix_ms,
                    finished_at_unix_ms,
                    elapsed_ms,
                    created_at_unix_ms,
                    updated_at_unix_ms,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut rows = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (
            id_text,
            job_id_text,
            summary_json,
            archived,
            label,
            started_at_unix_ms,
            finished_at_unix_ms,
            elapsed_ms,
            created_at_unix_ms,
            updated_at_unix_ms,
        ) in raw_rows
        {
            let id = Uuid::parse_str(&id_text)
                .map_err(|error| StorageError::InvalidRecord(error.to_string()))?;
            let summary: ScanSummaryData =
                serde_json::from_str(&summary_json).map_err(|error| {
                    StorageError::InvalidRecord(format!("stored scan summary invalid: {error}"))
                })?;
            let job_id = job_id_text
                .map(|value| {
                    Uuid::parse_str(&value)
                        .map_err(|error| StorageError::InvalidRecord(error.to_string()))
                })
                .transpose()?;
            let row = ScanResultRow::from_summary(
                id,
                job_id,
                summary,
                archived,
                label,
                false,
                started_at_unix_ms,
                finished_at_unix_ms,
                u64::try_from(elapsed_ms).unwrap_or_default(),
                created_at_unix_ms,
                updated_at_unix_ms,
            );
            if filter.matches(&row) {
                seen.insert(id);
                rows.push(row);
            } else {
                seen.insert(id);
            }
        }

        for legacy in self.list_scans(MAX_HISTORY_LIMIT)? {
            if seen.contains(&legacy.id) {
                continue;
            }
            let outcome = outcome_from_legacy(&legacy);
            let summary = ScanSummaryData::from_outcome(&outcome);
            let row = ScanResultRow::from_summary(
                legacy.id,
                Some(legacy.id),
                summary,
                false,
                None,
                true,
                legacy.started_at_unix_ms,
                legacy.finished_at_unix_ms,
                legacy.elapsed_ms,
                legacy.started_at_unix_ms,
                legacy.finished_at_unix_ms,
            );
            if filter.matches(&row) {
                rows.push(row);
            }
        }

        rows.sort_by(|left, right| {
            right
                .started_at_unix_ms
                .cmp(&left.started_at_unix_ms)
                .then_with(|| right.id.cmp(&left.id))
        });
        rows.truncate(limit);
        Ok(rows)
    }

    /// Count structured scan results.
    pub fn count_scan_results(&self) -> Result<usize, StorageError> {
        count_table(&self.connection, "scan_results")
    }

    /// Count archived structured scan results.
    pub fn count_archived_results(&self) -> Result<usize, StorageError> {
        let count: i64 = self.connection.query_row(
            "SELECT COUNT(*) FROM scan_results WHERE archived = 1",
            [],
            |row| row.get(0),
        )?;
        usize::try_from(count).map_err(|error| {
            StorageError::InvalidRecord(format!("count conversion failed: {error}"))
        })
    }

    /// Load a scan outcome by id, converting legacy records when necessary.
    pub fn get_scan_outcome(
        &self,
        id: Uuid,
    ) -> Result<Option<(ScanOutcome, bool, Option<String>)>, StorageError> {
        if let Some(stored) = self.get_scan_result(id)? {
            return Ok(Some((stored.outcome, stored.archived, stored.label)));
        }
        Ok(self
            .get_scan(id)?
            .map(|legacy| (outcome_from_legacy(&legacy), false, None)))
    }

    /// Archive/unarchive or label a scan, migrating legacy rows on demand.
    pub fn update_scan_meta(
        &mut self,
        id: Uuid,
        archived: Option<bool>,
        label: Option<String>,
        now_unix_ms: i64,
    ) -> Result<Option<ScanResultRow>, StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists: Option<i64> = transaction
            .query_row(
                "SELECT 1 FROM scan_results WHERE id = ?1",
                [id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_none() {
            let legacy: Option<ScanRecord> = {
                let mut statement = transaction.prepare(
                    "SELECT id, target, profile, timeout_ms, max_concurrency,
                            started_at_unix_ms, finished_at_unix_ms, elapsed_ms, state, cancelled
                     FROM scan_sessions WHERE id = ?1",
                )?;
                statement
                    .query_row([id.to_string()], super::scan_from_row)
                    .optional()?
            };
            if let Some(mut legacy) = legacy {
                legacy.ports = load_legacy_ports(&transaction, id)?;
                legacy.selected_ports = load_legacy_selected_ports(&transaction, id)?;
                let outcome = outcome_from_legacy(&legacy);
                insert_outcome(&transaction, &outcome, Some(id), now_unix_ms)?;
            } else {
                return Ok(None);
            }
        }
        if let Some(archived) = archived {
            transaction.execute(
                "UPDATE scan_results SET archived = ?2, updated_at_unix_ms = ?3 WHERE id = ?1",
                params![id.to_string(), archived, now_unix_ms],
            )?;
        }
        if let Some(label) = label {
            let trimmed = label.trim();
            let normalized = if trimmed.is_empty() {
                None
            } else if trimmed.chars().count() > 120 {
                return Err(StorageError::InvalidRecord(
                    "label must be at most 120 characters".to_owned(),
                ));
            } else {
                Some(trimmed.to_owned())
            };
            transaction.execute(
                "UPDATE scan_results SET label = ?2, updated_at_unix_ms = ?3 WHERE id = ?1",
                params![id.to_string(), normalized, now_unix_ms],
            )?;
        }
        transaction.commit()?;
        self.get_row(id)
    }

    fn get_row(&self, id: Uuid) -> Result<Option<ScanResultRow>, StorageError> {
        let filter = ScanHistoryFilter {
            limit: MAX_HISTORY_LIMIT,
            ..ScanHistoryFilter::default()
        };
        Ok(self
            .list_scan_results(&filter)?
            .into_iter()
            .find(|row| row.id == id))
    }

    /// Delete a scan from both structured and legacy tables.
    pub fn delete_scan(&mut self, id: Uuid) -> Result<bool, StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let results =
            transaction.execute("DELETE FROM scan_results WHERE id = ?1", [id.to_string()])?;
        let legacy =
            transaction.execute("DELETE FROM scan_sessions WHERE id = ?1", [id.to_string()])?;
        transaction.commit()?;
        Ok(results + legacy > 0)
    }

    /// List scan profiles (built-in first, then user profiles by name).
    pub fn list_profiles(&self) -> Result<Vec<ScanProfileRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, name, description, ports, protocol, builtin,
                    created_at_unix_ms, updated_at_unix_ms
             FROM scan_profiles
             ORDER BY builtin DESC, name COLLATE NOCASE",
        )?;
        let rows = statement
            .query_map([], profile_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Load one scan profile.
    pub fn get_profile(&self, id: &str) -> Result<Option<ScanProfileRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, name, description, ports, protocol, builtin,
                    created_at_unix_ms, updated_at_unix_ms
             FROM scan_profiles WHERE id = ?1",
        )?;
        Ok(statement.query_row([id], profile_from_row).optional()?)
    }

    /// Create a user scan profile.
    pub fn create_profile(
        &mut self,
        name: &str,
        description: &str,
        ports: &str,
        protocol: &str,
        now_unix_ms: i64,
    ) -> Result<ScanProfileRecord, StorageError> {
        let (name, description, ports, protocol) =
            validate_profile_fields(name, description, ports, protocol)?;
        let record = ScanProfileRecord {
            id: Uuid::new_v4().to_string(),
            name,
            description,
            ports,
            protocol,
            builtin: false,
            created_at_unix_ms: now_unix_ms,
            updated_at_unix_ms: now_unix_ms,
        };
        self.connection.execute(
            "INSERT INTO scan_profiles (
                 id, name, description, ports, protocol, builtin,
                 created_at_unix_ms, updated_at_unix_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
            params![
                record.id,
                record.name,
                record.description,
                record.ports,
                record.protocol,
                record.created_at_unix_ms,
                record.updated_at_unix_ms
            ],
        )?;
        Ok(record)
    }

    /// Update a user scan profile.
    pub fn update_profile(
        &mut self,
        id: &str,
        name: &str,
        description: &str,
        ports: &str,
        protocol: &str,
        now_unix_ms: i64,
    ) -> Result<Option<ScanProfileRecord>, StorageError> {
        let Some(existing) = self.get_profile(id)? else {
            return Ok(None);
        };
        if existing.builtin {
            return Err(StorageError::InvalidRecord(
                "les profils intégrés ne peuvent pas être modifiés".to_owned(),
            ));
        }
        let (name, description, ports, protocol) =
            validate_profile_fields(name, description, ports, protocol)?;
        self.connection.execute(
            "UPDATE scan_profiles SET name = ?2, description = ?3, ports = ?4,
                 protocol = ?5, updated_at_unix_ms = ?6 WHERE id = ?1",
            params![id, name, description, ports, protocol, now_unix_ms],
        )?;
        self.get_profile(id)
    }

    /// Delete a user scan profile.
    pub fn delete_profile(&mut self, id: &str) -> Result<bool, StorageError> {
        if let Some(existing) = self.get_profile(id)?
            && existing.builtin
        {
            return Err(StorageError::InvalidRecord(
                "les profils intégrés ne peuvent pas être supprimés".to_owned(),
            ));
        }
        let deleted = self
            .connection
            .execute("DELETE FROM scan_profiles WHERE id = ?1", [id])?;
        Ok(deleted > 0)
    }

    /// List persistent target groups.
    pub fn list_target_groups(&self) -> Result<Vec<TargetGroupRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, name, targets, exclude_targets, created_at_unix_ms, updated_at_unix_ms
             FROM target_groups ORDER BY name COLLATE NOCASE",
        )?;
        let rows = statement
            .query_map([], target_group_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Load one target group.
    pub fn get_target_group(&self, id: Uuid) -> Result<Option<TargetGroupRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, name, targets, exclude_targets, created_at_unix_ms, updated_at_unix_ms
             FROM target_groups WHERE id = ?1",
        )?;
        Ok(statement
            .query_row([id.to_string()], target_group_from_row)
            .optional()?)
    }

    /// Create a target group.
    pub fn create_target_group(
        &mut self,
        name: &str,
        targets: &str,
        exclude_targets: &str,
        now_unix_ms: i64,
    ) -> Result<TargetGroupRecord, StorageError> {
        let (name, targets, exclude_targets) =
            validate_target_group_fields(name, targets, exclude_targets)?;
        let record = TargetGroupRecord {
            id: Uuid::new_v4(),
            name,
            targets,
            exclude_targets,
            created_at_unix_ms: now_unix_ms,
            updated_at_unix_ms: now_unix_ms,
        };
        self.connection.execute(
            "INSERT INTO target_groups (id, name, targets, exclude_targets, created_at_unix_ms, updated_at_unix_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                record.id.to_string(),
                record.name,
                record.targets,
                record.exclude_targets,
                record.created_at_unix_ms,
                record.updated_at_unix_ms
            ],
        )?;
        Ok(record)
    }

    /// Update a target group.
    pub fn update_target_group(
        &mut self,
        id: Uuid,
        name: &str,
        targets: &str,
        exclude_targets: &str,
        now_unix_ms: i64,
    ) -> Result<Option<TargetGroupRecord>, StorageError> {
        if self.get_target_group(id)?.is_none() {
            return Ok(None);
        }
        let (name, targets, exclude_targets) =
            validate_target_group_fields(name, targets, exclude_targets)?;
        self.connection.execute(
            "UPDATE target_groups SET name = ?2, targets = ?3, exclude_targets = ?4,
                 updated_at_unix_ms = ?5 WHERE id = ?1",
            params![id.to_string(), name, targets, exclude_targets, now_unix_ms],
        )?;
        self.get_target_group(id)
    }

    /// Delete a target group.
    pub fn delete_target_group(&mut self, id: Uuid) -> Result<bool, StorageError> {
        let deleted = self
            .connection
            .execute("DELETE FROM target_groups WHERE id = ?1", [id.to_string()])?;
        Ok(deleted > 0)
    }

    /// Create an empty conversation.
    pub fn create_conversation(
        &mut self,
        title: &str,
        now_unix_ms: i64,
    ) -> Result<ConversationRecord, StorageError> {
        let title = normalize_title(title);
        let record = ConversationRecord {
            id: Uuid::new_v4(),
            title,
            created_at_unix_ms: now_unix_ms,
            updated_at_unix_ms: now_unix_ms,
            message_count: 0,
        };
        self.connection.execute(
            "INSERT INTO conversations (id, title, created_at_unix_ms, updated_at_unix_ms)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                record.id.to_string(),
                record.title,
                record.created_at_unix_ms,
                record.updated_at_unix_ms
            ],
        )?;
        Ok(record)
    }

    /// List conversations newest first with message counts.
    pub fn list_conversations(&self) -> Result<Vec<ConversationRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT c.id, c.title, c.created_at_unix_ms, c.updated_at_unix_ms,
                    (SELECT COUNT(*) FROM messages m WHERE m.conversation_id = c.id)
             FROM conversations c
             ORDER BY c.updated_at_unix_ms DESC, c.id DESC",
        )?;
        let rows = statement
            .query_map([], conversation_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Load one conversation.
    pub fn get_conversation(&self, id: Uuid) -> Result<Option<ConversationRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT c.id, c.title, c.created_at_unix_ms, c.updated_at_unix_ms,
                    (SELECT COUNT(*) FROM messages m WHERE m.conversation_id = c.id)
             FROM conversations c WHERE c.id = ?1",
        )?;
        Ok(statement
            .query_row([id.to_string()], conversation_from_row)
            .optional()?)
    }

    /// Rename a conversation and return the updated row.
    pub fn update_conversation_title(
        &mut self,
        id: Uuid,
        title: &str,
        now_unix_ms: i64,
    ) -> Result<Option<ConversationRecord>, StorageError> {
        if self.get_conversation(id)?.is_none() {
            return Ok(None);
        }
        let title = normalize_title(title);
        self.connection.execute(
            "UPDATE conversations SET title = ?2, updated_at_unix_ms = ?3 WHERE id = ?1",
            params![id.to_string(), title, now_unix_ms],
        )?;
        self.get_conversation(id)
    }

    /// Delete a conversation and its messages (cascade).
    pub fn delete_conversation(&mut self, id: Uuid) -> Result<bool, StorageError> {
        let deleted = self
            .connection
            .execute("DELETE FROM conversations WHERE id = ?1", [id.to_string()])?;
        Ok(deleted > 0)
    }

    /// Append a message to a conversation.
    pub fn add_message(
        &mut self,
        conversation_id: Uuid,
        role: &str,
        content: &str,
        model: Option<&str>,
        context: Option<&serde_json::Value>,
        now_unix_ms: i64,
    ) -> Result<MessageRecord, StorageError> {
        if !matches!(role, "system" | "user" | "assistant" | "error") {
            return Err(StorageError::InvalidRecord(
                "invalid message role".to_owned(),
            ));
        }
        if content.len() > 100_000 {
            return Err(StorageError::InvalidRecord(
                "message content exceeds 100000 bytes".to_owned(),
            ));
        }
        if self.get_conversation(conversation_id)?.is_none() {
            return Err(StorageError::InvalidRecord(
                "conversation does not exist".to_owned(),
            ));
        }
        let context_json = context
            .map(serde_json::to_string)
            .transpose()
            .map_err(|error| {
                StorageError::InvalidRecord(format!("context serialization: {error}"))
            })?;
        let record = MessageRecord {
            id: Uuid::new_v4(),
            conversation_id,
            role: role.to_owned(),
            content: content.to_owned(),
            model: model.map(str::to_owned),
            context: context.cloned(),
            created_at_unix_ms: now_unix_ms,
        };
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "INSERT INTO messages (id, conversation_id, role, content, model, context_json, created_at_unix_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                record.id.to_string(),
                conversation_id.to_string(),
                record.role,
                record.content,
                record.model,
                context_json,
                record.created_at_unix_ms
            ],
        )?;
        transaction.execute(
            "UPDATE conversations SET updated_at_unix_ms = ?2 WHERE id = ?1",
            params![conversation_id.to_string(), now_unix_ms],
        )?;
        transaction.commit()?;
        Ok(record)
    }

    /// List messages of a conversation in chronological order.
    pub fn list_messages(&self, conversation_id: Uuid) -> Result<Vec<MessageRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, conversation_id, role, content, model, context_json, created_at_unix_ms
             FROM messages WHERE conversation_id = ?1
             ORDER BY created_at_unix_ms ASC, rowid ASC",
        )?;
        let rows = statement
            .query_map([conversation_id.to_string()], |row| {
                let id_text: String = row.get(0)?;
                let conv_text: String = row.get(1)?;
                let role: String = row.get(2)?;
                let content: String = row.get(3)?;
                let model: Option<String> = row.get(4)?;
                let context_text: Option<String> = row.get(5)?;
                let created_at_unix_ms: i64 = row.get(6)?;
                Ok((
                    id_text,
                    conv_text,
                    role,
                    content,
                    model,
                    context_text,
                    created_at_unix_ms,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut messages = Vec::with_capacity(rows.len());
        for (id_text, conv_text, role, content, model, context_text, created_at_unix_ms) in rows {
            let context = context_text
                .map(|text| serde_json::from_str(&text))
                .transpose()
                .map_err(|error| {
                    StorageError::InvalidRecord(format!("stored context invalid: {error}"))
                })?;
            messages.push(MessageRecord {
                id: Uuid::parse_str(&id_text)
                    .map_err(|error| StorageError::InvalidRecord(error.to_string()))?,
                conversation_id: Uuid::parse_str(&conv_text)
                    .map_err(|error| StorageError::InvalidRecord(error.to_string()))?,
                role,
                content,
                model,
                context,
                created_at_unix_ms,
            });
        }
        Ok(messages)
    }

    /// Count all conversations.
    pub fn count_conversations(&self) -> Result<usize, StorageError> {
        count_table(&self.connection, "conversations")
    }

    /// Count all messages.
    pub fn count_messages(&self) -> Result<usize, StorageError> {
        count_table(&self.connection, "messages")
    }

    /// Load provider configuration by identifier.
    pub fn get_ai_provider(&self, id: &str) -> Result<Option<AiProviderRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, name, kind, endpoint, model_mode, model_selected, model_resolved,
                    model_reason, key_hint, last_test_status, last_test_at_unix_ms,
                    last_test_message, models_json, models_fetched_at_unix_ms, updated_at_unix_ms
             FROM ai_providers WHERE id = ?1",
        )?;
        let row = statement
            .query_row([id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, Option<i64>>(10)?,
                    row.get::<_, Option<String>>(11)?,
                    row.get::<_, String>(12)?,
                    row.get::<_, Option<i64>>(13)?,
                    row.get::<_, i64>(14)?,
                ))
            })
            .optional()?;
        let Some((
            id,
            name,
            kind,
            endpoint,
            model_mode,
            model_selected,
            model_resolved,
            model_reason,
            key_hint,
            last_test_status,
            last_test_at_unix_ms,
            last_test_message,
            models_json,
            models_fetched_at_unix_ms,
            updated_at_unix_ms,
        )) = row
        else {
            return Ok(None);
        };
        let models: Vec<String> = serde_json::from_str(&models_json).map_err(|error| {
            StorageError::InvalidRecord(format!("stored models list invalid: {error}"))
        })?;
        Ok(Some(AiProviderRecord {
            id,
            name,
            kind,
            endpoint,
            model_mode,
            model_selected,
            model_resolved,
            model_reason,
            key_hint,
            last_test_status,
            last_test_at_unix_ms,
            last_test_message,
            models,
            models_fetched_at_unix_ms,
            updated_at_unix_ms,
        }))
    }

    /// Insert or update provider configuration (metadata only, no secret).
    pub fn upsert_ai_provider(&mut self, provider: &AiProviderRecord) -> Result<(), StorageError> {
        if provider.id.trim().is_empty() || provider.endpoint.trim().is_empty() {
            return Err(StorageError::InvalidRecord(
                "provider id and endpoint are required".to_owned(),
            ));
        }
        if !matches!(provider.model_mode.as_str(), "auto" | "manual") {
            return Err(StorageError::InvalidRecord(
                "provider model_mode must be auto or manual".to_owned(),
            ));
        }
        let models_json = serde_json::to_string(&provider.models).map_err(|error| {
            StorageError::InvalidRecord(format!("models serialization: {error}"))
        })?;
        self.connection.execute(
            "INSERT INTO ai_providers (
                 id, name, kind, endpoint, model_mode, model_selected, model_resolved,
                 model_reason, key_hint, last_test_status, last_test_at_unix_ms,
                 last_test_message, models_json, models_fetched_at_unix_ms, updated_at_unix_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
             ON CONFLICT(id) DO UPDATE SET
                 name = excluded.name,
                 kind = excluded.kind,
                 endpoint = excluded.endpoint,
                 model_mode = excluded.model_mode,
                 model_selected = excluded.model_selected,
                 model_resolved = excluded.model_resolved,
                 model_reason = excluded.model_reason,
                 key_hint = excluded.key_hint,
                 last_test_status = excluded.last_test_status,
                 last_test_at_unix_ms = excluded.last_test_at_unix_ms,
                 last_test_message = excluded.last_test_message,
                 models_json = excluded.models_json,
                 models_fetched_at_unix_ms = excluded.models_fetched_at_unix_ms,
                 updated_at_unix_ms = excluded.updated_at_unix_ms",
            params![
                provider.id,
                provider.name,
                provider.kind,
                provider.endpoint,
                provider.model_mode,
                provider.model_selected,
                provider.model_resolved,
                provider.model_reason,
                provider.key_hint,
                provider.last_test_status,
                provider.last_test_at_unix_ms,
                provider.last_test_message,
                models_json,
                provider.models_fetched_at_unix_ms,
                provider.updated_at_unix_ms,
            ],
        )?;
        Ok(())
    }

    /// Delete a provider metadata row.
    pub fn delete_ai_provider(&mut self, id: &str) -> Result<bool, StorageError> {
        let deleted = self
            .connection
            .execute("DELETE FROM ai_providers WHERE id = ?1", [id])?;
        Ok(deleted > 0)
    }
}

fn count_table(connection: &rusqlite::Connection, table: &str) -> Result<usize, StorageError> {
    let sql = format!("SELECT COUNT(*) FROM {table}");
    let count: i64 = connection.query_row(&sql, [], |row| row.get(0))?;
    usize::try_from(count)
        .map_err(|error| StorageError::InvalidRecord(format!("count conversion failed: {error}")))
}

fn load_legacy_ports(
    transaction: &Transaction<'_>,
    scan_id: Uuid,
) -> Result<Vec<r4_domain::PortResult>, StorageError> {
    let mut statement = transaction.prepare(
        "SELECT target, port, status, elapsed_ms FROM ports WHERE scan_id = ?1 ORDER BY port",
    )?;
    let rows = statement
        .query_map([scan_id.to_string()], |row| {
            let target: String = row.get(0)?;
            let port: i64 = row.get(1)?;
            let status: String = row.get(2)?;
            let elapsed_ms: i64 = row.get(3)?;
            Ok((target, port, status, elapsed_ms))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut ports = Vec::with_capacity(rows.len());
    for (target, port, status, elapsed_ms) in rows {
        let target = IpAddr::from_str(&target)
            .map_err(|error| StorageError::InvalidRecord(error.to_string()))?;
        let port =
            u16::try_from(port).map_err(|error| StorageError::InvalidRecord(error.to_string()))?;
        let status = match status.as_str() {
            "Open" => PortStatus::Open,
            "Closed" => PortStatus::Closed,
            "TimedOut" => PortStatus::TimedOut,
            "Unknown" => PortStatus::Unknown,
            other => {
                return Err(StorageError::InvalidRecord(format!(
                    "invalid legacy status {other}"
                )));
            }
        };
        ports.push(r4_domain::PortResult {
            target,
            port,
            status,
            elapsed_ms: u64::try_from(elapsed_ms).unwrap_or_default(),
        });
    }
    Ok(ports)
}

fn load_legacy_selected_ports(
    transaction: &Transaction<'_>,
    scan_id: Uuid,
) -> Result<Vec<u16>, StorageError> {
    let mut statement =
        transaction.prepare("SELECT port FROM selected_ports WHERE scan_id = ?1 ORDER BY port")?;
    let rows = statement
        .query_map([scan_id.to_string()], |row| {
            let value: i64 = row.get(0)?;
            Ok(value)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|value| {
            u16::try_from(value).map_err(|error| StorageError::InvalidRecord(error.to_string()))
        })
        .collect()
}

fn profile_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScanProfileRecord> {
    Ok(ScanProfileRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        ports: row.get(3)?,
        protocol: row.get(4)?,
        builtin: row.get(5)?,
        created_at_unix_ms: row.get(6)?,
        updated_at_unix_ms: row.get(7)?,
    })
}

fn validate_profile_fields(
    name: &str,
    description: &str,
    ports: &str,
    protocol: &str,
) -> Result<(String, String, String, String), StorageError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(StorageError::InvalidRecord(
            "profile name must be 1..=80 characters".to_owned(),
        ));
    }
    let description = description.trim();
    if description.chars().count() > 500 {
        return Err(StorageError::InvalidRecord(
            "profile description must be at most 500 characters".to_owned(),
        ));
    }
    let ports = ports.trim();
    if ports.is_empty() || ports.len() > 512 {
        return Err(StorageError::InvalidRecord(
            "profile ports must be 1..=512 characters".to_owned(),
        ));
    }
    let protocol = protocol.trim().to_ascii_lowercase();
    if !matches!(protocol.as_str(), "tcp" | "udp" | "both") {
        return Err(StorageError::InvalidRecord(
            "profile protocol must be tcp, udp or both".to_owned(),
        ));
    }
    Ok((
        name.to_owned(),
        description.to_owned(),
        ports.to_owned(),
        protocol,
    ))
}

fn target_group_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TargetGroupRecord> {
    let id: String = row.get(0)?;
    let id = Uuid::parse_str(&id).map_err(|error| {
        super::conversion_error(0, rusqlite::types::Type::Text, error.to_string())
    })?;
    Ok(TargetGroupRecord {
        id,
        name: row.get(1)?,
        targets: row.get(2)?,
        exclude_targets: row.get(3)?,
        created_at_unix_ms: row.get(4)?,
        updated_at_unix_ms: row.get(5)?,
    })
}

fn validate_target_group_fields(
    name: &str,
    targets: &str,
    exclude_targets: &str,
) -> Result<(String, String, String), StorageError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(StorageError::InvalidRecord(
            "target group name must be 1..=80 characters".to_owned(),
        ));
    }
    let targets = targets.trim();
    if targets.is_empty() || targets.len() > 4000 {
        return Err(StorageError::InvalidRecord(
            "target group targets must be 1..=4000 characters".to_owned(),
        ));
    }
    let exclude_targets = exclude_targets.trim();
    if exclude_targets.len() > 4000 {
        return Err(StorageError::InvalidRecord(
            "target group exclusions must be at most 4000 characters".to_owned(),
        ));
    }
    Ok((
        name.to_owned(),
        targets.to_owned(),
        exclude_targets.to_owned(),
    ))
}

fn conversation_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConversationRecord> {
    let id: String = row.get(0)?;
    let id = Uuid::parse_str(&id).map_err(|error| {
        super::conversion_error(0, rusqlite::types::Type::Text, error.to_string())
    })?;
    let count: i64 = row.get(4)?;
    Ok(ConversationRecord {
        id,
        title: row.get(1)?,
        created_at_unix_ms: row.get(2)?,
        updated_at_unix_ms: row.get(3)?,
        message_count: usize::try_from(count).unwrap_or_default(),
    })
}

fn normalize_title(title: &str) -> String {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        "Nouvelle conversation".to_owned()
    } else {
        trimmed.chars().take(120).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{JobRecord, JobStatus};
    use r4_domain::console::{ScanJobRequest, validate_scan_request};

    fn sample_outcome(kind: ConsoleJobKind, state: ScanOutcomeState) -> ScanOutcome {
        let mut request = ScanJobRequest {
            kind: Some(kind.as_str().to_owned()),
            targets: Some("127.0.0.1".to_owned()),
            ..ScanJobRequest::default()
        };
        request.ports = Some("80,443".to_owned());
        let config = validate_scan_request(request).unwrap();
        let mut host = HostScan::new(IpAddr::from([127, 0, 0, 1]));
        host.availability = HostAvailability::Available;
        host.tcp_ports = vec![PortObservation {
            port: 443,
            protocol: "tcp".to_owned(),
            state: ObservedPortState::Open,
            reason: Some("connected".to_owned()),
            elapsed_ms: 2,
        }];
        ScanOutcome {
            scan_id: Uuid::new_v4(),
            job_id: None,
            kind,
            state,
            cancelled: state == ScanOutcomeState::Cancelled,
            target_spec: "127.0.0.1".to_owned(),
            targets: vec![IpAddr::from([127, 0, 0, 1])],
            policy: TargetPolicy::LoopbackOnly,
            config,
            started_at_unix_ms: 1_000,
            finished_at_unix_ms: 1_250,
            elapsed_ms: 250,
            hosts: vec![host],
            warnings: Vec::new(),
            errors: Vec::new(),
        }
    }

    #[test]
    fn migration_seeds_builtin_profiles_and_is_idempotent() {
        let database = Database::open_in_memory().unwrap();
        assert_eq!(database.schema_version().unwrap(), 3);
        let profiles = database.list_profiles().unwrap();
        assert!(profiles.len() >= 6);
        assert!(profiles.iter().all(|profile| profile.builtin));
    }

    #[test]
    fn structured_scans_round_trip_list_filter_archive_delete() {
        let mut database = Database::open_in_memory().unwrap();
        let outcome = sample_outcome(ConsoleJobKind::ServiceScan, ScanOutcomeState::Completed);
        let id = outcome.scan_id;
        database
            .save_scan_result(&outcome, Some(id), 1_500)
            .unwrap();

        let stored = database.get_scan_result(id).unwrap().unwrap();
        assert_eq!(stored.outcome, outcome);
        assert!(!stored.archived);

        let rows = database
            .list_scan_results(&ScanHistoryFilter {
                kind: Some("service_scan".to_owned()),
                query: Some("443".to_owned()),
                limit: 10,
                ..ScanHistoryFilter::default()
            })
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].open_count, 1);
        assert_eq!(rows[0].open_ports, vec![443]);
        assert_eq!(rows[0].service_count, 0);

        let updated = database
            .update_scan_meta(id, Some(true), Some("Lab".to_owned()), 1_600)
            .unwrap()
            .unwrap();
        assert!(updated.archived);
        assert_eq!(updated.label.as_deref(), Some("Lab"));

        let archived = database
            .list_scan_results(&ScanHistoryFilter {
                archived: Some(true),
                limit: 10,
                ..ScanHistoryFilter::default()
            })
            .unwrap();
        assert_eq!(archived.len(), 1);

        assert!(database.delete_scan(id).unwrap());
        assert!(database.get_scan_result(id).unwrap().is_none());
        assert!(
            database
                .list_scan_results(&ScanHistoryFilter::default())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn legacy_scans_are_listed_and_migrated_on_metadata_update() {
        let mut database = Database::open_in_memory().unwrap();
        let legacy = ScanRecord {
            id: Uuid::new_v4(),
            target: IpAddr::from([127, 0, 0, 1]),
            profile: ScanProfile::Custom,
            timeout_ms: 500,
            max_concurrency: 2,
            selected_ports: vec![80],
            started_at_unix_ms: 1_000,
            finished_at_unix_ms: 1_250,
            elapsed_ms: 250,
            state: ScanLifecycle::Completed,
            cancelled: false,
            ports: vec![r4_domain::PortResult {
                target: IpAddr::from([127, 0, 0, 1]),
                port: 80,
                status: PortStatus::Open,
                elapsed_ms: 2,
            }],
        };
        database.save_scan(&legacy).unwrap();

        let rows = database
            .list_scan_results(&ScanHistoryFilter::default())
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].legacy);
        assert_eq!(rows[0].open_ports, vec![80]);

        let (outcome, archived, label) = database.get_scan_outcome(legacy.id).unwrap().unwrap();
        assert_eq!(outcome.scan_id, legacy.id);
        assert!(!archived);
        assert!(label.is_none());

        let updated = database
            .update_scan_meta(legacy.id, Some(true), Some("Ancien".to_owned()), 2_000)
            .unwrap()
            .unwrap();
        assert!(updated.archived);
        assert!(!updated.legacy);
        assert!(database.get_scan_result(legacy.id).unwrap().is_some());

        assert!(database.delete_scan(legacy.id).unwrap());
        assert!(database.get_scan(legacy.id).unwrap().is_none());
    }

    #[test]
    fn profile_and_target_group_crud() {
        let mut database = Database::open_in_memory().unwrap();
        let profile = database
            .create_profile("Web", "Ports web", "80,443", "tcp", 100)
            .unwrap();
        assert!(!profile.builtin);
        assert_eq!(database.list_profiles().unwrap().len(), 7);
        let updated = database
            .update_profile(&profile.id, "Web+", "desc", "80,443,8443", "tcp", 200)
            .unwrap()
            .unwrap();
        assert_eq!(updated.name, "Web+");
        assert!(database.delete_profile(&profile.id).unwrap());
        assert!(database.delete_profile("quick").is_err());

        let group = database
            .create_target_group("Lab", "192.168.1.0/30", "192.168.1.2", 100)
            .unwrap();
        assert_eq!(database.list_target_groups().unwrap().len(), 1);
        let updated = database
            .update_target_group(group.id, "Lab 2", "10.0.0.1", "", 200)
            .unwrap()
            .unwrap();
        assert_eq!(updated.targets, "10.0.0.1");
        assert!(database.delete_target_group(group.id).unwrap());
    }

    #[test]
    fn conversations_messages_and_provider_metadata() {
        let mut database = Database::open_in_memory().unwrap();
        let conv = database.create_conversation("", 100).unwrap();
        assert_eq!(conv.title, "Nouvelle conversation");
        database
            .add_message(conv.id, "user", "Explique le port 443", None, None, 110)
            .unwrap();
        let ctx = serde_json::json!({"scan_ids": []});
        database
            .add_message(
                conv.id,
                "assistant",
                "HTTPS...",
                Some("model-x"),
                Some(&ctx),
                120,
            )
            .unwrap();
        let messages = database.list_messages(conv.id).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[1].model.as_deref(), Some("model-x"));
        assert_eq!(database.count_conversations().unwrap(), 1);
        assert_eq!(database.count_messages().unwrap(), 2);

        let renamed = database
            .update_conversation_title(conv.id, "TLS", 130)
            .unwrap()
            .unwrap();
        assert_eq!(renamed.title, "TLS");
        assert!(database.delete_conversation(conv.id).unwrap());
        assert!(database.list_messages(conv.id).unwrap().is_empty());

        let provider = AiProviderRecord {
            id: "nvidia".to_owned(),
            name: "NVIDIA".to_owned(),
            kind: "nvidia".to_owned(),
            endpoint: "https://integrate.api.nvidia.com/v1".to_owned(),
            model_mode: "auto".to_owned(),
            model_selected: None,
            model_resolved: Some("some/model".to_owned()),
            model_reason: Some("matched".to_owned()),
            key_hint: Some("••••1234".to_owned()),
            last_test_status: Some("ok".to_owned()),
            last_test_at_unix_ms: Some(10),
            last_test_message: Some("ok".to_owned()),
            models: vec!["some/model".to_owned()],
            models_fetched_at_unix_ms: Some(10),
            updated_at_unix_ms: 10,
        };
        database.upsert_ai_provider(&provider).unwrap();
        let loaded = database.get_ai_provider("nvidia").unwrap().unwrap();
        assert_eq!(loaded, provider);
        assert!(database.delete_ai_provider("nvidia").unwrap());
    }

    #[test]
    fn job_round_trip_still_works_with_schema_v3() {
        let mut database = Database::open_in_memory().unwrap();
        let job = JobRecord {
            id: Uuid::new_v4(),
            kind: "service_scan".to_owned(),
            status: JobStatus::Queued,
            progress_completed: 0,
            progress_total: 10,
            config: serde_json::json!({"kind": "service_scan"}),
            result: None,
            error: None,
            scan_id: None,
            created_at_unix_ms: 1,
            started_at_unix_ms: None,
            finished_at_unix_ms: None,
            updated_at_unix_ms: 1,
        };
        database.insert_job(&job).unwrap();
        assert_eq!(
            database.get_job(job.id).unwrap().unwrap().kind,
            "service_scan"
        );
    }
}

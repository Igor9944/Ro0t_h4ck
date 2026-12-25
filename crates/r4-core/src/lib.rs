//! Shared application orchestration and scan lifecycle.

pub mod scan;

pub use scan::{
    ConsoleScanContext, HOST_DISCOVERY_PORTS, default_nse_scripts_dir, execute_console_scan,
};

use r4_domain::{ScanEvent, ScanEventKind, ScanLifecycle, ScanPlan, ScanSession, TargetScope};
use r4_network::{TcpScanError, TcpScanReport, scan_tcp_connect, validate_tcp_plan};
use r4_storage::{Database, ScanRecord, StorageError};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::sync::{mpsc, watch};

/// Invalid scan lifecycle transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("invalid scan lifecycle transition")]
pub struct LifecycleTransitionError;

/// Errors while orchestrating an application scan.
#[derive(Debug, Error)]
pub enum ScanExecutionError {
    /// A requested state transition was not allowed.
    #[error(transparent)]
    Lifecycle(#[from] LifecycleTransitionError),
    /// The plan did not satisfy the TCP engine's safety or resource limits.
    #[error(transparent)]
    Network(#[from] TcpScanError),
    /// Target scope could not be represented by the domain model.
    #[error("invalid target scope: {0}")]
    InvalidScope(String),
    /// The caller did not provide the prepared, confirmed scan session.
    #[error("scan session is not awaiting confirmation or does not match the plan")]
    SessionNotPrepared,
    /// The event receiver disconnected during orchestration.
    #[error("scan event receiver was closed")]
    EventReceiverClosed,
    /// Persistent scan storage failed.
    #[error(transparent)]
    Storage(#[from] StorageError),
    /// The system clock could not provide a valid Unix timestamp.
    #[error("could not create scan timestamp: {0}")]
    Clock(#[from] std::time::SystemTimeError),
    /// A timestamp exceeded SQLite's signed integer range.
    #[error("scan timestamp exceeds supported range")]
    TimestampOutOfRange,
}

/// Validate a plan and put its session into the confirmation-required state.
pub fn prepare_tcp_scan(plan: &ScanPlan) -> Result<ScanSession, ScanExecutionError> {
    let mut lifecycle = ScanLifecycle::Created;
    lifecycle = transition(lifecycle, ScanLifecycle::Validating)?;
    validate_tcp_plan(plan)?;

    let scope = TargetScope::parse(&plan.target.to_string())
        .map_err(|error| ScanExecutionError::InvalidScope(error.to_string()))?;
    lifecycle = transition(lifecycle, ScanLifecycle::AwaitingConfirmation)?;
    Ok(ScanSession {
        id: plan.scan_id,
        state: lifecycle,
        scope: scope.to_string(),
    })
}

/// Run a TCP Connect scan for a prepared session after the caller confirms it.
pub async fn execute_tcp_scan(
    session: ScanSession,
    plan: ScanPlan,
    database: &mut Database,
    events: mpsc::Sender<ScanEvent>,
    cancellation: watch::Receiver<bool>,
) -> Result<(ScanSession, TcpScanReport), ScanExecutionError> {
    execute_tcp_scan_with(session, plan, events, cancellation, |record| {
        database.save_scan(record)
    })
    .await
}

/// Run a confirmed TCP Connect scan and delegate final persistence to `persist`.
///
/// This lets long-lived callers (console jobs) keep storage available for other
/// queries while the network scan is running.
pub async fn execute_tcp_scan_with<F>(
    mut session: ScanSession,
    plan: ScanPlan,
    events: mpsc::Sender<ScanEvent>,
    cancellation: watch::Receiver<bool>,
    persist: F,
) -> Result<(ScanSession, TcpScanReport), ScanExecutionError>
where
    F: FnOnce(&ScanRecord) -> Result<(), StorageError>,
{
    if session.state != ScanLifecycle::AwaitingConfirmation || session.id != plan.scan_id {
        return Err(ScanExecutionError::SessionNotPrepared);
    }
    let expected_scope = TargetScope::parse(&plan.target.to_string())
        .map_err(|error| ScanExecutionError::InvalidScope(error.to_string()))?;
    if session.scope != expected_scope.to_string() {
        return Err(ScanExecutionError::SessionNotPrepared);
    }

    let mut lifecycle = transition(session.state, ScanLifecycle::Queued)?;
    session.state = lifecycle;
    emit_lifecycle(&events, session.id, lifecycle).await?;
    lifecycle = transition(lifecycle, ScanLifecycle::Running)?;
    session.state = lifecycle;
    emit_lifecycle(&events, session.id, lifecycle).await?;

    let started_at_unix_ms = unix_timestamp_ms()?;
    let scan_metadata = (
        plan.target,
        plan.profile,
        plan.timeout_ms,
        plan.max_concurrency,
        plan.ports.clone(),
    );
    let report = scan_tcp_connect(plan, events.clone(), cancellation).await?;
    let finished_at_unix_ms = unix_timestamp_ms()?.max(started_at_unix_ms);

    lifecycle = transition(lifecycle, ScanLifecycle::ProcessingResults)?;
    session.state = lifecycle;
    emit_lifecycle(&events, report.scan_id, lifecycle).await?;
    lifecycle = transition(lifecycle, ScanLifecycle::Persisting)?;
    session.state = lifecycle;
    emit_lifecycle(&events, report.scan_id, lifecycle).await?;

    let final_state = if report.cancelled {
        ScanLifecycle::Cancelled
    } else {
        ScanLifecycle::Completed
    };
    let record = ScanRecord {
        id: report.scan_id,
        target: scan_metadata.0,
        profile: scan_metadata.1,
        timeout_ms: scan_metadata.2,
        max_concurrency: scan_metadata.3,
        selected_ports: scan_metadata.4,
        started_at_unix_ms,
        finished_at_unix_ms,
        elapsed_ms: report.elapsed_ms,
        state: final_state,
        cancelled: report.cancelled,
        ports: report.results.clone(),
    };
    if let Err(error) = persist(&record) {
        lifecycle = transition(lifecycle, ScanLifecycle::Failed)?;
        session.state = lifecycle;
        if let Err(event_error) = emit_lifecycle(&events, report.scan_id, lifecycle).await {
            tracing::warn!(%event_error, "could not emit lifecycle failure after storage error");
        }
        return Err(error.into());
    }

    lifecycle = transition(lifecycle, final_state)?;
    session.state = lifecycle;
    emit_lifecycle(&events, report.scan_id, lifecycle).await?;

    Ok((session, report))
}

fn unix_timestamp_ms() -> Result<i64, ScanExecutionError> {
    let value = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    i64::try_from(value).map_err(|_| ScanExecutionError::TimestampOutOfRange)
}

async fn emit_lifecycle(
    events: &mpsc::Sender<ScanEvent>,
    scan_id: uuid::Uuid,
    state: ScanLifecycle,
) -> Result<(), ScanExecutionError> {
    let occurred_at_unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    events
        .send(ScanEvent {
            scan_id,
            occurred_at_unix_ms,
            kind: ScanEventKind::LifecycleChanged { state },
        })
        .await
        .map_err(|_| ScanExecutionError::EventReceiverClosed)
}

/// Validate and perform one legal scan lifecycle transition.
pub fn transition(
    current: ScanLifecycle,
    next: ScanLifecycle,
) -> Result<ScanLifecycle, LifecycleTransitionError> {
    let valid = matches!(
        (current, next),
        (ScanLifecycle::Created, ScanLifecycle::Validating)
            | (
                ScanLifecycle::Validating,
                ScanLifecycle::AwaitingConfirmation
            )
            | (ScanLifecycle::AwaitingConfirmation, ScanLifecycle::Queued)
            | (ScanLifecycle::Queued, ScanLifecycle::Running)
            | (ScanLifecycle::Running, ScanLifecycle::ProcessingResults)
            | (ScanLifecycle::ProcessingResults, ScanLifecycle::Persisting)
            | (ScanLifecycle::ProcessingResults, ScanLifecycle::Completed)
            | (ScanLifecycle::Persisting, ScanLifecycle::Completed)
            | (
                ScanLifecycle::Persisting,
                ScanLifecycle::Partial | ScanLifecycle::Failed | ScanLifecycle::Cancelled
            )
            | (
                ScanLifecycle::Running,
                ScanLifecycle::Cancelled | ScanLifecycle::Failed | ScanLifecycle::Partial
            )
    );

    if valid {
        Ok(next)
    } else {
        Err(LifecycleTransitionError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use r4_domain::{PortStatus, ScanProfile};
    use r4_storage::Database;
    use tokio::{net::TcpListener, sync::watch};
    use uuid::Uuid;

    #[test]
    fn accepts_and_rejects_lifecycle_transitions() {
        assert_eq!(
            transition(ScanLifecycle::Created, ScanLifecycle::Validating),
            Ok(ScanLifecycle::Validating)
        );
        assert_eq!(
            transition(ScanLifecycle::Created, ScanLifecycle::Completed),
            Err(LifecycleTransitionError)
        );
    }

    #[tokio::test]
    async fn orchestrates_a_confirmed_loopback_scan() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accept = tokio::spawn(async move { listener.accept().await });
        let plan = ScanPlan {
            scan_id: Uuid::new_v4(),
            target: "127.0.0.1".parse().unwrap(),
            ports: vec![port],
            timeout_ms: 500,
            max_concurrency: 1,
            profile: ScanProfile::Custom,
        };
        let (event_tx, mut event_rx) = mpsc::channel(16);
        let (_cancel_tx, cancel_rx) = watch::channel(false);

        let session = prepare_tcp_scan(&plan).unwrap();
        let mut database = Database::open_in_memory().unwrap();
        let (session, report) = execute_tcp_scan(session, plan, &mut database, event_tx, cancel_rx)
            .await
            .unwrap();

        assert_eq!(session.state, ScanLifecycle::Completed);
        assert_eq!(report.results[0].status, PortStatus::Open);
        assert_eq!(database.list_scans(1).unwrap().len(), 1);
        assert!(event_rx.recv().await.is_some());
        accept.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn rejects_a_session_not_bound_to_the_prepared_scope() {
        let plan = ScanPlan {
            scan_id: Uuid::new_v4(),
            target: "127.0.0.1".parse().unwrap(),
            ports: vec![80],
            timeout_ms: 500,
            max_concurrency: 1,
            profile: ScanProfile::Custom,
        };
        let mut session = prepare_tcp_scan(&plan).unwrap();
        session.scope = "127.0.0.2/32".to_owned();
        let (event_tx, _event_rx) = mpsc::channel(16);
        let (_cancel_tx, cancel_rx) = watch::channel(false);
        let mut database = Database::open_in_memory().unwrap();

        assert!(matches!(
            execute_tcp_scan(session, plan, &mut database, event_tx, cancel_rx).await,
            Err(ScanExecutionError::SessionNotPrepared)
        ));
    }

    #[tokio::test]
    async fn persists_cancelled_scan_without_fabricating_unobserved_ports() {
        let plan = ScanPlan {
            scan_id: Uuid::new_v4(),
            target: "127.0.0.1".parse().unwrap(),
            ports: vec![80, 443],
            timeout_ms: 500,
            max_concurrency: 1,
            profile: ScanProfile::Custom,
        };
        let (event_tx, mut event_rx) = mpsc::channel(16);
        let (_cancel_tx, cancel_rx) = watch::channel(true);
        let mut database = Database::open_in_memory().unwrap();
        let session = prepare_tcp_scan(&plan).unwrap();

        let (session, report) = execute_tcp_scan(session, plan, &mut database, event_tx, cancel_rx)
            .await
            .unwrap();

        assert_eq!(session.state, ScanLifecycle::Cancelled);
        assert!(report.results.is_empty());
        let stored = database.get_scan(report.scan_id).unwrap().unwrap();
        assert_eq!(stored.state, ScanLifecycle::Cancelled);
        assert_eq!(stored.selected_ports, vec![80, 443]);
        assert!(stored.ports.is_empty());

        let lifecycle_events = std::iter::from_fn(|| event_rx.try_recv().ok())
            .filter_map(|event| match event.kind {
                ScanEventKind::LifecycleChanged { state } => Some(state),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            lifecycle_events,
            vec![
                ScanLifecycle::Queued,
                ScanLifecycle::Running,
                ScanLifecycle::ProcessingResults,
                ScanLifecycle::Persisting,
                ScanLifecycle::Cancelled,
            ]
        );
    }
}

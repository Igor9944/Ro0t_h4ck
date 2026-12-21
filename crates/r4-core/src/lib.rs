//! Shared application orchestration and scan lifecycle.

use r4_domain::{ScanEvent, ScanEventKind, ScanLifecycle, ScanPlan, ScanSession, TargetScope};
use r4_network::{TcpScanError, TcpScanReport, scan_tcp_connect, validate_tcp_plan};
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
    mut session: ScanSession,
    plan: ScanPlan,
    events: mpsc::Sender<ScanEvent>,
    cancellation: watch::Receiver<bool>,
) -> Result<(ScanSession, TcpScanReport), ScanExecutionError> {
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

    let report = scan_tcp_connect(plan, events.clone(), cancellation).await?;
    if report.cancelled {
        lifecycle = transition(lifecycle, ScanLifecycle::Cancelled)?;
        session.state = lifecycle;
        emit_lifecycle(&events, report.scan_id, lifecycle).await?;
    } else {
        lifecycle = transition(lifecycle, ScanLifecycle::ProcessingResults)?;
        session.state = lifecycle;
        emit_lifecycle(&events, report.scan_id, lifecycle).await?;
        lifecycle = transition(lifecycle, ScanLifecycle::Completed)?;
        session.state = lifecycle;
        emit_lifecycle(&events, report.scan_id, lifecycle).await?;
    }

    Ok((session, report))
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
                ScanLifecycle::Partial | ScanLifecycle::Failed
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
        let (session, report) = execute_tcp_scan(session, plan, event_tx, cancel_rx)
            .await
            .unwrap();

        assert_eq!(session.state, ScanLifecycle::Completed);
        assert_eq!(report.results[0].status, PortStatus::Open);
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

        assert!(matches!(
            execute_tcp_scan(session, plan, event_tx, cancel_rx).await,
            Err(ScanExecutionError::SessionNotPrepared)
        ));
    }
}

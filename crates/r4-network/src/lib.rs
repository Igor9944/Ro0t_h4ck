//! Bounded network engines. Active probes in this crate are loopback-only.

use r4_domain::{PortResult, PortStatus, ScanEvent, ScanEventKind, ScanPlan};
use std::{
    collections::HashSet,
    io,
    net::{IpAddr, SocketAddr},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use thiserror::Error;
use tokio::{
    net::TcpStream,
    sync::{mpsc, watch},
    task::JoinSet,
    time,
};
use uuid::Uuid;

/// Upper bound for an individual local TCP scan.
pub const MAX_TCP_PORTS: usize = 1024;
/// Upper bound on simultaneous local TCP connection attempts.
pub const MAX_TCP_CONCURRENCY: usize = 64;

/// Errors raised while preparing or running a TCP Connect scan.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum TcpScanError {
    /// Active scans are intentionally restricted to loopback addresses.
    #[error("active TCP scans are restricted to loopback addresses (127.0.0.0/8 or ::1)")]
    NonLoopbackTarget,
    /// At least one port must be selected.
    #[error("select at least one TCP port")]
    EmptyPorts,
    /// Port zero is not a valid remote service port.
    #[error("port 0 is not valid")]
    PortZero,
    /// Port selections are bounded to protect system resources.
    #[error("port selection exceeds the limit of {MAX_TCP_PORTS}")]
    TooManyPorts,
    /// Duplicate port entries are rejected to keep the plan unambiguous.
    #[error("port selection contains duplicate ports")]
    DuplicatePorts,
    /// The timeout must be a positive, bounded duration.
    #[error("timeout must be between 1 and 30000 milliseconds")]
    InvalidTimeout,
    /// Concurrency must be bounded and non-zero.
    #[error("concurrency must be between 1 and {MAX_TCP_CONCURRENCY}")]
    InvalidConcurrency,
    /// The bounded event receiver was closed during execution.
    #[error("scan event receiver was closed")]
    EventReceiverClosed,
    /// A worker task unexpectedly failed.
    #[error("TCP worker task failed: {0}")]
    WorkerFailed(String),
}

/// Results from one loopback-only TCP Connect scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpScanReport {
    /// Unique scan identifier.
    pub scan_id: Uuid,
    /// The local target scanned.
    pub target: IpAddr,
    /// Port observations received before completion or cancellation.
    pub results: Vec<PortResult>,
    /// Whether cancellation interrupted the selected ports.
    pub cancelled: bool,
    /// Elapsed time in milliseconds.
    pub elapsed_ms: u64,
}

/// Validate the settings required by the TCP Connect engine.
pub fn validate_tcp_plan(plan: &ScanPlan) -> Result<(), TcpScanError> {
    if !plan.target.is_loopback() {
        return Err(TcpScanError::NonLoopbackTarget);
    }
    if plan.ports.is_empty() {
        return Err(TcpScanError::EmptyPorts);
    }
    if plan.ports.len() > MAX_TCP_PORTS {
        return Err(TcpScanError::TooManyPorts);
    }
    if plan.ports.contains(&0) {
        return Err(TcpScanError::PortZero);
    }
    if plan.timeout_ms == 0 || plan.timeout_ms > 30_000 {
        return Err(TcpScanError::InvalidTimeout);
    }
    if plan.max_concurrency == 0 || plan.max_concurrency > MAX_TCP_CONCURRENCY {
        return Err(TcpScanError::InvalidConcurrency);
    }

    let unique_ports = plan.ports.iter().copied().collect::<HashSet<_>>();
    if unique_ports.len() != plan.ports.len() {
        return Err(TcpScanError::DuplicatePorts);
    }

    Ok(())
}

/// Connect to explicitly selected TCP ports on a loopback address only.
///
/// The caller supplies a bounded event channel and a watch receiver. Set the
/// receiver value to `true` to cancel the scan. The function never probes
/// non-loopback hosts.
pub async fn scan_tcp_connect(
    plan: ScanPlan,
    events: mpsc::Sender<ScanEvent>,
    mut cancellation: watch::Receiver<bool>,
) -> Result<TcpScanReport, TcpScanError> {
    validate_tcp_plan(&plan)?;

    let scan_id = plan.scan_id;
    let target = plan.target;
    let total_ports = plan.ports.len();
    let scan_started = Instant::now();
    let mut results = Vec::with_capacity(total_ports);

    send_event(&events, scan_id, ScanEventKind::ScanStarted { total_ports }).await?;

    if *cancellation.borrow() {
        send_event(
            &events,
            scan_id,
            ScanEventKind::ScanCancelled { completed_ports: 0 },
        )
        .await?;
        return Ok(TcpScanReport {
            scan_id,
            target,
            results,
            cancelled: true,
            elapsed_ms: elapsed_ms(scan_started),
        });
    }

    let mut pending = plan.ports.into_iter();
    let timeout = Duration::from_millis(plan.timeout_ms);
    let mut workers = JoinSet::new();

    for _ in 0..plan.max_concurrency {
        if let Some(port) = pending.next() {
            spawn_probe(&mut workers, target, port, timeout);
        }
    }

    let mut cancellation_open = true;
    while !workers.is_empty() {
        tokio::select! {
            changed = cancellation.changed(), if cancellation_open => {
                match changed {
                    Ok(()) if *cancellation.borrow() => {
                        workers.abort_all();
                        while workers.join_next().await.is_some() {}
                        send_event(
                            &events,
                            scan_id,
                            ScanEventKind::ScanCancelled {
                                completed_ports: results.len(),
                            },
                        )
                        .await?;
                        return Ok(TcpScanReport {
                            scan_id,
                            target,
                            results,
                            cancelled: true,
                            elapsed_ms: elapsed_ms(scan_started),
                        });
                    }
                    Ok(()) => {}
                    Err(_) => cancellation_open = false,
                }
            }
            joined = workers.join_next() => {
                let result = match joined {
                    Some(Ok(result)) => result,
                    Some(Err(error)) => {
                        workers.abort_all();
                        return Err(TcpScanError::WorkerFailed(error.to_string()));
                    }
                    None => break,
                };
                results.push(result.clone());
                send_event(
                    &events,
                    scan_id,
                    ScanEventKind::PortAnalyzed {
                        result,
                        completed: results.len(),
                        total: total_ports,
                    },
                )
                .await?;
                if let Some(port) = pending.next() {
                    spawn_probe(&mut workers, target, port, timeout);
                }
            }
        }
    }

    send_event(
        &events,
        scan_id,
        ScanEventKind::ScanCompleted {
            completed_ports: results.len(),
        },
    )
    .await?;

    Ok(TcpScanReport {
        scan_id,
        target,
        results,
        cancelled: false,
        elapsed_ms: elapsed_ms(scan_started),
    })
}

fn spawn_probe(workers: &mut JoinSet<PortResult>, target: IpAddr, port: u16, timeout: Duration) {
    workers.spawn(async move {
        let started = Instant::now();
        let address = SocketAddr::new(target, port);
        let outcome = match time::timeout(timeout, TcpStream::connect(address)).await {
            Ok(Ok(stream)) => {
                drop(stream);
                Ok(Ok(()))
            }
            Ok(Err(error)) => Ok(Err(error)),
            Err(_) => Err(()),
        };
        let status = classify_connect_result(outcome);
        PortResult {
            target,
            port,
            status,
            elapsed_ms: elapsed_ms(started),
        }
    });
}

fn classify_connect_result(outcome: Result<io::Result<()>, ()>) -> PortStatus {
    match outcome {
        Ok(Ok(())) => PortStatus::Open,
        Ok(Err(error)) if error.kind() == io::ErrorKind::ConnectionRefused => PortStatus::Closed,
        Ok(Err(_)) => PortStatus::Unknown,
        Err(()) => PortStatus::TimedOut,
    }
}

async fn send_event(
    events: &mpsc::Sender<ScanEvent>,
    scan_id: Uuid,
    kind: ScanEventKind,
) -> Result<(), TcpScanError> {
    let occurred_at_unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    events
        .send(ScanEvent {
            scan_id,
            occurred_at_unix_ms,
            kind,
        })
        .await
        .map_err(|_| TcpScanError::EventReceiverClosed)
}

fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use r4_domain::ScanProfile;
    use tokio::{net::TcpListener, sync::watch};

    fn plan(target: IpAddr, ports: Vec<u16>) -> ScanPlan {
        ScanPlan {
            scan_id: Uuid::new_v4(),
            target,
            ports,
            timeout_ms: 2_000,
            max_concurrency: 8,
            profile: ScanProfile::Custom,
        }
    }

    #[test]
    fn rejects_non_loopback_targets_and_unbounded_settings() {
        assert_eq!(
            validate_tcp_plan(&plan("192.0.2.10".parse().unwrap(), vec![80])),
            Err(TcpScanError::NonLoopbackTarget)
        );
        assert_eq!(
            validate_tcp_plan(&plan("127.0.0.1".parse().unwrap(), vec![0])),
            Err(TcpScanError::PortZero)
        );
    }

    #[tokio::test]
    async fn identifies_open_and_closed_loopback_ports() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let open_port = listener.local_addr().unwrap().port();
        let accept = tokio::spawn(async move { listener.accept().await });

        let closed_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_port = closed_listener.local_addr().unwrap().port();
        drop(closed_listener);

        let (event_tx, mut event_rx) = mpsc::channel(16);
        let (_cancel_tx, cancel_rx) = watch::channel(false);
        let report = scan_tcp_connect(
            plan("127.0.0.1".parse().unwrap(), vec![open_port, closed_port]),
            event_tx,
            cancel_rx,
        )
        .await
        .unwrap();

        let open = report
            .results
            .iter()
            .find(|result| result.port == open_port)
            .unwrap();
        let closed = report
            .results
            .iter()
            .find(|result| result.port == closed_port)
            .unwrap();
        assert_eq!(open.status, PortStatus::Open);
        assert_ne!(closed.status, PortStatus::Open);
        assert!(event_rx.recv().await.is_some());
        accept.await.unwrap().unwrap();
    }

    #[test]
    fn classifies_connection_outcomes_without_guessing() {
        assert_eq!(classify_connect_result(Ok(Ok(()))), PortStatus::Open);
        assert_eq!(
            classify_connect_result(Ok(Err(io::Error::from(io::ErrorKind::ConnectionRefused)))),
            PortStatus::Closed
        );
        assert_eq!(
            classify_connect_result(Ok(Err(io::Error::from(io::ErrorKind::PermissionDenied)))),
            PortStatus::Unknown
        );
        assert_eq!(classify_connect_result(Err(())), PortStatus::TimedOut);
    }

    #[tokio::test]
    async fn cancellation_is_reported_without_claiming_unscanned_ports() {
        let (event_tx, _event_rx) = mpsc::channel(4);
        let (_cancel_tx, cancel_rx) = watch::channel(true);
        let report = scan_tcp_connect(
            plan("127.0.0.1".parse().unwrap(), vec![80, 443]),
            event_tx,
            cancel_rx,
        )
        .await
        .unwrap();
        assert!(report.cancelled);
        assert!(report.results.is_empty());
    }
}

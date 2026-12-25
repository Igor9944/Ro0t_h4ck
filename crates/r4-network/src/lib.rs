//! Bounded network engines. Active probes in this crate are loopback-only.

mod console_net;
mod nse;
pub use console_net::*;
pub use nse::*;

use network_interface::NetworkInterfaceConfig;
use r4_domain::{
    HostAvailability, HostResult, OsFingerprint, PortResult, PortStatus, ScanEvent, ScanEventKind,
    ScanPlan, ServiceDetection, UdpResult, UdpStatus, VulnFinding, VulnStatus,
};
use std::{
    collections::{BTreeSet, HashSet},
    io,
    net::{IpAddr, SocketAddr},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use thiserror::Error;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    sync::{mpsc, watch},
    task::JoinSet,
    time,
};
use uuid::Uuid;

/// Upper bound for an individual local TCP scan.
pub const MAX_TCP_PORTS: usize = 1024;
/// Upper bound on simultaneous local TCP connection attempts.
pub const MAX_TCP_CONCURRENCY: usize = 64;
/// Upper bound on simultaneous local UDP probe attempts.
pub const MAX_UDP_CONCURRENCY: usize = 64;
/// Upper bound on host discovery targets.
pub const MAX_DISCOVERY_HOSTS: usize = 256;
/// Ports evaluated during a loopback defensive assessment.
pub const ASSESSMENT_PORTS: &[u16] = &[
    21, 22, 23, 25, 53, 80, 110, 135, 139, 443, 445, 3306, 5432, 6379,
];
const DISCOVERY_PROBE_PORTS: &[u16] = &[22, 80, 443];
const DISCOVERY_MAX_CONCURRENT_HOSTS: usize = 16;
const SERVICE_CONNECT_TIMEOUT: Duration = Duration::from_millis(800);
const SERVICE_READ_TIMEOUT: Duration = Duration::from_millis(400);
const MAX_BANNER_LEN: usize = 128;
const ASSESSMENT_TIMEOUT: Duration = Duration::from_millis(800);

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

/// Errors raised by UDP port probing.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum UdpScanError {
    /// UDP probes are restricted to loopback addresses.
    #[error("active UDP scans are restricted to loopback addresses (127.0.0.0/8 or ::1)")]
    NonLoopbackTarget,
    /// At least one port must be selected.
    #[error("select at least one UDP port")]
    EmptyPorts,
    /// Port selection exceeds the limit.
    #[error("port selection exceeds the limit of {MAX_UDP_CONCURRENCY} ports per batch")]
    TooManyPorts,
    /// Port zero is not valid.
    #[error("port 0 is not valid")]
    PortZero,
    /// Duplicate port entries are rejected.
    #[error("port selection contains duplicate ports")]
    DuplicatePorts,
    /// The timeout must be a positive, bounded duration.
    #[error("timeout must be between 1 and 30000 milliseconds")]
    InvalidTimeout,
    /// Concurrency must be bounded and non-zero.
    #[error("concurrency must be between 1 and {MAX_UDP_CONCURRENCY}")]
    InvalidConcurrency,
    /// The event receiver was closed during execution.
    #[error("scan event receiver was closed")]
    EventReceiverClosed,
    /// Binding a local UDP socket failed.
    #[error("failed to bind UDP socket: {0}")]
    SocketBind(String),
    /// A worker task unexpectedly failed.
    #[error("UDP worker task failed: {0}")]
    WorkerFailed(String),
}

/// Results from one UDP port probe scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdpScanReport {
    /// Unique scan identifier.
    pub scan_id: Uuid,
    /// The local target scanned.
    pub target: IpAddr,
    /// Port observations received before completion or cancellation.
    pub results: Vec<UdpResult>,
    /// Whether cancellation interrupted the selected ports.
    pub cancelled: bool,
    /// Elapsed time in milliseconds.
    pub elapsed_ms: u64,
}

/// Validate the settings required by the UDP probe engine.
pub fn validate_udp_plan(
    target: IpAddr,
    ports: &[u16],
    timeout_ms: u64,
    max_concurrency: usize,
) -> Result<(), UdpScanError> {
    if !target.is_loopback() {
        return Err(UdpScanError::NonLoopbackTarget);
    }
    if ports.is_empty() {
        return Err(UdpScanError::EmptyPorts);
    }
    if ports.len() > MAX_UDP_CONCURRENCY {
        return Err(UdpScanError::TooManyPorts);
    }
    if ports.contains(&0) {
        return Err(UdpScanError::PortZero);
    }
    if timeout_ms == 0 || timeout_ms > 30_000 {
        return Err(UdpScanError::InvalidTimeout);
    }
    if max_concurrency == 0 || max_concurrency > MAX_UDP_CONCURRENCY {
        return Err(UdpScanError::InvalidConcurrency);
    }

    let unique_ports = ports.iter().copied().collect::<HashSet<_>>();
    if unique_ports.len() != ports.len() {
        return Err(UdpScanError::DuplicatePorts);
    }

    Ok(())
}

/// Probe UDP ports on a loopback address only.
///
/// Because UDP is connectionless, an absent response cannot distinguish an open
/// port from a filtered one. A received UDP datagram is reported as `Open`, an
/// ICMP port-unreachable (refused/reset) as `Closed`, inconclusive I/O errors
/// as `OpenOrFiltered`, and timeouts as `TimedOut`.
pub async fn scan_udp_ports(
    target: IpAddr,
    ports: Vec<u16>,
    timeout_ms: u64,
    max_concurrency: usize,
) -> Result<UdpScanReport, UdpScanError> {
    validate_udp_plan(target, &ports, timeout_ms, max_concurrency)?;

    let scan_id = Uuid::new_v4();
    let scan_started = Instant::now();
    let timeout = Duration::from_millis(timeout_ms);
    let bind_addr = match target {
        IpAddr::V4(_) => "0.0.0.0:0",
        IpAddr::V6(_) => "[::]:0",
    };
    let mut results = Vec::with_capacity(ports.len());

    let mut pending = ports.into_iter();
    let mut workers = JoinSet::new();

    for _ in 0..max_concurrency {
        if let Some(port) = pending.next() {
            let socket = match UdpSocket::bind(bind_addr).await {
                Ok(socket) => socket,
                Err(error) => {
                    workers.abort_all();
                    return Err(UdpScanError::SocketBind(error.to_string()));
                }
            };
            spawn_udp_probe(&mut workers, socket, target, port, timeout);
        }
    }

    while let Some(result) = workers.join_next().await {
        match result {
            Ok(result) => results.push(result),
            Err(error) => {
                workers.abort_all();
                return Err(UdpScanError::WorkerFailed(error.to_string()));
            }
        }
        if let Some(port) = pending.next() {
            let socket = match UdpSocket::bind(bind_addr).await {
                Ok(socket) => socket,
                Err(error) => {
                    workers.abort_all();
                    return Err(UdpScanError::SocketBind(error.to_string()));
                }
            };
            spawn_udp_probe(&mut workers, socket, target, port, timeout);
        }
    }

    results.sort_by_key(|result| result.port);

    Ok(UdpScanReport {
        scan_id,
        target,
        results,
        cancelled: false,
        elapsed_ms: elapsed_ms(scan_started),
    })
}

fn spawn_udp_probe(
    workers: &mut JoinSet<UdpResult>,
    socket: UdpSocket,
    target: IpAddr,
    port: u16,
    timeout: Duration,
) {
    workers.spawn(async move {
        let started = Instant::now();
        let address = SocketAddr::new(target, port);
        let status = match time::timeout(timeout, async {
            if let Err(error) = socket.connect(address).await {
                return classify_udp_io_error(&error);
            }
            if let Err(error) = socket.send(&[0u8]).await {
                return classify_udp_io_error(&error);
            }
            let mut buf = [0u8; 1024];
            match socket.recv(&mut buf).await {
                Ok(_) => UdpStatus::Open,
                Err(error) => classify_udp_io_error(&error),
            }
        })
        .await
        {
            Ok(status) => status,
            Err(_) => UdpStatus::TimedOut,
        };
        UdpResult {
            target,
            port,
            status,
            elapsed_ms: elapsed_ms(started),
        }
    });
}

fn classify_udp_io_error(error: &io::Error) -> UdpStatus {
    match error.kind() {
        io::ErrorKind::ConnectionRefused | io::ErrorKind::ConnectionReset => UdpStatus::Closed,
        _ => UdpStatus::OpenOrFiltered,
    }
}

/// Errors raised by host discovery.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DiscoveryError {
    /// The target scope exceeds the discovery bound.
    #[error("discovery scope exceeds the limit of {MAX_DISCOVERY_HOSTS} hosts")]
    TooManyHosts,
    /// No hosts were specified.
    #[error("no hosts specified for discovery")]
    EmptyHosts,
    /// The timeout must be a positive, bounded duration.
    #[error("timeout must be between 1 and 30000 milliseconds")]
    InvalidTimeout,
    /// Interface enumeration failed.
    #[error("interface enumeration failed: {0}")]
    InterfaceEnumeration(String),
}

/// Discover hosts on the local network.
///
/// Without explicit targets, this enumerates local network interfaces and
/// reports the addresses configured on them without sending active probes.
/// With explicit targets, loopback addresses are verified using bounded TCP
/// Connect probes (open or refused confirms availability); non-loopback
/// targets are not probed and are reported as `Uncertain`.
pub async fn discover_hosts(
    targets: Option<Vec<IpAddr>>,
    timeout_ms: u64,
) -> Result<Vec<HostResult>, DiscoveryError> {
    match targets {
        Some(hosts) => {
            if hosts.is_empty() {
                return Err(DiscoveryError::EmptyHosts);
            }
            if hosts.len() > MAX_DISCOVERY_HOSTS {
                return Err(DiscoveryError::TooManyHosts);
            }
            if timeout_ms == 0 || timeout_ms > 30_000 {
                return Err(DiscoveryError::InvalidTimeout);
            }

            let timeout = Duration::from_millis(timeout_ms);
            let mut results = Vec::with_capacity(hosts.len());
            let mut pending = hosts.into_iter().enumerate();
            let mut workers = JoinSet::new();

            for _ in 0..DISCOVERY_MAX_CONCURRENT_HOSTS {
                if let Some((index, ip)) = pending.next() {
                    spawn_host_probe(&mut workers, index, ip, timeout);
                }
            }

            while let Some(joined) = workers.join_next().await {
                if let Ok(item) = joined {
                    results.push(item);
                }
                if let Some((index, ip)) = pending.next() {
                    spawn_host_probe(&mut workers, index, ip, timeout);
                }
            }

            results.sort_by_key(|(index, _)| *index);
            Ok(results.into_iter().map(|(_, host)| host).collect())
        }
        None => discover_interfaces(),
    }
}

fn spawn_host_probe(
    workers: &mut JoinSet<(usize, HostResult)>,
    index: usize,
    ip: IpAddr,
    timeout: Duration,
) {
    workers.spawn(async move {
        let availability = if ip.is_loopback() {
            probe_loopback_host(ip, timeout).await
        } else {
            HostAvailability::Uncertain
        };
        (
            index,
            HostResult {
                ip,
                hostname: None,
                mac: None,
                availability,
            },
        )
    });
}

async fn probe_loopback_host(target: IpAddr, timeout: Duration) -> HostAvailability {
    let mut workers = JoinSet::new();
    for &port in DISCOVERY_PROBE_PORTS {
        spawn_probe(&mut workers, target, port, timeout);
    }

    while let Some(joined) = workers.join_next().await {
        if let Ok(result) = joined
            && matches!(result.status, PortStatus::Open | PortStatus::Closed)
        {
            workers.abort_all();
            return HostAvailability::Available;
        }
    }

    HostAvailability::NotObserved
}

/// Discover hosts by enumerating local network interfaces (no active probes).
fn discover_interfaces() -> Result<Vec<HostResult>, DiscoveryError> {
    let interfaces = network_interface::NetworkInterface::show()
        .map_err(|error| DiscoveryError::InterfaceEnumeration(error.to_string()))?;

    let mut hosts = Vec::new();
    for interface in interfaces {
        if interface.internal {
            continue;
        }
        for address in interface.addr {
            let ip = address.ip();
            if ip.is_loopback() {
                continue;
            }
            hosts.push(HostResult {
                ip,
                hostname: None,
                mac: interface.mac_addr.clone(),
                availability: HostAvailability::Available,
            });
        }
    }

    Ok(hosts)
}

/// Errors raised by service detection.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ServiceError {
    /// Service detection targets must be loopback.
    #[error("service detection is restricted to loopback addresses")]
    NonLoopbackTarget,
    /// Port zero is not valid.
    #[error("port 0 is not valid")]
    PortZero,
}

/// Detect services on one loopback port using bounded passive/active banner grabbing.
pub async fn detect_service(target: IpAddr, port: u16) -> Result<ServiceDetection, ServiceError> {
    if !target.is_loopback() {
        return Err(ServiceError::NonLoopbackTarget);
    }
    if port == 0 {
        return Err(ServiceError::PortZero);
    }

    let detection = match time::timeout(
        SERVICE_CONNECT_TIMEOUT,
        TcpStream::connect(SocketAddr::new(target, port)),
    )
    .await
    {
        Ok(Ok(mut stream)) => {
            // Try passive read first so greeting-based protocols (SSH, FTP, SMTP)
            // are not disrupted by an early client payload.
            let mut raw = read_banner(&mut stream, SERVICE_READ_TIMEOUT).await;
            if raw.is_empty() {
                let probe = default_service_probe(port);
                let _ = stream.write_all(probe).await;
                raw = read_banner(&mut stream, SERVICE_READ_TIMEOUT).await;
            }
            let (service, product, version, confidence) = if raw.is_empty() {
                (None, None, None, 20)
            } else {
                parse_service_banner(&raw)
            };
            ServiceDetection {
                target,
                port,
                service,
                product,
                version,
                confidence,
            }
        }
        Ok(Err(_)) | Err(_) => ServiceDetection {
            target,
            port,
            service: None,
            product: None,
            version: None,
            confidence: 0,
        },
    };

    Ok(detection)
}

async fn read_banner(stream: &mut TcpStream, timeout: Duration) -> Vec<u8> {
    let mut buf = [0u8; 512];
    match time::timeout(timeout, stream.read(&mut buf)).await {
        Ok(Ok(n)) if n > 0 => buf[..n].to_vec(),
        _ => Vec::new(),
    }
}

fn default_service_probe(port: u16) -> &'static [u8] {
    match port {
        80 | 3000 | 5000 | 8000 | 8080 | 8081 | 8888 | 9000 => {
            b"HEAD / HTTP/1.0\r\nHost: localhost\r\n\r\n"
        }
        _ => b"\r\n",
    }
}

fn sanitize_banner(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len().min(MAX_BANNER_LEN));
    let mut chars = raw.chars().peekable();
    let mut last_was_space = true;

    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for esc_ch in chars.by_ref() {
                    if ('@'..='~').contains(&esc_ch) {
                        break;
                    }
                }
            }
            continue;
        }
        if ch == '\r' || ch == '\n' || ch == '\t' || ch == ' ' {
            if !last_was_space {
                cleaned.push(' ');
                last_was_space = true;
            }
            continue;
        }
        if ch.is_control() {
            continue;
        }
        cleaned.push(ch);
        last_was_space = false;
        if cleaned.chars().count() >= MAX_BANNER_LEN {
            break;
        }
    }

    cleaned.trim_end().to_owned()
}

fn parse_service_banner(raw: &[u8]) -> (Option<String>, Option<String>, Option<String>, u8) {
    let text = String::from_utf8_lossy(raw);
    let first_line = text
        .lines()
        .map(sanitize_banner)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    if first_line.is_empty() {
        return (None, None, None, 20);
    }

    if let Some(rest) = first_line.strip_prefix("SSH-") {
        let software = rest
            .split_once('-')
            .map(|(_, value)| value.split_whitespace().next().unwrap_or_default());
        let (product, version) = software
            .and_then(|value| value.split_once('_'))
            .map(|(prod, ver)| (Some(prod.to_owned()), Some(ver.to_owned())))
            .unwrap_or((software.filter(|v| !v.is_empty()).map(str::to_owned), None));
        return (Some("ssh".to_owned()), product, version, 90);
    }

    if first_line.starts_with("HTTP/1.") || first_line.starts_with("HTTP/2") {
        let server_header = text.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("server")
                .then(|| sanitize_banner(value))
                .filter(|value| !value.is_empty())
        });
        let (product, version) = server_header
            .as_deref()
            .and_then(|server| {
                let first_token = server.split_whitespace().next()?;
                if let Some((prod, ver)) = first_token.split_once('/') {
                    Some((Some(prod.to_owned()), Some(ver.to_owned())))
                } else {
                    Some((Some(first_token.to_owned()), None))
                }
            })
            .unwrap_or((None, None));
        return (Some("http".to_owned()), product, version, 85);
    }

    let upper = first_line.to_ascii_uppercase();
    if upper.starts_with("220 ") && upper.contains("FTP") {
        return (Some("ftp".to_owned()), None, None, 80);
    }
    if upper.starts_with("220 ") && (upper.contains("SMTP") || upper.contains("ESMTP")) {
        return (Some("smtp".to_owned()), None, None, 80);
    }
    if upper.starts_with("+OK") {
        return (Some("pop3".to_owned()), None, None, 75);
    }
    if upper.starts_with("* OK") {
        return (Some("imap".to_owned()), None, None, 75);
    }
    if upper.starts_with("+PONG") {
        return (Some("redis".to_owned()), None, None, 70);
    }
    if upper.starts_with("-ERR") {
        return (Some("redis".to_owned()), None, None, 55);
    }

    (Some(sanitize_banner(&text)), None, None, 40)
}

/// Errors raised by OS fingerprinting.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum OsError {
    /// OS fingerprinting targets must be loopback.
    #[error("OS fingerprinting is restricted to loopback addresses")]
    NonLoopbackTarget,
}

/// Fingerprint the operating system of a loopback host.
///
/// This is a best-effort heuristic based on the local platform only; it does
/// not perform active OS fingerprinting against remote hosts.
pub fn fingerprint_os(target: IpAddr) -> Result<OsFingerprint, OsError> {
    if !target.is_loopback() {
        return Err(OsError::NonLoopbackTarget);
    }

    let (os_family, os_generation, confidence) = if cfg!(target_os = "windows") {
        ("Windows".to_owned(), None, 90)
    } else if cfg!(target_os = "linux") {
        ("Linux".to_owned(), None, 90)
    } else if cfg!(target_os = "macos") {
        ("macOS".to_owned(), None, 90)
    } else {
        ("unknown".to_owned(), None, 10)
    };

    Ok(OsFingerprint {
        target,
        os_family: Some(os_family),
        os_generation,
        confidence,
    })
}

/// Errors raised by defensive vulnerability assessment.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum VulnError {
    /// Assessment targets must be loopback.
    #[error("vulnerability assessment is restricted to loopback addresses")]
    NonLoopbackTarget,
}

/// Run a defensive heuristic assessment on one loopback target by probing
/// [`ASSESSMENT_PORTS`] and reporting findings only for ports observed open.
///
/// This does not perform exploitation, remote scanning, or CVE lookups.
pub async fn assess_vulnerabilities(target: IpAddr) -> Result<Vec<VulnFinding>, VulnError> {
    if !target.is_loopback() {
        return Err(VulnError::NonLoopbackTarget);
    }

    let mut workers = JoinSet::new();
    for &port in ASSESSMENT_PORTS {
        spawn_probe(&mut workers, target, port, ASSESSMENT_TIMEOUT);
    }

    let mut open_ports = Vec::new();
    while let Some(joined) = workers.join_next().await {
        if let Ok(result) = joined
            && result.status == PortStatus::Open
        {
            open_ports.push(result.port);
        }
    }

    assess_vulnerabilities_for_ports(target, &open_ports)
}

/// Produce defensive heuristic findings exclusively for the ports actually
/// observed as `Open` on a loopback target.
pub fn assess_vulnerabilities_for_ports(
    target: IpAddr,
    open_ports: &[u16],
) -> Result<Vec<VulnFinding>, VulnError> {
    if !target.is_loopback() {
        return Err(VulnError::NonLoopbackTarget);
    }

    let unique_ports: BTreeSet<u16> = open_ports.iter().copied().collect();
    let mut findings = Vec::new();

    for port in unique_ports {
        let finding = match port {
            21 => Some((
                "ROOT-FTP-001",
                "Service FTP en clair observé",
                VulnStatus::Low,
                "Le port 21 (FTP) est ouvert sur la boucle locale ; ce protocole transmet identifiants et données sans chiffrement.",
                "Remplacer FTP par SFTP/FTPS ou restreindre l'écoute si ce service est nécessaire.",
            )),
            22 => Some((
                "ROOT-SSH-001",
                "Service SSH observé — vérifier le durcissement",
                VulnStatus::Info,
                "Le port 22 (SSH) est ouvert sur la boucle locale ; vérifiez la politique d'authentification.",
                "Privilégier l'authentification par clé publique et désactiver l'authentification par mot de passe si possible.",
            )),
            23 => Some((
                "ROOT-TELNET-001",
                "Service Telnet en clair observé",
                VulnStatus::Medium,
                "Le port 23 (Telnet) est ouvert sur la boucle locale ; Telnet n'assure aucun chiffrement.",
                "Désactiver Telnet et utiliser SSH.",
            )),
            80 => Some((
                "ROOT-HTTP-001",
                "Service HTTP en clair observé",
                VulnStatus::Info,
                "Le port 80 (HTTP) est ouvert sur la boucle locale sans chiffrement TLS.",
                "Vérifier que ce service est intentionnel et activer TLS s'il est exposé au-delà du loopback.",
            )),
            445 => Some((
                "ROOT-SMB-001",
                "Service SMB observé",
                VulnStatus::Low,
                "Le port 445 (SMB) est ouvert sur la boucle locale.",
                "Vérifier les règles de pare-feu et désactiver les partages inutilisés.",
            )),
            3306 => Some((
                "ROOT-MYSQL-001",
                "Port MySQL/MariaDB observé",
                VulnStatus::Info,
                "Le port 3306 (MySQL/MariaDB) est ouvert sur la boucle locale.",
                "Confirmer la restriction d'écoute au loopback et l'usage d'identifiants forts.",
            )),
            5432 => Some((
                "ROOT-PG-001",
                "Port PostgreSQL observé",
                VulnStatus::Info,
                "Le port 5432 (PostgreSQL) est ouvert sur la boucle locale.",
                "Vérifier listen_addresses et les règles pg_hba.conf.",
            )),
            6379 => Some((
                "ROOT-REDIS-001",
                "Port Redis observé",
                VulnStatus::Low,
                "Le port 6379 (Redis) est ouvert sur la boucle locale.",
                "Confirmer protected-mode, la liaison au loopback et l'authentification par ACL.",
            )),
            _ => None,
        };

        if let Some((id, title, severity, description, remediation)) = finding {
            findings.push(VulnFinding {
                target,
                port: Some(port),
                id: id.to_owned(),
                title: title.to_owned(),
                severity,
                description: description.to_owned(),
                remediation: Some(remediation.to_owned()),
            });
        }
    }

    Ok(findings)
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

    #[test]
    fn classifies_udp_errors_correctly() {
        assert_eq!(
            classify_udp_io_error(&io::Error::from(io::ErrorKind::ConnectionRefused)),
            UdpStatus::Closed
        );
        assert_eq!(
            classify_udp_io_error(&io::Error::from(io::ErrorKind::ConnectionReset)),
            UdpStatus::Closed
        );
        assert_eq!(
            classify_udp_io_error(&io::Error::from(io::ErrorKind::PermissionDenied)),
            UdpStatus::OpenOrFiltered
        );
    }

    #[tokio::test]
    async fn udp_scan_identifies_responding_loopback_socket_as_open() {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        let responder = tokio::spawn(async move {
            let mut buf = [0u8; 64];
            if let Ok((_, peer)) = server.recv_from(&mut buf).await {
                let _ = server.send_to(b"ok", peer).await;
            }
        });

        let report = scan_udp_ports("127.0.0.1".parse().unwrap(), vec![port], 800, 1)
            .await
            .unwrap();
        assert_eq!(report.results.len(), 1);
        assert_eq!(report.results[0].status, UdpStatus::Open);
        responder.await.unwrap();
    }

    #[test]
    fn validates_udp_plan_bounds() {
        assert_eq!(
            validate_udp_plan("192.0.2.1".parse().unwrap(), &[53], 500, 1),
            Err(UdpScanError::NonLoopbackTarget)
        );
        assert_eq!(
            validate_udp_plan("127.0.0.1".parse().unwrap(), &[53, 53], 500, 1),
            Err(UdpScanError::DuplicatePorts)
        );
        assert_eq!(
            validate_udp_plan("::1".parse().unwrap(), &[53], 500, 1),
            Ok(())
        );
    }

    #[test]
    fn sanitizes_and_parses_service_banners() {
        let sanitized = sanitize_banner("SSH-2.0-\x1b[31mOpenSSH_9.6\x1b[0m\r\n");
        assert_eq!(sanitized, "SSH-2.0-OpenSSH_9.6");

        let (service, product, version, confidence) =
            parse_service_banner(b"SSH-2.0-OpenSSH_9.6p1 Ubuntu\r\n");
        assert_eq!(service.as_deref(), Some("ssh"));
        assert_eq!(product.as_deref(), Some("OpenSSH"));
        assert_eq!(version.as_deref(), Some("9.6p1"));
        assert_eq!(confidence, 90);

        let (service, product, version, confidence) =
            parse_service_banner(b"HTTP/1.1 200 OK\r\nServer: nginx/1.24.0\r\nDate: Tue\r\n\r\n");
        assert_eq!(service.as_deref(), Some("http"));
        assert_eq!(product.as_deref(), Some("nginx"));
        assert_eq!(version.as_deref(), Some("1.24.0"));
        assert_eq!(confidence, 85);
    }

    #[tokio::test]
    async fn detects_greeting_banner_without_sending_early_probe() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            socket.write_all(b"SSH-2.0-OpenSSH_9.5\r\n").await.unwrap();
        });

        let detection = detect_service("127.0.0.1".parse().unwrap(), port)
            .await
            .unwrap();
        assert_eq!(detection.service.as_deref(), Some("ssh"));
        assert_eq!(detection.product.as_deref(), Some("OpenSSH"));
        assert_eq!(detection.version.as_deref(), Some("9.5"));
        server.await.unwrap();
    }

    #[test]
    fn assessment_reports_only_observed_open_ports() {
        let loopback: IpAddr = "127.0.0.1".parse().unwrap();
        assert!(
            assess_vulnerabilities_for_ports(loopback, &[])
                .unwrap()
                .is_empty()
        );

        let findings = assess_vulnerabilities_for_ports(loopback, &[23, 80, 23]).unwrap();
        let ids: Vec<&str> = findings.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["ROOT-TELNET-001", "ROOT-HTTP-001"]);
        assert!(assess_vulnerabilities_for_ports("192.0.2.1".parse().unwrap(), &[80]).is_err());
    }

    #[tokio::test]
    async fn discovery_marks_non_loopback_uncertain_and_validates_timeout() {
        assert_eq!(
            discover_hosts(Some(vec!["127.0.0.1".parse().unwrap()]), 0).await,
            Err(DiscoveryError::InvalidTimeout)
        );

        let hosts = discover_hosts(Some(vec!["192.0.2.1".parse().unwrap()]), 200)
            .await
            .unwrap();
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].availability, HostAvailability::Uncertain);
    }
}

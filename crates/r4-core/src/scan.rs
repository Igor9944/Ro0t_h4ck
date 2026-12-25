//! Unified multi-host scan executor backing console jobs.
//!
//! The legacy single-target TCP orchestrator in `lib.rs` remains unchanged.
//! This module runs bounded probes for TCP, UDP, host discovery, service/version
//! heuristics, passive OS estimates and controlled NSE-style scripts.

use r4_domain::{
    HostAvailability, ScanEvent, ScanEventKind,
    console::{
        COMMON_UDP_PORTS, ConsoleJobKind, HostScan, ObservedPortState, PortObservation,
        ScanJobConfig, ScanOutcome, ScanOutcomeState, ScriptObservation, ServiceObservation,
    },
};
use r4_network::{
    NseRunInput, detect_service_extended, list_nse_scripts, nse_script_source, passive_os_estimate,
    probe_tcp_connect, probe_udp_authorized, reverse_dns_name, run_nse_script,
};
use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{mpsc, watch},
    task::JoinSet,
};
use uuid::Uuid;

/// Probe ports used for lightweight TCP host discovery.
pub const HOST_DISCOVERY_PORTS: &[u16] = &[22, 80, 443, 445, 3389];
const MAX_NSE_OPEN_PORTS: usize = 128;
const MAX_NSE_EXECUTIONS: usize = 512;

/// Extra execution context for a console scan.
#[derive(Debug, Clone, Default)]
pub struct ConsoleScanContext {
    pub scan_id: Uuid,
    pub job_id: Option<Uuid>,
    pub scripts_dir: Option<PathBuf>,
}

impl ConsoleScanContext {
    pub fn new(scan_id: Uuid, job_id: Option<Uuid>) -> Self {
        Self {
            scan_id,
            job_id,
            scripts_dir: default_nse_scripts_dir(),
        }
    }
}

/// Resolve the default directory for custom NSE scripts.
pub fn default_nse_scripts_dir() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RO0T_NSE_SCRIPTS_DIR") {
        return Some(PathBuf::from(path));
    }
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
        })
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|home| PathBuf::from(home).join(".local").join("share"))
            })
    };
    base.map(|directory| directory.join("Ro0t_CLI").join("scripts").join("nse"))
}

struct Reporter {
    events: Option<mpsc::Sender<ScanEvent>>,
    scan_id: Uuid,
    completed: usize,
    total: usize,
}

impl Reporter {
    fn advance(&mut self, amount: usize, message: &str) {
        self.completed = self.completed.saturating_add(amount).min(self.total);
        if let Some(events) = &self.events {
            let _ = events.try_send(ScanEvent {
                scan_id: self.scan_id,
                occurred_at_unix_ms: unix_ms() as u128,
                kind: ScanEventKind::Progress {
                    completed: self.completed,
                    total: self.total,
                    message: Some(message.to_owned()),
                },
            });
        }
    }

    async fn finish(&mut self, message: &str) {
        self.completed = self.total;
        if let Some(events) = &self.events {
            let _ = events
                .send(ScanEvent {
                    scan_id: self.scan_id,
                    occurred_at_unix_ms: unix_ms() as u128,
                    kind: ScanEventKind::Progress {
                        completed: self.total,
                        total: self.total,
                        message: Some(message.to_owned()),
                    },
                })
                .await;
        }
    }
}

/// Execute a validated scan configuration and return a structured outcome.
///
/// Cancellation is cooperative: in-flight join tasks are aborted and partial
/// observations collected so far are retained with `state = Cancelled`.
pub async fn execute_console_scan(
    config: ScanJobConfig,
    context: ConsoleScanContext,
    events: Option<mpsc::Sender<ScanEvent>>,
    cancellation: watch::Receiver<bool>,
) -> ScanOutcome {
    let started_at = unix_ms();
    let started = Instant::now();
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    let udp_ports = complete_udp_ports(&config);
    let progress_ports = match config.kind {
        ConsoleJobKind::HostDiscovery => HOST_DISCOVERY_PORTS.len(),
        ConsoleJobKind::UdpScan => config.ports.len(),
        ConsoleJobKind::CompleteScan => config.ports.len() + udp_ports.len(),
        _ => config.ports.len(),
    };
    let total = (config.targets.len() * progress_ports).max(1);
    let mut reporter = Reporter {
        events,
        scan_id: context.scan_id,
        completed: 0,
        total,
    };

    if config.kind == ConsoleJobKind::CompleteScan {
        if udp_ports.is_empty() {
            warnings.push(
                "Scan complet : aucun port UDP courant sélectionné; seul le volet TCP est exécuté."
                    .to_owned(),
            );
        } else {
            warnings.push(format!(
                "Scan complet : {} ports UDP courants testés en complément des ports TCP (sous-ensemble borné).",
                udp_ports.len()
            ));
        }
    }

    let nse_enabled = config.kind == ConsoleJobKind::NseScan || !config.scripts.is_empty();
    let script_plan = if nse_enabled && config.kind != ConsoleJobKind::HostDiscovery {
        build_script_plan(
            &config,
            context.scripts_dir.as_deref(),
            &mut warnings,
            &mut errors,
        )
    } else {
        Vec::new()
    };

    let mut hosts = Vec::with_capacity(config.targets.len());
    let mut cancelled = *cancellation.borrow();

    for ip in &config.targets {
        if cancelled {
            break;
        }
        let mut host = HostScan::new(*ip);
        if config.resolve_dns {
            host.hostname = reverse_dns_name(*ip).await;
        }

        let mut host_cancelled = false;
        match config.kind {
            ConsoleJobKind::HostDiscovery => {
                let (observations, was_cancelled) = probe_tcp_host(
                    *ip,
                    HOST_DISCOVERY_PORTS.to_vec(),
                    &config,
                    &cancellation,
                    &mut reporter,
                )
                .await;
                host_cancelled |= was_cancelled;
                let responded = observations.iter().any(|port| {
                    matches!(
                        port.state,
                        ObservedPortState::Open | ObservedPortState::Closed
                    )
                });
                host.availability = if ip.is_loopback() || responded {
                    HostAvailability::Available
                } else {
                    HostAvailability::NotObserved
                };
                host.tcp_ports = observations
                    .into_iter()
                    .filter(|port| port.state == ObservedPortState::Open)
                    .collect();
            }
            _ => {
                if matches!(
                    config.kind,
                    ConsoleJobKind::TcpScan
                        | ConsoleJobKind::ServiceScan
                        | ConsoleJobKind::OsScan
                        | ConsoleJobKind::CompleteScan
                        | ConsoleJobKind::NseScan
                ) && !config.ports.is_empty()
                {
                    let (observations, was_cancelled) = probe_tcp_host(
                        *ip,
                        config.ports.clone(),
                        &config,
                        &cancellation,
                        &mut reporter,
                    )
                    .await;
                    host_cancelled |= was_cancelled;
                    host.tcp_ports = observations;
                }
                if matches!(
                    config.kind,
                    ConsoleJobKind::UdpScan | ConsoleJobKind::CompleteScan
                ) && !udp_ports.is_empty()
                {
                    let (observations, was_cancelled) = probe_udp_host(
                        *ip,
                        udp_ports.clone(),
                        &config,
                        &cancellation,
                        &mut reporter,
                    )
                    .await;
                    host_cancelled |= was_cancelled;
                    host.udp_ports = observations;
                }
                let responded = host
                    .tcp_ports
                    .iter()
                    .chain(host.udp_ports.iter())
                    .any(|port| {
                        matches!(
                            port.state,
                            ObservedPortState::Open | ObservedPortState::Closed
                        )
                    });
                host.availability = if ip.is_loopback() || responded {
                    HostAvailability::Available
                } else {
                    HostAvailability::NotObserved
                };
            }
        }

        let should_detect_service = config.kind != ConsoleJobKind::HostDiscovery
            && (config.service_detection || config.kind == ConsoleJobKind::NseScan);
        let open_tcp_ports: Vec<u16> = host
            .tcp_ports
            .iter()
            .filter(|port| port.state == ObservedPortState::Open)
            .map(|port| port.port)
            .collect();

        if should_detect_service && !open_tcp_ports.is_empty() && !host_cancelled {
            let (services, was_cancelled) =
                detect_services(*ip, open_tcp_ports.clone(), &config, &cancellation).await;
            host_cancelled |= was_cancelled;
            host.services = services
                .into_iter()
                .filter(|service| {
                    service.name.is_some()
                        || service.product.is_some()
                        || service.version.is_some()
                        || service.banner.is_some()
                        || service.confidence > 0
                })
                .collect();
        }

        if config.kind != ConsoleJobKind::HostDiscovery && config.os_detection {
            host.os = Some(passive_os_estimate(*ip, &host.services));
        }

        if nse_enabled
            && config.kind != ConsoleJobKind::HostDiscovery
            && !open_tcp_ports.is_empty()
            && !host_cancelled
            && !script_plan.is_empty()
        {
            let (scripts, script_warnings, was_cancelled) = run_scripts_for_host(
                *ip,
                host.hostname.clone(),
                &open_tcp_ports,
                &host.services,
                &config,
                &script_plan,
                &cancellation,
            )
            .await;
            host_cancelled |= was_cancelled;
            warnings.extend(script_warnings);
            host.scripts = scripts;
        }

        hosts.push(host);
        cancelled |= host_cancelled || *cancellation.borrow();

        // Keep the reporter aligned if a phase finished early (cancel, no open ports).
        if !cancelled {
            let expected_done = (hosts.len() * progress_ports).min(total);
            if reporter.completed < expected_done {
                reporter.completed = expected_done;
            }
        }
    }

    let finished_at = unix_ms().max(started_at);
    let state = if cancelled {
        ScanOutcomeState::Cancelled
    } else if hosts.is_empty() && !errors.is_empty() {
        ScanOutcomeState::Failed
    } else if !errors.is_empty() || hosts.iter().any(|host| !host.errors.is_empty()) {
        ScanOutcomeState::Partial
    } else {
        ScanOutcomeState::Completed
    };
    if !cancelled {
        reporter.finish("scan terminé").await;
    }

    ScanOutcome {
        scan_id: context.scan_id,
        job_id: context.job_id,
        kind: config.kind,
        state,
        cancelled,
        target_spec: config.target_spec.clone(),
        targets: config.targets.clone(),
        policy: config.policy,
        config,
        started_at_unix_ms: started_at,
        finished_at_unix_ms: finished_at,
        elapsed_ms: started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
        hosts,
        warnings,
        errors,
    }
}

fn complete_udp_ports(config: &ScanJobConfig) -> Vec<u16> {
    if config.kind != ConsoleJobKind::CompleteScan {
        return Vec::new();
    }
    COMMON_UDP_PORTS
        .iter()
        .copied()
        .filter(|port| !excluded_port(config, *port))
        .take(64)
        .collect()
}

fn excluded_port(config: &ScanJobConfig, port: u16) -> bool {
    let Ok(parsed) = r4_domain::console::parse_port_spec(&config.exclude_ports) else {
        return false;
    };
    parsed.binary_search(&port).is_ok()
}

fn build_script_plan(
    config: &ScanJobConfig,
    scripts_dir: Option<&std::path::Path>,
    warnings: &mut Vec<String>,
    errors: &mut Vec<String>,
) -> Vec<(String, Vec<String>, String)> {
    let available = list_nse_scripts(scripts_dir);
    let mut selected = Vec::new();
    if !config.scripts.is_empty() {
        for wanted in &config.scripts {
            match available.iter().find(|script| &script.id == wanted) {
                Some(script) => selected.push(script.clone()),
                None => warnings.push(format!("script NSE introuvable: {wanted}")),
            }
        }
    } else {
        for script in &available {
            if script
                .categories
                .iter()
                .any(|category| config.script_categories.contains(category))
            {
                selected.push(script.clone());
            }
        }
    }
    if selected.is_empty() {
        warnings.push("aucun script NSE sélectionné pour ce scan".to_owned());
        return Vec::new();
    }
    let mut plan = Vec::new();
    for script in selected {
        match nse_script_source(&script.id, scripts_dir) {
            Ok(source) => plan.push((script.id, script.categories, source)),
            Err(error) => errors.push(format!(
                "chargement du script NSE '{}' impossible: {error}",
                script.id
            )),
        }
    }
    plan
}

async fn wait_cancel(rx: &mut watch::Receiver<bool>) {
    loop {
        if *rx.borrow() {
            return;
        }
        if rx.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

async fn probe_tcp_with_retries(
    ip: std::net::IpAddr,
    port: u16,
    timeout_ms: u64,
    retries: u8,
    delay_ms: u64,
    source_ip: Option<std::net::IpAddr>,
) -> PortObservation {
    let mut elapsed_total = 0u64;
    let mut last_state = ObservedPortState::Unknown;
    let mut last_reason = String::new();
    for attempt in 0..=retries {
        if delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let probe = probe_tcp_connect(ip, port, timeout_ms, source_ip).await;
        elapsed_total = elapsed_total.saturating_add(probe.elapsed_ms);
        last_state = probe.state;
        last_reason = probe.reason;
        if !matches!(
            last_state,
            ObservedPortState::Filtered | ObservedPortState::Unknown
        ) {
            break;
        }
    }
    PortObservation {
        port,
        protocol: "tcp".to_owned(),
        state: last_state,
        reason: if last_reason.is_empty() {
            None
        } else {
            Some(last_reason)
        },
        elapsed_ms: elapsed_total,
    }
}

async fn probe_tcp_host(
    ip: std::net::IpAddr,
    ports: Vec<u16>,
    config: &ScanJobConfig,
    cancellation: &watch::Receiver<bool>,
    reporter: &mut Reporter,
) -> (Vec<PortObservation>, bool) {
    let limit = config.max_concurrency.clamp(1, 64);
    let timeout_ms = config.timeout_ms;
    let retries = config.retries;
    let delay_ms = config.delay_ms;
    let source_ip = config.source_ip;
    let mut queue: VecDeque<u16> = ports.into_iter().collect();
    let mut join_set: JoinSet<PortObservation> = JoinSet::new();
    let mut results = Vec::new();
    let mut active = 0usize;
    let mut cancelled = false;
    let mut cancel_watch = cancellation.clone();

    loop {
        while active < limit {
            let Some(port) = queue.pop_front() else {
                break;
            };
            active += 1;
            join_set.spawn(probe_tcp_with_retries(
                ip, port, timeout_ms, retries, delay_ms, source_ip,
            ));
        }
        if join_set.is_empty() {
            break;
        }
        tokio::select! {
            biased;
            _ = wait_cancel(&mut cancel_watch) => {
                cancelled = true;
                join_set.abort_all();
                while join_set.join_next().await.is_some() {}
                break;
            }
            joined = join_set.join_next() => {
                if joined.is_some() {
                    active = active.saturating_sub(1);
                }
                if let Some(Ok(observation)) = joined {
                    results.push(observation);
                    reporter.advance(1, "ports TCP");
                }
            }
        }
    }
    results.sort_by_key(|observation| observation.port);
    (results, cancelled)
}

async fn probe_udp_with_retries(
    ip: std::net::IpAddr,
    port: u16,
    timeout_ms: u64,
    retries: u8,
    delay_ms: u64,
    source_ip: Option<std::net::IpAddr>,
) -> PortObservation {
    let mut elapsed_total = 0u64;
    let mut last_state = ObservedPortState::Unknown;
    let mut last_reason = String::new();
    for attempt in 0..=retries {
        if delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let (state, reason, elapsed) = probe_udp_authorized(ip, port, timeout_ms, source_ip).await;
        elapsed_total = elapsed_total.saturating_add(elapsed);
        last_state = state;
        last_reason = reason;
        if !matches!(
            last_state,
            ObservedPortState::OpenOrFiltered | ObservedPortState::Unknown
        ) {
            break;
        }
    }
    PortObservation {
        port,
        protocol: "udp".to_owned(),
        state: last_state,
        reason: if last_reason.is_empty() {
            None
        } else {
            Some(last_reason)
        },
        elapsed_ms: elapsed_total,
    }
}

async fn probe_udp_host(
    ip: std::net::IpAddr,
    ports: Vec<u16>,
    config: &ScanJobConfig,
    cancellation: &watch::Receiver<bool>,
    reporter: &mut Reporter,
) -> (Vec<PortObservation>, bool) {
    let limit = config.max_concurrency.clamp(1, 64);
    let timeout_ms = config.timeout_ms;
    let retries = config.retries;
    let delay_ms = config.delay_ms;
    let source_ip = config.source_ip;
    let mut queue: VecDeque<u16> = ports.into_iter().collect();
    let mut join_set: JoinSet<PortObservation> = JoinSet::new();
    let mut results = Vec::new();
    let mut active = 0usize;
    let mut cancelled = false;
    let mut cancel_watch = cancellation.clone();

    loop {
        while active < limit {
            let Some(port) = queue.pop_front() else {
                break;
            };
            active += 1;
            join_set.spawn(probe_udp_with_retries(
                ip, port, timeout_ms, retries, delay_ms, source_ip,
            ));
        }
        if join_set.is_empty() {
            break;
        }
        tokio::select! {
            biased;
            _ = wait_cancel(&mut cancel_watch) => {
                cancelled = true;
                join_set.abort_all();
                while join_set.join_next().await.is_some() {}
                break;
            }
            joined = join_set.join_next() => {
                if joined.is_some() {
                    active = active.saturating_sub(1);
                }
                if let Some(Ok(observation)) = joined {
                    results.push(observation);
                    reporter.advance(1, "ports UDP");
                }
            }
        }
    }
    results.sort_by_key(|observation| observation.port);
    (results, cancelled)
}

async fn detect_services(
    ip: std::net::IpAddr,
    ports: Vec<u16>,
    config: &ScanJobConfig,
    cancellation: &watch::Receiver<bool>,
) -> (Vec<ServiceObservation>, bool) {
    let limit = config.max_concurrency.clamp(1, 16);
    let timeout_ms = config.timeout_ms;
    let source_ip = config.source_ip;
    let mut queue: VecDeque<u16> = ports.into_iter().collect();
    let mut join_set: JoinSet<ServiceObservation> = JoinSet::new();
    let mut results = Vec::new();
    let mut active = 0usize;
    let mut cancelled = false;
    let mut cancel_watch = cancellation.clone();

    loop {
        while active < limit {
            let Some(port) = queue.pop_front() else {
                break;
            };
            active += 1;
            join_set.spawn(async move {
                detect_service_extended(ip, port, timeout_ms, source_ip).await
            });
        }
        if join_set.is_empty() {
            break;
        }
        tokio::select! {
            biased;
            _ = wait_cancel(&mut cancel_watch) => {
                cancelled = true;
                join_set.abort_all();
                while join_set.join_next().await.is_some() {}
                break;
            }
            joined = join_set.join_next() => {
                if joined.is_some() {
                    active = active.saturating_sub(1);
                }
                if let Some(Ok(observation)) = joined {
                    results.push(observation);
                }
            }
        }
    }
    results.sort_by_key(|observation| observation.port);
    (results, cancelled)
}

#[allow(clippy::too_many_arguments)]
async fn run_scripts_for_host(
    ip: std::net::IpAddr,
    hostname: Option<String>,
    open_ports: &[u16],
    services: &[ServiceObservation],
    config: &ScanJobConfig,
    script_plan: &[(String, Vec<String>, String)],
    cancellation: &watch::Receiver<bool>,
) -> (Vec<ScriptObservation>, Vec<String>, bool) {
    let mut warnings = Vec::new();
    let mut ports = open_ports.to_vec();
    if ports.len() > MAX_NSE_OPEN_PORTS {
        warnings.push(format!(
            "scripts NSE limités aux {MAX_NSE_OPEN_PORTS} premiers ports ouverts ({} détectés)",
            open_ports.len()
        ));
        ports.truncate(MAX_NSE_OPEN_PORTS);
    }
    let mut tasks = Vec::new();
    'outer: for port in &ports {
        for (script_id, categories, source) in script_plan {
            if tasks.len() >= MAX_NSE_EXECUTIONS {
                warnings.push(format!(
                    "exécutions NSE plafonnées à {MAX_NSE_EXECUTIONS} combinaisons script/port"
                ));
                break 'outer;
            }
            tasks.push((*port, script_id.clone(), categories.clone(), source.clone()));
        }
    }
    let service_map: BTreeMap<u16, ServiceObservation> = services
        .iter()
        .cloned()
        .map(|service| (service.port, service))
        .collect();

    let limit = config.max_concurrency.clamp(1, 4);
    let timeout_ms = config.timeout_ms;
    let script_args = config.script_args.clone();
    let mut queue: VecDeque<(u16, String, Vec<String>, String)> = tasks.into_iter().collect();
    let mut join_set: JoinSet<Option<ScriptObservation>> = JoinSet::new();
    let mut results = Vec::new();
    let mut active = 0usize;
    let mut cancelled = false;
    let mut cancel_watch = cancellation.clone();

    loop {
        while active < limit {
            let Some((port, script_id, categories, source)) = queue.pop_front() else {
                break;
            };
            active += 1;
            let service = service_map.get(&port).cloned();
            let request = NseRunInput {
                script_id: script_id.clone(),
                ip,
                hostname: hostname.clone(),
                port,
                service: service.as_ref().and_then(|value| value.name.clone()),
                product: service.as_ref().and_then(|value| value.product.clone()),
                version: service.as_ref().and_then(|value| value.version.clone()),
                banner: service.as_ref().and_then(|value| value.banner.clone()),
                script_args: script_args.clone(),
                timeout_ms,
            };
            join_set.spawn(async move {
                let started = Instant::now();
                let executed =
                    tokio::task::spawn_blocking(move || run_nse_script(&request, &source)).await;
                let elapsed_ms = started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
                match executed {
                    Ok(Ok(output)) => {
                        if output.trim().is_empty() {
                            None
                        } else {
                            Some(ScriptObservation {
                                id: script_id,
                                port: Some(port),
                                categories,
                                output,
                                error: None,
                                elapsed_ms,
                            })
                        }
                    }
                    Ok(Err(error)) => Some(ScriptObservation {
                        id: script_id,
                        port: Some(port),
                        categories,
                        output: String::new(),
                        error: Some(error),
                        elapsed_ms,
                    }),
                    Err(error) => Some(ScriptObservation {
                        id: script_id,
                        port: Some(port),
                        categories,
                        output: String::new(),
                        error: Some(format!("tâche de script interrompue: {error}")),
                        elapsed_ms,
                    }),
                }
            });
        }
        if join_set.is_empty() {
            break;
        }
        tokio::select! {
            biased;
            _ = wait_cancel(&mut cancel_watch) => {
                cancelled = true;
                join_set.abort_all();
                while join_set.join_next().await.is_some() {}
                break;
            }
            joined = join_set.join_next() => {
                if joined.is_some() {
                    active = active.saturating_sub(1);
                }
                if let Some(Ok(maybe)) = joined
                    && let Some(observation) = maybe
                {
                    results.push(observation);
                }
            }
        }
    }
    results.sort_by(|left, right| {
        left.port
            .cmp(&right.port)
            .then_with(|| left.id.cmp(&right.id))
    });
    (results, warnings, cancelled)
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use r4_domain::console::{ScanJobRequest, validate_scan_request};
    use r4_network::save_custom_nse_script;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn tcp_config(ports: String) -> ScanJobConfig {
        validate_scan_request(ScanJobRequest {
            targets: Some("127.0.0.1".to_owned()),
            ports: Some(ports),
            timeout_ms: Some(300),
            max_concurrency: Some(8),
            ..ScanJobRequest::default()
        })
        .unwrap()
    }

    #[tokio::test]
    async fn tcp_scan_collects_open_and_closed_observations() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accept = tokio::spawn(async move {
            let _ = listener.accept().await;
        });
        let config = tcp_config(port.to_string());
        let context = ConsoleScanContext::new(Uuid::new_v4(), None);
        let (_cancel_tx, cancel_rx) = watch::channel(false);
        let outcome = execute_console_scan(config, context, None, cancel_rx).await;
        assert_eq!(outcome.state, ScanOutcomeState::Completed);
        assert_eq!(outcome.hosts.len(), 1);
        let host = &outcome.hosts[0];
        assert_eq!(host.availability, HostAvailability::Available);
        assert_eq!(host.tcp_ports.len(), 1);
        assert_eq!(host.tcp_ports[0].state, ObservedPortState::Open);
        assert_eq!(outcome.open_ports_summary(), vec![port]);
        accept.await.unwrap();
    }

    #[tokio::test]
    async fn service_scan_fingerprints_loopback_http_banner() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            for _ in 0..4 {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buffer = [0u8; 512];
                    let _ = stream.read(&mut buffer).await;
                    let _ = stream
                        .write_all(b"HTTP/1.1 200 OK\r\nServer: DemoServer/2.0\r\nContent-Length: 0\r\n\r\n")
                        .await;
                });
            }
        });
        let config = validate_scan_request(ScanJobRequest {
            kind: Some("service_scan".to_owned()),
            targets: Some("127.0.0.1".to_owned()),
            ports: Some(port.to_string()),
            timeout_ms: Some(500),
            max_concurrency: Some(2),
            ..ScanJobRequest::default()
        })
        .unwrap();
        let context = ConsoleScanContext::new(Uuid::new_v4(), None);
        let (_cancel_tx, cancel_rx) = watch::channel(false);
        let outcome = execute_console_scan(config, context, None, cancel_rx).await;
        assert_eq!(outcome.state, ScanOutcomeState::Completed);
        let host = &outcome.hosts[0];
        assert!(!host.services.is_empty());
        assert!(
            host.services
                .iter()
                .any(|service| service.product.as_deref() == Some("DemoServer")),
            "services: {:?}",
            host.services
        );
        server.abort();
    }

    #[tokio::test]
    async fn cancelled_scan_stops_before_probes() {
        let config = tcp_config("80,443".to_owned());
        let context = ConsoleScanContext::new(Uuid::new_v4(), None);
        let (_cancel_tx, cancel_rx) = watch::channel(true);
        let outcome = execute_console_scan(config, context, None, cancel_rx).await;
        assert_eq!(outcome.state, ScanOutcomeState::Cancelled);
        assert!(outcome.cancelled);
        assert!(outcome.hosts.is_empty());
    }

    #[tokio::test]
    async fn custom_nse_script_runs_on_open_port() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accept = tokio::spawn(async move {
            let _ = listener.accept().await;
        });
        let directory = std::env::temp_dir().join(format!("ro0t-core-nse-{}", Uuid::new_v4()));
        save_custom_nse_script(
            &directory,
            "demo-script",
            r#"
            description = "demo"
            categories = {"safe"}
            portrule = function(host, port) return port.state == "open" end
            action = function(host, port) return "open:" .. tostring(port.number) end
            "#,
        )
        .unwrap();
        let config = validate_scan_request(ScanJobRequest {
            kind: Some("nse_scan".to_owned()),
            targets: Some("127.0.0.1".to_owned()),
            ports: Some(port.to_string()),
            timeout_ms: Some(500),
            max_concurrency: Some(2),
            scripts: Some(vec!["demo-script".to_owned()]),
            ..ScanJobRequest::default()
        })
        .unwrap();
        let context = ConsoleScanContext {
            scan_id: Uuid::new_v4(),
            job_id: None,
            scripts_dir: Some(directory.clone()),
        };
        let (_cancel_tx, cancel_rx) = watch::channel(false);
        let outcome = execute_console_scan(config, context, None, cancel_rx).await;
        assert_eq!(outcome.state, ScanOutcomeState::Completed, "{outcome:?}");
        let scripts = &outcome.hosts[0].scripts;
        assert_eq!(scripts.len(), 1);
        assert_eq!(scripts[0].output, format!("open:{port}"));
        let _ = std::fs::remove_dir_all(directory);
        let _ = accept.await;
    }

    #[tokio::test]
    async fn host_discovery_reports_available_loopback() {
        let config = validate_scan_request(ScanJobRequest {
            kind: Some("host_discovery".to_owned()),
            targets: Some("127.0.0.1".to_owned()),
            timeout_ms: Some(200),
            max_concurrency: Some(5),
            ..ScanJobRequest::default()
        })
        .unwrap();
        let context = ConsoleScanContext::new(Uuid::new_v4(), None);
        let (_cancel_tx, cancel_rx) = watch::channel(false);
        let outcome = execute_console_scan(config, context, None, cancel_rx).await;
        assert_eq!(outcome.state, ScanOutcomeState::Completed);
        assert_eq!(outcome.hosts[0].availability, HostAvailability::Available);
    }

    #[test]
    fn default_scripts_dir_respects_environment_override() {
        // Serialize only this check's env mutation within the test process.
        let previous = std::env::var_os("RO0T_NSE_SCRIPTS_DIR");
        unsafe {
            std::env::set_var("RO0T_NSE_SCRIPTS_DIR", "C:/ro0t-test-scripts");
        }
        assert_eq!(
            default_nse_scripts_dir(),
            Some(PathBuf::from("C:/ro0t-test-scripts"))
        );
        unsafe {
            match previous {
                Some(value) => std::env::set_var("RO0T_NSE_SCRIPTS_DIR", value),
                None => std::env::remove_var("RO0T_NSE_SCRIPTS_DIR"),
            }
        }
    }
}

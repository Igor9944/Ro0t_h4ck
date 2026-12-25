//! Extended scan-domain model shared by the console API, storage, and engines.
//!
//! The legacy single-target loopback model in `lib.rs` remains intact. These
//! types describe the richer job configuration and structured results used by
//! the console, while enforcing bounded target and port selections.

use crate::{HostAvailability, PortStatus};
use ipnet::IpNet;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs},
    str::FromStr,
};
use uuid::Uuid;

const CONSOLE_MAX_TIMEOUT_MS: u64 = 30_000;
const CONSOLE_MAX_CONCURRENCY: usize = 64;

/// Maximum number of expanded target addresses accepted for one job.
pub const MAX_TARGETS: usize = 1024;
/// Maximum number of ports accepted for one job.
pub const MAX_PORTS: usize = 65_535;
/// Maximum custom NSE scripts selected for one job.
pub const MAX_SCRIPTS: usize = 64;
/// Default timeout used by console jobs.
pub const DEFAULT_CONSOLE_TIMEOUT_MS: u64 = 1_000;
/// Default worker concurrency for console jobs.
pub const DEFAULT_CONSOLE_CONCURRENCY: usize = 16;

/// Nmap-like "top 100" TCP ports used by profiles and presets.
pub const TOP_PORTS: &[u16] = &[
    7, 9, 13, 21, 22, 23, 25, 26, 37, 53, 79, 80, 81, 88, 106, 110, 111, 113, 119, 135, 139, 143,
    144, 179, 199, 389, 427, 443, 444, 445, 465, 513, 514, 515, 543, 544, 548, 554, 587, 631, 646,
    873, 990, 993, 995, 1025, 1026, 1027, 1028, 1029, 1110, 1433, 1720, 1723, 1755, 1900, 2000,
    2001, 2049, 2121, 2717, 3000, 3128, 3306, 3389, 3986, 4899, 5000, 5009, 5051, 5060, 5101, 5190,
    5357, 5432, 5631, 5666, 5800, 5900, 6000, 6001, 6646, 7070, 8000, 8008, 8009, 8080, 8081, 8443,
    8888, 9100, 9999, 10000, 32768, 49152, 49153, 49154, 49155, 49156, 49157,
];

/// Common UDP ports used by complete scans and UDP presets.
pub const COMMON_UDP_PORTS: &[u16] = &[
    53, 67, 68, 69, 111, 123, 135, 137, 138, 139, 161, 162, 500, 514, 520, 631, 1900, 4500, 5353,
    5355,
];

/// Built-in scan profiles exposed by the console.
pub const CONSOLE_PROFILES: &[(&str, &str, &str, &str)] = &[
    (
        "quick",
        "Rapide",
        "8 ports web et administration les plus courants.",
        "22,80,443,3000,5000,8000,8080,8443",
    ),
    (
        "standard",
        "Standard",
        "20 ports TCP courants (web, messagerie, bases de données, accès distant).",
        "21,22,23,25,53,80,110,139,143,443,445,3306,3389,5432,5900,6379,8000,8080,8443,9000",
    ),
    (
        "top100",
        "Top 100",
        "100 ports TCP les plus fréquents.",
        "top100",
    ),
    (
        "full",
        "Tous les ports TCP",
        "Balayage des 65 535 ports TCP (long et bruyant).",
        "all",
    ),
    (
        "service",
        "Services",
        "Ports TCP courants avec empreintes de services.",
        "21,22,23,25,53,80,110,111,135,139,143,443,445,993,995,1433,1521,2049,2375,3306,3389,5432,5900,6379,8000,8080,8443,9000,9200,11211,27017",
    ),
    (
        "discovery",
        "Découverte",
        "Sondes TCP légères pour identifier les hôtes actifs.",
        "22,80,443,445,3389,8080",
    ),
];

/// Kind of job executed by the central job manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleJobKind {
    /// TCP connect port scan (legacy compatible).
    #[default]
    TcpScan,
    /// UDP probe scan.
    UdpScan,
    /// Host discovery probes.
    HostDiscovery,
    /// TCP scan with service/version heuristics.
    ServiceScan,
    /// TCP scan with passive OS heuristic estimation.
    OsScan,
    /// Combined TCP/UDP/service/OS scan.
    CompleteScan,
    /// Controlled NSE-compatible script execution on open TCP ports.
    NseScan,
}

impl ConsoleJobKind {
    /// Stable snake_case identifier used by APIs and storage.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TcpScan => "tcp_scan",
            Self::UdpScan => "udp_scan",
            Self::HostDiscovery => "host_discovery",
            Self::ServiceScan => "service_scan",
            Self::OsScan => "os_scan",
            Self::CompleteScan => "complete_scan",
            Self::NseScan => "nse_scan",
        }
    }

    /// Parse a stable kind identifier.
    pub fn parse(value: &str) -> Result<Self, ScanValidationError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "tcp_scan" | "tcp" | "ports" | "port_scan" => Ok(Self::TcpScan),
            "udp_scan" | "udp" => Ok(Self::UdpScan),
            "host_discovery" | "discovery" | "hosts" => Ok(Self::HostDiscovery),
            "service_scan" | "services" => Ok(Self::ServiceScan),
            "os_scan" | "os" => Ok(Self::OsScan),
            "complete_scan" | "complete" | "full" => Ok(Self::CompleteScan),
            "nse_scan" | "nse" | "scripts" => Ok(Self::NseScan),
            other => Err(ScanValidationError::Parameter(format!(
                "type de scan inconnu: {other}"
            ))),
        }
    }

    /// Human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::TcpScan => "Scanner TCP",
            Self::UdpScan => "Scanner UDP",
            Self::HostDiscovery => "Découverte d'hôtes",
            Self::ServiceScan => "Détection de services",
            Self::OsScan => "Détection de système",
            Self::CompleteScan => "Scan complet",
            Self::NseScan => "Scripts NSE",
        }
    }
}

impl fmt::Display for ConsoleJobKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Transport protocols targeted by a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScanProtocol {
    #[default]
    Tcp,
    Udp,
    Both,
}

impl ScanProtocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "tcp",
            Self::Udp => "udp",
            Self::Both => "both",
        }
    }

    pub fn parse(value: &str) -> Result<Self, ScanValidationError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "tcp" => Ok(Self::Tcp),
            "udp" => Ok(Self::Udp),
            "both" | "tcp+udp" | "tcp_udp" => Ok(Self::Both),
            other => Err(ScanValidationError::Parameter(format!(
                "protocole invalide: {other} (attendu: tcp, udp ou both)"
            ))),
        }
    }
}

/// Target authorization policy attached to a validated configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TargetPolicy {
    /// Active probes are restricted to loopback addresses.
    #[default]
    LoopbackOnly,
    /// User explicitly authorized active probes on private lab ranges.
    AuthorizedPrivateLab,
}

impl TargetPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LoopbackOnly => "loopback_only",
            Self::AuthorizedPrivateLab => "authorized_private_lab",
        }
    }
}

/// Validation error for console scan requests.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ScanValidationError {
    #[error("cible invalide: {0}")]
    Target(String),
    #[error("trop de cibles: {found} (limite {max})")]
    TooManyTargets { found: usize, max: usize },
    #[error(
        "cible hors loopback refusée ({0}) : activez explicitement le scan réseau local autorisé et confirmez l'autorisation"
    )]
    AuthorizationRequired(String),
    #[error(
        "cible publique ou spéciale refusée ({0}) : seules les adresses loopback et privées de laboratoire sont autorisées"
    )]
    PublicTarget(String),
    #[error("sélection de ports invalide: {0}")]
    Ports(String),
    #[error("profil invalide: {0}")]
    Profile(String),
    #[error("méthode de scan indisponible: {0}")]
    UnsupportedMethod(String),
    #[error("paramètre invalide: {0}")]
    Parameter(String),
}

/// Parsed scan request before validation and normalization.
#[derive(Debug, Clone, Default)]
pub struct ScanJobRequest {
    pub kind: Option<String>,
    pub targets: Option<String>,
    pub exclude_targets: Option<String>,
    pub allow_lan: bool,
    pub confirm_authorized: bool,
    pub profile: Option<String>,
    pub ports: Option<String>,
    pub exclude_ports: Option<String>,
    pub protocol: Option<String>,
    pub timeout_ms: Option<u64>,
    pub max_concurrency: Option<usize>,
    pub retries: Option<u8>,
    pub delay_ms: Option<u64>,
    pub resolve_dns: Option<bool>,
    pub service_detection: Option<bool>,
    pub os_detection: Option<bool>,
    pub scan_method: Option<String>,
    pub scripts: Option<Vec<String>>,
    pub script_categories: Option<Vec<String>>,
    pub script_args: Option<String>,
    pub intensity: Option<u8>,
    pub source_ip: Option<String>,
}

/// Normalized, validated configuration persisted with a scan job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanJobConfig {
    pub kind: ConsoleJobKind,
    pub target_spec: String,
    pub targets: Vec<IpAddr>,
    pub exclude_targets: String,
    pub policy: TargetPolicy,
    pub profile: String,
    pub ports: Vec<u16>,
    pub port_spec: String,
    pub exclude_ports: String,
    pub protocol: ScanProtocol,
    pub timeout_ms: u64,
    pub max_concurrency: usize,
    pub retries: u8,
    pub delay_ms: u64,
    pub resolve_dns: bool,
    pub service_detection: bool,
    pub os_detection: bool,
    pub scan_method: String,
    pub scripts: Vec<String>,
    pub script_categories: Vec<String>,
    pub script_args: String,
    pub intensity: u8,
    pub source_ip: Option<IpAddr>,
}

impl ScanJobConfig {
    /// Validate a request against policy, bounds, and kind-specific rules.
    pub fn from_request(request: ScanJobRequest) -> Result<Self, ScanValidationError> {
        let kind = match request.kind.as_deref() {
            Some(value) if !value.trim().is_empty() => ConsoleJobKind::parse(value)?,
            _ => ConsoleJobKind::TcpScan,
        };

        let raw_targets = request
            .targets
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("127.0.0.1");
        let target_spec = raw_targets.to_owned();
        let exclude_targets = request.exclude_targets.unwrap_or_default();
        let excluded = expand_target_spec(&exclude_targets, false)?;
        let mut targets = expand_target_spec(raw_targets, true)?;
        targets.retain(|ip| !excluded.contains(ip));
        if targets.is_empty() {
            return Err(ScanValidationError::Target(
                "aucune cible restante après exclusion".to_owned(),
            ));
        }
        if targets.len() > MAX_TARGETS {
            return Err(ScanValidationError::TooManyTargets {
                found: targets.len(),
                max: MAX_TARGETS,
            });
        }

        let mut any_non_loopback = false;
        for ip in &targets {
            if ip.is_loopback() {
                continue;
            }
            any_non_loopback = true;
            if !request.allow_lan || !request.confirm_authorized {
                return Err(ScanValidationError::AuthorizationRequired(ip.to_string()));
            }
            if !is_private_lab_target(*ip) {
                return Err(ScanValidationError::PublicTarget(ip.to_string()));
            }
        }
        let policy = if any_non_loopback {
            TargetPolicy::AuthorizedPrivateLab
        } else {
            TargetPolicy::LoopbackOnly
        };

        let timeout_ms = request.timeout_ms.unwrap_or(DEFAULT_CONSOLE_TIMEOUT_MS);
        if !(1..=CONSOLE_MAX_TIMEOUT_MS).contains(&timeout_ms) {
            return Err(ScanValidationError::Parameter(format!(
                "timeout_ms doit être compris entre 1 et {CONSOLE_MAX_TIMEOUT_MS}"
            )));
        }
        let max_concurrency = request
            .max_concurrency
            .unwrap_or(DEFAULT_CONSOLE_CONCURRENCY);
        if max_concurrency == 0 || max_concurrency > CONSOLE_MAX_CONCURRENCY {
            return Err(ScanValidationError::Parameter(format!(
                "max_concurrency doit être compris entre 1 et {CONSOLE_MAX_CONCURRENCY}"
            )));
        }
        let retries = request.retries.unwrap_or(0);
        if retries > 3 {
            return Err(ScanValidationError::Parameter(
                "retries doit être compris entre 0 et 3".to_owned(),
            ));
        }
        let delay_ms = request.delay_ms.unwrap_or(0);
        if delay_ms > 5_000 {
            return Err(ScanValidationError::Parameter(
                "delay_ms doit être compris entre 0 et 5000".to_owned(),
            ));
        }
        let intensity = request.intensity.unwrap_or(3);
        if intensity > 5 {
            return Err(ScanValidationError::Parameter(
                "intensity doit être comprise entre 0 et 5".to_owned(),
            ));
        }

        let method = request
            .scan_method
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("connect")
            .to_ascii_lowercase();
        const KNOWN_METHODS: &[&str] = &[
            "connect",
            "syn",
            "ack",
            "window",
            "fin",
            "null",
            "xmas",
            "maimon",
            "sctp_init",
            "sctp_cookie_echo",
            "ip_protocol",
        ];
        if !KNOWN_METHODS.contains(&method.as_str()) {
            return Err(ScanValidationError::Parameter(format!(
                "méthode de scan inconnue: {method} (disponible: connect; méthodes brutes reconnues mais indisponibles: syn, ack, window, fin, null, xmas, maimon, sctp_init, sctp_cookie_echo, ip_protocol)"
            )));
        }
        if method != "connect" {
            return Err(ScanValidationError::UnsupportedMethod(format!(
                "{method}: les sockets bruts ne sont pas implémentés dans cette version; seule la méthode TCP Connect (connect) est disponible"
            )));
        }

        let profile = request
            .profile
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("quick")
            .to_ascii_lowercase();
        if !CONSOLE_PROFILES.iter().any(|(id, ..)| *id == profile) {
            return Err(ScanValidationError::Profile(format!(
                "{profile} (profils: quick, standard, top100, full, service, discovery)"
            )));
        }

        let (protocol, ports, port_spec, exclude_ports) = match kind {
            ConsoleJobKind::HostDiscovery => {
                if let Some(protocol) = request.protocol.as_deref().filter(|v| !v.trim().is_empty())
                {
                    let parsed = ScanProtocol::parse(protocol)?;
                    if parsed != ScanProtocol::Tcp {
                        return Err(ScanValidationError::Parameter(
                            "la découverte d'hôtes utilise uniquement des sondes TCP".to_owned(),
                        ));
                    }
                }
                (ScanProtocol::Tcp, Vec::new(), String::new(), String::new())
            }
            ConsoleJobKind::TcpScan
            | ConsoleJobKind::ServiceScan
            | ConsoleJobKind::OsScan
            | ConsoleJobKind::NseScan => {
                if let Some(protocol) = request.protocol.as_deref().filter(|v| !v.trim().is_empty())
                {
                    let parsed = ScanProtocol::parse(protocol)?;
                    if parsed != ScanProtocol::Tcp {
                        return Err(ScanValidationError::Parameter(
                            "ce type de scan utilise uniquement TCP".to_owned(),
                        ));
                    }
                }
                let port_spec = resolve_port_spec(request.ports.as_deref(), &profile)?;
                let exclude_ports = request.exclude_ports.unwrap_or_default();
                let ports = apply_port_exclusions(&port_spec, &exclude_ports)?;
                (ScanProtocol::Tcp, ports, port_spec, exclude_ports)
            }
            ConsoleJobKind::UdpScan => {
                if let Some(protocol) = request.protocol.as_deref().filter(|v| !v.trim().is_empty())
                {
                    let parsed = ScanProtocol::parse(protocol)?;
                    if parsed != ScanProtocol::Udp {
                        return Err(ScanValidationError::Parameter(
                            "un scan UDP utilise uniquement le protocole udp".to_owned(),
                        ));
                    }
                }
                let port_spec = resolve_port_spec(request.ports.as_deref(), &profile)?;
                let exclude_ports = request.exclude_ports.unwrap_or_default();
                let ports = apply_port_exclusions(&port_spec, &exclude_ports)?;
                (ScanProtocol::Udp, ports, port_spec, exclude_ports)
            }
            ConsoleJobKind::CompleteScan => {
                if let Some(protocol) = request.protocol.as_deref().filter(|v| !v.trim().is_empty())
                {
                    let parsed = ScanProtocol::parse(protocol)?;
                    if parsed != ScanProtocol::Both {
                        return Err(ScanValidationError::Parameter(
                            "un scan complet utilise tcp et udp (both)".to_owned(),
                        ));
                    }
                }
                let port_spec = resolve_port_spec(request.ports.as_deref(), &profile)?;
                let exclude_ports = request.exclude_ports.unwrap_or_default();
                let ports = apply_port_exclusions(&port_spec, &exclude_ports)?;
                (ScanProtocol::Both, ports, port_spec, exclude_ports)
            }
        };

        let service_detection = request.service_detection.unwrap_or(matches!(
            kind,
            ConsoleJobKind::ServiceScan | ConsoleJobKind::OsScan | ConsoleJobKind::CompleteScan
        ));
        let os_detection = request.os_detection.unwrap_or(matches!(
            kind,
            ConsoleJobKind::OsScan | ConsoleJobKind::CompleteScan
        ));
        let resolve_dns = request.resolve_dns.unwrap_or(true);

        let mut scripts = Vec::new();
        if let Some(items) = request.scripts {
            for item in items {
                let item = item.trim();
                if item.is_empty() {
                    continue;
                }
                if item.len() > 64
                    || !item
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
                {
                    return Err(ScanValidationError::Parameter(format!(
                        "nom de script invalide: {item}"
                    )));
                }
                if !scripts.iter().any(|existing| existing == item) {
                    scripts.push(item.to_owned());
                }
            }
        }
        if scripts.len() > MAX_SCRIPTS {
            return Err(ScanValidationError::Parameter(format!(
                "trop de scripts sélectionnés (limite {MAX_SCRIPTS})"
            )));
        }
        const CATEGORIES: &[&str] = &[
            "default",
            "auth",
            "broadcast",
            "discovery",
            "safe",
            "version",
            "vuln",
            "info",
        ];
        let mut script_categories = Vec::new();
        if let Some(items) = request.script_categories {
            for item in items {
                let item = item.trim().to_ascii_lowercase();
                if item.is_empty() {
                    continue;
                }
                if !CATEGORIES.contains(&item.as_str()) {
                    return Err(ScanValidationError::Parameter(format!(
                        "catégorie de script invalide: {item} (catégories: {})",
                        CATEGORIES.join(", ")
                    )));
                }
                if !script_categories.contains(&item) {
                    script_categories.push(item);
                }
            }
        }
        let script_args = request.script_args.unwrap_or_default();
        if script_args.len() > 2_000 || script_args.chars().any(char::is_control) {
            return Err(ScanValidationError::Parameter(
                "script_args invalide (2000 caractères maximum, sans caractères de contrôle)"
                    .to_owned(),
            ));
        }
        if kind == ConsoleJobKind::NseScan && scripts.is_empty() && script_categories.is_empty() {
            script_categories.push("default".to_owned());
        }

        let source_ip = match request.source_ip.as_deref().map(str::trim) {
            Some(value) if !value.is_empty() => Some(
                value
                    .parse::<IpAddr>()
                    .map_err(|_| ScanValidationError::Parameter("source_ip invalide".to_owned()))?,
            ),
            _ => None,
        };

        Ok(Self {
            kind,
            target_spec,
            targets,
            exclude_targets,
            policy,
            profile,
            ports,
            port_spec,
            exclude_ports,
            protocol,
            timeout_ms,
            max_concurrency,
            retries,
            delay_ms,
            resolve_dns,
            service_detection,
            os_detection,
            scan_method: method,
            scripts,
            script_categories,
            script_args,
            intensity,
            source_ip,
        })
    }

    /// True when any target is outside loopback.
    pub fn touches_lan(&self) -> bool {
        self.targets.iter().any(|ip| !ip.is_loopback())
    }
}

/// Validate a scan request and return the normalized configuration.
pub fn validate_scan_request(
    request: ScanJobRequest,
) -> Result<ScanJobConfig, ScanValidationError> {
    ScanJobConfig::from_request(request)
}

fn expand_target_spec(
    spec: &str,
    allow_hostname: bool,
) -> Result<Vec<IpAddr>, ScanValidationError> {
    let cleaned = spec
        .lines()
        .map(|line| line.split('#').next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    let mut result = BTreeSet::new();
    for raw_token in cleaned.split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | ';')) {
        let token = raw_token.trim();
        if token.is_empty() {
            continue;
        }
        let expanded = expand_target_token(token, allow_hostname)?;
        for ip in expanded {
            result.insert(ip);
            if result.len() > MAX_TARGETS {
                return Err(ScanValidationError::TooManyTargets {
                    found: result.len(),
                    max: MAX_TARGETS,
                });
            }
        }
    }
    Ok(result.into_iter().collect())
}

fn expand_target_token(
    token: &str,
    allow_hostname: bool,
) -> Result<Vec<IpAddr>, ScanValidationError> {
    if token.contains('/') {
        return expand_cidr(token);
    }
    if let Ok(ip) = token.parse::<IpAddr>() {
        return Ok(vec![ip]);
    }
    if let Some(range) = token.split_once('-') {
        return expand_ipv4_range(range.0.trim(), range.1.trim());
    }
    if !allow_hostname {
        return Err(ScanValidationError::Target(format!(
            "cible d'exclusion invalide: {token}"
        )));
    }
    let valid_hostname = token.len() <= 253
        && token
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
        && token.chars().any(|ch| ch.is_ascii_alphabetic());
    if !valid_hostname {
        return Err(ScanValidationError::Target(format!(
            "cible invalide: {token}"
        )));
    }
    let resolved = (token, 0u16).to_socket_addrs().map_err(|error| {
        ScanValidationError::Target(format!("résolution DNS de {token}: {error}"))
    })?;
    let mut addresses = BTreeSet::new();
    for address in resolved {
        addresses.insert(address.ip());
    }
    if addresses.is_empty() {
        return Err(ScanValidationError::Target(format!(
            "{token} ne résout vers aucune adresse"
        )));
    }
    Ok(addresses.into_iter().collect())
}

fn expand_cidr(token: &str) -> Result<Vec<IpAddr>, ScanValidationError> {
    let network = IpNet::from_str(token)
        .map_err(|error| ScanValidationError::Target(format!("{token}: {error}")))?;
    match network {
        IpNet::V4(net) => {
            let prefix = net.prefix_len();
            if prefix < 22 {
                return Err(ScanValidationError::Target(format!(
                    "{token}: plage trop grande (maximum /22, soit {MAX_TARGETS} adresses)"
                )));
            }
            let start = u32::from(net.network());
            let end = u32::from(net.broadcast());
            let skip_edges = prefix <= 30;
            let first = if skip_edges { start + 1 } else { start };
            let last = if skip_edges {
                end.saturating_sub(1)
            } else {
                end
            };
            let mut addresses = Vec::new();
            for value in first..=last {
                addresses.push(IpAddr::V4(Ipv4Addr::from(value)));
                if addresses.len() > MAX_TARGETS {
                    return Err(ScanValidationError::TooManyTargets {
                        found: addresses.len(),
                        max: MAX_TARGETS,
                    });
                }
            }
            Ok(addresses)
        }
        IpNet::V6(net) => {
            let prefix = net.prefix_len();
            if prefix < 120 {
                return Err(ScanValidationError::Target(format!(
                    "{token}: plage IPv6 trop grande (maximum /120, soit 256 adresses)"
                )));
            }
            let start = u128::from(net.network());
            let end = u128::from(net.broadcast());
            let mut addresses = Vec::new();
            for value in start..=end {
                addresses.push(IpAddr::V6(Ipv6Addr::from(value)));
                if addresses.len() > MAX_TARGETS {
                    return Err(ScanValidationError::TooManyTargets {
                        found: addresses.len(),
                        max: MAX_TARGETS,
                    });
                }
            }
            Ok(addresses)
        }
    }
}

fn expand_ipv4_range(start_text: &str, end_text: &str) -> Result<Vec<IpAddr>, ScanValidationError> {
    let start: Ipv4Addr = start_text.parse().map_err(|_| {
        ScanValidationError::Target(format!("plage IPv4 invalide: {start_text}-{end_text}"))
    })?;
    let last_octet_range = end_text.parse::<u8>().ok();
    let (end, short_range) = if let Some(last) = last_octet_range {
        let octets = start.octets();
        (Ipv4Addr::new(octets[0], octets[1], octets[2], last), true)
    } else {
        let end: Ipv4Addr = end_text.parse().map_err(|_| {
            ScanValidationError::Target(format!("plage IPv4 invalide: {start_text}-{end_text}"))
        })?;
        (end, false)
    };
    let start_value = u32::from(start);
    let end_value = u32::from(end);
    if end_value < start_value {
        return Err(ScanValidationError::Target(format!(
            "plage IPv4 inversée: {start_text}-{end_text}"
        )));
    }
    if short_range && end_value.saturating_sub(start_value) > 255 {
        return Err(ScanValidationError::Target(format!(
            "plage IPv4 trop grande: {start_text}-{end_text}"
        )));
    }
    let count = usize::try_from(end_value - start_value).unwrap_or(usize::MAX) + 1;
    if count > MAX_TARGETS {
        return Err(ScanValidationError::TooManyTargets {
            found: count,
            max: MAX_TARGETS,
        });
    }
    let mut addresses = Vec::with_capacity(count);
    for value in start_value..=end_value {
        addresses.push(IpAddr::V4(Ipv4Addr::from(value)));
    }
    Ok(addresses)
}

/// Return true for private/benchmark ranges allowed for explicitly authorized
/// local-lab scans. Public, multicast, unspecified, and broadcast ranges are
/// never accepted.
pub fn is_private_lab_target(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            v4.is_private()
                || v4.is_link_local()
                || (octets[0] == 100 && (64..=127).contains(&octets[1]))
        }
        IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
    }
}

/// Resolve profile/port specification to a sorted port set (unbounded up to 65 535).
pub fn parse_port_spec(input: &str) -> Result<Vec<u16>, ScanValidationError> {
    let mut ports = BTreeSet::new();
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ScanValidationError::Ports(
            "la sélection de ports est vide".to_owned(),
        ));
    }
    for token in trimmed
        .split(|ch: char| ch == ',' || ch.is_whitespace())
        .map(str::trim)
    {
        if token.is_empty() {
            return Err(ScanValidationError::Ports(
                "liste de ports contenant une entrée vide".to_owned(),
            ));
        }
        match token.to_ascii_lowercase().as_str() {
            "all" | "full" => {
                ports.extend(1..=u16::MAX);
            }
            "top100" => {
                ports.extend(TOP_PORTS.iter().copied());
            }
            "quick" => {
                ports.extend(ScanProfilePorts::quick());
            }
            "standard" => {
                ports.extend(ScanProfilePorts::standard());
            }
            "service" => {
                ports.extend(ScanProfilePorts::service());
            }
            "discovery" => {
                ports.extend(ScanProfilePorts::discovery());
            }
            "udp" => {
                ports.extend(COMMON_UDP_PORTS.iter().copied());
            }
            other => {
                if let Some((start, end)) = other.split_once('-') {
                    let start = parse_port_number(start, token)?;
                    let end = parse_port_number(end, token)?;
                    if end < start {
                        return Err(ScanValidationError::Ports(format!(
                            "plage inversée: {other}"
                        )));
                    }
                    ports.extend(start..=end);
                } else {
                    ports.insert(parse_port_number(other, token)?);
                }
            }
        }
        if ports.len() > MAX_PORTS {
            return Err(ScanValidationError::Ports(format!(
                "la sélection dépasse la limite de {MAX_PORTS} ports"
            )));
        }
    }
    if ports.is_empty() {
        return Err(ScanValidationError::Ports(
            "la sélection de ports est vide".to_owned(),
        ));
    }
    Ok(ports.into_iter().collect())
}

fn parse_port_number(value: &str, token: &str) -> Result<u16, ScanValidationError> {
    let port = value
        .parse::<u16>()
        .map_err(|_| ScanValidationError::Ports(format!("port invalide: {token}")))?;
    if port == 0 {
        return Err(ScanValidationError::Ports(
            "le port 0 n'est pas valide".to_owned(),
        ));
    }
    Ok(port)
}

struct ScanProfilePorts;

impl ScanProfilePorts {
    fn quick() -> Vec<u16> {
        vec![22, 80, 443, 3000, 5000, 8000, 8080, 8443]
    }

    fn standard() -> Vec<u16> {
        vec![
            21, 22, 23, 25, 53, 80, 110, 139, 143, 443, 445, 3306, 3389, 5432, 5900, 6379, 8000,
            8080, 8443, 9000,
        ]
    }

    fn service() -> Vec<u16> {
        vec![
            21, 22, 23, 25, 53, 80, 110, 111, 135, 139, 143, 443, 445, 993, 995, 1433, 1521, 2049,
            2375, 3306, 3389, 5432, 5900, 6379, 8000, 8080, 8443, 9000, 9200, 11211, 27017,
        ]
    }

    fn discovery() -> Vec<u16> {
        vec![22, 80, 443, 445, 3389, 8080]
    }

    fn by_profile(profile: &str) -> Result<Vec<u16>, ScanValidationError> {
        match profile {
            "quick" => Ok(Self::quick()),
            "standard" => Ok(Self::standard()),
            "top100" => Ok(TOP_PORTS.to_vec()),
            "full" => Ok((1..=u16::MAX).collect()),
            "service" => Ok(Self::service()),
            "discovery" => Ok(Self::discovery()),
            "custom" => Err(ScanValidationError::Ports(
                "le profil personnalisé nécessite une sélection de ports explicite".to_owned(),
            )),
            other => Err(ScanValidationError::Profile(other.to_owned())),
        }
    }
}

fn resolve_port_spec(explicit: Option<&str>, profile: &str) -> Result<String, ScanValidationError> {
    let explicit = explicit.map(str::trim).filter(|value| !value.is_empty());
    if let Some(value) = explicit {
        // Validate eagerly for a clear error before exclusions.
        parse_port_spec(value)?;
        return Ok(value.to_owned());
    }
    let ports = ScanProfilePorts::by_profile(profile)?;
    if ports == ScanProfilePorts::quick() {
        Ok("quick".to_owned())
    } else if ports == ScanProfilePorts::standard() {
        Ok("standard".to_owned())
    } else if ports == ScanProfilePorts::service() {
        Ok("service".to_owned())
    } else if ports == ScanProfilePorts::discovery() {
        Ok("discovery".to_owned())
    } else if profile == "top100" {
        Ok("top100".to_owned())
    } else if profile == "full" {
        Ok("all".to_owned())
    } else {
        Ok(profile.to_owned())
    }
}

fn apply_port_exclusions(
    port_spec: &str,
    exclude_spec: &str,
) -> Result<Vec<u16>, ScanValidationError> {
    let mut ports: BTreeSet<u16> = parse_port_spec(port_spec)?.into_iter().collect();
    if !exclude_spec.trim().is_empty() {
        let excluded = parse_port_spec(exclude_spec)?;
        for port in excluded {
            ports.remove(&port);
        }
    }
    if ports.is_empty() {
        return Err(ScanValidationError::Ports(
            "la sélection de ports est vide après exclusion".to_owned(),
        ));
    }
    Ok(ports.into_iter().collect())
}

/// Compatibility helper for legacy single-target requests.
pub fn legacy_scan_request(
    target: Option<String>,
    profile: Option<String>,
    ports: Option<String>,
    timeout_ms: Option<u64>,
    max_concurrency: Option<usize>,
) -> ScanJobRequest {
    ScanJobRequest {
        kind: Some("tcp_scan".to_owned()),
        targets: target,
        profile,
        ports,
        timeout_ms,
        max_concurrency,
        ..ScanJobRequest::default()
    }
}

/// Observation state for a port in structured scan results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservedPortState {
    Open,
    Closed,
    Filtered,
    TimedOut,
    OpenOrFiltered,
    Unknown,
}

impl ObservedPortState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Filtered => "filtered",
            Self::TimedOut => "timed_out",
            Self::OpenOrFiltered => "open_or_filtered",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_legacy(status: PortStatus) -> Self {
        match status {
            PortStatus::Open => Self::Open,
            PortStatus::Closed => Self::Closed,
            PortStatus::TimedOut => Self::TimedOut,
            PortStatus::Unknown => Self::Unknown,
        }
    }

    pub fn to_legacy(self) -> PortStatus {
        match self {
            Self::Open | Self::OpenOrFiltered => PortStatus::Open,
            Self::Closed => PortStatus::Closed,
            Self::TimedOut | Self::Filtered => PortStatus::TimedOut,
            Self::Unknown => PortStatus::Unknown,
        }
    }
}

/// One port observation in a structured result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortObservation {
    pub port: u16,
    pub protocol: String,
    pub state: ObservedPortState,
    pub reason: Option<String>,
    pub elapsed_ms: u64,
}

/// Service/version observation on one port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceObservation {
    pub port: u16,
    pub protocol: String,
    pub name: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
    pub extra_info: Option<String>,
    pub confidence: u8,
    pub method: String,
    pub banner: Option<String>,
}

/// Passive/estimated OS observation for one host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsObservation {
    pub family: Option<String>,
    pub generation: Option<String>,
    pub device_type: Option<String>,
    pub accuracy: u8,
    pub method: String,
    pub notes: Option<String>,
}

/// Result of one controlled NSE-style script execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptObservation {
    pub id: String,
    pub port: Option<u16>,
    pub categories: Vec<String>,
    pub output: String,
    pub error: Option<String>,
    pub elapsed_ms: u64,
}

/// Structured result for one scanned host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostScan {
    pub ip: IpAddr,
    pub hostname: Option<String>,
    pub mac: Option<String>,
    pub availability: HostAvailability,
    pub tcp_ports: Vec<PortObservation>,
    pub udp_ports: Vec<PortObservation>,
    pub services: Vec<ServiceObservation>,
    pub os: Option<OsObservation>,
    pub scripts: Vec<ScriptObservation>,
    pub errors: Vec<String>,
}

impl HostScan {
    pub fn new(ip: IpAddr) -> Self {
        Self {
            ip,
            hostname: None,
            mac: None,
            availability: HostAvailability::NotObserved,
            tcp_ports: Vec::new(),
            udp_ports: Vec::new(),
            services: Vec::new(),
            os: None,
            scripts: Vec::new(),
            errors: Vec::new(),
        }
    }

    pub fn open_port_count(&self) -> usize {
        self.tcp_ports
            .iter()
            .chain(self.udp_ports.iter())
            .filter(|port| {
                matches!(
                    port.state,
                    ObservedPortState::Open | ObservedPortState::OpenOrFiltered
                )
            })
            .count()
    }

    pub fn is_active(&self) -> bool {
        self.availability == HostAvailability::Available || self.open_port_count() > 0
    }
}

/// Final state persisted for a completed scan job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum ScanOutcomeState {
    #[default]
    Completed,
    Partial,
    Failed,
    Cancelled,
}

impl ScanOutcomeState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "Completed",
            Self::Partial => "Partial",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }
}

/// Full structured result of a console scan job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanOutcome {
    pub scan_id: Uuid,
    pub job_id: Option<Uuid>,
    pub kind: ConsoleJobKind,
    pub state: ScanOutcomeState,
    pub cancelled: bool,
    pub target_spec: String,
    pub targets: Vec<IpAddr>,
    pub policy: TargetPolicy,
    pub config: ScanJobConfig,
    pub started_at_unix_ms: u64,
    pub finished_at_unix_ms: u64,
    pub elapsed_ms: u64,
    pub hosts: Vec<HostScan>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

impl ScanOutcome {
    pub fn host_count(&self) -> usize {
        self.hosts.len()
    }

    pub fn active_host_count(&self) -> usize {
        self.hosts.iter().filter(|host| host.is_active()).count()
    }

    pub fn observed_port_count(&self) -> usize {
        self.hosts
            .iter()
            .map(|host| host.tcp_ports.len() + host.udp_ports.len())
            .sum()
    }

    pub fn open_port_count(&self) -> usize {
        self.hosts.iter().map(HostScan::open_port_count).sum()
    }

    pub fn service_count(&self) -> usize {
        self.hosts.iter().map(|host| host.services.len()).sum()
    }

    /// Unique sorted open port numbers across all hosts (for legacy summaries).
    pub fn open_ports_summary(&self) -> Vec<u16> {
        let mut ports = BTreeSet::new();
        for host in &self.hosts {
            for port in host.tcp_ports.iter().chain(host.udp_ports.iter()) {
                if matches!(
                    port.state,
                    ObservedPortState::Open | ObservedPortState::OpenOrFiltered
                ) {
                    ports.insert(port.port);
                }
            }
        }
        ports.into_iter().collect()
    }
}

/// One changed port between two scans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortChange {
    pub port: u16,
    pub protocol: String,
    pub from_state: ObservedPortState,
    pub to_state: ObservedPortState,
    pub from_service: Option<String>,
    pub to_service: Option<String>,
}

/// One changed service between two scans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceChange {
    pub port: u16,
    pub protocol: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// Per-host differences between two scans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostDiff {
    pub host: String,
    pub ports_added: Vec<PortObservation>,
    pub ports_removed: Vec<PortObservation>,
    pub ports_changed: Vec<PortChange>,
    pub services_changed: Vec<ServiceChange>,
}

/// Aggregate counters for a comparison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ComparisonSummary {
    pub hosts_added: usize,
    pub hosts_removed: usize,
    pub hosts_changed: usize,
    pub ports_added: usize,
    pub ports_removed: usize,
    pub ports_changed: usize,
    pub services_changed: usize,
}

/// Comparison between two scan outcomes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanComparison {
    pub left_id: Uuid,
    pub right_id: Uuid,
    pub left_kind: ConsoleJobKind,
    pub right_kind: ConsoleJobKind,
    pub left_finished_at_unix_ms: u64,
    pub right_finished_at_unix_ms: u64,
    pub hosts_added: Vec<String>,
    pub hosts_removed: Vec<String>,
    pub hosts: Vec<HostDiff>,
    pub summary: ComparisonSummary,
}

impl ScanComparison {
    /// Compare two structured outcomes host by host and port by port.
    pub fn between(left: &ScanOutcome, right: &ScanOutcome) -> Self {
        let left_hosts: BTreeMap<IpAddr, &HostScan> =
            left.hosts.iter().map(|host| (host.ip, host)).collect();
        let right_hosts: BTreeMap<IpAddr, &HostScan> =
            right.hosts.iter().map(|host| (host.ip, host)).collect();

        let mut hosts_added = Vec::new();
        let mut hosts_removed = Vec::new();
        let mut host_diffs = Vec::new();
        let mut ports_added_total = 0;
        let mut ports_removed_total = 0;
        let mut ports_changed_total = 0;
        let mut services_changed_total = 0;

        for (ip, right_host) in &right_hosts {
            if !left_hosts.contains_key(ip) && right_host.is_active() {
                hosts_added.push(ip.to_string());
            }
        }
        for (ip, left_host) in &left_hosts {
            if !right_hosts.contains_key(ip) && left_host.is_active() {
                hosts_removed.push(ip.to_string());
            }
        }

        let all_hosts: BTreeSet<IpAddr> = left_hosts
            .keys()
            .chain(right_hosts.keys())
            .copied()
            .collect();
        for ip in all_hosts {
            let left_host = left_hosts.get(&ip).copied();
            let right_host = right_hosts.get(&ip).copied();
            let diff = compare_hosts(ip, left_host, right_host);
            if !diff.ports_added.is_empty()
                || !diff.ports_removed.is_empty()
                || !diff.ports_changed.is_empty()
                || !diff.services_changed.is_empty()
            {
                ports_added_total += diff.ports_added.len();
                ports_removed_total += diff.ports_removed.len();
                ports_changed_total += diff.ports_changed.len();
                services_changed_total += diff.services_changed.len();
                host_diffs.push(diff);
            }
        }
        hosts_added.sort();
        hosts_removed.sort();
        let summary = ComparisonSummary {
            hosts_added: hosts_added.len(),
            hosts_removed: hosts_removed.len(),
            hosts_changed: host_diffs.len(),
            ports_added: ports_added_total,
            ports_removed: ports_removed_total,
            ports_changed: ports_changed_total,
            services_changed: services_changed_total,
        };
        Self {
            left_id: left.scan_id,
            right_id: right.scan_id,
            left_kind: left.kind,
            right_kind: right.kind,
            left_finished_at_unix_ms: left.finished_at_unix_ms,
            right_finished_at_unix_ms: right.finished_at_unix_ms,
            hosts_added,
            hosts_removed,
            hosts: host_diffs,
            summary,
        }
    }
}

fn compare_hosts(ip: IpAddr, left: Option<&HostScan>, right: Option<&HostScan>) -> HostDiff {
    let left_ports = collect_ports(left);
    let right_ports = collect_ports(right);
    let left_services = collect_services(left);
    let right_services = collect_services(right);

    let mut ports_added = Vec::new();
    let mut ports_removed = Vec::new();
    let mut ports_changed = Vec::new();
    let mut services_changed = Vec::new();

    for (key, right_port) in &right_ports {
        match left_ports.get(key) {
            None => {
                if matches!(
                    right_port.state,
                    ObservedPortState::Open | ObservedPortState::OpenOrFiltered
                ) {
                    ports_added.push((*right_port).clone());
                }
            }
            Some(left_port) => {
                if left_port.state != right_port.state {
                    ports_changed.push(PortChange {
                        port: right_port.port,
                        protocol: right_port.protocol.clone(),
                        from_state: left_port.state,
                        to_state: right_port.state,
                        from_service: left_services.get(key).cloned(),
                        to_service: right_services.get(key).cloned(),
                    });
                }
            }
        }
    }
    for (key, left_port) in &left_ports {
        if !right_ports.contains_key(key)
            && matches!(
                left_port.state,
                ObservedPortState::Open | ObservedPortState::OpenOrFiltered
            )
        {
            ports_removed.push((*left_port).clone());
        }
    }
    let service_keys: BTreeSet<(String, u16)> = left_services
        .keys()
        .chain(right_services.keys())
        .cloned()
        .collect();
    for key in service_keys {
        let from = left_services.get(&key).cloned();
        let to = right_services.get(&key).cloned();
        if from != to {
            services_changed.push(ServiceChange {
                port: key.1,
                protocol: key.0,
                from,
                to,
            });
        }
    }
    HostDiff {
        host: ip.to_string(),
        ports_added,
        ports_removed,
        ports_changed,
        services_changed,
    }
}

type PortKey = (String, u16);

fn collect_ports(host: Option<&HostScan>) -> BTreeMap<PortKey, &PortObservation> {
    let mut map = BTreeMap::new();
    if let Some(host) = host {
        for port in host.tcp_ports.iter().chain(host.udp_ports.iter()) {
            map.insert((port.protocol.clone(), port.port), port);
        }
    }
    map
}

fn collect_services(host: Option<&HostScan>) -> BTreeMap<PortKey, String> {
    let mut map = BTreeMap::new();
    if let Some(host) = host {
        for service in &host.services {
            let label = match (&service.name, &service.product, &service.version) {
                (name, Some(product), Some(version)) => format!(
                    "{} {product} {version}",
                    name.as_deref().unwrap_or("inconnu")
                ),
                (name, Some(product), None) => {
                    format!("{} {product}", name.as_deref().unwrap_or("inconnu"))
                }
                (Some(name), None, Some(version)) => format!("{name} {version}"),
                (Some(name), None, None) => name.clone(),
                (None, None, Some(version)) => format!("version {version}"),
                (None, None, None) => "service détecté".to_owned(),
            };
            map.insert((service.protocol.clone(), service.port), label);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(targets: &str, kind: &str) -> ScanJobRequest {
        ScanJobRequest {
            kind: Some(kind.to_owned()),
            targets: Some(targets.to_owned()),
            ..ScanJobRequest::default()
        }
    }

    #[test]
    fn top_ports_contains_one_hundred_unique_ports() {
        let unique: BTreeSet<u16> = TOP_PORTS.iter().copied().collect();
        assert_eq!(TOP_PORTS.len(), 100);
        assert_eq!(unique.len(), 100);
        assert!(TOP_PORTS.iter().all(|port| *port > 0));
    }

    #[test]
    fn validates_loopback_and_private_lab_targets() {
        let config = validate_scan_request(request("127.0.0.1", "tcp_scan")).unwrap();
        assert_eq!(config.policy, TargetPolicy::LoopbackOnly);
        assert_eq!(config.targets, vec![IpAddr::from([127, 0, 0, 1])]);

        let mut req = request("192.168.1.10", "tcp_scan");
        assert!(matches!(
            validate_scan_request(req.clone()),
            Err(ScanValidationError::AuthorizationRequired(_))
        ));
        req.allow_lan = true;
        req.confirm_authorized = true;
        let config = validate_scan_request(req).unwrap();
        assert_eq!(config.policy, TargetPolicy::AuthorizedPrivateLab);

        let mut public = request("8.8.8.8", "tcp_scan");
        public.allow_lan = true;
        public.confirm_authorized = true;
        assert!(matches!(
            validate_scan_request(public),
            Err(ScanValidationError::PublicTarget(_))
        ));
    }

    #[test]
    fn expands_ranges_cidr_and_exclusions_with_bounds() {
        let mut req = request("192.168.1.1-3,192.168.1.0/30", "tcp_scan");
        req.exclude_targets = Some("192.168.1.3".to_owned());
        req.allow_lan = true;
        req.confirm_authorized = true;
        req.ports = Some("80,443".to_owned());
        let config = validate_scan_request(req).unwrap();
        let values: Vec<String> = config.targets.iter().map(ToString::to_string).collect();
        assert_eq!(values, vec!["192.168.1.1", "192.168.1.2"]);

        assert!(matches!(
            validate_scan_request(request("10.0.0.0/8", "tcp_scan")),
            Err(ScanValidationError::Target(_))
        ));
    }

    #[test]
    fn resolves_hostname_localhost() {
        let config = validate_scan_request(request("localhost", "tcp_scan")).unwrap();
        assert!(config.targets.iter().any(IpAddr::is_loopback));
    }

    #[test]
    fn parses_ports_profiles_and_exclusions() {
        assert_eq!(
            parse_port_spec("80,22,80-82").unwrap(),
            vec![22, 80, 81, 82]
        );
        assert_eq!(parse_port_spec("top100").unwrap().len(), 100);
        assert_eq!(parse_port_spec("all").unwrap().len(), 65_535);
        assert!(parse_port_spec("0").is_err());
        assert!(parse_port_spec("90-80").is_err());

        let mut req = request("127.0.0.1", "tcp_scan");
        req.ports = Some("80,443,8080".to_owned());
        req.exclude_ports = Some("443".to_owned());
        let config = validate_scan_request(req).unwrap();
        assert_eq!(config.ports, vec![80, 8080]);

        let req = request("127.0.0.1", "tcp_scan");
        let config = validate_scan_request(req).unwrap();
        assert_eq!(
            config.ports,
            vec![22, 80, 443, 3000, 5000, 8000, 8080, 8443]
        );
    }

    #[test]
    fn raw_scan_methods_are_rejected_explicitly() {
        let mut req = request("127.0.0.1", "tcp_scan");
        req.scan_method = Some("syn".to_owned());
        let error = validate_scan_request(req).unwrap_err();
        assert!(matches!(error, ScanValidationError::UnsupportedMethod(_)));
        assert!(error.to_string().contains("connect"));
    }

    #[test]
    fn builds_kind_specific_configs() {
        let discovery = validate_scan_request(request("127.0.0.1", "host_discovery")).unwrap();
        assert!(discovery.ports.is_empty());
        assert_eq!(discovery.protocol, ScanProtocol::Tcp);

        let udp = validate_scan_request(request("127.0.0.1", "udp_scan")).unwrap();
        assert_eq!(udp.protocol, ScanProtocol::Udp);

        let complete = validate_scan_request(request("127.0.0.1", "complete_scan")).unwrap();
        assert_eq!(complete.protocol, ScanProtocol::Both);
        assert!(complete.service_detection);
        assert!(complete.os_detection);

        let mut nse = request("127.0.0.1", "nse_scan");
        nse.scripts = Some(vec!["ro0t-http-title".to_owned()]);
        let nse = validate_scan_request(nse).unwrap();
        assert_eq!(nse.scripts, vec!["ro0t-http-title"]);

        let nse_default = validate_scan_request(request("127.0.0.1", "nse_scan")).unwrap();
        assert_eq!(nse_default.script_categories, vec!["default"]);
    }

    #[test]
    fn rejects_invalid_parameters() {
        let mut req = request("127.0.0.1", "tcp_scan");
        req.timeout_ms = Some(0);
        assert!(validate_scan_request(req).is_err());

        let mut req = request("127.0.0.1", "tcp_scan");
        req.max_concurrency = Some(1000);
        assert!(validate_scan_request(req).is_err());

        let mut req = request("127.0.0.1", "tcp_scan");
        req.scripts = Some(vec!["../evil".to_owned()]);
        assert!(validate_scan_request(req).is_err());

        let mut req = request("127.0.0.1", "tcp_scan");
        req.profile = Some("unknown".to_owned());
        assert!(validate_scan_request(req).is_err());
    }

    #[test]
    fn builds_comparison_with_added_removed_and_changed_ports() {
        let config = validate_scan_request(request("127.0.0.1", "service_scan")).unwrap();
        let mut left = ScanOutcome {
            scan_id: Uuid::new_v4(),
            job_id: None,
            kind: ConsoleJobKind::ServiceScan,
            state: ScanOutcomeState::Completed,
            cancelled: false,
            target_spec: "127.0.0.1".to_owned(),
            targets: vec![IpAddr::from([127, 0, 0, 1])],
            policy: TargetPolicy::LoopbackOnly,
            config: config.clone(),
            started_at_unix_ms: 1,
            finished_at_unix_ms: 2,
            elapsed_ms: 1,
            hosts: Vec::new(),
            warnings: Vec::new(),
            errors: Vec::new(),
        };
        let mut left_host = HostScan::new(IpAddr::from([127, 0, 0, 1]));
        left_host.tcp_ports = vec![
            PortObservation {
                port: 22,
                protocol: "tcp".to_owned(),
                state: ObservedPortState::Open,
                reason: None,
                elapsed_ms: 1,
            },
            PortObservation {
                port: 80,
                protocol: "tcp".to_owned(),
                state: ObservedPortState::Closed,
                reason: None,
                elapsed_ms: 1,
            },
        ];
        left_host.services.push(ServiceObservation {
            port: 22,
            protocol: "tcp".to_owned(),
            name: Some("ssh".to_owned()),
            product: Some("OpenSSH".to_owned()),
            version: Some("9.0".to_owned()),
            extra_info: None,
            confidence: 80,
            method: "banner".to_owned(),
            banner: None,
        });
        left.hosts = vec![left_host];

        let mut right = left.clone();
        right.scan_id = Uuid::new_v4();
        let mut right_host = HostScan::new(IpAddr::from([127, 0, 0, 1]));
        right_host.tcp_ports = vec![
            PortObservation {
                port: 22,
                protocol: "tcp".to_owned(),
                state: ObservedPortState::Open,
                reason: None,
                elapsed_ms: 1,
            },
            PortObservation {
                port: 80,
                protocol: "tcp".to_owned(),
                state: ObservedPortState::Open,
                reason: None,
                elapsed_ms: 1,
            },
            PortObservation {
                port: 443,
                protocol: "tcp".to_owned(),
                state: ObservedPortState::Open,
                reason: None,
                elapsed_ms: 1,
            },
        ];
        right_host.services.push(ServiceObservation {
            port: 22,
            protocol: "tcp".to_owned(),
            name: Some("ssh".to_owned()),
            product: Some("OpenSSH".to_owned()),
            version: Some("9.6".to_owned()),
            extra_info: None,
            confidence: 80,
            method: "banner".to_owned(),
            banner: None,
        });
        right.hosts = vec![right_host];

        let comparison = ScanComparison::between(&left, &right);
        assert_eq!(comparison.summary.ports_added, 1);
        assert_eq!(comparison.summary.ports_changed, 1);
        assert_eq!(comparison.summary.services_changed, 1);
        assert_eq!(comparison.hosts.len(), 1);
    }
}

//! Shared serializable models and validation for application plans.

pub mod console;

pub use console::{
    HostScan, ScanJobConfig, ScanJobRequest, ScanOutcome, ScanValidationError,
    validate_scan_request,
};

use ipnet::IpNet;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fmt, net::IpAddr, str::FromStr};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// States in a scan session's lifecycle.
pub enum ScanLifecycle {
    Created,
    Validating,
    AwaitingConfirmation,
    Queued,
    Running,
    ProcessingResults,
    Persisting,
    Completed,
    Partial,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Normalized observation about a host.
pub struct HostResult {
    /// Host IP address.
    pub ip: IpAddr,
    /// Resolved hostname, if known.
    pub hostname: Option<String>,
    /// Link-layer address, if available.
    pub mac: Option<String>,
    /// Availability classification based on observations.
    pub availability: HostAvailability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Classification of host availability based on observations.
pub enum HostAvailability {
    Available,
    Uncertain,
    NotObserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Mechanism that produced a host observation.
pub enum DiscoveryMethod {
    InterfaceEnumeration,
    TcpConnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Classification of one TCP port observation.
pub enum PortStatus {
    Open,
    Closed,
    TimedOut,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Normalized TCP port observation.
pub struct PortResult {
    /// Address that was tested.
    pub target: IpAddr,
    /// TCP destination port.
    pub port: u16,
    /// Interpretation of the connection outcome.
    pub status: PortStatus,
    /// Time spent on this connection attempt.
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Classification of one UDP port observation.
pub enum UdpStatus {
    /// A UDP response datagram was received from the target port.
    Open,
    /// No definitive response or ICMP port unreachable was observed.
    OpenOrFiltered,
    /// An ICMP port-unreachable (connection refused/reset) was received.
    Closed,
    /// The probe timed out before receiving a response or ICMP error.
    TimedOut,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Normalized UDP port observation.
pub struct UdpResult {
    /// Address that was tested.
    pub target: IpAddr,
    /// UDP destination port.
    pub port: u16,
    /// Interpretation of the probe outcome.
    pub status: UdpStatus,
    /// Time spent on this probe attempt.
    pub elapsed_ms: u64,
}

/// Detected service on one TCP port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceDetection {
    /// Host IP address.
    pub target: IpAddr,
    /// TCP port where the service was detected.
    pub port: u16,
    /// Observed service name (best-effort).
    pub service: Option<String>,
    /// Observed product, if any.
    pub product: Option<String>,
    /// Observed version, if any.
    pub version: Option<String>,
    /// Confidence in the detection (0-100).
    pub confidence: u8,
}

/// OS fingerprinting result for one host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsFingerprint {
    /// Target host IP address.
    pub target: IpAddr,
    /// Best-guess operating system family.
    pub os_family: Option<String>,
    /// Best-guess OS generation/version hint.
    pub os_generation: Option<String>,
    /// Confidence in the fingerprint (0-100).
    pub confidence: u8,
}

/// Severity of one vulnerability finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VulnStatus {
    None,
    Info,
    Low,
    Medium,
    High,
    Critical,
}

/// One vulnerability finding produced by defensive assessment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VulnFinding {
    /// Host IP address where the finding applies.
    pub target: IpAddr,
    /// Port where the finding applies, if port-specific.
    pub port: Option<u16>,
    /// Finding identifier.
    pub id: String,
    /// Human-readable title.
    pub title: String,
    /// Severity of the finding.
    pub severity: VulnStatus,
    /// Short description.
    pub description: String,
    /// Recommended remediation, if any.
    pub remediation: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// User-facing port-selection preset.
pub enum ScanProfile {
    Quick,
    Standard,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// A bounded scan plan for one IP target.
pub struct ScanPlan {
    /// Identifier shared by the session, events, and results.
    pub scan_id: Uuid,
    /// Target IP. The active engine enforces its loopback-only policy.
    pub target: IpAddr,
    /// Explicit TCP ports selected for the scan.
    pub ports: Vec<u16>,
    /// Connection timeout in milliseconds.
    pub timeout_ms: u64,
    /// Maximum number of concurrent connections.
    pub max_concurrency: usize,
    /// Preset associated with this plan.
    pub profile: ScanProfile,
}

impl ScanProfile {
    /// Return the built-in ports for this profile; Custom has no default ports.
    pub fn ports(self) -> Vec<u16> {
        match self {
            Self::Quick => vec![22, 80, 443, 3000, 5000, 8000, 8080, 8443],
            Self::Standard => vec![
                21, 22, 23, 25, 53, 80, 110, 139, 143, 443, 445, 3306, 3389, 5432, 5900, 6379,
                8000, 8080, 8443, 9000,
            ],
            Self::Custom => Vec::new(),
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
/// An invalid user-provided port selection.
pub enum PortSelectionError {
    /// The selection is empty or contains an empty entry.
    #[error("la sélection de ports est vide")]
    Empty,
    /// A port or range is malformed.
    #[error("port invalide: {0}")]
    Invalid(String),
    /// Port zero is not a valid service port.
    #[error("le port 0 n'est pas valide")]
    Zero,
    /// The requested selection exceeds the configured bound.
    #[error("la sélection dépasse la limite de {MAX_SELECTED_PORTS} ports")]
    TooMany,
}

/// Maximum number of distinct ports accepted from CLI input.
pub const MAX_SELECTED_PORTS: usize = 1024;

/// Parse comma-separated ports and ranges, sort them, and remove duplicates.
pub fn parse_ports(input: &str) -> Result<Vec<u16>, PortSelectionError> {
    let mut ports = BTreeSet::new();

    for token in input.split(',').map(str::trim) {
        if token.is_empty() {
            return Err(PortSelectionError::Empty);
        }

        let (start, end) = match token.split_once('-') {
            Some((start, end)) => {
                let start = parse_port(start, token)?;
                let end = parse_port(end, token)?;
                if end < start {
                    return Err(PortSelectionError::Invalid(token.to_owned()));
                }
                (start, end)
            }
            None => {
                let port = parse_port(token, token)?;
                (port, port)
            }
        };

        if usize::from(end) - usize::from(start) + 1 > MAX_SELECTED_PORTS {
            return Err(PortSelectionError::TooMany);
        }
        for port in start..=end {
            ports.insert(port);
            if ports.len() > MAX_SELECTED_PORTS {
                return Err(PortSelectionError::TooMany);
            }
        }
    }

    if ports.is_empty() {
        return Err(PortSelectionError::Empty);
    }

    Ok(ports.into_iter().collect())
}

fn parse_port(value: &str, token: &str) -> Result<u16, PortSelectionError> {
    let port = value
        .parse::<u16>()
        .map_err(|_| PortSelectionError::Invalid(token.to_owned()))?;
    if port == 0 {
        return Err(PortSelectionError::Zero);
    }
    Ok(port)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Typed events emitted by scan execution.
pub enum ScanEventKind {
    LifecycleChanged {
        state: ScanLifecycle,
    },
    ScanStarted {
        total_ports: usize,
    },
    PortAnalyzed {
        result: PortResult,
        completed: usize,
        total: usize,
    },
    ScanCompleted {
        completed_ports: usize,
    },
    ScanCancelled {
        completed_ports: usize,
    },
    /// Coarse-grained progress reported by multi-host / multi-stage jobs.
    Progress {
        completed: usize,
        total: usize,
        message: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
/// Timestamped event emitted by the core or a network engine.
pub struct ScanEvent {
    /// Stable scan identifier.
    pub scan_id: Uuid,
    /// Unix timestamp in milliseconds.
    pub occurred_at_unix_ms: u128,
    /// Typed event details.
    pub kind: ScanEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Parsed IP/CIDR targets. Engines apply stricter active-scan scope rules.
pub struct TargetScope {
    /// Explicit networks selected by the user; parsing does not expand ranges.
    pub networks: Vec<IpNet>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
/// An invalid target or empty scope.
pub enum TargetValidationError {
    /// No target was provided.
    #[error("la portée ne contient aucune cible")]
    Empty,
    /// A target could not be parsed.
    #[error("cible invalide: {0}")]
    Invalid(String),
}

impl TargetScope {
    /// Parse comma-separated IP addresses or CIDR networks without expansion.
    pub fn parse(input: &str) -> Result<Self, TargetValidationError> {
        let input = input.trim();
        if input.is_empty() {
            return Err(TargetValidationError::Empty);
        }

        let mut networks = Vec::new();
        for item in input.split(',').map(str::trim) {
            if item.is_empty() {
                return Err(TargetValidationError::Empty);
            }
            let network = if item.contains('/') {
                IpNet::from_str(item)
                    .map_err(|error| TargetValidationError::Invalid(format!("{item}: {error}")))?
            } else {
                let ip = item
                    .parse::<IpAddr>()
                    .map_err(|error| TargetValidationError::Invalid(format!("{item}: {error}")))?;
                IpNet::from(ip)
            };
            networks.push(network);
        }

        if networks.is_empty() {
            Err(TargetValidationError::Empty)
        } else {
            Ok(Self { networks })
        }
    }
}

impl fmt::Display for TargetScope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let values = self
            .networks
            .iter()
            .map(IpNet::to_string)
            .collect::<Vec<_>>();
        write!(formatter, "{}", values.join(", "))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// In-memory session associated with a scan plan.
pub struct ScanSession {
    /// Stable scan identifier.
    pub id: Uuid,
    /// Current lifecycle state.
    pub state: ScanLifecycle,
    /// Normalized textual target scope.
    pub scope: String,
}

impl ScanSession {
    /// Create a new session in the Created state.
    pub fn new(scope: TargetScope) -> Self {
        Self {
            id: Uuid::new_v4(),
            state: ScanLifecycle::Created,
            scope: scope.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_ipv4_target() {
        assert_eq!(
            TargetScope::parse("127.0.0.1").unwrap().to_string(),
            "127.0.0.1/32"
        );
    }

    #[test]
    fn parses_ipv4_cidr_and_ipv6() {
        let scope = TargetScope::parse("192.168.1.0/30,::1").unwrap();
        assert_eq!(scope.networks.len(), 2);
    }

    #[test]
    fn rejects_empty_scope() {
        assert_eq!(TargetScope::parse(" "), Err(TargetValidationError::Empty));
    }

    #[test]
    fn parses_and_deduplicates_port_ranges() {
        assert_eq!(parse_ports("80,22,80-82").unwrap(), vec![22, 80, 81, 82]);
    }

    #[test]
    fn rejects_invalid_and_oversized_port_selection() {
        assert_eq!(parse_ports("0"), Err(PortSelectionError::Zero));
        assert_eq!(parse_ports("1-65535"), Err(PortSelectionError::TooMany));
        assert!(parse_ports("80,,443").is_err());
    }

    #[test]
    fn hosts_are_observed_with_availability() {
        let host = HostResult {
            ip: "127.0.0.1".parse().unwrap(),
            hostname: Some("localhost".to_owned()),
            mac: None,
            availability: HostAvailability::Available,
        };
        assert!(host.ip.is_loopback());
        assert_eq!(host.hostname.as_deref(), Some("localhost"));
        assert_eq!(host.availability, HostAvailability::Available);
    }

    #[test]
    fn discovery_methods_classify_observation_source() {
        let interface_method = DiscoveryMethod::InterfaceEnumeration;
        let tcp_method = DiscoveryMethod::TcpConnect;
        assert_ne!(interface_method, tcp_method);
    }

    #[test]
    fn vuln_statuses_are_distinct() {
        assert_ne!(VulnStatus::None, VulnStatus::Info);
        assert_ne!(VulnStatus::Info, VulnStatus::Low);
        assert_ne!(VulnStatus::Low, VulnStatus::Medium);
        assert_ne!(VulnStatus::Medium, VulnStatus::High);
        assert_ne!(VulnStatus::High, VulnStatus::Critical);
    }
}

use ipnet::IpNet;
use serde::{Deserialize, Serialize};
use std::{fmt, net::IpAddr, str::FromStr};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
pub struct HostResult {
    pub ip: IpAddr,
    pub hostname: Option<String>,
    pub mac: Option<String>,
    pub availability: HostAvailability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostAvailability {
    Available,
    Uncertain,
    NotObserved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetScope {
    pub networks: Vec<IpNet>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TargetValidationError {
    #[error("la portée ne contient aucune cible")]
    Empty,
    #[error("cible invalide: {0}")]
    Invalid(String),
}

impl TargetScope {
    pub fn parse(input: &str) -> Result<Self, TargetValidationError> {
        let input = input.trim();
        if input.is_empty() {
            return Err(TargetValidationError::Empty);
        }

        let mut networks = Vec::new();
        for item in input
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
        {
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
pub struct ScanSession {
    pub id: Uuid,
    pub state: ScanLifecycle,
    pub scope: String,
}

impl ScanSession {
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
}

//! Platform detection and observed network-interface information.

use ipnet::IpNet;
use network_interface::{NetworkInterface as SystemInterface, NetworkInterfaceConfig};
use serde::{Deserialize, Serialize};
use std::{fmt, net::IpAddr};

/// Operating system detected at compile time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlatformKind {
    /// Linux.
    Linux,
    /// Microsoft Windows.
    Windows,
    /// Apple macOS.
    MacOS,
    /// Any target not explicitly supported by this application.
    Unsupported,
}

/// Runtime status for an individual system capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CapabilityStatus {
    /// The application has a real implementation for this capability.
    Implemented,
    /// The platform is known to support the operation, but it was not probed.
    Supported,
    /// The capability was exercised successfully in this process.
    Available,
    /// The capability is implemented but this environment could not provide it.
    Unavailable,
    /// The operation requires elevated privileges.
    RequiresPrivilege,
    /// A system component required by the operation is missing.
    RequiresDependency,
    /// The platform does not support the operation.
    Unsupported,
    /// The application does not implement the operation.
    NotImplemented,
}

/// A checked or explicitly unimplemented platform capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityReport {
    /// Human-readable capability name.
    pub name: String,
    /// Capability status.
    pub status: CapabilityStatus,
    /// Runtime evidence or an explanation.
    pub details: Option<String>,
}

/// An address configured on a local interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceAddress {
    /// Local IP address.
    pub address: IpAddr,
    /// Netmask when reported by the operating system.
    pub netmask: Option<IpAddr>,
    /// Prefix length when the netmask is valid.
    pub prefix_len: Option<u8>,
    /// Subnet derived from the IP address and prefix.
    pub subnet: Option<IpNet>,
}

/// Observed local interface details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkInterfaceInfo {
    /// Operating system interface name.
    pub name: String,
    /// Operating system interface index.
    pub index: u32,
    /// Whether this is a loopback or internal interface.
    pub internal: bool,
    /// Hardware address when the platform exposes one.
    pub mac_address: Option<String>,
    /// IP addresses and available subnet information.
    pub addresses: Vec<InterfaceAddress>,
}

/// Errors returned by the platform adapter.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlatformError {
    /// The operating system could not enumerate interfaces.
    #[error("interface enumeration failed: {0}")]
    InterfaceEnumeration(String),
}

/// Return the interfaces visible to the current process.
pub fn list_interfaces() -> Result<Vec<NetworkInterfaceInfo>, PlatformError> {
    let interfaces = SystemInterface::show()
        .map_err(|error| PlatformError::InterfaceEnumeration(error.to_string()))?;

    Ok(interfaces.into_iter().map(convert_interface).collect())
}

fn convert_interface(interface: SystemInterface) -> NetworkInterfaceInfo {
    let addresses = interface
        .addr
        .into_iter()
        .map(|address| {
            let ip = address.ip();
            let netmask = address.netmask();
            let prefix_len = netmask.and_then(|mask| prefix_length(ip, mask));
            let subnet = prefix_len
                .and_then(|prefix| IpNet::new(ip, prefix).ok().map(|network| network.trunc()));

            InterfaceAddress {
                address: ip,
                netmask,
                prefix_len,
                subnet,
            }
        })
        .collect();

    NetworkInterfaceInfo {
        name: interface.name,
        index: interface.index,
        internal: interface.internal,
        mac_address: interface.mac_addr,
        addresses,
    }
}

fn prefix_length(address: IpAddr, netmask: IpAddr) -> Option<u8> {
    match (address, netmask) {
        (IpAddr::V4(_), IpAddr::V4(mask)) => {
            let mask = u32::from(mask);
            let prefix = mask.leading_ones();
            let expected = if prefix == 0 {
                0
            } else {
                u32::MAX << (32 - prefix)
            };
            (mask == expected).then_some(prefix as u8)
        }
        (IpAddr::V6(_), IpAddr::V6(mask)) => {
            let mask = u128::from(mask);
            let prefix = mask.leading_ones();
            let expected = if prefix == 0 {
                0
            } else {
                u128::MAX << (128 - prefix)
            };
            (mask == expected).then_some(prefix as u8)
        }
        _ => None,
    }
}

/// A platform-specific view of available network capabilities.
pub trait NetworkBackend: fmt::Display {
    /// Return the detected operating system.
    fn platform(&self) -> PlatformKind;

    /// Check capabilities rather than inferring them from the operating system alone.
    fn capabilities(&self) -> Vec<CapabilityReport>;
}

/// Runtime platform adapter used by the application.
#[derive(Debug, Clone)]
pub struct RuntimePlatform {
    platform: PlatformKind,
}

impl RuntimePlatform {
    /// Detect the operating system that the binary was compiled for.
    pub fn detect() -> Self {
        let platform = if cfg!(target_os = "linux") {
            PlatformKind::Linux
        } else if cfg!(target_os = "windows") {
            PlatformKind::Windows
        } else if cfg!(target_os = "macos") {
            PlatformKind::MacOS
        } else {
            PlatformKind::Unsupported
        };
        Self { platform }
    }
}

impl NetworkBackend for RuntimePlatform {
    fn platform(&self) -> PlatformKind {
        self.platform
    }

    fn capabilities(&self) -> Vec<CapabilityReport> {
        let interfaces = list_interfaces();
        let (interface_status, details) = match interfaces {
            Ok(interfaces) => (
                CapabilityStatus::Available,
                Some(format!("{} interface(s) enumerated", interfaces.len())),
            ),
            Err(error) => (CapabilityStatus::Unavailable, Some(error.to_string())),
        };

        let raw_packet_status = if self.platform == PlatformKind::Unsupported {
            CapabilityStatus::Unsupported
        } else {
            CapabilityStatus::NotImplemented
        };

        vec![
            CapabilityReport {
                name: "Interface enumeration".to_owned(),
                status: interface_status,
                details,
            },
            CapabilityReport {
                name: "Raw packet access".to_owned(),
                status: raw_packet_status,
                details: Some("no raw packet engine is compiled into this application".to_owned()),
            },
            CapabilityReport {
                name: "Packet capture".to_owned(),
                status: raw_packet_status,
                details: Some("packet capture is not implemented".to_owned()),
            },
        ]
    }
}

impl fmt::Display for RuntimePlatform {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self.platform {
            PlatformKind::Linux => "Linux",
            PlatformKind::Windows => "Windows",
            PlatformKind::MacOS => "macOS",
            PlatformKind::Unsupported => "unsupported",
        };
        write!(formatter, "{name} ({})", std::env::consts::ARCH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_subnets_from_observed_masks() {
        assert_eq!(
            prefix_length(
                "192.168.10.5".parse().unwrap(),
                "255.255.255.0".parse().unwrap()
            ),
            Some(24)
        );
        assert_eq!(
            prefix_length(
                "192.168.10.5".parse().unwrap(),
                "255.0.255.0".parse().unwrap()
            ),
            None
        );
        assert_eq!(
            prefix_length(
                "2001:db8::1".parse().unwrap(),
                "ffff:ffff:ffff:ffff::".parse().unwrap()
            ),
            Some(64)
        );
        assert_eq!(
            IpNet::new("192.168.1.74".parse().unwrap(), 24)
                .unwrap()
                .trunc()
                .to_string(),
            "192.168.1.0/24"
        );
    }

    #[test]
    fn enumerates_interfaces_on_supported_test_hosts() {
        let interfaces = list_interfaces().expect("interface enumeration should succeed");
        assert!(!interfaces.is_empty());
        assert!(
            interfaces
                .iter()
                .any(|interface| !interface.name.is_empty())
        );
    }

    #[test]
    fn reports_unimplemented_packet_engines_honestly() {
        let platform = RuntimePlatform::detect();
        let capabilities = platform.capabilities();
        assert_eq!(
            capabilities
                .iter()
                .find(|report| report.name == "Interface enumeration")
                .unwrap()
                .status,
            CapabilityStatus::Available
        );
        assert_eq!(
            capabilities
                .iter()
                .find(|report| report.name == "Packet capture")
                .unwrap()
                .status,
            CapabilityStatus::NotImplemented
        );
    }
}

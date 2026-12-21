use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformKind {
    Linux,
    Windows,
    MacOS,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    TcpConnect,
    UdpSockets,
    InterfaceEnumeration,
    RawPacketAccess,
    PacketCapture,
    PacketTransmission,
}

impl fmt::Display for Capability {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = match self {
            Self::TcpConnect => "TCP Connect: disponible",
            Self::UdpSockets => "UDP sockets: disponible",
            Self::InterfaceEnumeration => "Énumération des interfaces: disponible",
            Self::RawPacketAccess => "Accès paquet brut: nécessite privilèges/dépendances",
            Self::PacketCapture => "Capture de paquets: nécessite privilèges/dépendances",
            Self::PacketTransmission => "Transmission de paquets: nécessite privilèges/dépendances",
        };
        write!(formatter, "{status}")
    }
}

pub trait NetworkBackend: fmt::Display {
    fn platform(&self) -> PlatformKind;
    fn capabilities(&self) -> Vec<Capability>;
}

#[derive(Debug, Clone)]
pub struct RuntimePlatform {
    platform: PlatformKind,
}

impl RuntimePlatform {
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

    fn capabilities(&self) -> Vec<Capability> {
        vec![
            Capability::TcpConnect,
            Capability::UdpSockets,
            Capability::InterfaceEnumeration,
        ]
    }
}

impl fmt::Display for RuntimePlatform {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self.platform {
            PlatformKind::Linux => "Linux",
            PlatformKind::Windows => "Windows",
            PlatformKind::MacOS => "macOS",
            PlatformKind::Unsupported => "Plateforme non prise en charge",
        };
        write!(formatter, "Plateforme: {name}")
    }
}

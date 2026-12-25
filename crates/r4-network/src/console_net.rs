//! Console scan probes supporting loopback and explicitly authorized private
//! lab targets. Policy enforcement happens in `r4-domain` validation and in the
//! job manager; these helpers perform bounded, non-evasive connect/probe work.

use super::*;
use r4_domain::console::{ObservedPortState, OsObservation, ServiceObservation};
use std::net::IpAddr;
use tokio::net::{TcpSocket, TcpStream};

/// Result of one bounded TCP connect probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpConnectProbe {
    pub state: ObservedPortState,
    pub reason: String,
    pub elapsed_ms: u64,
}

/// Open a TCP connection with optional local source address binding.
async fn connect_with_source(
    target: IpAddr,
    port: u16,
    timeout: Duration,
    source_ip: Option<IpAddr>,
) -> io::Result<TcpStream> {
    let attempt = async {
        let socket = match target {
            IpAddr::V4(_) => TcpSocket::new_v4()?,
            IpAddr::V6(_) => TcpSocket::new_v6()?,
        };
        if let Some(source) = source_ip {
            if source.is_ipv4() != target.is_ipv4() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "source_ip family does not match target family",
                ));
            }
            socket.bind(SocketAddr::new(source, 0))?;
        }
        socket.connect(SocketAddr::new(target, port)).await
    };
    match time::timeout(timeout, attempt).await {
        Ok(result) => result,
        Err(_) => Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "connection attempt timed out",
        )),
    }
}

/// Perform one bounded TCP connect probe and classify the outcome.
pub async fn probe_tcp_connect(
    target: IpAddr,
    port: u16,
    timeout_ms: u64,
    source_ip: Option<IpAddr>,
) -> TcpConnectProbe {
    let started = Instant::now();
    let timeout = Duration::from_millis(timeout_ms.max(1));
    let (state, reason) = match connect_with_source(target, port, timeout, source_ip).await {
        Ok(stream) => {
            drop(stream);
            (ObservedPortState::Open, "connexion TCP établie".to_owned())
        }
        Err(error) => match error.kind() {
            io::ErrorKind::ConnectionRefused => (
                ObservedPortState::Closed,
                "connexion refusée (RST)".to_owned(),
            ),
            io::ErrorKind::TimedOut => (
                ObservedPortState::Filtered,
                "délai dépassé (aucune réponse TCP)".to_owned(),
            ),
            io::ErrorKind::PermissionDenied => (
                ObservedPortState::Filtered,
                "connexion bloquée par l'hôte local (permission)".to_owned(),
            ),
            io::ErrorKind::NetworkUnreachable | io::ErrorKind::HostUnreachable => (
                ObservedPortState::Filtered,
                "hôte ou réseau injoignable".to_owned(),
            ),
            io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted => (
                ObservedPortState::Closed,
                "connexion réinitialisée par l'hôte".to_owned(),
            ),
            _ => (
                ObservedPortState::Unknown,
                format!("résultat de connexion indéterminé ({})", error.kind()),
            ),
        },
    };
    TcpConnectProbe {
        state,
        reason: reason.to_owned(),
        elapsed_ms: elapsed_ms(started),
    }
}

/// Perform one bounded UDP probe against an authorized target.
///
/// UDP is connectionless: a received datagram confirms `open`, an ICMP refusal
/// confirms `closed`, and a timeout is reported as `open_or_filtered`.
pub async fn probe_udp_authorized(
    target: IpAddr,
    port: u16,
    timeout_ms: u64,
    source_ip: Option<IpAddr>,
) -> (ObservedPortState, String, u64) {
    let started = Instant::now();
    let timeout = Duration::from_millis(timeout_ms.max(1));
    let bind_addr = match source_ip {
        Some(ip) if ip.is_ipv4() == target.is_ipv4() => SocketAddr::new(ip, 0),
        _ => match target {
            IpAddr::V4(_) => SocketAddr::from(([0, 0, 0, 0], 0)),
            IpAddr::V6(_) => SocketAddr::from(([0u16; 8], 0)),
        },
    };
    let socket = match UdpSocket::bind(bind_addr).await {
        Ok(socket) => socket,
        Err(error) => {
            return (
                ObservedPortState::Unknown,
                format!("socket UDP indisponible: {}", error.kind()),
                elapsed_ms(started),
            );
        }
    };
    let address = SocketAddr::new(target, port);
    let outcome = time::timeout(timeout, async {
        if let Err(error) = socket.connect(address).await {
            return classify_udp_probe_error(&error);
        }
        let payload: &[u8] = match port {
            53 => &[
                0x12, 0x34, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x02, b'r', b'o', 0x07, b'i', b'n', b'v', b'a', b'l', b'i', b'd', 0x00, 0x00, 0x01,
                0x00, 0x01,
            ],
            123 => &[
                0x1b, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            _ => b"\0",
        };
        if let Err(error) = socket.send(payload).await {
            return classify_udp_probe_error(&error);
        }
        let mut buf = [0u8; 2048];
        match socket.recv(&mut buf).await {
            Ok(size) => (
                ObservedPortState::Open,
                format!("datagramme UDP reçu ({size} octets)"),
            ),
            Err(error) => classify_udp_probe_error(&error),
        }
    })
    .await;
    match outcome {
        Ok((state, reason)) => (state, reason, elapsed_ms(started)),
        Err(_) => (
            ObservedPortState::OpenOrFiltered,
            "aucune réponse UDP (ouvert ou filtré)".to_owned(),
            elapsed_ms(started),
        ),
    }
}

fn classify_udp_probe_error(error: &io::Error) -> (ObservedPortState, String) {
    match error.kind() {
        io::ErrorKind::ConnectionRefused | io::ErrorKind::ConnectionReset => (
            ObservedPortState::Closed,
            "port UDP fermé (ICMP port unreachable)".to_owned(),
        ),
        io::ErrorKind::PermissionDenied => (
            ObservedPortState::Filtered,
            "sonde UDP bloquée par l'hôte local (permission)".to_owned(),
        ),
        io::ErrorKind::NetworkUnreachable | io::ErrorKind::HostUnreachable => (
            ObservedPortState::Filtered,
            "hôte ou réseau injoignable".to_owned(),
        ),
        _ => (
            ObservedPortState::Unknown,
            format!("résultat UDP indéterminé ({})", error.kind()),
        ),
    }
}

fn port_assumed_service(port: u16) -> Option<(&'static str, Option<&'static str>)> {
    let name = match port {
        20 | 21 => ("ftp", Some("FTP")),
        22 => ("ssh", Some("SSH")),
        23 => ("telnet", Some("Telnet")),
        25 => ("smtp", Some("SMTP")),
        53 => ("domain", Some("DNS")),
        80 => ("http", Some("HTTP")),
        110 => ("pop3", Some("POP3")),
        111 => ("rpcbind", Some("RPC")),
        135 => ("msrpc", Some("Microsoft RPC")),
        139 => ("netbios-ssn", Some("NetBIOS")),
        143 => ("imap", Some("IMAP")),
        443 => ("https", Some("HTTPS")),
        445 => ("microsoft-ds", Some("SMB")),
        993 => ("imaps", Some("IMAPS")),
        995 => ("pop3s", Some("POP3S")),
        1433 => ("ms-sql-s", Some("Microsoft SQL Server")),
        1521 => ("oracle", Some("Oracle")),
        2049 => ("nfs", Some("NFS")),
        2375 => ("docker", Some("Docker API")),
        3000 | 5000 | 8000 | 8008 | 8080 | 8081 | 8088 | 8888 | 9000 => {
            ("http-alt", Some("HTTP alternatif"))
        }
        3306 => ("mysql", Some("MySQL")),
        3389 => ("ms-wbt-server", Some("RDP")),
        5432 => ("postgresql", Some("PostgreSQL")),
        5900 => ("vnc", Some("VNC")),
        6379 => ("redis", Some("Redis")),
        8009 => ("ajp13", Some("AJP")),
        8443 => ("https-alt", Some("HTTPS alternatif")),
        9200 => ("elasticsearch", Some("Elasticsearch")),
        11211 => ("memcached", Some("Memcached")),
        27017 => ("mongodb", Some("MongoDB")),
        _ => return None,
    };
    Some(name)
}

fn service_probe_payload(port: u16) -> &'static [u8] {
    match port {
        6379 => b"PING\r\n",
        11211 => b"version\r\n",
        80 | 3000 | 5000 | 8000 | 8008 | 8080 | 8081 | 8088 | 8888 | 9000 | 9200 => {
            b"HEAD / HTTP/1.0\r\nHost: ro0t.local\r\nUser-Agent: ro0t/0.1\r\n\r\n"
        }
        _ => b"\r\n",
    }
}

/// Perform bounded service/version detection against one open TCP port.
pub async fn detect_service_extended(
    target: IpAddr,
    port: u16,
    timeout_ms: u64,
    source_ip: Option<IpAddr>,
) -> ServiceObservation {
    let started = Instant::now();
    let connect_timeout = Duration::from_millis(timeout_ms.clamp(50, 3_000));
    let read_timeout = Duration::from_millis(timeout_ms.clamp(50, 500));
    let mut stream = match connect_with_source(target, port, connect_timeout, source_ip).await {
        Ok(stream) => stream,
        Err(error) => {
            return ServiceObservation {
                port,
                protocol: "tcp".to_owned(),
                name: None,
                product: None,
                version: None,
                extra_info: Some(format!(
                    "connexion impossible pour l'empreinte ({})",
                    error.kind()
                )),
                confidence: 0,
                method: "aucune".to_owned(),
                banner: None,
            };
        }
    };

    let mut raw = read_banner_limited(&mut stream, read_timeout).await;
    let mut probed = false;
    if raw.is_empty() {
        probed = true;
        let _ = stream.write_all(service_probe_payload(port)).await;
        let _ = stream.flush().await;
        raw = read_banner_limited(&mut stream, read_timeout).await;
    }
    drop(stream);

    let port_hint = port_assumed_service(port);
    let banner_text = if raw.is_empty() {
        None
    } else {
        let text = String::from_utf8_lossy(&raw);
        let cleaned = sanitize_banner(&text);
        if cleaned.is_empty() {
            None
        } else {
            Some(cleaned.chars().take(240).collect::<String>())
        }
    };

    if raw.is_empty() {
        let (name, product) = match port_hint {
            Some((name, product)) => (Some(name.to_owned()), product.map(str::to_owned)),
            None => (None, None),
        };
        return ServiceObservation {
            port,
            protocol: "tcp".to_owned(),
            name,
            product,
            version: None,
            extra_info: if probed {
                Some("aucune bannière reçue après sonde".to_owned())
            } else {
                Some("aucune bannière reçue".to_owned())
            },
            confidence: if port_hint.is_some() { 25 } else { 0 },
            method: if port_hint.is_some() {
                "port-assumption"
            } else {
                "aucune"
            }
            .to_owned(),
            banner: None,
        };
    }

    let (mut service, mut product, version, mut confidence) = parse_service_banner(&raw);
    // If the parser only returned the raw banner, prefer the known port label
    // while keeping a lower confidence and the raw banner as evidence.
    if let Some((known, known_product)) = port_hint {
        let generic_banner = service
            .as_deref()
            .is_some_and(|value| value.contains(' ') || value.len() > 24);
        if service.is_none() || generic_banner {
            service = Some(known.to_owned());
            if product.is_none() {
                product = known_product.map(str::to_owned);
            }
            confidence = confidence.max(35);
        }
    }
    let elapsed = elapsed_ms(started);
    ServiceObservation {
        port,
        protocol: "tcp".to_owned(),
        name: service,
        product,
        version,
        extra_info: Some(format!("empreinte en {elapsed} ms")),
        confidence,
        method: "banner".to_owned(),
        banner: banner_text,
    }
}

async fn read_banner_limited(stream: &mut TcpStream, timeout: Duration) -> Vec<u8> {
    let mut buf = [0u8; 1024];
    match time::timeout(timeout, stream.read(&mut buf)).await {
        Ok(Ok(size)) if size > 0 => buf[..size].to_vec(),
        _ => Vec::new(),
    }
}

/// Best-effort reverse DNS lookup, bounded in time.
pub async fn reverse_dns_name(target: IpAddr) -> Option<String> {
    let result = time::timeout(
        Duration::from_millis(600),
        tokio::task::spawn_blocking(move || dns_lookup::lookup_addr(&target)),
    )
    .await
    .ok()?
    .ok()?
    .ok()?;
    if result.is_empty() || result == target.to_string() {
        None
    } else {
        Some(result.chars().take(253).collect())
    }
}

/// Passive OS estimate derived from local platform (loopback) or observed
/// service banners (remote). Never claims an active Nmap-style fingerprint.
pub fn passive_os_estimate(target: IpAddr, services: &[ServiceObservation]) -> OsObservation {
    if target.is_loopback() {
        let family = if cfg!(target_os = "windows") {
            "Windows"
        } else if cfg!(target_os = "linux") {
            "Linux"
        } else if cfg!(target_os = "macos") {
            "macOS"
        } else {
            "inconnu"
        };
        let generation = os_version_for(family, None);
        return OsObservation {
            family: Some(family.to_owned()),
            generation,
            device_type: Some("station de travail".to_owned()),
            accuracy: 90,
            method: "plateforme locale (loopback)".to_owned(),
            notes: Some(
                "hôte local : famille déduite de la plateforme d'exécution, pas d'empreinte réseau active"
                    .to_owned(),
            ),
        };
    }

    let combined = services
        .iter()
        .map(|service| {
            format!(
                "{} {} {} {}",
                service.name.as_deref().unwrap_or_default(),
                service.product.as_deref().unwrap_or_default(),
                service.version.as_deref().unwrap_or_default(),
                service.banner.as_deref().unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();

    let (family, device_type, accuracy, product_hint) = if combined.contains("microsoft-iis")
        || combined.contains("microsoft windows")
        || combined.contains("ms-wbt-server")
        || combined.contains("windows")
    {
        (
            "Windows",
            "station de travail / serveur",
            55u8,
            Some("Windows"),
        )
    } else if combined.contains("ubuntu")
        || combined.contains("debian")
        || combined.contains("fedora")
        || combined.contains("centos")
        || combined.contains("linux")
    {
        ("Linux", "serveur / station de travail", 55u8, Some("Linux"))
    } else if combined.contains("cisco")
        || combined.contains("mikrotik")
        || combined.contains("routeros")
        || combined.contains("fortigate")
        || combined.contains("pfsense")
        || combined.contains("openwrt")
    {
        ("Linux", "équipement réseau", 45u8, Some("Linux"))
    } else if combined.contains("synology") || combined.contains("qnap") || combined.contains("nas")
    {
        ("Linux", "stockage réseau (NAS)", 40u8, Some("Linux"))
    } else {
        return OsObservation {
            family: None,
            generation: None,
            device_type: None,
            accuracy: 0,
            method: "heuristique passive (services)".to_owned(),
            notes: Some(
                "aucune empreinte active tentée; aucun indice de système exploitable dans les bannières observées"
                    .to_owned(),
            ),
        };
    };

    let generation = os_version_for(family, product_hint);
    OsObservation {
        family: Some(family.to_owned()),
        generation,
        device_type: Some(device_type.to_owned()),
        accuracy,
        method: "heuristique passive (services)".to_owned(),
        notes: Some(
            "estimation indicative à partir des bannières/services; pas d'empreinte active TCP/IP (Nmap -O non équivalent)"
                .to_owned(),
        ),
    }
}

fn os_version_for(family: &str, hint: Option<&str>) -> Option<String> {
    if family == "Windows"
        && let Some(value) = hint
        && let Some(version) = value.strip_prefix("Windows ")
    {
        return Some(version.chars().take(32).collect());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn tcp_probe_classifies_open_and_closed_loopback_ports() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let accept = tokio::spawn(async move {
            let _ = listener.accept().await;
        });
        let open = probe_tcp_connect(address.ip(), address.port(), 500, None).await;
        assert_eq!(open.state, ObservedPortState::Open);
        accept.await.unwrap();

        let closed = probe_tcp_connect(address.ip(), address.port(), 500, None).await;
        // Windows may silently drop SYNs to closed loopback ports (filtered)
        // whereas Unix returns RST (closed); both are non-open observations.
        assert!(
            matches!(
                closed.state,
                ObservedPortState::Closed | ObservedPortState::Filtered
            ),
            "unexpected closed state: {:?} ({})",
            closed.state,
            closed.reason
        );
    }

    #[tokio::test]
    async fn service_detection_identifies_http_banner() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nServer: TestServer/1.2\r\nContent-Length: 0\r\n\r\n",
                    )
                    .await;
            }
        });
        let observation = detect_service_extended(address.ip(), address.port(), 800, None).await;
        server.await.unwrap();
        assert_eq!(observation.name.as_deref(), Some("http"));
        assert_eq!(observation.product.as_deref(), Some("TestServer"));
        assert_eq!(observation.version.as_deref(), Some("1.2"));
        assert!(observation.confidence >= 80);
    }

    #[test]
    fn passive_os_estimate_never_claims_remote_certainty() {
        let local = passive_os_estimate("127.0.0.1".parse().unwrap(), &[]);
        assert_eq!(local.accuracy, 90);
        let remote = passive_os_estimate("192.168.1.10".parse().unwrap(), &[]);
        assert_eq!(remote.family, None);
        assert_eq!(remote.accuracy, 0);
    }
}

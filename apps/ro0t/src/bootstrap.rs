use anyhow::{Context, bail};
use clap::{CommandFactory, Parser};
use r4_cli::{AiAction, Cli, Commands, DiscoverKind, ProfileArg, ReportFormatArg, ScanKind};
use r4_core::{execute_tcp_scan, prepare_tcp_scan};
use r4_domain::{ScanEvent, ScanEventKind, ScanPlan, ScanProfile, parse_ports};
use r4_network::{
    assess_vulnerabilities, detect_service, discover_hosts, fingerprint_os, scan_udp_ports,
    validate_udp_plan,
};
use r4_platform::{
    CapabilityReport, CapabilityStatus, NetworkBackend, RuntimePlatform, list_interfaces,
};
use r4_report::{ReportFormat, write_new};
use r4_storage::{Database, ScanRecord};
use std::{
    io::{self, IsTerminal, Write},
    net::IpAddr,
    path::PathBuf,
    process::Command,
};
use tokio::sync::{mpsc, watch};
use uuid::Uuid;

pub async fn run() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    if std::env::args_os().nth(1).is_none() {
        let mut command = Cli::command();
        command.print_help()?;
        println!();
        return Ok(());
    }

    match Cli::parse().command {
        Commands::Doctor => doctor(),
        Commands::Discover {
            kind,
            target,
            ports,
            yes: _,
        } => match kind {
            DiscoverKind::Interfaces => print_interfaces(),
            DiscoverKind::Hosts => {
                if let Some(target) = target {
                    let hosts = discover_hosts(Some(vec![target]), 800).await?;
                    for host in hosts {
                        println!("{:?} — disponibilité : {:?}", host.ip, host.availability);
                    }
                    Ok(())
                } else {
                    bail!("discover --kind hosts nécessite --target")
                }
            }
            DiscoverKind::Udp => {
                if let Some(target) = target {
                    let ports = parse_port_list(&ports)?;
                    run_udp_scan(target, ports, 800, 16).await
                } else {
                    bail!("discover --kind udp nécessite --target");
                }
            }
        },
        Commands::Scan {
            target,
            kind,
            profile,
            ports,
            timeout_ms,
            concurrency,
            yes,
        } => match kind {
            ScanKind::Ports => {
                let (ports, profile) = select_ports(profile, ports.as_deref())?;
                run_tcp_scan(target, ports, profile, timeout_ms, concurrency, yes).await
            }
            ScanKind::Udp => {
                let ports = parse_port_list(
                    &ports.ok_or_else(|| anyhow::anyhow!("--ports requis pour --kind udp"))?,
                )?;
                run_udp_scan(target, ports, timeout_ms, concurrency).await
            }
            _ => bail!("ce type de scan n'est pas implémenté; utilisez --kind ports ou --kind udp"),
        },
        Commands::Analyze { scan } => analyze_scan(scan),
        Commands::Assess { target, yes } => {
            if !yes {
                bail!("assess nécessite --yes pour confirmer l'évaluation défensive");
            }
            run_assess(target).await
        }
        Commands::History { last, compare } => match compare {
            Some(ids) if ids.len() == 2 => compare_scans(ids[0], ids[1]),
            Some(_) => bail!("--compare nécessite exactement deux Scan ID"),
            None => show_history(last),
        },
        Commands::Results { scan } => show_results(scan),
        Commands::Reports {
            scan,
            format,
            output,
        } => export_report(scan, format, output),
        Commands::Update => check_for_updates(),
        Commands::Settings => {
            bail!("settings n'est pas disponible: la configuration TOML n'est pas implémentée")
        }
        Commands::Tui => bail!("TUI n'est pas encore implémentée"),
        Commands::Config { key, value } => {
            if let Some(key) = key {
                if let Some(value) = value {
                    bail!("définir une clé de configuration n'est pas implémenté: {key}={value}");
                }
                bail!("lecture d'une clé de configuration non implémentée: {key}");
            }
            bail!("aucune clé de configuration spécifiée; utilisez --key")
        }
        Commands::Ai { action, target } => match action {
            AiAction::Briefing => {
                if let Some(target) = target {
                    bail!("briefing IA non implémenté pour la cible: {target}");
                }
                bail!("briefing IA non implémenté")
            }
            AiAction::Explain => {
                if let Some(target) = target {
                    bail!("explication IA non implémentée pour: {target}");
                }
                bail!("explication IA non implémentée")
            }
            AiAction::Status => {
                println!("Intégration IA NVIDIA : non configurée.");
                println!("Aucune clé API ni endpoint n'est définie.");
                Ok(())
            }
            AiAction::Config => {
                bail!("configuration IA non implémentée");
            }
        },
    }
}

fn check_for_updates() -> anyhow::Result<()> {
    let response = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--location",
            "--max-time",
            "10",
            "--write-out",
            "\n%{http_code}",
            "https://registry.npmjs.org/ro0t-cli/latest",
        ])
        .output()
        .context("la vérification nécessite curl, introuvable dans PATH")?;
    if !response.status.success() {
        bail!(
            "impossible de joindre le registre npm via curl: {}",
            String::from_utf8_lossy(&response.stderr).trim()
        );
    }

    let response_text = String::from_utf8_lossy(&response.stdout);
    let (body, status) = response_text
        .rsplit_once('\n')
        .context("réponse du registre npm incomplète")?;
    match status.trim() {
        "200" => {}
        "404" => bail!("ro0t-cli n'est pas encore publié sur npm"),
        status => bail!("le registre npm a répondu avec le code HTTP {status}"),
    }

    let metadata: serde_json::Value = serde_json::from_str(body).context("réponse npm invalide")?;
    let latest = metadata
        .get("version")
        .and_then(serde_json::Value::as_str)
        .filter(|version| !version.is_empty())
        .context("la réponse npm ne contient pas de version")?;
    let current = env!("CARGO_PKG_VERSION");

    println!("{}", update_message(current, latest));
    Ok(())
}

fn update_message(current: &str, latest: &str) -> String {
    if latest == current {
        format!("ro0t {current} est à jour.")
    } else {
        format!(
            "Version npm disponible : {latest} (version actuelle : {current}).\n\
             Mettez à jour avec : npm update -g ro0t-cli\n\
             Aucune mise à jour n'a été installée automatiquement."
        )
    }
}

fn doctor() -> anyhow::Result<()> {
    let platform = RuntimePlatform::detect();
    println!("RO0T — SYSTEM DIAGNOSTICS");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!();
    println!("PLATFORM");
    println!("  Operating System : {platform}");
    println!();
    println!("NETWORK CAPABILITIES");
    for report in platform.capabilities() {
        print_capability(&report);
    }
    println!();
    println!("APPLICATION ENGINES");
    print_line(
        "Target and port validation",
        CapabilityStatus::Implemented,
        None,
    );
    print_line(
        "TCP Connect (loopback only)",
        CapabilityStatus::Implemented,
        Some("implemented; non-loopback targets are rejected".to_owned()),
    );
    print_line(
        "Remote network discovery",
        CapabilityStatus::NotImplemented,
        Some("active probes are restricted to loopback".to_owned()),
    );
    print_line("UDP scan engine", CapabilityStatus::NotImplemented, None);
    print_line("Service detection", CapabilityStatus::NotImplemented, None);
    print_line("OS fingerprinting", CapabilityStatus::NotImplemented, None);
    print_line(
        "Vulnerability assessment",
        CapabilityStatus::NotImplemented,
        None,
    );
    println!();
    println!("STORAGE");
    print_line(
        "SQLite",
        CapabilityStatus::Implemented,
        Some("versioned local schema; initialized on first scan/history/report command".to_owned()),
    );
    println!();
    println!("AI");
    print_line(
        "NVIDIA briefings",
        CapabilityStatus::NotImplemented,
        Some("optional integration is not implemented".to_owned()),
    );
    println!();
    println!("SYSTEM STATUS");
    println!("  Foundation ready; active network probes are loopback-only.");
    Ok(())
}

fn print_capability(report: &CapabilityReport) {
    print_line(&report.name, report.status, report.details.clone());
}

fn print_line(name: &str, status: CapabilityStatus, details: Option<String>) {
    let marker = match status {
        CapabilityStatus::Implemented | CapabilityStatus::Available => "[✓]",
        CapabilityStatus::Supported => "[~]",
        CapabilityStatus::Unavailable => "[!]",
        CapabilityStatus::RequiresPrivilege | CapabilityStatus::RequiresDependency => "[!]",
        CapabilityStatus::Unsupported | CapabilityStatus::NotImplemented => "[ ]",
    };
    match details {
        Some(details) => println!("  {marker} {name}: {status:?} ({details})"),
        None => println!("  {marker} {name}: {status:?}"),
    }
}

fn print_interfaces() -> anyhow::Result<()> {
    let interfaces = list_interfaces().context("unable to enumerate network interfaces")?;
    println!("INTERFACES LOCALES — aucune sonde réseau n'est envoyée");
    if interfaces.is_empty() {
        println!("Aucune interface n'a été signalée par le système.");
        return Ok(());
    }

    for interface in interfaces {
        println!();
        println!(
            "{} (index {}, {})",
            interface.name,
            interface.index,
            if interface.internal {
                "loopback/interne"
            } else {
                "interface réseau"
            }
        );
        if let Some(mac) = interface.mac_address {
            println!("  MAC : {mac}");
        }
        if interface.addresses.is_empty() {
            println!("  Aucune adresse IP signalée.");
        }
        for address in interface.addresses {
            println!(
                "  IP : {}{}",
                address.address,
                address
                    .prefix_len
                    .map(|prefix| format!("/{prefix}"))
                    .unwrap_or_default()
            );
            if let Some(subnet) = address.subnet {
                println!(
                    "  Sous-réseau : {subnet} (capacité d'adresses: {})",
                    address_capacity(subnet.prefix_len(), subnet.addr())
                );
            }
        }
    }
    Ok(())
}

fn address_capacity(prefix: u8, address: IpAddr) -> String {
    let address_bits = if address.is_ipv4() { 32 } else { 128 };
    let host_bits = address_bits - prefix;
    if host_bits < 128 {
        1u128
            .checked_shl(u32::from(host_bits))
            .map(|count| count.to_string())
            .unwrap_or_else(|| format!("2^{host_bits}"))
    } else {
        "2^128".to_owned()
    }
}

/// PowerShell can hand a comma-separated list to a native command as one
/// space-separated string (`--ports 8000,22`). Treat commas and whitespace as
/// separators without changing the engine's comma/range syntax.
fn parse_port_list(input: &str) -> anyhow::Result<Vec<u16>> {
    let normalized = input
        .split(|character: char| character == ',' || character.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    Ok(parse_ports(&normalized)?)
}

fn select_ports(
    profile: ProfileArg,
    custom_ports: Option<&str>,
) -> anyhow::Result<(Vec<u16>, ScanProfile)> {
    if let Some(custom_ports) = custom_ports {
        return Ok((parse_port_list(custom_ports)?, ScanProfile::Custom));
    }

    match profile {
        ProfileArg::Quick => Ok((ScanProfile::Quick.ports(), ScanProfile::Quick)),
        ProfileArg::Standard => Ok((ScanProfile::Standard.ports(), ScanProfile::Standard)),
        ProfileArg::Custom => bail!("--profile custom nécessite --ports"),
    }
}

async fn run_tcp_scan(
    target: IpAddr,
    ports: Vec<u16>,
    profile: ScanProfile,
    timeout_ms: u64,
    concurrency: usize,
    confirmed: bool,
) -> anyhow::Result<()> {
    let plan = ScanPlan {
        scan_id: Uuid::new_v4(),
        target,
        ports,
        timeout_ms,
        max_concurrency: concurrency,
        profile,
    };
    let session = prepare_tcp_scan(&plan).context("scan plan rejected")?;
    confirm_plan(&plan, confirmed)?;
    let (database_path, mut database) = open_database().context("unable to open scan database")?;

    println!();
    println!("Plan confirmé — sonde TCP Connect vers localhost uniquement.");
    println!("Cible       : {}", plan.target);
    println!("Profil      : {:?}", plan.profile);
    println!(
        "Ports       : {}",
        plan.ports
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(",")
    );
    println!("Timeout     : {} ms", plan.timeout_ms);
    println!("Concurrence : {}", plan.max_concurrency);
    println!("Base SQLite : {}", database_path.display());
    println!("Progression : événements reçus du moteur\n");

    let (events_tx, mut events_rx) = mpsc::channel::<ScanEvent>(2048);
    let (cancel_tx, cancel_rx) = watch::channel(false);
    let event_output = tokio::spawn(async move {
        while let Some(event) = events_rx.recv().await {
            match event.kind {
                ScanEventKind::LifecycleChanged { state } => {
                    println!("État : {state:?}");
                }
                ScanEventKind::ScanStarted { total_ports } => {
                    println!("Scan démarré: {total_ports} port(s)");
                }
                ScanEventKind::PortAnalyzed {
                    result,
                    completed,
                    total,
                } => {
                    println!(
                        "[{completed}/{total}] {}:{} {:?} ({} ms)",
                        result.target, result.port, result.status, result.elapsed_ms
                    );
                }
                ScanEventKind::ScanCompleted { completed_ports } => {
                    println!("Scan terminé: {completed_ports} port(s) observé(s)");
                }
                ScanEventKind::ScanCancelled { completed_ports } => {
                    println!("Scan annulé: {completed_ports} résultat(s) obtenu(s)");
                }
            }
        }
    });

    let scan = execute_tcp_scan(session, plan, &mut database, events_tx, cancel_rx);
    tokio::pin!(scan);
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);
    let mut cancellation_requested = false;
    let scan_result = loop {
        tokio::select! {
            result = &mut scan => break result,
            signal = &mut interrupt, if !cancellation_requested => {
                signal.context("failed to listen for Ctrl+C")?;
                cancellation_requested = true;
                println!("\nAnnulation demandée; arrêt des connexions en cours...");
                if cancel_tx.send(true).is_err() {
                    break scan.await;
                }
            }
        }
    };
    let event_output_result = event_output.await.context("scan event display task failed");
    let (session, report) = scan_result?;
    event_output_result?;

    println!();
    println!("Résultat : {:?}", session.state);
    println!("Scan ID  : {}", session.id);
    println!("Hôtes    : {}", report.target);
    println!("Ports observés : {}", report.results.len());
    if report.cancelled {
        println!("Analyse annulée après {} ms.", report.elapsed_ms);
    } else {
        println!("Durée : {} ms.", report.elapsed_ms);
    }
    Ok(())
}

fn show_history(limit: usize) -> anyhow::Result<()> {
    let (path, database) = open_database().context("unable to open scan database")?;
    println!("Historique — {}", path.display());
    let scans = database.list_scans(limit)?;
    if scans.is_empty() {
        println!("Aucun scan enregistré.");
        return Ok(());
    }

    for scan in scans {
        println!(
            "{}  {}  {:?}  {:?}  {} observation(s) / {} port(s) sélectionné(s)  {} ms",
            scan.id,
            scan.target,
            scan.state,
            scan.profile,
            scan.ports.len(),
            scan.selected_ports.len(),
            scan.elapsed_ms
        );
    }
    Ok(())
}

fn compare_scans(first_id: Uuid, second_id: Uuid) -> anyhow::Result<()> {
    let (path, database) = open_database().context("unable to open scan database")?;
    let first = database
        .get_scan(first_id)?
        .with_context(|| format!("scan {first_id} not found in {}", path.display()))?;
    let second = database
        .get_scan(second_id)?
        .with_context(|| format!("scan {second_id} not found in {}", path.display()))?;
    if first.target != second.target {
        bail!("les deux scans doivent cibler la même adresse loopback");
    }

    println!("Comparaison TCP — cible {}", first.target);
    println!("Ancien : {} ({:?})", first.id, first.state);
    println!("Récent : {} ({:?})", second.id, second.state);
    let ports = first
        .selected_ports
        .iter()
        .chain(second.selected_ports.iter())
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    for port in ports {
        println!(
            "{port}: {} -> {}",
            comparison_status(&first, port),
            comparison_status(&second, port)
        );
    }
    Ok(())
}

fn comparison_status(scan: &ScanRecord, port: u16) -> String {
    if let Some(result) = scan.ports.iter().find(|result| result.port == port) {
        format!("{:?}", result.status)
    } else if scan.selected_ports.contains(&port) {
        "Non observé".to_owned()
    } else {
        "Non sélectionné".to_owned()
    }
}

fn show_results(scan_id: Uuid) -> anyhow::Result<()> {
    let (path, database) = open_database().context("unable to open scan database")?;
    let scan = database
        .get_scan(scan_id)?
        .with_context(|| format!("scan {scan_id} not found in {}", path.display()))?;
    print_scan_record(&scan);
    Ok(())
}

fn print_scan_record(scan: &ScanRecord) {
    println!("Identifiant : {}", scan.id);
    println!("Cible       : {}", scan.target);
    println!("Profil      : {:?}", scan.profile);
    println!("État        : {:?}", scan.state);
    println!("Durée       : {} ms", scan.elapsed_ms);
    println!("Ports       : {} sélectionné(s)", scan.selected_ports.len());
    println!(
        "Sélection   : {}",
        scan.selected_ports
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(",")
    );
    println!("Observés    : {}", scan.ports.len());
    for result in &scan.ports {
        println!(
            "  {}:{} {:?} ({} ms)",
            result.target, result.port, result.status, result.elapsed_ms
        );
    }
}

fn export_report(scan_id: Uuid, format: ReportFormatArg, output: PathBuf) -> anyhow::Result<()> {
    let (database_path, database) = open_database().context("unable to open scan database")?;
    let scan = database
        .get_scan(scan_id)?
        .with_context(|| format!("scan {scan_id} not found in {}", database_path.display()))?;
    let format = match format {
        ReportFormatArg::Json => ReportFormat::Json,
        ReportFormatArg::Text => ReportFormat::Text,
        ReportFormatArg::Html => ReportFormat::Html,
    };
    let path = write_new(&scan, format, &output)?;
    println!("Rapport créé : {}", path.display());
    Ok(())
}

fn open_database() -> anyhow::Result<(PathBuf, Database)> {
    let path = database_path()?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("unable to create database directory {}", parent.display()))?;
    }
    let database = Database::open(&path)
        .with_context(|| format!("unable to initialize database {}", path.display()))?;
    Ok((path, database))
}

fn database_path() -> anyhow::Result<PathBuf> {
    if let Some(path) = std::env::var_os("RO0T_CLI_DB_PATH") {
        return Ok(PathBuf::from(path));
    }
    Ok(default_data_directory()?
        .join("Ro0t_CLI")
        .join("roothacker.db"))
}

#[cfg(windows)]
fn default_data_directory() -> anyhow::Result<PathBuf> {
    if let Some(path) = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("APPDATA")) {
        return Ok(PathBuf::from(path));
    }
    Ok(std::env::current_dir()?)
}

#[cfg(target_os = "macos")]
fn default_data_directory() -> anyhow::Result<PathBuf> {
    if let Some(home) = std::env::var_os("HOME") {
        return Ok(PathBuf::from(home)
            .join("Library")
            .join("Application Support"));
    }
    Ok(std::env::current_dir()?)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn default_data_directory() -> anyhow::Result<PathBuf> {
    if let Some(path) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from)
        && path.is_absolute()
    {
        return Ok(path);
    }
    if let Some(home) = std::env::var_os("HOME") {
        return Ok(PathBuf::from(home).join(".local").join("share"));
    }
    Ok(std::env::current_dir()?)
}

#[cfg(not(any(windows, unix)))]
fn default_data_directory() -> anyhow::Result<PathBuf> {
    Ok(std::env::current_dir()?)
}

fn confirm_plan(plan: &ScanPlan, confirmed: bool) -> anyhow::Result<()> {
    println!("CIBLE LOCALE : {}", plan.target);
    println!(
        "PORTS : {}",
        plan.ports
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(",")
    );
    println!(
        "Limites : timeout {} ms, concurrence {}",
        plan.timeout_ms, plan.max_concurrency
    );
    if confirmed {
        return Ok(());
    }

    let stdin = io::stdin();
    if !stdin.is_terminal() {
        bail!("confirmation requise; relancez uniquement le scan localhost avec --yes");
    }
    print!("Confirmer ce plan local? [o/N] ");
    io::stdout()
        .flush()
        .context("failed to flush confirmation prompt")?;
    let mut answer = String::new();
    stdin
        .read_line(&mut answer)
        .context("failed to read confirmation")?;
    if !matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "o" | "oui" | "y" | "yes"
    ) {
        bail!("scan annulé avant son lancement");
    }
    Ok(())
}

async fn run_udp_scan(
    target: IpAddr,
    ports: Vec<u16>,
    timeout_ms: u64,
    concurrency: usize,
) -> anyhow::Result<()> {
    validate_udp_plan(target, &ports, timeout_ms, concurrency).context("scan plan rejected")?;

    println!();
    println!("Scan UDP — cible {}", target);
    println!(
        "Ports : {}",
        ports
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(",")
    );
    println!("Timeout : {} ms", timeout_ms);

    let report = scan_udp_ports(target, ports, timeout_ms, concurrency)
        .await
        .context("scan UDP engine failed")?;

    for result in report.results {
        println!(
            "{}:{} {:?} ({} ms)",
            result.target, result.port, result.status, result.elapsed_ms
        );
    }

    Ok(())
}

fn analyze_scan(scan_id: Uuid) -> anyhow::Result<()> {
    let (path, database) = open_database().context("unable to open scan database")?;
    let scan = database
        .get_scan(scan_id)?
        .with_context(|| format!("scan {scan_id} not found in {}", path.display()))?;
    println!("Analyse — {}", scan.target);
    println!("Ports sélectionnés : {}", scan.selected_ports.len());
    println!("Ports observés : {}", scan.ports.len());
    Ok(())
}

async fn run_assess(target: IpAddr) -> anyhow::Result<()> {
    let interfaces = list_interfaces().context("unable to enumerate interfaces")?;
    println!("Évaluation défensive — {}", target);
    println!("Interfaces locales énumérées : {}", interfaces.len());

    let hosts = discover_hosts(Some(vec![target]), 800).await?;
    println!("Hôtes découverts : {}", hosts.len());

    let ports = vec![21u16, 22, 23, 25, 53, 80, 110, 135, 139, 443, 445];
    for port in ports {
        if let Ok(service) = detect_service(target, port).await
            && service.confidence > 0
        {
            println!(
                "{}:{} {:?} — service détecté",
                target, port, service.service
            );
        }
    }

    let os = fingerprint_os(target)?;
    println!("Empreinte OS : {:?}", os.os_family);

    let vulns = assess_vulnerabilities(target).await?;
    println!("Résultats vulnérabilité : {}", vulns.len());
    for finding in vulns {
        println!(
            "  [{:?}] {} — {}",
            finding.severity, finding.id, finding.description
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_check_never_installs_a_new_version() {
        let current = update_message("0.1.0", "0.1.0");
        assert!(current.contains("est à jour"));

        let available = update_message("0.1.0", "0.2.0");
        assert!(available.contains("npm update -g ro0t-cli"));
        assert!(available.contains("Aucune mise à jour n'a été installée"));
    }

    #[test]
    fn calculates_ipv4_and_ipv6_capacity_without_enumerating() {
        assert_eq!(address_capacity(24, "192.168.1.1".parse().unwrap()), "256");
        assert_eq!(
            address_capacity(64, "2001:db8::1".parse().unwrap()),
            "18446744073709551616"
        );
        assert_eq!(address_capacity(0, "::1".parse().unwrap()), "2^128");
    }

    #[test]
    fn custom_profile_requires_explicit_ports() {
        assert!(select_ports(ProfileArg::Custom, None).is_err());
        assert_eq!(
            select_ports(ProfileArg::Quick, Some("22,80")).unwrap(),
            (vec![22, 80], ScanProfile::Custom)
        );
    }

    #[test]
    fn accepts_whitespace_separated_lists_sent_by_powershell() {
        assert_eq!(parse_port_list("8000 22").unwrap(), vec![22, 8000]);
        assert_eq!(parse_port_list("80, 443").unwrap(), vec![80, 443]);
    }

    #[test]
    fn comparison_distinguishes_unobserved_from_unselected_ports() {
        let scan = ScanRecord {
            id: Uuid::new_v4(),
            target: "127.0.0.1".parse().unwrap(),
            profile: ScanProfile::Custom,
            timeout_ms: 500,
            max_concurrency: 1,
            selected_ports: vec![80],
            started_at_unix_ms: 1,
            finished_at_unix_ms: 2,
            elapsed_ms: 1,
            state: r4_domain::ScanLifecycle::Completed,
            cancelled: false,
            ports: Vec::new(),
        };
        assert_eq!(comparison_status(&scan, 80), "Non observé");
        assert_eq!(comparison_status(&scan, 443), "Non sélectionné");
    }
}

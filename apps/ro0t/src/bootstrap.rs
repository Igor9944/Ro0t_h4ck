use anyhow::{Context, bail};
use clap::Parser;
use r4_cli::{Cli, Commands, ProfileArg, ScanKind};
use r4_core::{execute_tcp_scan, prepare_tcp_scan};
use r4_domain::{ScanEvent, ScanEventKind, ScanPlan, ScanProfile, parse_ports};
use r4_platform::{
    CapabilityReport, CapabilityStatus, NetworkBackend, RuntimePlatform, list_interfaces,
};
use std::{
    io::{self, IsTerminal, Write},
    net::IpAddr,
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

    match Cli::parse().command {
        Commands::Doctor => doctor(),
        Commands::Discover { target, ports, yes } => {
            if let Some(target) = target {
                let ports = parse_ports(&ports)?;
                run_tcp_scan(target, ports, ScanProfile::Custom, 800, 16, yes).await
            } else {
                print_interfaces()
            }
        }
        Commands::Scan {
            target,
            kind,
            profile,
            ports,
            timeout_ms,
            concurrency,
            yes,
        } => {
            if kind != ScanKind::Ports {
                bail!("ce type de scan n'est pas implémenté; seul --kind ports est disponible");
            }
            let (ports, profile) = select_ports(profile, ports.as_deref())?;
            run_tcp_scan(target, ports, profile, timeout_ms, concurrency, yes).await
        }
        Commands::History => bail!("history n'est pas disponible: SQLite n'est pas implémentée"),
        Commands::Reports => bail!("reports n'est pas disponible: aucun export n'est implémenté"),
        Commands::Settings => {
            bail!("settings n'est pas disponible: la configuration TOML n'est pas implémentée")
        }
        Commands::Tui => bail!("TUI n'est pas encore implémentée"),
    }
}

fn doctor() -> anyhow::Result<()> {
    let platform = RuntimePlatform::detect();
    println!("RO0T_CLI — SYSTEM DIAGNOSTICS");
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
        CapabilityStatus::NotImplemented,
        Some("no database is initialized".to_owned()),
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

fn select_ports(
    profile: ProfileArg,
    custom_ports: Option<&str>,
) -> anyhow::Result<(Vec<u16>, ScanProfile)> {
    if let Some(custom_ports) = custom_ports {
        return Ok((parse_ports(custom_ports)?, ScanProfile::Custom));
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

    let scan = execute_tcp_scan(session, plan, events_tx, cancel_rx);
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
    println!("Hôtes    : {}", report.target);
    println!("Ports observés : {}", report.results.len());
    if report.cancelled {
        println!("Analyse annulée après {} ms.", report.elapsed_ms);
    } else {
        println!("Durée : {} ms.", report.elapsed_ms);
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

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
}

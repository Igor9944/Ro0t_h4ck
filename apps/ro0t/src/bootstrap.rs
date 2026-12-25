use anyhow::{Context, bail};
use clap::Parser;
use r4_cli::{
    AiAction, AutostartAction, Cli, Commands, DiscoverKind, ProfileArg, ReportFormatArg, ScanKind,
};
use r4_common::{AppConfig, CONFIG_KEYS};
use r4_core::{execute_tcp_scan, prepare_tcp_scan};
use r4_domain::{
    HostAvailability, PortStatus, ScanEvent, ScanEventKind, ScanPlan, ScanProfile,
    ServiceDetection, parse_ports,
};
use r4_network::{
    ASSESSMENT_PORTS, TcpScanReport, assess_vulnerabilities_for_ports, detect_service,
    discover_hosts, fingerprint_os, scan_tcp_connect, scan_udp_ports, validate_udp_plan,
};
use r4_platform::{
    CapabilityReport, CapabilityStatus, NetworkBackend, RuntimePlatform, list_interfaces,
};
use r4_report::{ReportFormat, write_new};
use r4_storage::{Database, MAX_HISTORY_LIMIT, ScanRecord};
use r4_tui::{MenuAction, prompt_menu, render_welcome};
use std::{
    io::{self, IsTerminal, Write},
    net::IpAddr,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Arc,
    time::Duration,
};
use tokio::sync::{mpsc, watch};
use uuid::Uuid;

#[cfg(windows)]
fn enable_windows_virtual_terminal() -> bool {
    use std::ffi::c_void;

    const STD_OUTPUT_HANDLE: u32 = -11_i32 as u32;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    const INVALID_HANDLE_VALUE: isize = -1;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(std_handle: u32) -> *mut c_void;
        fn GetConsoleMode(console_handle: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(console_handle: *mut c_void, mode: u32) -> i32;
    }

    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if handle.is_null() || handle as isize == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut mode = 0;
        if GetConsoleMode(handle, &mut mode) == 0 {
            return false;
        }
        if mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0 {
            return true;
        }
        SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}

fn color_output_enabled() -> bool {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    let dumb_terminal = std::env::var("TERM").is_ok_and(|value| value == "dumb");
    let enabled = !(no_color || dumb_terminal || !io::stdout().is_terminal());
    #[cfg(windows)]
    {
        enabled && enable_windows_virtual_terminal()
    }
    #[cfg(not(windows))]
    {
        enabled
    }
}

pub async fn run() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    if std::env::args_os().nth(1).is_none() {
        let welcome = render_welcome(env!("CARGO_PKG_VERSION"), color_output_enabled());
        let mut stdout = io::stdout();
        stdout.write_all(welcome.as_bytes())?;
        stdout.flush()?;
        return Ok(());
    }

    match Cli::parse().command {
        Commands::Doctor => doctor(),
        Commands::Discover {
            kind,
            target,
            ports,
            yes,
        } => match kind {
            DiscoverKind::Interfaces => print_interfaces(),
            DiscoverKind::Hosts => run_hosts_discovery(target, 800).await,
            DiscoverKind::Udp => {
                if let Some(target) = target {
                    let ports = parse_port_list(&ports)?;
                    run_udp_scan(target, ports, 800, 16, yes).await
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
        } => {
            let config = load_config()?;
            let (profile, timeout_ms, concurrency) =
                resolve_scan_defaults(profile, timeout_ms, concurrency, &config);
            match kind {
                ScanKind::Ports => {
                    let (ports, profile) = select_ports(profile, ports.as_deref())?;
                    run_tcp_scan(target, ports, profile, timeout_ms, concurrency, yes)
                        .await
                        .map(|_| ())
                }
                ScanKind::Udp => {
                    let ports = parse_port_list(
                        &ports.ok_or_else(|| anyhow::anyhow!("--ports requis pour --kind udp"))?,
                    )?;
                    run_udp_scan(target, ports, timeout_ms, concurrency, yes).await
                }
                ScanKind::Services => {
                    let (ports, _) = select_ports(profile, ports.as_deref())?;
                    run_services_scan(target, ports, timeout_ms, concurrency, yes).await
                }
                ScanKind::Os => run_os_scan(target, yes),
                ScanKind::Vulnerabilities => {
                    let ports = match ports.as_deref() {
                        Some(raw) => parse_port_list(raw)?,
                        None => ASSESSMENT_PORTS.to_vec(),
                    };
                    run_vulnerabilities_scan(target, ports, timeout_ms, concurrency, yes).await
                }
                ScanKind::Complete => {
                    let (ports, profile) = select_ports(profile, ports.as_deref())?;
                    run_complete_scan(target, ports, profile, timeout_ms, concurrency, yes).await
                }
                ScanKind::Hosts => run_hosts_discovery(Some(target), timeout_ms).await,
            }
        }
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
        Commands::Settings => show_settings(),
        Commands::Tui => run_tui().await,
        Commands::Dashboard { port, no_open } => run_dashboard(port, no_open).await,
        Commands::Stop { force } => stop_console(force).await,
        Commands::Autostart { action } => run_autostart(action),
        Commands::Serve { port } => run_serve(port).await,
        Commands::Config { key, value } => manage_config(key, value),
        Commands::Ai {
            action,
            target,
            yes,
        } => run_ai(action, target, yes),
    }
}

async fn run_dashboard(port: u16, no_open: bool) -> anyhow::Result<()> {
    let runtime_path = console_runtime_path()?;
    if let Some(existing) = r4_web::running_instance(&runtime_path)
        .await
        .context("fichier d'exécution de la console illisible")?
    {
        let url = format!(
            "http://127.0.0.1:{}/#ro0t_token={}",
            existing.port, existing.token
        );
        print_dashboard_banner(&url, existing.port, port, true);
        if !no_open {
            open_console_browser(&url);
        }
        return Ok(());
    }

    let mut child = spawn_background_service(port)?;
    let runtime = wait_for_service(&runtime_path, &mut child, Duration::from_secs(12))
        .await
        .context("impossible de démarrer le service local Ro0t")?;
    let url = format!(
        "http://127.0.0.1:{}/#ro0t_token={}",
        runtime.port, runtime.token
    );
    print_dashboard_banner(&url, runtime.port, port, false);
    if !no_open {
        open_console_browser(&url);
    }
    Ok(())
}

fn print_dashboard_banner(url: &str, actual_port: u16, requested_port: u16, reused: bool) {
    println!("Ro0t Security Console");
    if reused {
        println!("  Service  : déjà actif, instance existante réutilisée");
    } else {
        println!("  Service  : démarré en arrière-plan (persistant)");
    }
    println!("  URL      : {url}");
    if requested_port != 0 && requested_port != actual_port {
        println!("  Note     : port {requested_port} occupé, bascule sur {actual_port}");
    }
    println!("  Écoute   : 127.0.0.1:{actual_port} (loopback uniquement)");
    if cfg!(target_os = "windows") {
        println!("  Tray     : icône dans la zone de notification");
        println!("             clic gauche : ouvrir le tableau de bord");
        println!("             clic droit  : état du service, Ouvrir, Quitter Ro0t");
    } else if cfg!(target_os = "macos") {
        println!("  Tray     : icône tray native indisponible sur macOS (source préservée)");
        println!("             le service reste accessible via l'URL et `ro0t stop`");
    } else {
        println!("  Tray     : icône tray native indisponible sur cette plateforme");
        println!("             le service reste accessible via l'URL et `ro0t stop`");
    }
    println!("  Arrêt    : icône tray → « Quitter Ro0t », ou `ro0t stop`");
    println!("  Sécurité : jeton de session requis; ne partagez pas cette URL.");
    println!("  Note     : fermer le navigateur n'arrête ni le service ni les scans actifs.");
    println!();
    if reused {
        println!("Le service était déjà en cours d'exécution.");
    } else {
        println!("Le service continue en arrière-plan; ce terminal peut être fermé.");
    }
    let _ = io::stdout().flush();
}

fn spawn_background_service(port: u16) -> anyhow::Result<Child> {
    let executable = std::env::current_exe().context("chemin de l'exécutable ro0t introuvable")?;
    let mut command = Command::new(executable);
    command
        .arg("__serve")
        .arg("--port")
        .arg(port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        detach_std_handles_from_children();
        command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command
        .spawn()
        .context("impossible de lancer le service local en arrière-plan")
}

#[cfg(windows)]
fn detach_std_handles_from_children() {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(std_handle: u32) -> *mut c_void;
        fn SetHandleInformation(object: *mut c_void, mask: u32, flags: u32) -> i32;
    }
    const STD_INPUT_HANDLE: u32 = (-10i32) as u32;
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
    const STD_ERROR_HANDLE: u32 = (-12i32) as u32;
    const HANDLE_FLAG_INHERIT: u32 = 0x0000_0001;
    for id in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: GetStdHandle/SetHandleInformation only inspect or update the inherit flag.
        let handle = unsafe { GetStdHandle(id) };
        if !handle.is_null() && handle as isize != -1 {
            unsafe {
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }
}

async fn wait_for_service(
    runtime_path: &Path,
    child: &mut Child,
    timeout: Duration,
) -> anyhow::Result<r4_web::RuntimeFile> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if let Some(runtime) = r4_web::running_instance(runtime_path)
            .await
            .context("fichier d'exécution de la console illisible")?
        {
            return Ok(runtime);
        }
        if let Some(status) = child.try_wait().context("suivi du service impossible")? {
            if let Some(runtime) = r4_web::running_instance(runtime_path).await? {
                return Ok(runtime);
            }
            bail!(
                "le service local s'est arrêté immédiatement (statut {status}); consultez `ro0t doctor` ou `ro0t stop --force`"
            );
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            bail!("le service local n'a pas répondu dans le délai imparti");
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
    }
}

async fn run_serve(port: u16) -> anyhow::Result<()> {
    let db_path = database_path()?;
    let config_path = config_path()?;
    let runtime_path = console_runtime_path()?;
    let options = r4_web::WebOptions {
        port,
        db_path,
        config_path,
        runtime_path,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        nse_scripts_dir: None,
    };
    let server = r4_web::launch(options)
        .await
        .context("impossible de démarrer le service local")?;
    let state = server.state();
    let initial_tray_state = r4_web::tray_snapshot(&state);
    let snapshot_state = Arc::clone(&state);
    let snapshot: r4_web::TraySnapshot = Arc::new(move || r4_web::tray_snapshot(&snapshot_state));
    let open_url: r4_web::TrayOpenUrl = Arc::new(open_console_browser);
    let mut tray = match r4_web::run_tray(initial_tray_state, snapshot, open_url) {
        Ok(handle) => Some(handle),
        Err(error) => {
            tracing::warn!(%error, "icône tray indisponible; service local lancé sans icône");
            None
        }
    };
    let wait = server.wait();
    tokio::pin!(wait);
    loop {
        tokio::select! {
            result = &mut wait => {
                stop_tray(&mut tray);
                result.context("le serveur local s'est arrêté avec une erreur")?;
                return Ok(());
            }
            signal = tokio::signal::ctrl_c() => {
                signal.context("impossible d'écouter Ctrl+C")?;
                let _ = state.shutdown_system(true).await;
                let result = (&mut wait).await;
                stop_tray(&mut tray);
                result.context("erreur pendant l'arrêt du service local")?;
                return Ok(());
            }
            event = next_tray_event(&mut tray) => {
                match event {
                    Some(r4_web::TrayEvent::QuitRequested { .. }) => {
                        if let Err(error) = state.shutdown_system(true).await {
                            tracing::warn!(%error, "arrêt après confirmation tray");
                        }
                        let result = (&mut wait).await;
                        stop_tray(&mut tray);
                        result.context("erreur pendant l'arrêt du service local")?;
                        return Ok(());
                    }
                    Some(r4_web::TrayEvent::Stopped) => {
                        if let Some(handle) = tray.take() {
                            handle.join();
                        }
                    }
                    Some(r4_web::TrayEvent::Error(message)) => {
                        tracing::warn!(%message, "erreur de l'icône tray");
                    }
                    _ => {}
                }
            }
        }
    }
}

async fn next_tray_event(tray: &mut Option<r4_web::TrayHandle>) -> Option<r4_web::TrayEvent> {
    match tray.as_mut() {
        Some(handle) => handle.events.recv().await,
        None => std::future::pending().await,
    }
}

fn stop_tray(tray: &mut Option<r4_web::TrayHandle>) {
    if let Some(handle) = tray.take() {
        handle.close();
        handle.join();
    }
}

fn run_autostart(action: AutostartAction) -> anyhow::Result<()> {
    let status = match action {
        AutostartAction::Enable => r4_web::set_autostart_enabled(true),
        AutostartAction::Disable => r4_web::set_autostart_enabled(false),
        AutostartAction::Status => Ok(r4_web::autostart_status()),
    }
    .map_err(|error| anyhow::anyhow!(error))?;
    println!(
        "Démarrage automatique : {}",
        if status.enabled {
            "activé"
        } else {
            "désactivé"
        }
    );
    println!(
        "  Prise en charge : {}",
        if status.supported { "oui" } else { "non" }
    );
    println!("  Mécanisme       : {}", status.mechanism);
    if !status.location.is_empty() {
        println!("  Emplacement     : {}", status.location);
    }
    println!("  Note            : {}", status.note);
    Ok(())
}

async fn stop_console(force: bool) -> anyhow::Result<()> {
    let runtime_path = console_runtime_path()?;
    match r4_web::stop_running_instance(&runtime_path, force).await {
        Ok(r4_web::StopOutcome::Stopped {
            port,
            cancelled_jobs,
        }) => {
            println!("Console Ro0t arrêtée (port {port}).");
            if cancelled_jobs > 0 {
                println!("{cancelled_jobs} tâche(s) active(s) interrompue(s).");
            }
            Ok(())
        }
        Ok(r4_web::StopOutcome::ActiveJobs { port, count }) => bail!(
            "{count} tâche(s) active(s) sur la console locale (port {port}); \
             utilisez `ro0t stop --force` pour les interrompre"
        ),
        Err(r4_web::StopError::NotRunning(message)) => {
            println!("Aucune console Ro0t à arrêter: {message}.");
            Ok(())
        }
        Err(error) => Err(error).context("impossible d'arrêter la console locale"),
    }
}

fn console_runtime_path() -> anyhow::Result<PathBuf> {
    if let Some(path) = std::env::var_os("RO0T_CONSOLE_RUNTIME_PATH")
        && !path.is_empty()
    {
        return Ok(PathBuf::from(path));
    }
    Ok(r4_web::runtime_path_for_db(&database_path()?))
}

#[cfg(windows)]
fn open_console_browser(url: &str) {
    let mut command = Command::new("cmd");
    command.args(["/C", "start", "", url]);
    spawn_browser(command, url);
}

#[cfg(target_os = "macos")]
fn open_console_browser(url: &str) {
    let mut command = Command::new("open");
    command.arg(url);
    spawn_browser(command, url);
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_console_browser(url: &str) {
    let mut command = Command::new("xdg-open");
    command.arg(url);
    spawn_browser(command, url);
}

#[cfg(not(any(windows, unix)))]
fn open_console_browser(url: &str) {
    println!("Ouvrez manuellement la console dans votre navigateur : {url}");
}

fn spawn_browser(mut command: Command, url: &str) {
    match command.stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(_) => {}
        Err(_) => {
            println!("Impossible d'ouvrir le navigateur automatiquement; ouvrez : {url}");
        }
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

struct SemVer<'a> {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<Vec<&'a str>>,
}

fn parse_semver(version: &str) -> Option<SemVer<'_>> {
    let (core, suffix) = match version.find(['-', '+']) {
        Some(index) => (&version[..index], &version[index..]),
        None => (version, ""),
    };
    let pre = if let Some(rest) = suffix.strip_prefix('-') {
        let identifiers = rest.split('+').next()?;
        if identifiers.is_empty() || identifiers.split('.').any(str::is_empty) {
            return None;
        }
        Some(identifiers.split('.').collect())
    } else {
        None
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
        pre,
    })
}

fn compare_semver(left: &SemVer<'_>, right: &SemVer<'_>) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (left.major, left.minor, left.patch).cmp(&(right.major, right.minor, right.patch)) {
        Ordering::Equal => match (&left.pre, &right.pre) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(left_ids), Some(right_ids)) => {
                for (a, b) in left_ids.iter().zip(right_ids.iter()) {
                    let ordering = match (a.parse::<u64>(), b.parse::<u64>()) {
                        (Ok(a), Ok(b)) => a.cmp(&b),
                        (Ok(_), Err(_)) => Ordering::Less,
                        (Err(_), Ok(_)) => Ordering::Greater,
                        (Err(_), Err(_)) => a.cmp(b),
                    };
                    if ordering != Ordering::Equal {
                        return ordering;
                    }
                }
                left_ids.len().cmp(&right_ids.len())
            }
        },
        ordering => ordering,
    }
}

fn update_message(current: &str, latest: &str) -> String {
    use std::cmp::Ordering;
    let comparison = match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => Some(compare_semver(&cur, &lat)),
        _ if latest == current => Some(Ordering::Equal),
        _ => None,
    };
    match comparison {
        Some(Ordering::Greater) => format!(
            "ro0t {current} est plus récent que la dernière version npm publiée ({latest})."
        ),
        Some(Ordering::Equal) => format!("ro0t {current} est à jour."),
        Some(Ordering::Less) | None => format!(
            "Version npm disponible : {latest} (version actuelle : {current}).\n\
             Mettez à jour avec : npm update -g ro0t-cli\n\
             Le lanceur npm installe automatiquement les nouvelles versions au prochain démarrage."
        ),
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
    print_line(
        "UDP scan engine (loopback only)",
        CapabilityStatus::Implemented,
        Some("implemented; non-loopback targets are rejected".to_owned()),
    );
    print_line(
        "Service detection (loopback only)",
        CapabilityStatus::Implemented,
        Some("passive/minimal banner grabbing with basic signatures".to_owned()),
    );
    print_line(
        "OS fingerprinting (local host)",
        CapabilityStatus::Implemented,
        Some("local compile-time platform heuristic only".to_owned()),
    );
    print_line(
        "Defensive assessment (loopback only)",
        CapabilityStatus::Implemented,
        Some("port-exposure heuristics only; no CVE database".to_owned()),
    );
    println!();
    println!("STORAGE & CONFIG");
    print_line(
        "SQLite",
        CapabilityStatus::Implemented,
        Some("versioned local schema; initialized on first scan/history/report command".to_owned()),
    );
    print_line(
        "TOML configuration",
        CapabilityStatus::Implemented,
        Some("local non-secret settings (config.toml); API keys stay in env vars".to_owned()),
    );
    print_line(
        "Interactive TUI",
        CapabilityStatus::Implemented,
        Some("menu-based terminal interface covering loopback engines and history".to_owned()),
    );
    println!();
    println!("CONSOLE & SERVICE LOCAL");
    print_line(
        "Local web console",
        CapabilityStatus::Implemented,
        Some(
            "Axum on 127.0.0.1 only, per-launch token, Host/Origin checks, HTTP/WS, SQLite"
                .to_owned(),
        ),
    );
    print_line(
        "Persistent service & tray",
        if cfg!(target_os = "windows") {
            CapabilityStatus::Implemented
        } else {
            CapabilityStatus::Unavailable
        },
        Some(
            "`ro0t dashboard` launches detached service; native tray icon on Windows only"
                .to_owned(),
        ),
    );
    print_line(
        "NSE scripts (controlled subset)",
        CapabilityStatus::Implemented,
        Some("sandboxed Lua 5.4 subset, built-in and custom scripts, loopback execution; not full Nmap NSE".to_owned()),
    );
    print_line(
        "Raw socket scan methods",
        CapabilityStatus::NotImplemented,
        Some("SYN/ACK/Window/FIN/NULL/Xmas/Maimon/SCTP/IP raw recognized and refused".to_owned()),
    );
    println!();
    println!("AI");
    let config = load_config().unwrap_or_default();
    let has_key = has_nvidia_api_key();
    let (ai_status, ai_details) = if config.ai_enabled && has_key {
        (
            CapabilityStatus::Available,
            format!("enabled with NVIDIA_API_KEY set; model {}", config.ai_model),
        )
    } else if has_key {
        (
            CapabilityStatus::Implemented,
            "NVIDIA_API_KEY set but ai_enabled=false".to_owned(),
        )
    } else {
        (
            CapabilityStatus::Implemented,
            "optional client ready; set NVIDIA_API_KEY and ai_enabled=true".to_owned(),
        )
    };
    print_line("NVIDIA briefings", ai_status, Some(ai_details));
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
) -> anyhow::Result<TcpScanReport> {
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
    println!("Ports       : {}", format_ports(&plan.ports));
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
                ScanEventKind::Progress {
                    completed,
                    total,
                    message,
                } => {
                    if let Some(message) = message {
                        println!("[{completed}/{total}] {message}");
                    }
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
    Ok(report)
}

fn show_history(limit: usize) -> anyhow::Result<()> {
    if !(1..=MAX_HISTORY_LIMIT).contains(&limit) {
        bail!("--last doit être compris entre 1 et {MAX_HISTORY_LIMIT}");
    }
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

fn load_scan(scan_id: Uuid) -> anyhow::Result<ScanRecord> {
    let (path, database) = open_database().context("unable to open scan database")?;
    database
        .get_scan(scan_id)?
        .with_context(|| format!("scan {scan_id} not found in {}", path.display()))
}

fn format_ports(ports: &[u16]) -> String {
    ports
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn show_results(scan_id: Uuid) -> anyhow::Result<()> {
    let scan = load_scan(scan_id)?;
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
    println!("Sélection   : {}", format_ports(&scan.selected_ports));
    println!("Observés    : {}", scan.ports.len());
    for result in &scan.ports {
        println!(
            "  {}:{} {:?} ({} ms)",
            result.target, result.port, result.status, result.elapsed_ms
        );
    }
}

fn export_report(scan_id: Uuid, format: ReportFormatArg, output: PathBuf) -> anyhow::Result<()> {
    let scan = load_scan(scan_id)?;
    let format = match format {
        ReportFormatArg::Json => ReportFormat::Json,
        ReportFormatArg::Text => ReportFormat::Text,
        ReportFormatArg::Html => ReportFormat::Html,
        ReportFormatArg::Xml => ReportFormat::Xml,
        ReportFormatArg::Normal => ReportFormat::Normal,
        ReportFormatArg::Grepable => ReportFormat::Grepable,
        ReportFormatArg::Csv => ReportFormat::Csv,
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
    confirm_action(
        plan.target,
        &plan.ports,
        plan.timeout_ms,
        plan.max_concurrency,
        confirmed,
    )
}

fn confirm_action(
    target: IpAddr,
    ports: &[u16],
    timeout_ms: u64,
    concurrency: usize,
    confirmed: bool,
) -> anyhow::Result<()> {
    println!("CIBLE LOCALE : {target}");
    println!("PORTS : {}", format_ports(ports));
    println!("Limites : timeout {timeout_ms} ms, concurrence {concurrency}");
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
    confirmed: bool,
) -> anyhow::Result<()> {
    validate_udp_plan(target, &ports, timeout_ms, concurrency).context("scan plan rejected")?;
    confirm_action(target, &ports, timeout_ms, concurrency, confirmed)?;

    println!();
    println!("Scan UDP — cible {target}");
    println!("Ports : {}", format_ports(&ports));
    println!("Timeout : {timeout_ms} ms");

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

#[derive(Debug, Default, PartialEq, Eq)]
struct ScanSummary {
    open_ports: Vec<u16>,
    closed: usize,
    timed_out: usize,
    unknown: usize,
    unobserved: usize,
}

fn summarize_scan(scan: &ScanRecord) -> ScanSummary {
    let mut summary = ScanSummary::default();
    for result in &scan.ports {
        match result.status {
            PortStatus::Open => summary.open_ports.push(result.port),
            PortStatus::Closed => summary.closed += 1,
            PortStatus::TimedOut => summary.timed_out += 1,
            PortStatus::Unknown => summary.unknown += 1,
        }
    }
    summary.open_ports.sort_unstable();
    summary.unobserved = scan.selected_ports.len().saturating_sub(scan.ports.len());
    summary
}

fn analyze_scan(scan_id: Uuid) -> anyhow::Result<()> {
    let scan = load_scan(scan_id)?;
    let summary = summarize_scan(&scan);
    println!("Analyse — {}", scan.target);
    println!("État               : {:?}", scan.state);
    println!("Durée              : {} ms", scan.elapsed_ms);
    println!("Ports sélectionnés : {}", scan.selected_ports.len());
    println!("Ports observés     : {}", scan.ports.len());
    println!("  Ouverts          : {}", summary.open_ports.len());
    println!("  Fermés           : {}", summary.closed);
    println!("  Expirés          : {}", summary.timed_out);
    println!("  Inconnus         : {}", summary.unknown);
    if summary.unobserved > 0 {
        println!("  Non observés     : {}", summary.unobserved);
    }
    if !summary.open_ports.is_empty() {
        println!("Ports ouverts      : {}", format_ports(&summary.open_ports));
    }
    Ok(())
}

fn format_service_detection(detection: &ServiceDetection) -> String {
    let name = detection.service.as_deref().unwrap_or("non identifié");
    let mut details = String::from(name);
    match (detection.product.as_deref(), detection.version.as_deref()) {
        (Some(product), Some(version)) => details.push_str(&format!(" ({product} {version})")),
        (Some(product), None) => details.push_str(&format!(" ({product})")),
        _ => {}
    }
    format!(
        "{}:{} — {} (confiance {}%)",
        detection.target, detection.port, details, detection.confidence
    )
}

async fn run_assess(target: IpAddr) -> anyhow::Result<()> {
    if !target.is_loopback() {
        bail!("assess est limité aux adresses loopback (127.0.0.0/8 ou ::1)");
    }

    let interfaces = list_interfaces().context("unable to enumerate interfaces")?;
    println!("Évaluation défensive — {target}");
    println!("Interfaces locales énumérées : {}", interfaces.len());

    let hosts = discover_hosts(Some(vec![target]), 800).await?;
    for host in &hosts {
        println!("Hôte {} : {:?}", host.ip, host.availability);
    }

    let plan = ScanPlan {
        scan_id: Uuid::new_v4(),
        target,
        ports: ASSESSMENT_PORTS.to_vec(),
        timeout_ms: 800,
        max_concurrency: ASSESSMENT_PORTS.len(),
        profile: ScanProfile::Custom,
    };
    let (events_tx, mut events_rx) = mpsc::channel::<ScanEvent>(64);
    let (_cancel_tx, cancel_rx) = watch::channel(false);
    let drain = tokio::spawn(async move { while events_rx.recv().await.is_some() {} });
    let report = scan_tcp_connect(plan, events_tx, cancel_rx)
        .await
        .context("échec du scan TCP d'évaluation")?;
    drain.await.context("event drain task failed")?;

    let mut open_ports: Vec<u16> = report
        .results
        .into_iter()
        .filter(|result| result.status == PortStatus::Open)
        .map(|result| result.port)
        .collect();
    open_ports.sort_unstable();

    println!("Ports ouverts observés : {}", open_ports.len());
    for &port in &open_ports {
        if let Ok(service) = detect_service(target, port).await {
            println!("  {}", format_service_detection(&service));
        }
    }

    let os = fingerprint_os(target)?;
    println!(
        "Empreinte OS locale : {} (confiance {}%)",
        os.os_family.as_deref().unwrap_or("inconnue"),
        os.confidence
    );

    let findings = assess_vulnerabilities_for_ports(target, &open_ports)?;
    println!("Constats défensifs heuristiques : {}", findings.len());
    for finding in findings {
        println!(
            "  [{:?}] {} — {}",
            finding.severity, finding.id, finding.description
        );
    }

    Ok(())
}

async fn run_hosts_discovery(target: Option<IpAddr>, timeout_ms: u64) -> anyhow::Result<()> {
    let hosts = discover_hosts(target.map(|ip| vec![ip]), timeout_ms).await?;
    if hosts.is_empty() {
        println!("Aucun hôte observé.");
    }
    for host in hosts {
        if host.availability == HostAvailability::Uncertain {
            println!(
                "{} — disponibilité : {:?} (cible hors loopback, aucune sonde envoyée)",
                host.ip, host.availability
            );
        } else {
            println!("{} — disponibilité : {:?}", host.ip, host.availability);
        }
    }
    Ok(())
}

async fn probe_open_ports(
    target: IpAddr,
    ports: Vec<u16>,
    timeout_ms: u64,
    concurrency: usize,
) -> anyhow::Result<Vec<u16>> {
    let plan = ScanPlan {
        scan_id: Uuid::new_v4(),
        target,
        ports,
        timeout_ms,
        max_concurrency: concurrency,
        profile: ScanProfile::Custom,
    };
    let (events_tx, mut events_rx) = mpsc::channel::<ScanEvent>(2048);
    let (_cancel_tx, cancel_rx) = watch::channel(false);
    let drain = tokio::spawn(async move { while events_rx.recv().await.is_some() {} });
    let report = scan_tcp_connect(plan, events_tx, cancel_rx)
        .await
        .context("échec du scan TCP")?;
    drain.await.context("event drain task failed")?;

    let mut open_ports: Vec<u16> = report
        .results
        .into_iter()
        .filter(|result| result.status == PortStatus::Open)
        .map(|result| result.port)
        .collect();
    open_ports.sort_unstable();
    Ok(open_ports)
}

async fn run_services_scan(
    target: IpAddr,
    ports: Vec<u16>,
    timeout_ms: u64,
    concurrency: usize,
    confirmed: bool,
) -> anyhow::Result<()> {
    if !target.is_loopback() {
        bail!("la détection de services est limitée au loopback (127.0.0.0/8 ou ::1)");
    }
    confirm_action(target, &ports, timeout_ms, concurrency, confirmed)?;

    let open_ports = probe_open_ports(target, ports, timeout_ms, concurrency).await?;
    println!("Ports ouverts observés : {}", open_ports.len());
    for port in open_ports {
        let detection = detect_service(target, port).await?;
        println!("  {}", format_service_detection(&detection));
    }
    Ok(())
}

fn run_os_scan(target: IpAddr, confirmed: bool) -> anyhow::Result<()> {
    if !target.is_loopback() {
        bail!("l'empreinte OS locale est limitée au loopback (127.0.0.0/8 ou ::1)");
    }
    if !confirmed {
        println!("CIBLE LOCALE : {target} (heuristique OS locale sans sonde réseau)");
        confirm_prompt()?;
    }
    let os = fingerprint_os(target)?;
    println!(
        "Empreinte OS locale : {} (confiance {}%)",
        os.os_family.as_deref().unwrap_or("inconnue"),
        os.confidence
    );
    Ok(())
}

async fn run_vulnerabilities_scan(
    target: IpAddr,
    ports: Vec<u16>,
    timeout_ms: u64,
    concurrency: usize,
    confirmed: bool,
) -> anyhow::Result<()> {
    if !target.is_loopback() {
        bail!("l'évaluation défensive est limitée au loopback (127.0.0.0/8 ou ::1)");
    }
    confirm_action(target, &ports, timeout_ms, concurrency, confirmed)?;

    let open_ports = probe_open_ports(target, ports, timeout_ms, concurrency).await?;
    println!("Ports ouverts observés : {}", open_ports.len());
    let findings = assess_vulnerabilities_for_ports(target, &open_ports)?;
    println!("Constats défensifs heuristiques : {}", findings.len());
    for finding in findings {
        println!(
            "  [{:?}] {} — {} ({})",
            finding.severity,
            finding.id,
            finding.description,
            finding
                .remediation
                .as_deref()
                .unwrap_or("vérifier manuellement")
        );
    }
    Ok(())
}

async fn run_complete_scan(
    target: IpAddr,
    ports: Vec<u16>,
    profile: ScanProfile,
    timeout_ms: u64,
    concurrency: usize,
    confirmed: bool,
) -> anyhow::Result<()> {
    if !target.is_loopback() {
        bail!("l'audit complet est limité au loopback (127.0.0.0/8 ou ::1)");
    }
    let interfaces = list_interfaces().context("unable to enumerate interfaces")?;
    println!("Audit complet loopback — {target}");
    println!("Interfaces locales énumérées : {}", interfaces.len());

    let report = run_tcp_scan(target, ports, profile, timeout_ms, concurrency, confirmed).await?;
    let mut open_ports: Vec<u16> = report
        .results
        .into_iter()
        .filter(|result| result.status == PortStatus::Open)
        .map(|result| result.port)
        .collect();
    open_ports.sort_unstable();

    println!();
    println!("Services détectés (ports ouverts : {})", open_ports.len());
    for &port in &open_ports {
        if let Ok(service) = detect_service(target, port).await {
            println!("  {}", format_service_detection(&service));
        }
    }

    let os = fingerprint_os(target)?;
    println!(
        "Empreinte OS locale : {} (confiance {}%)",
        os.os_family.as_deref().unwrap_or("inconnue"),
        os.confidence
    );

    let findings = assess_vulnerabilities_for_ports(target, &open_ports)?;
    println!("Constats défensifs heuristiques : {}", findings.len());
    for finding in findings {
        println!(
            "  [{:?}] {} — {}",
            finding.severity, finding.id, finding.description
        );
    }
    Ok(())
}

fn confirm_prompt() -> anyhow::Result<()> {
    let stdin = io::stdin();
    if !stdin.is_terminal() {
        bail!("confirmation requise; relancez avec --yes");
    }
    print!("Confirmer ? [o/N] ");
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
        bail!("opération annulée avant son lancement");
    }
    Ok(())
}

fn config_path() -> anyhow::Result<PathBuf> {
    if let Some(path) = std::env::var_os("RO0T_CLI_CONFIG_PATH") {
        return Ok(PathBuf::from(path));
    }
    Ok(default_data_directory()?
        .join("Ro0t_CLI")
        .join("config.toml"))
}

fn load_config() -> anyhow::Result<AppConfig> {
    let path = config_path()?;
    AppConfig::load(&path).with_context(|| format!("impossible de lire {}", path.display()))
}

fn resolve_scan_defaults(
    profile: Option<ProfileArg>,
    timeout_ms: Option<u64>,
    concurrency: Option<usize>,
    config: &AppConfig,
) -> (ProfileArg, u64, usize) {
    let default_profile = match config.default_profile.as_str() {
        "standard" => ProfileArg::Standard,
        _ => ProfileArg::Quick,
    };
    (
        profile.unwrap_or(default_profile),
        timeout_ms.unwrap_or(config.default_timeout_ms),
        concurrency.unwrap_or(config.default_concurrency),
    )
}

fn has_nvidia_api_key() -> bool {
    std::env::var("NVIDIA_API_KEY")
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false)
}

fn show_settings() -> anyhow::Result<()> {
    let path = config_path()?;
    let config = AppConfig::load(&path)?;
    println!("Paramètres locaux — {}", path.display());
    for (key, value) in config.entries() {
        println!("  {key} = {value}");
    }
    println!(
        "  NVIDIA_API_KEY = {}",
        if has_nvidia_api_key() {
            "définie (masquée)"
        } else {
            "non définie"
        }
    );
    Ok(())
}

fn manage_config(key: Option<String>, value: Option<String>) -> anyhow::Result<()> {
    let path = config_path()?;
    let mut config = AppConfig::load(&path)?;
    match (key, value) {
        (None, None) => {
            println!("Clés de configuration valides ({}) :", path.display());
            for k in CONFIG_KEYS {
                println!("  {k} = {}", config.get_value(k)?);
            }
            Ok(())
        }
        (None, Some(_)) => bail!("--value nécessite --key"),
        (Some(key), None) => {
            println!("{}", config.get_value(&key)?);
            Ok(())
        }
        (Some(key), Some(value)) => {
            config.set_value(&key, &value)?;
            config.save(&path)?;
            println!("Enregistré : {key} = {}", config.get_value(&key)?);
            Ok(())
        }
    }
}

fn run_ai(action: AiAction, target: Option<String>, confirmed: bool) -> anyhow::Result<()> {
    let config = load_config()?;
    let has_key = has_nvidia_api_key();

    match action {
        AiAction::Status => {
            println!("Intégration IA NVIDIA :");
            println!(
                "  Activée        : {}",
                if config.ai_enabled { "oui" } else { "non" }
            );
            println!("  Endpoint       : {}", config.ai_endpoint);
            println!("  Modèle         : {}", config.ai_model);
            println!(
                "  NVIDIA_API_KEY : {}",
                if has_key {
                    "définie (masquée)"
                } else {
                    "non définie"
                }
            );
            Ok(())
        }
        AiAction::Config => {
            println!("Configuration sécurisée de NVIDIA AI :");
            println!(
                "  1. Définir la clé dans l'environnement (jamais stockée dans SQLite/TOML) :"
            );
            println!("     PowerShell : $env:NVIDIA_API_KEY = \"nvapi-...\"");
            println!("     sh/bash    : export NVIDIA_API_KEY=\"nvapi-...\"");
            println!("  2. Activer et choisir le modèle via config :");
            println!("     ro0t config --key ai_enabled --value true");
            println!(
                "     ro0t config --key ai_model --value {}",
                config.ai_model
            );
            println!(
                "     ro0t config --key ai_endpoint --value {}",
                config.ai_endpoint
            );
            Ok(())
        }
        AiAction::Briefing => {
            let scan_id_raw = target
                .ok_or_else(|| anyhow::anyhow!("--target <SCAN_UUID> requis pour briefing"))?;
            let scan_id: Uuid = scan_id_raw
                .parse()
                .context("--target doit être un Scan ID (UUID) valide")?;
            let scan = load_scan(scan_id)?;
            let prompt = build_scan_ai_prompt(&scan, "briefing");
            execute_nvidia_prompt(&config, &prompt, confirmed)
        }
        AiAction::Explain => {
            let target_raw = target.ok_or_else(|| {
                anyhow::anyhow!("--target <SCAN_UUID ou PORT> requis pour explain")
            })?;
            if let Ok(port) = target_raw.parse::<u16>()
                && port > 0
            {
                println!("{}", explain_port_locally(port));
                return Ok(());
            }
            let scan_id: Uuid = target_raw
                .parse()
                .context("--target doit être un numéro de port (1-65535) ou un Scan ID (UUID)")?;
            let scan = load_scan(scan_id)?;
            let prompt = build_scan_ai_prompt(&scan, "explain");
            execute_nvidia_prompt(&config, &prompt, confirmed)
        }
    }
}

fn explain_port_locally(port: u16) -> String {
    let description = match port {
        21 => "FTP (transfert de fichiers non chiffré — préférer SFTP/FTPS)",
        22 => "SSH (administration distante chiffrée — privilégier l'auth par clé publique)",
        23 => "Telnet (accès terminal non chiffré — à remplacer par SSH)",
        25 => "SMTP (transfert de courriel)",
        53 => "DNS (résolution de noms)",
        80 => "HTTP (trafic web non chiffré — envisager HTTPS/TLS hors loopback)",
        110 => "POP3 (relève de courriel — préférer POP3S)",
        135 => "MSRPC (appels de procédure distante Windows)",
        139 => "NetBIOS Session Service (partage Windows historique)",
        143 => "IMAP (relève de courriel — préférer IMAPS)",
        443 => "HTTPS (trafic web chiffré via TLS)",
        445 => "SMB (partage de fichiers — restreindre par pare-feu)",
        3000 => "Port fréquent de serveurs web de développement (Node/Grafana)",
        3306 => "MySQL / MariaDB (base de données relationnelle)",
        3389 => "RDP (bureau à distance Windows — protéger par VPN/MFA)",
        5000 => "Port fréquent d'API/serveurs de développement (Flask/ASP.NET)",
        5432 => "PostgreSQL (base de données relationnelle)",
        5900 => "VNC (contrôle graphique distant — encapsuler via SSH/VPN)",
        6379 => "Redis (cache clé-valeur — activer ACL et protected-mode)",
        8000 => "Port fréquent de serveurs HTTP/API de développement",
        8080 => "HTTP alternatif / proxy / serveur applicatif",
        8443 => "HTTPS alternatif",
        9000 => "Port applicatif courant (PHP-FPM, SonarQube, MinIO, etc.)",
        _ => "Port non répertorié dans le dictionnaire local de Ro0t_CLI",
    };
    format!("Port {port} : {description}")
}

fn build_scan_ai_prompt(scan: &ScanRecord, mode: &str) -> String {
    let summary = summarize_scan(scan);
    let instruction = if mode == "briefing" {
        "Rédige un briefing défensif concis en français à partir de ces observations brutes sans inventer de vulnérabilités ni de versions."
    } else {
        "Explique simplement en français ce que signifient ces observations de ports sans inventer de vulnérabilités ni de versions."
    };
    let ports_text = if scan.ports.is_empty() {
        "aucun port observé".to_owned()
    } else {
        scan.ports
            .iter()
            .map(|r| format!("{}:{:?} ({} ms)", r.port, r.status, r.elapsed_ms))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "{instruction}\n\
         Scan ID: {}\n\
         Cible: {}\n\
         État: {:?}\n\
         Durée: {} ms\n\
         Ports sélectionnés: {}\n\
         Résumé: {} ouverts, {} fermés, {} expirés, {} inconnus, {} non observés\n\
         Détails: {ports_text}",
        scan.id,
        scan.target,
        scan.state,
        scan.elapsed_ms,
        format_ports(&scan.selected_ports),
        summary.open_ports.len(),
        summary.closed,
        summary.timed_out,
        summary.unknown,
        summary.unobserved,
    )
}

fn build_nvidia_payload(model: &str, prompt: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": [
            {
                "role": "system",
                "content": "Tu es un assistant défensif pour Ro0t_CLI. Ne prétends jamais confirmer une CVE absente des données fournies."
            },
            {
                "role": "user",
                "content": prompt
            }
        ],
        "temperature": 0.2,
        "max_tokens": 512
    })
}

fn extract_nvidia_content(body: &str) -> anyhow::Result<String> {
    let json: serde_json::Value =
        serde_json::from_str(body).context("réponse JSON invalide de l'API NVIDIA")?;
    let content = json
        .get("choices")
        .and_then(serde_json::Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))
        .and_then(serde_json::Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .context("réponse NVIDIA sans contenu exploitable")?;
    Ok(content.trim().to_owned())
}

fn execute_nvidia_prompt(config: &AppConfig, prompt: &str, confirmed: bool) -> anyhow::Result<()> {
    if !config.ai_enabled {
        bail!(
            "l'intégration IA est désactivée ; activez-la avec : ro0t config --key ai_enabled --value true"
        );
    }
    let api_key = std::env::var("NVIDIA_API_KEY")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .context("variable d'environnement NVIDIA_API_KEY absente")?;
    if api_key
        .chars()
        .any(|ch| ch.is_control() || ch == '"' || ch == '\\')
    {
        bail!("NVIDIA_API_KEY contient des caractères non autorisés");
    }

    println!(
        "Données qui seront transmises à {} (modèle {}) :",
        config.ai_endpoint, config.ai_model
    );
    println!("---");
    println!("{prompt}");
    println!("---");
    if !confirmed {
        confirm_prompt()?;
    }

    let payload = serde_json::to_vec(&build_nvidia_payload(&config.ai_model, prompt))?;
    let tmp_path = std::env::temp_dir().join(format!("ro0t-ai-{}.json", Uuid::new_v4()));
    std::fs::write(&tmp_path, payload).context("impossible d'écrire la charge JSON temporaire")?;

    let mut child = match Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--max-time",
            "30",
            "--config",
            "-",
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            &format!("@{}", tmp_path.display()),
            "--write-out",
            "\n%{http_code}",
            &config.ai_endpoint,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(error).context("l'appel IA nécessite curl, introuvable dans PATH");
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        // Pass the bearer token via stdin so it never appears in process arguments.
        writeln!(stdin, "header = \"Authorization: Bearer {api_key}\"")
            .context("impossible de transmettre l'en-tête d'autorisation à curl")?;
    }
    let output = child
        .wait_with_output()
        .context("échec de l'exécution de curl")?;
    let _ = std::fs::remove_file(&tmp_path);

    if !output.status.success() {
        bail!(
            "impossible de joindre l'API NVIDIA: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }

    let response_text = String::from_utf8_lossy(&output.stdout);
    let (body, status) = response_text
        .rsplit_once('\n')
        .context("réponse de l'API NVIDIA incomplète")?;
    if status.trim() != "200" {
        bail!("l'API NVIDIA a répondu avec le code HTTP {}", status.trim());
    }

    println!("{}", extract_nvidia_content(body)?);
    Ok(())
}

async fn run_tui() -> anyhow::Result<()> {
    let stdin = io::stdin();
    if !stdin.is_terminal() {
        bail!("l'interface TUI nécessite un terminal interactif");
    }

    loop {
        let ai_label = match load_config() {
            Ok(config) if config.ai_enabled && has_nvidia_api_key() => "prête",
            Ok(_) if has_nvidia_api_key() => "clé présente, désactivée",
            _ => "non configurée",
        };
        let choice = {
            let mut reader = stdin.lock();
            let mut writer = io::stdout();
            prompt_menu(&mut reader, &mut writer, ai_label)?
        };
        let result = match choice {
            Some(MenuAction::Interfaces) => print_interfaces(),
            Some(MenuAction::ScanTcp) => tui_scan_tcp().await,
            Some(MenuAction::ScanUdp) => tui_scan_udp().await,
            Some(MenuAction::Assess) => tui_assess().await,
            Some(MenuAction::History) => show_history(10),
            Some(MenuAction::ResultsOrAnalyze) => tui_inspect_scan(),
            Some(MenuAction::ExportReport) => tui_export_report(),
            Some(MenuAction::Settings) => show_settings(),
            Some(MenuAction::Doctor) => doctor(),
            Some(MenuAction::AiStatus) => run_ai(AiAction::Status, None, false),
            Some(MenuAction::Exit) => break,
            None => {
                println!("Choix invalide. Entrez un nombre entre 0 et 10.");
                Ok(())
            }
        };
        if let Err(error) = result {
            eprintln!("Erreur : {error}");
        }
        println!();
    }

    Ok(())
}

fn read_line_prompt(prompt: &str) -> anyhow::Result<String> {
    print!("{prompt}");
    io::stdout().flush().context("failed to flush prompt")?;
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .context("failed to read input")?;
    Ok(line.trim().to_owned())
}

async fn tui_scan_tcp() -> anyhow::Result<()> {
    let config = load_config()?;
    let target_raw = read_line_prompt("Cible loopback [127.0.0.1] : ")?;
    let target: IpAddr = if target_raw.is_empty() {
        "127.0.0.1".parse()?
    } else {
        target_raw.parse().context("adresse IP invalide")?
    };
    let ports_raw = read_line_prompt("Ports (vide = profil par défaut) : ")?;
    let (profile_arg, timeout_ms, concurrency) = resolve_scan_defaults(None, None, None, &config);
    let custom = (!ports_raw.is_empty()).then_some(ports_raw.as_str());
    let (ports, profile) = select_ports(profile_arg, custom)?;
    run_tcp_scan(target, ports, profile, timeout_ms, concurrency, false)
        .await
        .map(|_| ())
}

async fn tui_scan_udp() -> anyhow::Result<()> {
    let config = load_config()?;
    let target_raw = read_line_prompt("Cible loopback [127.0.0.1] : ")?;
    let target: IpAddr = if target_raw.is_empty() {
        "127.0.0.1".parse()?
    } else {
        target_raw.parse().context("adresse IP invalide")?
    };
    let ports_raw = read_line_prompt("Ports UDP (ex. 53,123) : ")?;
    let ports = parse_port_list(&ports_raw)?;
    run_udp_scan(
        target,
        ports,
        config.default_timeout_ms,
        config.default_concurrency,
        false,
    )
    .await
}

async fn tui_assess() -> anyhow::Result<()> {
    let target_raw = read_line_prompt("Cible loopback [127.0.0.1] : ")?;
    let target: IpAddr = if target_raw.is_empty() {
        "127.0.0.1".parse()?
    } else {
        target_raw.parse().context("adresse IP invalide")?
    };
    if !target.is_loopback() {
        bail!("assess est limité aux adresses loopback (127.0.0.0/8 ou ::1)");
    }
    confirm_prompt()?;
    run_assess(target).await
}

fn tui_inspect_scan() -> anyhow::Result<()> {
    let id_raw = read_line_prompt("Scan ID (UUID) : ")?;
    let scan_id: Uuid = id_raw.parse().context("Scan ID invalide")?;
    show_results(scan_id)?;
    println!();
    analyze_scan(scan_id)
}

fn tui_export_report() -> anyhow::Result<()> {
    let id_raw = read_line_prompt("Scan ID (UUID) : ")?;
    let scan_id: Uuid = id_raw.parse().context("Scan ID invalide")?;
    let format_raw = read_line_prompt("Format [text/json/html/xml/normal/grepable/csv] (text) : ")?;
    let format = match format_raw.to_ascii_lowercase().as_str() {
        "" | "text" | "txt" => ReportFormatArg::Text,
        "json" => ReportFormatArg::Json,
        "html" => ReportFormatArg::Html,
        "xml" => ReportFormatArg::Xml,
        "normal" | "nmap" => ReportFormatArg::Normal,
        "grepable" | "gnmap" => ReportFormatArg::Grepable,
        "csv" => ReportFormatArg::Csv,
        other => bail!("format invalide : {other}"),
    };
    let output_raw = read_line_prompt("Chemin du fichier de sortie : ")?;
    if output_raw.is_empty() {
        bail!("chemin de sortie requis");
    }
    export_report(scan_id, format, PathBuf::from(output_raw))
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
        assert!(available.contains("installe automatiquement"));
        assert!(!available.contains("Version npm disponible : 0.1.0"));

        let newer_local = update_message("0.2.0", "0.1.0");
        assert!(newer_local.contains("plus récent"));

        assert!(update_message("0.2.0", "0.2.0-rc.1").contains("plus récent"));
        assert!(update_message("0.2.0-rc.1", "0.2.0").contains("Version npm disponible"));
        assert!(update_message("0.2.0-rc.1", "0.2.0-rc.10").contains("Version npm disponible"));
        assert!(update_message("0.2.0-rc.2", "0.2.0-rc.10").contains("Version npm disponible"));
        assert!(update_message("0.2.0-alpha", "0.2.0-alpha.1").contains("Version npm disponible"));
        assert!(update_message("0.2.0-1", "0.2.0-alpha").contains("Version npm disponible"));
        assert!(update_message("0.2.0", "0.2.0").contains("est à jour"));
    }

    #[test]
    fn summarizes_scan_observations_by_status() {
        let scan = ScanRecord {
            id: Uuid::new_v4(),
            target: "127.0.0.1".parse().unwrap(),
            profile: ScanProfile::Custom,
            timeout_ms: 500,
            max_concurrency: 2,
            selected_ports: vec![22, 80, 443, 8080, 9000],
            started_at_unix_ms: 1,
            finished_at_unix_ms: 10,
            elapsed_ms: 9,
            state: r4_domain::ScanLifecycle::Cancelled,
            cancelled: true,
            ports: vec![
                r4_domain::PortResult {
                    target: "127.0.0.1".parse().unwrap(),
                    port: 80,
                    status: PortStatus::Open,
                    elapsed_ms: 1,
                },
                r4_domain::PortResult {
                    target: "127.0.0.1".parse().unwrap(),
                    port: 22,
                    status: PortStatus::Closed,
                    elapsed_ms: 1,
                },
                r4_domain::PortResult {
                    target: "127.0.0.1".parse().unwrap(),
                    port: 443,
                    status: PortStatus::TimedOut,
                    elapsed_ms: 5,
                },
            ],
        };
        let summary = summarize_scan(&scan);
        assert_eq!(
            summary,
            ScanSummary {
                open_ports: vec![80],
                closed: 1,
                timed_out: 1,
                unknown: 0,
                unobserved: 2,
            }
        );
    }

    #[test]
    fn formats_service_detection_without_debug_wrappers() {
        let detection = ServiceDetection {
            target: "127.0.0.1".parse().unwrap(),
            port: 22,
            service: Some("ssh".to_owned()),
            product: Some("OpenSSH".to_owned()),
            version: Some("9.6".to_owned()),
            confidence: 90,
        };
        assert_eq!(
            format_service_detection(&detection),
            "127.0.0.1:22 — ssh (OpenSSH 9.6) (confiance 90%)"
        );

        let unknown = ServiceDetection {
            target: "127.0.0.1".parse().unwrap(),
            port: 9999,
            service: None,
            product: None,
            version: None,
            confidence: 20,
        };
        assert_eq!(
            format_service_detection(&unknown),
            "127.0.0.1:9999 — non identifié (confiance 20%)"
        );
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

    #[test]
    fn resolves_scan_defaults_from_config_without_overriding_cli_flags() {
        let mut config = AppConfig::default();
        config.set_value("default_profile", "standard").unwrap();
        config.set_value("default_timeout_ms", "2000").unwrap();
        config.set_value("default_concurrency", "8").unwrap();

        assert_eq!(
            resolve_scan_defaults(None, None, None, &config),
            (ProfileArg::Standard, 2000, 8)
        );
        assert_eq!(
            resolve_scan_defaults(Some(ProfileArg::Quick), Some(500), Some(4), &config),
            (ProfileArg::Quick, 500, 4)
        );
    }

    #[test]
    fn builds_and_parses_nvidia_ai_payloads_and_local_port_explanations() {
        let payload = build_nvidia_payload("meta/llama-3.1-8b-instruct", "test prompt");
        assert_eq!(payload["model"], "meta/llama-3.1-8b-instruct");
        assert_eq!(payload["messages"][1]["content"], "test prompt");

        let content =
            extract_nvidia_content(r#"{"choices":[{"message":{"content":"Résumé défensif."}}]}"#)
                .unwrap();
        assert_eq!(content, "Résumé défensif.");
        assert!(extract_nvidia_content("{}").is_err());

        assert!(explain_port_locally(22).contains("SSH"));
        assert!(explain_port_locally(5432).contains("PostgreSQL"));
    }
}

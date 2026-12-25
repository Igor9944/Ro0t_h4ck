//! Human-readable and machine-readable reports for persisted scan observations.

use r4_domain::{
    HostAvailability,
    console::{HostScan, ObservedPortState, ScanOutcome},
};
use r4_storage::ScanRecord;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};
use thiserror::Error;

/// Supported report output formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFormat {
    Json,
    Text,
    Html,
    /// Documented Nmap-like XML subset (Ro0t extension fields included).
    Xml,
    /// Plain Nmap-like line output.
    Normal,
    /// Tabular grepable output (`Host:` lines).
    Grepable,
    Csv,
}

impl ReportFormat {
    /// Parse a user-facing format name or alias.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "json" => Some(Self::Json),
            "text" | "txt" => Some(Self::Text),
            "html" | "htm" => Some(Self::Html),
            "xml" => Some(Self::Xml),
            "normal" | "nmap" => Some(Self::Normal),
            "grepable" | "grep" | "gnmap" => Some(Self::Grepable),
            "csv" => Some(Self::Csv),
            _ => None,
        }
    }

    /// File extension used for downloaded reports.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Text => "txt",
            Self::Html => "html",
            Self::Xml => "xml",
            Self::Normal => "nmap.txt",
            Self::Grepable => "gnmap.txt",
            Self::Csv => "csv",
        }
    }

    /// HTTP content type for inline or downloaded reports.
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Json => "application/json; charset=utf-8",
            Self::Text | Self::Normal | Self::Grepable => "text/plain; charset=utf-8",
            Self::Html => "text/html; charset=utf-8",
            Self::Xml => "application/xml; charset=utf-8",
            Self::Csv => "text/csv; charset=utf-8",
        }
    }
}

/// Report rendering or file output failed.
#[derive(Debug, Error)]
pub enum ReportError {
    /// JSON serialization failed.
    #[error("could not serialize report: {0}")]
    Json(#[from] serde_json::Error),
    /// Output file could not be created or written.
    #[error("could not write report to {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// Render one legacy persisted scan without adding inferred findings.
pub fn render(scan: &ScanRecord, format: ReportFormat) -> Result<String, ReportError> {
    match format {
        ReportFormat::Json => Ok(serde_json::to_string_pretty(scan)?),
        ReportFormat::Text => Ok(render_text(scan)),
        ReportFormat::Html => Ok(render_html(scan)),
        other => render_outcome(&r4_storage::outcome_from_legacy(scan), other, None),
    }
}

/// Render one structured scan outcome, optionally restricted to one host.
pub fn render_outcome(
    outcome: &ScanOutcome,
    format: ReportFormat,
    host_filter: Option<&str>,
) -> Result<String, ReportError> {
    let filter = host_filter
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase);
    let hosts: Vec<&HostScan> = outcome
        .hosts
        .iter()
        .filter(|host| {
            filter.as_ref().is_none_or(|needle| {
                host.ip.to_string().contains(needle)
                    || host
                        .hostname
                        .as_deref()
                        .is_some_and(|name| name.to_ascii_lowercase().contains(needle))
            })
        })
        .collect();
    match format {
        ReportFormat::Json => {
            if filter.is_some() {
                let mut filtered = outcome.clone();
                filtered.hosts = hosts.into_iter().cloned().collect();
                Ok(serde_json::to_string_pretty(&filtered)?)
            } else {
                Ok(serde_json::to_string_pretty(outcome)?)
            }
        }
        ReportFormat::Text => Ok(render_outcome_text(outcome, &hosts)),
        ReportFormat::Html => Ok(render_outcome_html(outcome, &hosts)),
        ReportFormat::Xml => Ok(render_outcome_xml(outcome, &hosts)),
        ReportFormat::Normal => Ok(render_outcome_normal(outcome, &hosts)),
        ReportFormat::Grepable => Ok(render_outcome_grepable(outcome, &hosts)),
        ReportFormat::Csv => Ok(render_outcome_csv(&hosts)),
    }
}

/// Create a new report file without overwriting an existing path.
pub fn write_new(
    scan: &ScanRecord,
    format: ReportFormat,
    path: impl AsRef<Path>,
) -> Result<PathBuf, ReportError> {
    let path = path.as_ref();
    let content = render(scan, format)?;
    write_content_new(&content, path)
}

/// Create a new report file from a structured outcome without overwriting.
pub fn write_outcome_new(
    outcome: &ScanOutcome,
    format: ReportFormat,
    host_filter: Option<&str>,
    path: impl AsRef<Path>,
) -> Result<PathBuf, ReportError> {
    let path = path.as_ref();
    let content = render_outcome(outcome, format, host_filter)?;
    write_content_new(&content, path)
}

fn write_content_new(content: &str, path: &Path) -> Result<PathBuf, ReportError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| ReportError::Io {
            path: parent.to_owned(),
            source,
        })?;
    }

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|source| ReportError::Io {
            path: path.to_owned(),
            source,
        })?;

    if let Err(source) = file.write_all(content.as_bytes()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(ReportError::Io {
            path: path.to_owned(),
            source,
        });
    }
    if let Err(source) = file.flush() {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(ReportError::Io {
            path: path.to_owned(),
            source,
        });
    }
    Ok(path.to_owned())
}

fn availability_label(availability: HostAvailability) -> &'static str {
    match availability {
        HostAvailability::Available => "up",
        HostAvailability::Uncertain => "uncertain",
        HostAvailability::NotObserved => "unknown",
    }
}

fn port_state_label(state: ObservedPortState) -> &'static str {
    match state {
        ObservedPortState::Open => "open",
        ObservedPortState::Closed => "closed",
        ObservedPortState::Filtered => "filtered",
        ObservedPortState::TimedOut => "timed_out",
        ObservedPortState::OpenOrFiltered => "open|filtered",
        ObservedPortState::Unknown => "unknown",
    }
}

fn all_ports(host: &HostScan) -> Vec<&r4_domain::console::PortObservation> {
    host.tcp_ports.iter().chain(host.udp_ports.iter()).collect()
}

fn render_outcome_text(outcome: &ScanOutcome, hosts: &[&HostScan]) -> String {
    let mut output = format!(
        "Ro0t Security Console — Rapport d'observations\n\
         Scan : {}\n\
         Type : {}\n\
         Cible : {}\n\
         Politique : {}\n\
         État : {}\n\
         Début (Unix ms) : {}\n\
         Fin (Unix ms) : {}\n\
         Durée : {} ms\n\
         Timeout : {} ms\n\
         Concurrence maximale : {}\n\
         Ports sélectionnés : {}\n\
         Hôtes : {} (actifs observés : {})\n\
         Ports ouverts : {}\n\
         Services détectés : {}\n\n",
        outcome.scan_id,
        outcome.kind.as_str(),
        outcome.target_spec,
        outcome.policy.as_str(),
        outcome.state.as_str(),
        outcome.started_at_unix_ms,
        outcome.finished_at_unix_ms,
        outcome.elapsed_ms,
        outcome.config.timeout_ms,
        outcome.config.max_concurrency,
        outcome.config.ports.len(),
        hosts.len(),
        hosts
            .iter()
            .filter(|host| host.availability == HostAvailability::Available)
            .count(),
        hosts
            .iter()
            .map(|host| host.open_port_count())
            .sum::<usize>(),
        hosts.iter().map(|host| host.services.len()).sum::<usize>(),
    );
    if !outcome.warnings.is_empty() {
        output.push_str("Avertissements\n");
        for warning in &outcome.warnings {
            output.push_str(&format!("- {warning}\n"));
        }
        output.push('\n');
    }
    if !outcome.errors.is_empty() {
        output.push_str("Erreurs\n");
        for error in &outcome.errors {
            output.push_str(&format!("- {error}\n"));
        }
        output.push('\n');
    }
    for host in hosts {
        let name = host
            .hostname
            .as_deref()
            .map(|name| format!(" ({name})"))
            .unwrap_or_default();
        output.push_str(&format!(
            "Hôte {} {}{}\n",
            host.ip,
            availability_label(host.availability),
            name
        ));
        for port in all_ports(host) {
            output.push_str(&format!(
                "  {}/{} — {} ({}) {} ms{}\n",
                port.port,
                port.protocol,
                port_state_label(port.state),
                port.reason.as_deref().unwrap_or("sans motif"),
                port.elapsed_ms,
                if port.reason.is_none() && port.port == 0 {
                    " [non observé]"
                } else {
                    ""
                }
            ));
        }
        for service in &host.services {
            let name = service.name.as_deref().unwrap_or("inconnu");
            let product = service.product.as_deref().unwrap_or("-");
            let version = service.version.as_deref().unwrap_or("-");
            output.push_str(&format!(
                "  Service {}/{}: {} {} {} (confiance {}%, méthode {})\n",
                service.port,
                service.protocol,
                name,
                product,
                version,
                service.confidence,
                service.method
            ));
            if let Some(banner) = service.banner.as_deref() {
                output.push_str(&format!("    Bannière : {}\n", banner.replace('\n', " ")));
            }
        }
        if let Some(os) = &host.os {
            output.push_str(&format!(
                "  OS : {} {} (précision {}%, méthode {})\n",
                os.family.as_deref().unwrap_or("inconnu"),
                os.generation.as_deref().unwrap_or(""),
                os.accuracy,
                os.method
            ));
            if let Some(notes) = os.notes.as_deref() {
                output.push_str(&format!("    Note : {notes}\n"));
            }
        }
        for script in &host.scripts {
            let port = script
                .port
                .map(|port| format!("/{port}"))
                .unwrap_or_default();
            match script.error.as_deref() {
                Some(error) => output.push_str(&format!(
                    "  Script {}{} — ERREUR : {}\n",
                    script.id, port, error
                )),
                None => output.push_str(&format!(
                    "  Script {}{} — {}\n",
                    script.id,
                    port,
                    script.output.replace('\n', " | ")
                )),
            }
        }
        for error in &host.errors {
            output.push_str(&format!("  Erreur hôte : {error}\n"));
        }
        output.push('\n');
    }
    output.push_str(
        "Les états reflètent uniquement les observations du moteur; les services, systèmes et \
         scripts sont des heuristiques explicitement étiquetées (aucune parité Nmap complète).\n",
    );
    output
}

fn render_outcome_html(outcome: &ScanOutcome, hosts: &[&HostScan]) -> String {
    let mut rows = String::new();
    for host in hosts {
        for port in all_ports(host) {
            rows.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                escape_html(&host.ip.to_string()),
                port.protocol,
                port.port,
                port_state_label(port.state),
                escape_html(port.reason.as_deref().unwrap_or("")),
                port.elapsed_ms
            ));
        }
    }
    let mut service_rows = String::new();
    for host in hosts {
        for service in &host.services {
            service_rows.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}%</td><td>{}</td></tr>",
                escape_html(&host.ip.to_string()),
                service.port,
                escape_html(service.name.as_deref().unwrap_or("")),
                escape_html(service.product.as_deref().unwrap_or("")),
                escape_html(service.version.as_deref().unwrap_or("")),
                service.confidence,
                escape_html(&service.method)
            ));
        }
    }
    let mut os_section = String::new();
    for host in hosts {
        if let Some(os) = &host.os {
            os_section.push_str(&format!(
                "<li>{} : {} {} — {}% ({}) {}</li>",
                escape_html(&host.ip.to_string()),
                escape_html(os.family.as_deref().unwrap_or("inconnu")),
                escape_html(os.generation.as_deref().unwrap_or("")),
                os.accuracy,
                escape_html(&os.method),
                escape_html(os.notes.as_deref().unwrap_or(""))
            ));
        }
    }
    let mut scripts_section = String::new();
    for host in hosts {
        for script in &host.scripts {
            let status = script
                .error
                .as_deref()
                .map(|error| format!("ERREUR : {error}"))
                .unwrap_or_else(|| script.output.clone());
            scripts_section.push_str(&format!(
                "<li>{} {}{} : {}</li>",
                escape_html(&host.ip.to_string()),
                escape_html(&script.id),
                script
                    .port
                    .map(|port| format!("/{port}"))
                    .unwrap_or_default(),
                escape_html(&status)
            ));
        }
    }
    format!(
        "<!doctype html>\n<html lang=\"fr\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Rapport Ro0t Security Console {}</title>\
         <style>body{{font:16px system-ui,sans-serif;max-width:76rem;margin:2rem auto;padding:0 1rem}}\
         table{{border-collapse:collapse;width:100%;margin:1rem 0}}th,td{{border:1px solid #bbb;padding:.4rem;text-align:left}}\
         code{{overflow-wrap:anywhere}}</style></head><body>\
         <h1>Rapport d'observations — Ro0t Security Console</h1>\
         <dl><dt>Scan</dt><dd><code>{}</code></dd>\
         <dt>Type</dt><dd>{}</dd><dt>Cible</dt><dd>{}</dd><dt>Politique</dt><dd>{}</dd>\
         <dt>État</dt><dd>{}</dd><dt>Durée</dt><dd>{} ms</dd>\
         <dt>Timeout</dt><dd>{} ms</dd><dt>Concurrence maximale</dt><dd>{}</dd>\
         <dt>Hôtes</dt><dd>{}</dd>\
         <dt>Début (Unix ms)</dt><dd>{}</dd><dt>Fin (Unix ms)</dt><dd>{}</dd></dl>\
         <h2>Ports observés</h2>\
         <table><thead><tr><th>Hôte</th><th>Protocole</th><th>Port</th><th>État</th><th>Motif</th><th>Durée</th>\
         </tr></thead><tbody>{}</tbody></table>\
         <h2>Services détectés</h2>\
         <table><thead><tr><th>Hôte</th><th>Port</th><th>Service</th><th>Produit</th><th>Version</th><th>Confiance</th><th>Méthode</th>\
         </tr></thead><tbody>{}</tbody></table>\
         <h2>Systèmes (heuristique)</h2><ul>{}</ul>\
         <h2>Scripts</h2><ul>{}</ul>\
         <p>Les états reflètent uniquement les observations du moteur; aucune vulnérabilité \
         n'est déduite et aucune parité Nmap complète n'est revendiquée.</p></body></html>\n",
        outcome.scan_id,
        outcome.scan_id,
        outcome.kind.as_str(),
        escape_html(&outcome.target_spec),
        outcome.policy.as_str(),
        outcome.state.as_str(),
        outcome.elapsed_ms,
        outcome.config.timeout_ms,
        outcome.config.max_concurrency,
        hosts.len(),
        outcome.started_at_unix_ms,
        outcome.finished_at_unix_ms,
        rows,
        service_rows,
        os_section,
        scripts_section
    )
}

/// Render a documented Nmap-like XML subset. This is intentionally not a
/// complete Nmap XML compatibility layer.
fn render_outcome_xml(outcome: &ScanOutcome, hosts: &[&HostScan]) -> String {
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!-- Ro0t Security Console: documented subset of Nmap-like XML, not full Nmap compatibility -->\n\
         <nmaprun scanner=\"ro0t\" args=\"{}\" start=\"{}\" startstr=\"{}\" version=\"0.2.0\" xmloutputversion=\"1.05\">\n\
         <scaninfo type=\"{}\" protocol=\"{}\" numservices=\"{}\"/>\n",
        escape_xml(&format!(
            "ro0t {} {}",
            outcome.kind.as_str(),
            outcome.target_spec
        )),
        outcome.started_at_unix_ms / 1000,
        outcome.started_at_unix_ms / 1000,
        outcome.kind.as_str(),
        outcome.config.protocol.as_str(),
        outcome.config.ports.len()
    );
    let mut up = 0usize;
    for host in hosts {
        let is_up = host.availability == HostAvailability::Available;
        if is_up {
            up += 1;
        }
        let addr_type = if host.ip.is_ipv4() { "ipv4" } else { "ipv6" };
        xml.push_str(&format!(
            "<host><status state=\"{}\" reason=\"observed\"/><address addr=\"{}\" addrtype=\"{}\"/>",
            availability_label(host.availability),
            escape_xml(&host.ip.to_string()),
            addr_type
        ));
        if let Some(name) = host.hostname.as_deref() {
            xml.push_str(&format!(
                "<hostnames><hostname name=\"{}\" type=\"PTR\"/></hostnames>",
                escape_xml(name)
            ));
        }
        xml.push_str("<ports>");
        for port in all_ports(host) {
            xml.push_str(&format!(
                "<port protocol=\"{}\" portid=\"{}\"><state state=\"{}\" reason=\"{}\" reason_ttl=\"0\"/>",
                escape_xml(&port.protocol),
                port.port,
                port_state_label(port.state),
                escape_xml(port.reason.as_deref().unwrap_or("observed"))
            ));
            if let Some(service) = host
                .services
                .iter()
                .find(|service| service.port == port.port && service.protocol == port.protocol)
            {
                xml.push_str(&format!(
                    "<service name=\"{}\" product=\"{}\" version=\"{}\" method=\"{}\" conf=\"{}\"/>",
                    escape_xml(service.name.as_deref().unwrap_or("unknown")),
                    escape_xml(service.product.as_deref().unwrap_or("")),
                    escape_xml(service.version.as_deref().unwrap_or("")),
                    escape_xml(&service.method),
                    service.confidence
                ));
            }
            for script in host
                .scripts
                .iter()
                .filter(|script| script.port == Some(port.port))
            {
                xml.push_str(&format!(
                    "<script id=\"{}\" output=\"{}\"/>",
                    escape_xml(&script.id),
                    escape_xml(script.error.as_deref().unwrap_or(&script.output))
                ));
            }
            xml.push_str("</port>");
        }
        xml.push_str("</ports>");
        if let Some(os) = &host.os {
            xml.push_str(&format!(
                "<os><osmatch name=\"{}\" accuracy=\"{}\" method=\"{}\"/></os>",
                escape_xml(os.family.as_deref().unwrap_or("unknown")),
                os.accuracy,
                escape_xml(&os.method)
            ));
        }
        xml.push_str("</host>\n");
    }
    xml.push_str(&format!(
        "<runstats><finished time=\"{}\" elapsed=\"{}.{:03}\" exit=\"success\"/><hosts up=\"{}\" down=\"0\" total=\"{}\"/></runstats>\n</nmaprun>\n",
        outcome.finished_at_unix_ms / 1000,
        outcome.elapsed_ms / 1000,
        outcome.elapsed_ms % 1000,
        up,
        hosts.len()
    ));
    xml
}

fn render_outcome_normal(outcome: &ScanOutcome, hosts: &[&HostScan]) -> String {
    let mut output = format!(
        "# ro0t scan {} ({}) — {} target(s), état {}\n",
        outcome.scan_id,
        outcome.kind.as_str(),
        hosts.len(),
        outcome.state.as_str()
    );
    for host in hosts {
        if host.availability == HostAvailability::NotObserved && host.tcp_ports.is_empty() {
            output.push_str(&format!("Host {} is unknown (not observed)\n", host.ip));
            continue;
        }
        let name = host
            .hostname
            .as_deref()
            .map(|name| format!(" ({name})"))
            .unwrap_or_default();
        output.push_str(&format!(
            "Host {} is {}{}\n",
            host.ip,
            availability_label(host.availability),
            name
        ));
        for port in all_ports(host) {
            let service = host
                .services
                .iter()
                .find(|service| service.port == port.port && service.protocol == port.protocol);
            let service_name = service.and_then(|s| s.name.as_deref()).unwrap_or("");
            let product = service.and_then(|s| s.product.as_deref()).unwrap_or("");
            let version = service.and_then(|s| s.version.as_deref()).unwrap_or("");
            let suffix = if product.is_empty() && version.is_empty() {
                String::new()
            } else {
                format!(" {product} {version}").trim_end().to_owned()
            };
            output.push_str(&format!(
                "{}/{} {} {}{}\n",
                port.port,
                port.protocol,
                port_state_label(port.state),
                service_name,
                suffix
            ));
        }
        if let Some(os) = &host.os {
            output.push_str(&format!(
                "OS estimate: {} ({}%) via {}\n",
                os.family.as_deref().unwrap_or("unknown"),
                os.accuracy,
                os.method
            ));
        }
        for script in &host.scripts {
            output.push_str(&format!(
                "|_ {}: {}\n",
                script.id,
                script
                    .error
                    .as_deref()
                    .unwrap_or(&script.output)
                    .replace('\n', " | ")
            ));
        }
    }
    output
}

fn render_outcome_grepable(outcome: &ScanOutcome, hosts: &[&HostScan]) -> String {
    let mut output = format!(
        "# ro0t scan {} ({}) state={}\n",
        outcome.scan_id,
        outcome.kind.as_str(),
        outcome.state.as_str()
    );
    for host in hosts {
        let name = host
            .hostname
            .as_deref()
            .map(|name| format!(" ({name})"))
            .unwrap_or_default();
        output.push_str(&format!(
            "Host: {} {}\tStatus: {}\n",
            host.ip,
            name.trim(),
            availability_label(host.availability)
        ));
        let ports = all_ports(host)
            .iter()
            .map(|port| {
                let service = host
                    .services
                    .iter()
                    .find(|service| service.port == port.port && service.protocol == port.protocol);
                format!(
                    "{}/{}/{}/{}/{}/{}/{}/",
                    port.port,
                    port_state_label(port.state),
                    port.protocol,
                    port.reason.as_deref().unwrap_or(""),
                    service.and_then(|s| s.name.as_deref()).unwrap_or(""),
                    service.and_then(|s| s.product.as_deref()).unwrap_or(""),
                    service.and_then(|s| s.version.as_deref()).unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        if !ports.is_empty() {
            output.push_str(&format!("Host: {}\tPorts: {}\n", host.ip, ports));
        }
        if let Some(os) = &host.os {
            output.push_str(&format!(
                "Host: {}\tOS: {} ({})\n",
                host.ip,
                os.family.as_deref().unwrap_or("unknown"),
                os.accuracy
            ));
        }
    }
    output
}

fn render_outcome_csv(hosts: &[&HostScan]) -> String {
    let mut output = String::from(
        "host,hostname,host_status,protocol,port,state,reason,service,product,version,confidence,method,elapsed_ms\n",
    );
    for host in hosts {
        for port in all_ports(host) {
            let service = host
                .services
                .iter()
                .find(|service| service.port == port.port && service.protocol == port.protocol);
            output.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                csv_field(&host.ip.to_string()),
                csv_field(host.hostname.as_deref().unwrap_or("")),
                availability_label(host.availability),
                csv_field(&port.protocol),
                port.port,
                port_state_label(port.state),
                csv_field(port.reason.as_deref().unwrap_or("")),
                csv_field(service.and_then(|s| s.name.as_deref()).unwrap_or("")),
                csv_field(service.and_then(|s| s.product.as_deref()).unwrap_or("")),
                csv_field(service.and_then(|s| s.version.as_deref()).unwrap_or("")),
                service.map(|s| s.confidence).unwrap_or(0),
                csv_field(service.map(|s| s.method.as_str()).unwrap_or("")),
                port.elapsed_ms
            ));
        }
    }
    output
}

fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn render_text(scan: &ScanRecord) -> String {
    let mut output = format!(
        "Ro0t_CLI — Rapport d'observations TCP\n\
         Scan : {}\n\
         Cible : {}\n\
         Profil : {:?}\n\
         État : {:?}\n\
         Début (Unix ms) : {}\n\
         Fin (Unix ms) : {}\n\
         Durée : {} ms\n\
         Timeout : {} ms\n\
         Concurrence maximale : {}\n\
         Ports sélectionnés : {}\n\
         Annulé : {}\n\
         Ports observés : {}\n\n\
         Résultats\n",
        scan.id,
        scan.target,
        scan.profile,
        scan.state,
        scan.started_at_unix_ms,
        scan.finished_at_unix_ms,
        scan.elapsed_ms,
        scan.timeout_ms,
        scan.max_concurrency,
        scan.selected_ports
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(","),
        scan.cancelled,
        scan.ports.len()
    );

    for result in &scan.ports {
        output.push_str(&format!(
            "{}:{} — {:?} ({} ms)\n",
            result.target, result.port, result.status, result.elapsed_ms
        ));
    }
    output.push_str(
        "\nLes états reflètent uniquement les observations du moteur; aucune vulnérabilité ou \
         version de service n'est déduite.\n",
    );
    output
}

fn render_html(scan: &ScanRecord) -> String {
    let selected_ports = scan
        .selected_ports
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let rows = scan
        .ports
        .iter()
        .map(|result| {
            format!(
                "<tr><td>{}</td><td>{}</td><td>{:?}</td><td>{} ms</td></tr>",
                escape_html(&result.target.to_string()),
                result.port,
                result.status,
                result.elapsed_ms
            )
        })
        .collect::<String>();

    format!(
        "<!doctype html>\n<html lang=\"fr\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Rapport Ro0t_CLI {}</title>\
         <style>body{{font:16px system-ui,sans-serif;max-width:70rem;margin:2rem auto;padding:0 1rem}}\
         table{{border-collapse:collapse;width:100%}}th,td{{border:1px solid #bbb;padding:.5rem;text-align:left}}\
         code{{overflow-wrap:anywhere}}</style></head><body>\
         <h1>Rapport d'observations TCP</h1>\
         <dl><dt>Scan</dt><dd><code>{}</code></dd>\
         <dt>Cible</dt><dd>{}</dd><dt>Profil</dt><dd>{:?}</dd>\
         <dt>État</dt><dd>{:?}</dd><dt>Annulé</dt><dd>{}</dd>\
         <dt>Durée</dt><dd>{} ms</dd>\
         <dt>Timeout</dt><dd>{} ms</dd>\
         <dt>Concurrence maximale</dt><dd>{}</dd>\
         <dt>Ports sélectionnés</dt><dd>{}</dd>\
         <dt>Début (Unix ms)</dt><dd>{}</dd><dt>Fin (Unix ms)</dt><dd>{}</dd></dl>\
         <table><thead><tr><th>Cible</th><th>Port TCP</th><th>Observation</th><th>Durée</th>\
         </tr></thead><tbody>{}</tbody></table>\
         <p>Les états reflètent uniquement les observations du moteur; aucune vulnérabilité \
         ou version de service n'est déduite.</p></body></html>\n",
        scan.id,
        scan.id,
        escape_html(&scan.target.to_string()),
        scan.profile,
        scan.state,
        if scan.cancelled { "oui" } else { "non" },
        scan.elapsed_ms,
        scan.timeout_ms,
        scan.max_concurrency,
        selected_ports,
        scan.started_at_unix_ms,
        scan.finished_at_unix_ms,
        rows
    )
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn escape_xml(value: &str) -> String {
    escape_html(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use r4_domain::{
        PortResult, PortStatus, ScanLifecycle, ScanProfile,
        console::{
            ConsoleJobKind, OsObservation, PortObservation, ScanJobConfig, ScanOutcomeState,
            ScanProtocol, ScriptObservation, ServiceObservation, TargetPolicy,
        },
    };
    use std::{fs, net::IpAddr, time::SystemTime};
    use uuid::Uuid;

    fn sample_scan() -> ScanRecord {
        ScanRecord {
            id: Uuid::new_v4(),
            target: IpAddr::from([127, 0, 0, 1]),
            profile: ScanProfile::Custom,
            timeout_ms: 500,
            max_concurrency: 2,
            selected_ports: vec![8080],
            started_at_unix_ms: 1_000,
            finished_at_unix_ms: 1_250,
            elapsed_ms: 250,
            state: ScanLifecycle::Completed,
            cancelled: false,
            ports: vec![PortResult {
                target: IpAddr::from([127, 0, 0, 1]),
                port: 8080,
                status: PortStatus::Open,
                elapsed_ms: 2,
            }],
        }
    }

    fn sample_outcome() -> ScanOutcome {
        let ip = IpAddr::from([127, 0, 0, 1]);
        let mut host = HostScan::new(ip);
        host.availability = HostAvailability::Available;
        host.hostname = Some("localhost".to_owned());
        host.tcp_ports.push(PortObservation {
            port: 8080,
            protocol: "tcp".to_owned(),
            state: ObservedPortState::Open,
            reason: Some("connexion TCP établie".to_owned()),
            elapsed_ms: 3,
        });
        host.services.push(ServiceObservation {
            port: 8080,
            protocol: "tcp".to_owned(),
            name: Some("http".to_owned()),
            product: Some("Demo <Server>".to_owned()),
            version: Some("1.0".to_owned()),
            extra_info: None,
            confidence: 85,
            method: "banner".to_owned(),
            banner: Some("HTTP/1.1 200 OK".to_owned()),
        });
        host.os = Some(OsObservation {
            family: Some("Windows".to_owned()),
            generation: None,
            device_type: Some("station de travail".to_owned()),
            accuracy: 90,
            method: "plateforme locale (loopback)".to_owned(),
            notes: None,
        });
        host.scripts.push(ScriptObservation {
            id: "ro0t-http-title".to_owned(),
            port: Some(8080),
            categories: vec!["default".to_owned()],
            output: "HTTP 200 - titre: Démo".to_owned(),
            error: None,
            elapsed_ms: 5,
        });
        ScanOutcome {
            scan_id: Uuid::new_v4(),
            job_id: None,
            kind: ConsoleJobKind::ServiceScan,
            state: ScanOutcomeState::Completed,
            cancelled: false,
            target_spec: "127.0.0.1".to_owned(),
            targets: vec![ip],
            policy: TargetPolicy::LoopbackOnly,
            config: ScanJobConfig {
                kind: ConsoleJobKind::ServiceScan,
                target_spec: "127.0.0.1".to_owned(),
                targets: vec![ip],
                exclude_targets: String::new(),
                policy: TargetPolicy::LoopbackOnly,
                profile: "quick".to_owned(),
                ports: vec![8080],
                port_spec: "8080".to_owned(),
                exclude_ports: String::new(),
                protocol: ScanProtocol::Tcp,
                timeout_ms: 500,
                max_concurrency: 2,
                retries: 0,
                delay_ms: 0,
                resolve_dns: false,
                service_detection: true,
                os_detection: true,
                scan_method: "connect".to_owned(),
                scripts: Vec::new(),
                script_categories: Vec::new(),
                script_args: String::new(),
                intensity: 3,
                source_ip: None,
            },
            started_at_unix_ms: 1_000,
            finished_at_unix_ms: 1_250,
            elapsed_ms: 250,
            hosts: vec![host],
            warnings: vec!["avertissement de test".to_owned()],
            errors: Vec::new(),
        }
    }

    #[test]
    fn text_and_json_reports_include_only_observed_data() {
        let scan = sample_scan();
        let text = render(&scan, ReportFormat::Text).unwrap();
        assert!(text.contains("127.0.0.1:8080 — Open"));
        assert!(text.contains("aucune vulnérabilité"));

        let json = render(&scan, ReportFormat::Json).unwrap();
        assert!(json.contains("\"status\": \"Open\""));
        assert!(!json.contains("vulnerability"));
    }

    #[test]
    fn html_report_contains_observed_rows_and_escapes_html_text() {
        let scan = sample_scan();
        let html = render(&scan, ReportFormat::Html).unwrap();
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("<td>8080</td>"));
        assert!(html.contains("<dt>Timeout</dt><dd>500 ms</dd>"));
        assert!(html.contains("<dt>Concurrence maximale</dt><dd>2</dd>"));
        assert!(html.contains("<dt>Annulé</dt><dd>non</dd>"));
        assert_eq!(
            escape_html("<script x='&'>"),
            "&lt;script x=&#39;&amp;&#39;&gt;"
        );
    }

    #[test]
    fn output_does_not_overwrite_existing_reports() {
        let unique = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("ro0t-report-{unique}.txt"));
        write_new(&sample_scan(), ReportFormat::Text, &path).unwrap();
        assert!(write_new(&sample_scan(), ReportFormat::Text, &path).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn outcome_formats_render_structured_observations_and_filter_hosts() {
        let outcome = sample_outcome();
        let text = render_outcome(&outcome, ReportFormat::Text, None).unwrap();
        assert!(text.contains("Demo <Server> 1.0"));
        assert!(text.contains("ro0t-http-title"));
        assert!(text.contains("plateforme locale"));

        let html = render_outcome(&outcome, ReportFormat::Html, None).unwrap();
        assert!(html.contains("Demo &lt;Server&gt;"));
        assert!(html.contains("report") || html.contains("Rapport"));

        let xml = render_outcome(&outcome, ReportFormat::Xml, None).unwrap();
        assert!(xml.starts_with("<?xml"));
        assert!(xml.contains("<port protocol=\"tcp\" portid=\"8080\">"));
        assert!(xml.contains("state=\"open\""));
        assert!(xml.contains("<script id=\"ro0t-http-title\""));
        assert!(xml.contains("Demo &lt;Server&gt;"));

        let normal = render_outcome(&outcome, ReportFormat::Normal, None).unwrap();
        assert!(normal.contains("8080/tcp open http"));
        assert!(normal.contains("OS estimate: Windows"));

        let grep = render_outcome(&outcome, ReportFormat::Grepable, None).unwrap();
        assert!(grep.contains("Host: 127.0.0.1 (localhost)\tStatus: up"));
        assert!(grep.contains("8080/open/tcp/"));

        let csv = render_outcome(&outcome, ReportFormat::Csv, None).unwrap();
        assert!(csv.starts_with("host,hostname,host_status"));
        assert!(csv.contains(",Demo <Server>,"));

        let filtered = render_outcome(&outcome, ReportFormat::Json, Some("10.0.0.1")).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&filtered).unwrap();
        assert!(parsed["hosts"].as_array().unwrap().is_empty());

        assert_eq!(ReportFormat::parse("XML"), Some(ReportFormat::Xml));
        assert_eq!(ReportFormat::parse("gnmap"), Some(ReportFormat::Grepable));
        assert_eq!(ReportFormat::parse("yaml"), None);
    }
}

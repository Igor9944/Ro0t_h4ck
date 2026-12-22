//! Human-readable and machine-readable reports for persisted scan observations.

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

/// Render one persisted scan without adding inferred findings.
pub fn render(scan: &ScanRecord, format: ReportFormat) -> Result<String, ReportError> {
    match format {
        ReportFormat::Json => Ok(serde_json::to_string_pretty(scan)?),
        ReportFormat::Text => Ok(render_text(scan)),
        ReportFormat::Html => Ok(render_html(scan)),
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

#[cfg(test)]
mod tests {
    use super::*;
    use r4_domain::{PortResult, PortStatus, ScanLifecycle, ScanProfile};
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
}

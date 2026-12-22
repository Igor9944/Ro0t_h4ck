//! Command-line argument types for Ro0t_CLI.

use clap::{Parser, Subcommand, ValueEnum};
use std::{net::IpAddr, path::PathBuf};
use uuid::Uuid;

/// Parsed application arguments.
#[derive(Debug, Parser)]
#[command(name = "ro0t", bin_name = "ro0t", version)]
#[command(about = "Scanner réseau Rust — les sondes actives sont limitées à localhost")]
pub struct Cli {
    /// Application command.
    #[command(subcommand)]
    pub command: Commands,
}

impl Cli {
    /// Parse process arguments.
    pub fn parse_args() -> Self {
        <Self as Parser>::parse()
    }
}

/// Available commands.
#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Afficher les capacités réellement vérifiées
    Doctor,
    /// Lister les interfaces locales, découvrir des hôtes ou sonder des ports UDP
    Discover {
        /// Mode de découverte : interfaces, hôtes ou udp
        #[arg(long, value_enum, default_value_t = DiscoverKind::Interfaces)]
        kind: DiscoverKind,
        /// Cible IP/CIDR (loopback uniquement pour les sondes actives)
        #[arg(long)]
        target: Option<IpAddr>,
        /// Ports à vérifier sur la cible loopback
        #[arg(long, default_value = "22,80,443,8080")]
        ports: String,
        /// Confirmer explicitement le plan affiché
        #[arg(long)]
        yes: bool,
    },
    /// Tester des ports TCP sur localhost
    Scan {
        /// Adresse loopback (127.0.0.0/8 ou ::1); les autres cibles sont refusées
        #[arg(long)]
        target: IpAddr,
        /// Type d'analyse
        #[arg(long, value_enum, default_value_t = ScanKind::Ports)]
        kind: ScanKind,
        /// Profil Quick ou Standard; Custom utilise --ports
        #[arg(long, value_enum, default_value_t = ProfileArg::Quick)]
        profile: ProfileArg,
        /// Liste ou plages de ports (ex. 22,80,8000-8010)
        #[arg(long)]
        ports: Option<String>,
        /// Délai par port en millisecondes
        #[arg(long, default_value_t = 800)]
        timeout_ms: u64,
        /// Nombre maximal de connexions simultanées (maximum 64)
        #[arg(long, default_value_t = 16)]
        concurrency: usize,
        /// Confirmer explicitement le plan affiché
        #[arg(long)]
        yes: bool,
    },
    /// Analyser un scan existant et produire des conclusions
    Analyze {
        /// Identifiant du scan à analyser
        #[arg(long)]
        scan: Uuid,
    },
    /// Évaluer la posture défensive d'une cible (non implémenté)
    Assess {
        /// Cible IP/CIDR à évaluer
        #[arg(long)]
        target: IpAddr,
        /// Confirmer explicitement le plan affiché
        #[arg(long)]
        yes: bool,
    },
    /// Afficher les derniers scans enregistrés
    History {
        /// Nombre maximal de scans à afficher (maximum 1000)
        #[arg(long, default_value_t = 10)]
        last: usize,
        /// Comparer deux Scan ID au lieu d'afficher la liste
        #[arg(long, num_args = 2, value_names = ["SCAN_ID_1", "SCAN_ID_2"])]
        compare: Option<Vec<Uuid>>,
    },
    /// Consulter les résultats persistés d'un scan
    Results {
        /// Identifiant du scan
        #[arg(long)]
        scan: Uuid,
    },
    /// Exporter un rapport d'un scan existant sans écraser de fichier
    Reports {
        /// Identifiant du scan à exporter
        #[arg(long)]
        scan: Uuid,
        /// Format du rapport
        #[arg(long, value_enum, default_value_t = ReportFormatArg::Text)]
        format: ReportFormatArg,
        /// Chemin de sortie; doit ne pas exister
        #[arg(long)]
        output: PathBuf,
    },
    /// Gérer la configuration persistante (non implémentée)
    Config {
        /// Clé de configuration à lire ou définir
        #[arg(long)]
        key: Option<String>,
        /// Valeur à définir pour la clé
        #[arg(long)]
        value: Option<String>,
    },
    /// Briefing, explication, statut ou configuration IA (NVIDIA optionnelle)
    Ai {
        /// Action IA : briefing, explain, status ou config
        #[arg(long, value_enum)]
        action: AiAction,
        /// Cible ou identifiant pour l'action
        #[arg(long)]
        target: Option<String>,
    },
    /// Afficher les paramètres (configuration non implémentée)
    Settings,
    /// Ouvrir l'interface terminal (TUI non implémentée)
    Tui,
    /// Vérifier la dernière version npm disponible
    Update,
}

/// Actions disponibles via la commande `ai`.
#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum AiAction {
    /// Générer un briefing de sécurité sur un scan ou une cible
    Briefing,
    /// Expliquer un résultat de scan ou une vulnérabilité
    Explain,
    /// Afficher le statut de l'intégration IA
    Status,
    /// Configurer l'intégration IA (non implémenté)
    Config,
}

/// Scan families exposed by the CLI.
#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum ScanKind {
    /// TCP Connect (localhost only).
    Ports,
    /// Service probing (not implemented).
    Services,
    /// OS fingerprinting (not implemented).
    Os,
    /// Vulnerability assessment (not implemented).
    Vulnerabilities,
    /// Complete audit (not implemented).
    Complete,
    /// UDP port probe (not implemented).
    Udp,
    /// Host discovery on a subnet (not implemented).
    Hosts,
}

/// Network discovery modes exposed by the CLI.
#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum DiscoverKind {
    /// List local interfaces without probing.
    Interfaces,
    /// Active host discovery on a subnet (not implemented).
    Hosts,
    /// UDP port probe on loopback (not implemented).
    Udp,
}

/// User-facing port-selection presets.
#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum ProfileArg {
    /// A small, common local-service set.
    Quick,
    /// A larger but still bounded common local-service set.
    Standard,
    /// Explicit ports supplied with `--ports`.
    Custom,
}

/// Supported report output formats.
#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum ReportFormatArg {
    Json,
    Text,
    Html,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{CommandFactory, Parser};

    #[test]
    fn parses_loopback_tcp_scan_options() {
        let cli = Cli::try_parse_from([
            "ro0t",
            "scan",
            "--target",
            "127.0.0.1",
            "--ports",
            "22,80-81",
            "--yes",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Scan {
                target: IpAddr::V4(_),
                yes: true,
                ..
            }
        ));
    }

    #[test]
    fn rejects_non_ip_target_at_argument_parsing() {
        assert!(Cli::try_parse_from(["ro0t", "scan", "--target", "example.org",]).is_err());
    }

    #[test]
    fn parses_result_lookup_and_report_export_options() {
        let scan_id = Uuid::new_v4().to_string();
        let result = Cli::try_parse_from(["ro0t", "results", "--scan", &scan_id]).unwrap();
        assert!(matches!(result.command, Commands::Results { .. }));

        let report = Cli::try_parse_from([
            "ro0t",
            "reports",
            "--scan",
            &scan_id,
            "--format",
            "html",
            "--output",
            "report.html",
        ])
        .unwrap();
        assert!(matches!(
            report.command,
            Commands::Reports {
                format: ReportFormatArg::Html,
                ..
            }
        ));
    }

    #[test]
    fn parses_history_comparison() {
        let first = Uuid::new_v4().to_string();
        let second = Uuid::new_v4().to_string();
        let cli = Cli::try_parse_from(["ro0t", "history", "--compare", &first, &second]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::History {
                compare: Some(ids),
                ..
            } if ids.len() == 2
        ));
    }

    #[test]
    fn exposes_version_and_update_command() {
        let version = Cli::try_parse_from(["ro0t", "--version"])
            .unwrap_err()
            .to_string();
        assert!(version.contains("ro0t "));

        assert!(matches!(
            Cli::try_parse_from(["ro0t", "update"]).unwrap().command,
            Commands::Update
        ));
    }

    #[test]
    fn public_help_uses_ro0t_regardless_of_the_executable_name() {
        let help = Cli::command().render_help().to_string();
        assert!(help.contains("Usage: ro0t"), "help was:\n{help}");
    }
}

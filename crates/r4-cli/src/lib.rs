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
        /// Adresse IP cible (loopback uniquement pour les sondes actives)
        #[arg(long)]
        target: Option<IpAddr>,
        /// Ports à vérifier sur la cible loopback
        #[arg(long, default_value = "22,80,443,8080")]
        ports: String,
        /// Confirmer explicitement le plan affiché
        #[arg(long)]
        yes: bool,
    },
    /// Analyser des ports ou lancer un moteur loopback sur localhost
    Scan {
        /// Adresse loopback (127.0.0.0/8 ou ::1); les autres cibles sont refusées
        #[arg(long)]
        target: IpAddr,
        /// Type d'analyse
        #[arg(long, value_enum, default_value_t = ScanKind::Ports)]
        kind: ScanKind,
        /// Profil Quick ou Standard; Custom utilise --ports (défaut issu de la config)
        #[arg(long, value_enum)]
        profile: Option<ProfileArg>,
        /// Liste ou plages de ports (ex. 22,80,8000-8010)
        #[arg(long)]
        ports: Option<String>,
        /// Délai par port en millisecondes (1 à 30000; défaut issu de la config)
        #[arg(long)]
        timeout_ms: Option<u64>,
        /// Nombre maximal de connexions simultanées (1 à 64; défaut issu de la config)
        #[arg(long)]
        concurrency: Option<usize>,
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
    /// Évaluer la posture défensive d'une cible loopback
    Assess {
        /// Adresse IP loopback à évaluer (127.0.0.0/8 ou ::1)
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
    /// Gérer la configuration persistante TOML (sans secrets)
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
        /// Scan ID (UUID) ou numéro de port pour l'action
        #[arg(long)]
        target: Option<String>,
        /// Confirmer explicitement l'envoi des données vers l'API NVIDIA
        #[arg(long)]
        yes: bool,
    },
    /// Afficher les paramètres locaux (config.toml)
    Settings,
    /// Ouvrir l'interface interactive dans le terminal
    Tui,
    /// Ouvrir la console locale Ro0t Security Console (127.0.0.1 uniquement)
    Dashboard {
        /// Port d'écoute sur 127.0.0.1 (0 = port éphémère; port suivant si occupé)
        #[arg(long, default_value_t = 3000)]
        port: u16,
        /// Ne pas ouvrir automatiquement le navigateur
        #[arg(long)]
        no_open: bool,
    },
    /// Arrêter proprement la console locale en cours d'exécution
    Stop {
        /// Interrompre aussi les tâches actives (refusé par défaut)
        #[arg(long)]
        force: bool,
    },
    /// Gérer le démarrage automatique facultatif du service local
    Autostart {
        /// Activer, désactiver ou consulter le démarrage automatique
        #[arg(long, value_enum, default_value_t = AutostartAction::Status)]
        action: AutostartAction,
    },
    /// Service local persistant et icône tray (commande interne lancée par `dashboard` ou l'autostart)
    #[command(name = "__serve", hide = true)]
    Serve {
        /// Port d'écoute sur 127.0.0.1 (0 = port éphémère; port suivant si occupé)
        #[arg(long, default_value_t = 3000)]
        port: u16,
    },
    /// Vérifier la dernière version npm disponible
    Update,
}

/// Actions de démarrage automatique facultatif.
#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum AutostartAction {
    Enable,
    Disable,
    Status,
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
    /// Service banner detection (localhost only).
    Services,
    /// Local platform OS heuristic (localhost only).
    Os,
    /// Defensive heuristic assessment on observed open ports (localhost only).
    Vulnerabilities,
    /// Consolidated loopback audit (interfaces, TCP, banners, local OS, heuristics).
    Complete,
    /// UDP port probe (localhost only).
    Udp,
    /// Host availability check (loopback probed; non-loopback reported Uncertain).
    Hosts,
}

/// Network discovery modes exposed by the CLI.
#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum DiscoverKind {
    /// List local interfaces without probing.
    Interfaces,
    /// Local interface enumeration, or loopback-only availability check with `--target`.
    Hosts,
    /// UDP port probe on loopback.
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
    Xml,
    Normal,
    Grepable,
    Csv,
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
    fn parses_dashboard_and_stop_commands() {
        let defaults = Cli::try_parse_from(["ro0t", "dashboard"]).unwrap();
        assert!(matches!(
            defaults.command,
            Commands::Dashboard {
                port: 3000,
                no_open: false
            }
        ));

        let custom =
            Cli::try_parse_from(["ro0t", "dashboard", "--port", "0", "--no-open"]).unwrap();
        assert!(matches!(
            custom.command,
            Commands::Dashboard {
                port: 0,
                no_open: true
            }
        ));

        let stop = Cli::try_parse_from(["ro0t", "stop", "--force"]).unwrap();
        assert!(matches!(stop.command, Commands::Stop { force: true }));
    }

    #[test]
    fn parses_extended_report_formats_and_console_service_commands() {
        let scan_id = Uuid::new_v4().to_string();
        for (raw, expected) in [
            ("xml", ReportFormatArg::Xml),
            ("normal", ReportFormatArg::Normal),
            ("grepable", ReportFormatArg::Grepable),
            ("csv", ReportFormatArg::Csv),
        ] {
            let cli = Cli::try_parse_from([
                "ro0t", "reports", "--scan", &scan_id, "--format", raw, "--output", "out",
            ])
            .unwrap();
            assert!(matches!(
                cli.command,
                Commands::Reports {
                    format,
                    ..
                } if format == expected
            ));
        }

        let serve = Cli::try_parse_from(["ro0t", "__serve", "--port", "0"]).unwrap();
        assert!(matches!(serve.command, Commands::Serve { port: 0 }));

        let autostart = Cli::try_parse_from(["ro0t", "autostart", "--action", "enable"]).unwrap();
        assert!(matches!(
            autostart.command,
            Commands::Autostart {
                action: AutostartAction::Enable
            }
        ));
        assert!(!Cli::command().render_help().to_string().contains("__serve"));
    }

    #[test]
    fn public_help_uses_ro0t_regardless_of_the_executable_name() {
        let help = Cli::command().render_help().to_string();
        assert!(help.contains("Usage: ro0t"), "help was:\n{help}");
    }
}

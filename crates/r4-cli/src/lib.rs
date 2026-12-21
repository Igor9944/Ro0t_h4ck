use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "ro0t_cli")]
#[command(about = "Scanner réseau autonome écrit en Rust")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

impl Cli {
    pub fn parse_args() -> Self {
        <Self as Parser>::parse()
    }
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Inspecter les capacités et le diagnostic de la plateforme
    Doctor,
    /// Rechercher des hôtes dans une portée explicitement autorisée
    Discover {
        /// Adresse IP ou plage CIDR
        target: String,
    },
    /// Construire ou préparer une opération de scan
    Scan {
        /// Adresse IP ou plage CIDR
        #[arg(long)]
        target: String,
        /// Famille de scan demandée
        #[arg(long, value_enum, default_value_t = ScanKind::Ports)]
        kind: ScanKind,
    },
    /// Afficher l'historique des scans
    History,
    /// Afficher les rapports disponibles
    Reports,
    /// Afficher les paramètres
    Settings,
    /// Démarrer l'interface terminal
    Tui,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum ScanKind {
    Ports,
    Services,
    Os,
    Vulnerabilities,
    Complete,
}

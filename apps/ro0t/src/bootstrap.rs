use r4_cli::{Cli, Commands};
use r4_platform::{NetworkBackend, RuntimePlatform};

pub async fn run() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse_args();

    match cli.command {
        Commands::Doctor => {
            let backend = RuntimePlatform::detect();
            println!("{backend}");
            println!();
            println!("DÉTECTION DES CAPACITÉS");
            for capability in backend.capabilities() {
                println!("- {capability}");
            }
        }
        Commands::Discover { target } => {
            println!("Découverte demandée pour: {}", target);
            println!("Fonction réelle non implémentée dans cette phase.");
        }
        Commands::Scan { target, kind } => {
            println!("Scan {:?} demandé pour: {}", kind, target);
            println!("Confirmation explicite et moteur de scan requis avant exécution.");
        }
        Commands::History => println!("Historique: aucune base SQLite configurée."),
        Commands::Reports => println!("Rapports: aucun rapport généré."),
        Commands::Settings => println!("Paramètres: aucune configuration persistante."),
        Commands::Tui => println!("TUI: module d'interface initialisé ultérieurement."),
    }

    Ok(())
}

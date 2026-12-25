# Architecture

Ro0t_CLI est un workspace Cargo (édition 2024, resolver 3) qui sépare l'application, les contrats métier, le moteur réseau, le stockage et la distribution. Ce document décrit l'architecture **actuelle** de la version `0.1.6` ; les futures capacités (découverte active LAN, paquets bruts, CVE...) ne sont pas présentées comme existantes.

## Vue d'ensemble

```text
Apps / CLI
  apps/ro0t (binaire ro0t)
     |  Clap -> r4-cli
     |  config TOML -> r4-common
     |  plan/cycle de vie -> r4-core
     |  moteur -> r4-network
     |  capacités/interfaces -> r4-platform
     |  persistance -> r4-storage
     |  rapports -> r4-report
     |  menu texte -> r4-tui
     |  IA NVIDIA / curl, auto-update côté npm
     v
Distribution npm (npm/ro0t-cli) : lanceur, installeur, auto-update
```

Le noyau ne délègue à Nmap ni à aucun autre scanner. Aucun binaire externe n'est utilisé pour les sondes : le moteur réseau est dans `r4-network`. `curl` n'est appelé que pour `ro0t update` et les appels IA ; `tar` n'est utilisé que par l'installeur/l'auto-update npm.

## Rôle des crates

| Crate | Rôle actuel |
|---|---|
| `apps/ro0t` | Bootstrap du binaire `ro0t` : résolution des commandes, confirmations interactives, rendu des sorties et événements, historique/analyse/comparaison, exports, configuration, client IA (curl), menu TUI, tests d'intégration CLI |
| `crates/r4-cli` | Définition Clap typée des commandes, sous-commandes et options (dont `--kind`, `--profile`, `--format`) |
| `crates/r4-common` | Configuration TOML locale : clés, valeurs par défaut, validation (URL d'endpoint, profil, bornes), sérialisation et sauvegarde par fichier temporaire |
| `crates/r4-domain` | Modèles et règles : cibles, ports (analyse de listes/plages, profils Quick/Standard, limite 1 024), états TCP/UDP/hôte/constats, cycle de vie des scans, événements, erreurs typées |
| `crates/r4-core` | Orchestration : préparation/validation du plan, exécution, cycle de vie, persistance transactionnelle, port de stockage |
| `crates/r4-platform` | Détection de la plateforme/OS, capacités constatées, inventaire des interfaces via `network-interface` |
| `crates/r4-network` | Moteur réseau loopback : TCP Connect asynchrone Tokio, UDP (un datagramme d'un octet), disponibilité d'hôte, détection de services par bannières assainies, empreinte OS locale, heuristiques défensives sur ports ouverts |
| `crates/r4-storage` | SQLite via `rusqlite` (bundled) : schéma versionné v1, migrations `PRAGMA user_version`, sessions, ports sélectionnés et observations TCP |
| `crates/r4-report` | Exports JSON, texte et HTML des scans persistés, sans écrasement de fichier |
| `crates/r4-tui` | Rendu du menu texte et analyse des choix (`MenuAction`, `parse_choice`), sans dépendance terminal externe |

## Dépendances Rust

| Dépendance | Usage |
|---|---|
| `tokio` (`macros`, `net`, `rt-multi-thread`, `signal`, `sync`, `time`, `io-util`) | Concurrence asynchrone, sockets TCP/UDP, Ctrl+C, canaux bornés |
| `clap` (derive) | Analyse des arguments |
| `rusqlite` (bundled) | Base SQLite locale |
| `network-interface` | Inventaire des interfaces |
| `serde`, `serde_json` | Modèles sérialisables, payload IA, JSON |
| `ipnet` | Réseaux/préfixes et capacités |
| `uuid` (`v4`, `serde`) | Identifiants de scan |
| `thiserror`, `anyhow` | Erreurs typées et contexte CLI |
| `tracing`, `tracing-subscriber` (`env-filter`, `fmt`) | Journalisation |

Il n'y a **pas** de dépendance HTTP Rust (`reqwest`), de bibliothèque de capture (`pcap`, `etherparse`), de TUI plein écran (`ratatui`, `crossterm`), de barre de progression (`indicatif`) ni de gestionnaire de secrets (`keyring`) dans ce build. Les appels réseau externes (registre npm pour `ro0t update`, API IA) passent par `curl` ; l'auto-update npm utilise `fetch` (Node.js) et `tar`.

## Moteur réseau et garanties

- **Loopback imposé par le moteur** : les validations `r4-network` et `r4-core` refusent toute cible hors `127.0.0.0/8` et `::1`, même si un appelant contourne la CLI.
- **Bornes** : 1 024 ports TCP maximum, 64 ports UDP maximum par lot, timeout `1..30000` ms, concurrence `1..64`. Les doublons sont éliminés et le port `0` refusé.
- **TCP Connect** : connexions asynchrones Tokio, événements de progression via canaux bornés, gestion d'annulation (les ports non atteints ne sont pas inventés `Closed`).
- **UDP** : un socket par port, envoi d'un unique octet `0x00`, états `Open`/`Closed`/`TimedOut`/`OpenOrFiltered`. Non persistant.
- **Services** : connexion 800 ms, lecture passive 400 ms, sonde HTTP HEAD (ports web) ou `\r\n`, relecture 400 ms, bannière assainie (ANSI/contrôle supprimés, 128 caractères max), signatures SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis. Non persistant.
- **OS local** : heuristique de plateforme de compilation (`Windows`/`Linux`/`macOS`), pas de fingerprint réseau.
- **Constat défensif** : uniquement sur ports réellement observés `Open` parmi 8 correspondances `ROOT-*`, sans base CVE.
- **Disponibilité d'hôte** : boucle locale sondée sur TCP 22/80/443 ; hors loopback, `Uncertain` sans aucune sonde.
- **Énumération d'interfaces** : passive et informative ; aucune sonde sur le LAN ni les sous-réseaux affichés.

## Persistance et rapports

Le schéma SQLite v1 est décrit dans [DATABASE.md](DATABASE.md). Sont persistés uniquement les scans TCP exécutés via le noyau (`scan --kind ports`, partie TCP de `scan --kind complete`, TUI choix 2) : session, ports sélectionnés et observations TCP avec état et durée. Les services, l'OS, les constats, l'UDP, `assess`, `discover`, les prompts/réponses IA ne sont pas stockés en base.

Les rapports (`r4-report`) lisent un scan persisté et écrivent un nouveau fichier JSON, texte ou HTML, sans écrasement, avec échappement HTML.

## Configuration

`r4-common` lit et écrit `config.toml` dans le répertoire de données utilisateur (même répertoire que `roothacker.db`) ou le chemin `RO0T_CLI_CONFIG_PATH`. Sept clés : `default_profile`, `default_timeout_ms`, `default_concurrency`, `ai_enabled`, `ai_endpoint`, `ai_model`, `auto_update`. Aucun secret n'y est stocké : `NVIDIA_API_KEY` reste en variable d'environnement. La sauvegarde utilise un fichier temporaire et un remplacement contrôlé.

## Distribution et mise à jour

Le paquet npm `ro0t-cli` est un distributeur mince (Node.js 18+) autour du binaire Rust :

- `scripts/install.js` : détection de cible, manifeste de release épinglé, téléchargement GitHub Releases, vérification SHA-256, extraction d'un fichier unique, contrôle `ro0t --version`, installation contrôlée dans `vendor/<cible>/` et marqueur `.ro0t-version`.
- `bin/ro0t.js` + `scripts/auto-update.js` (à partir de `0.1.6`) : vérification du registre npm au démarrage, comparaison SemVer, tarball npm vérifié `sha512`, extraction du `release-manifest.json`, archive vérifiée SHA-256, contrôle de version, remplacement atomique, échec sans effet hors ligne ; désactivable par `auto_update=false` ou `RO0T_NO_AUTO_UPDATE`.
- `.github/workflows/` : CI (qualité/tests/archives), release sur tag (builds des quatre cibles, tests natifs et E2E, brouillon de release), publication npm OIDC (trusted publishing, provenance SLSA).

Le détail se trouve dans [DISTRIBUTION.md](DISTRIBUTION.md) et [RELEASING.md](RELEASING.md).

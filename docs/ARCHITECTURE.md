# Architecture

Ro0t_CLI est un workspace Cargo (édition 2024, resolver 3) qui sépare l'application, les contrats métier, le moteur réseau, le stockage, la console locale et la distribution. Ce document décrit l'architecture **actuelle** du dépôt : version `0.1.6` publiée, plus la Phase 1 de la **Ro0t Security Console** intégrée à la branche `main` (pas encore publiée dans `0.1.6`). Les futures capacités (découverte active LAN, paquets bruts, CVE, Ro0t AI Hub...) ne sont pas présentées comme existantes.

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
     |  `ro0t dashboard` / `ro0t stop` -> r4-web (serveur Axum loopback)
     |  IA NVIDIA / curl, auto-update côté npm
     v
Console locale (Phase 1)
  r4-web (Axum 0.8 + WebSocket) -> API JSON /api/v1/*, /ws, assets embarqués
     |  gestion des tâches -> r4-jobs (JobManager, max 2 tâches actives)
     |  persistance -> r4-storage (schéma v2)
     |  moteur de scan -> r4-core / r4-network (loopback uniquement)
     v
  web/console (React 19 + TypeScript + Vite + Tailwind), compilé dans
  web/console/dist puis embarqué dans le binaire par r4-web/build.rs
     v
Distribution npm (npm/ro0t-cli) : lanceur, installeur, auto-update
```

Le noyau ne délègue à Nmap ni à aucun autre scanner. Aucun binaire externe n'est utilisé pour les sondes : le moteur réseau est dans `r4-network`. `curl` n'est appelé que pour `ro0t update` et les appels IA de la CLI ; `tar` n'est utilisé que par l'installeur/l'auto-update npm. La console locale est servie par le serveur Rust embarqué (`r4-web`), sans serveur externe.

## Rôle des crates

| Crate | Rôle actuel |
|---|---|
| `apps/ro0t` | Bootstrap du binaire `ro0t` : résolution des commandes, confirmations interactives, rendu des sorties et événements, historique/analyse/comparaison, exports, configuration, client IA (curl), menu TUI, lancement/arrêt de la console (`dashboard`, `stop`), tests d'intégration CLI |
| `crates/r4-cli` | Définition Clap typée des commandes, sous-commandes et options (dont `--kind`, `--profile`, `--format`, `dashboard`, `stop`) |
| `crates/r4-common` | Configuration TOML locale : clés, valeurs par défaut, validation (URL d'endpoint, profil, bornes), sérialisation et sauvegarde par fichier temporaire |
| `crates/r4-domain` | Modèles et règles : cibles, ports (analyse de listes/plages, profils Quick/Standard, limite 1 024), états TCP/UDP/hôte/constats, cycle de vie des scans, événements, erreurs typées |
| `crates/r4-core` | Orchestration : préparation/validation du plan, exécution, cycle de vie, persistance transactionnelle, port de stockage |
| `crates/r4-platform` | Détection de la plateforme/OS, capacités constatées, inventaire des interfaces via `network-interface` |
| `crates/r4-network` | Moteur réseau loopback : TCP Connect asynchrone Tokio, UDP (un datagramme d'un octet), disponibilité d'hôte, détection de services par bannières assainies, empreinte OS locale, heuristiques défensives sur ports ouverts |
| `crates/r4-jobs` | Gestionnaire central des tâches de la console : identifiants UUID, états (`queued`, `running`, `cancelling`, `completed`, `failed`, `cancelled`, `interrupted`), progression, configuration, résultats, annulation, limite de 2 tâches actives, diffusion d'événements, reprise au démarrage (tâches inachevées marquées `interrupted`), arrêt avec ou sans `force` |
| `crates/r4-storage` | SQLite via `rusqlite` (bundled) : schéma versionné v2, migrations `PRAGMA user_version`, sessions, ports sélectionnés et observations TCP, tâches de la console (`console_jobs`) et préférences (`console_preferences`) |
| `crates/r4-web` | Serveur local Axum sur `127.0.0.1` : API JSON `/api/v1/*`, WebSocket `/ws`, jeton de session, contrôles `Host`/`Origin`, en-têtes de sécurité/CSP, plans de scan en deux temps, fichiers runtime, assets de la console embarqués au build |
| `crates/r4-report` | Exports JSON, texte et HTML des scans persistés, sans écrasement de fichier |
| `crates/r4-tui` | Rendu du menu texte et analyse des choix (`MenuAction`, `parse_choice`), sans dépendance terminal externe |
| `web/console` | Interface React 19 / TypeScript / Vite 8 / Tailwind 4 de la Ro0t Security Console : 14 modules de navigation (Phase 1 active : Accueil, Scanner de ports, Tâches, Historique des scans, Rapports, Paramètres, Stockage local ; Phase 2/3 : pages de présentation), client API/WS et jeton en mémoire de session |

## Dépendances Rust

| Dépendance | Usage |
|---|---|
| `tokio` (`macros`, `net`, `rt-multi-thread`, `signal`, `sync`, `time`, `io-util`) | Concurrence asynchrone, sockets TCP/UDP, Ctrl+C, canaux bornés, serveur local |
| `axum` 0.8 (`ws`) | Serveur HTTP/WebSocket local de la console (utilisé par `r4-web`) |
| `futures-util` | Flux WebSocket (réception/émission, `select!`) dans `r4-web` |
| `clap` (derive) | Analyse des arguments |
| `rusqlite` (bundled) | Base SQLite locale |
| `network-interface` | Inventaire des interfaces |
| `serde`, `serde_json` | Modèles sérialisables, payload IA, JSON de l'API locale |
| `ipnet` | Réseaux/préfixes et capacités |
| `uuid` (`v4`, `serde`) | Identifiants de scan et de tâches, jeton de session |
| `thiserror`, `anyhow` | Erreurs typées et contexte CLI |
| `tracing`, `tracing-subscriber` (`env-filter`, `fmt`) | Journalisation |

Il n'y a **pas** de dépendance de client HTTP Rust (`reqwest`), de bibliothèque de capture (`pcap`, `etherparse`), de TUI plein écran (`ratatui`, `crossterm`), de barre de progression (`indicatif`) ni de gestionnaire de secrets (`keyring`) dans ce build. Les appels réseau sortants (registre npm pour `ro0t update`, API IA de la CLI) passent par `curl` ; l'auto-update npm utilise `fetch` (Node.js) et `tar`. Le serveur Axum de `r4-web` n'écoute que sur `127.0.0.1` et ne génère aucune requête sortante.

## Console locale (Phase 1)

- **Lancement** : `ro0t dashboard [--port 3000] [--no-open]` démarre le serveur Axum sur `127.0.0.1` (port éphémère avec `--port 0`, bascule sur le port suivant si occupé dans la limite de 10 essais), génère un jeton de session (deux UUID v4, 64 caractères hexadécimaux), écrit `console-runtime.json` (`instance_id`, `pid`, `port`, `token`, `started_at_unix_ms`, `version`), ouvre le navigateur sur `http://127.0.0.1:<port>/#ro0t_token=<jeton>` et reste au premier plan. Une seule instance est autorisée.
- **Frontend embarqué** : `r4-web/build.rs` embarque les fichiers de `web/console/dist` (hors `*.map`) ; si `dist` est absent, un HTML de repli explique comment compiler la console, et `RO0T_REQUIRE_CONSOLE=1` transforme cette absence en erreur de build.
- **API locale** : `GET /api/v1/health` (public, condensé), `GET /api/v1/status`, `GET`/`PUT /api/v1/settings`, `GET /api/v1/storage`, `POST /api/v1/scan-plans`, `GET`/`POST /api/v1/jobs`, `GET /api/v1/jobs/{id}`, `POST /api/v1/jobs/{id}/cancel`, `GET /api/v1/scans`, `GET /api/v1/scans/{id}`, `GET /api/v1/reports/{id}`, `POST /api/v1/system/shutdown`. Toutes les routes hors santé exigent `X-Ro0t-Token` et valident `Host`/`Origin`.
- **Flux de tâche** : l'interface demande un plan (`POST /scan-plans`) ; le backend valide la cible loopback et renvoie un plan avec `confirmation_token` valable 10 minutes (64 plans en attente maximum). La confirmation (`POST /jobs`) consomme le jeton et enfile une tâche `tcp_scan` dans `r4-jobs` (2 tâches actives simultanées maximum, 202 `JobRecord`). Les événements `job_updated` et `scan_event` sont diffusés via `/ws` (snapshot initial, message `resync` en cas de retard). Le résultat persiste un scan SQLite et un rapport consultable/téléchargeable (texte, JSON, HTML).
- **Arrêt** : bouton « Quitter Ro0t » (avec gestion des tâches actives), `ro0t stop [--force]` ou Ctrl+C. Sans `force`, l'arrêt est refusé (409 `active_jobs`) tant que des tâches sont actives ; avec `force`, elles sont annulées et attendues pendant une grâce de 10 secondes, puis marquées `interrupted` si nécessaire. Le fichier runtime est supprimé après l'arrêt propre.
- **Modules UI** : les pages Phase 1 sont fonctionnelles ; les modules de découverte réseau, scanner réseau, explorateur de services, explorateur d'hôtes (Phase 2) et Assistant IA / Fournisseurs IA (Phase 3) affichent une page de présentation et ne réalisent aucune action.

Détails complets dans [CONSOLE.md](CONSOLE.md).

## Moteur réseau et garanties

- **Loopback imposé par le moteur** : les validations `r4-network` et `r4-core` refusent toute cible hors `127.0.0.0/8` et `::1`, même si un appelant contourne la CLI ou passe par l'API locale.
- **Bornes** : 1 024 ports TCP maximum, 64 ports UDP maximum par lot, timeout `1..30000` ms, concurrence `1..64`. Les doublons sont éliminés et le port `0` refusé.
- **TCP Connect** : connexions asynchrones Tokio, événements de progression via canaux bornés, gestion d'annulation (les ports non atteints ne sont pas inventés `Closed`).
- **UDP** : un socket par port, envoi d'un unique octet `0x00`, états `Open`/`Closed`/`TimedOut`/`OpenOrFiltered`. Non persistant.
- **Services** : connexion 800 ms, lecture passive 400 ms, sonde HTTP HEAD (ports web) ou `\r\n`, relecture 400 ms, bannière assainie (ANSI/contrôle supprimés, 128 caractères max), signatures SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis. Non persistant.
- **OS local** : heuristique de plateforme de compilation (`Windows`/`Linux`/`macOS`), pas de fingerprint réseau.
- **Constat défensif** : uniquement sur ports réellement observés `Open` parmi 8 correspondances `ROOT-*`, sans base CVE.
- **Disponibilité d'hôte** : boucle locale sondée sur TCP 22/80/443 ; hors loopback, `Uncertain` sans aucune sonde.
- **Énumération d'interfaces** : passive et informative ; aucune sonde sur le LAN ni les sous-réseaux affichés.

## Persistance et rapports

Le schéma SQLite v2 est décrit dans [DATABASE.md](DATABASE.md) : tables v1 (scans TCP loopback) et tables v2 (`console_jobs` pour les tâches de la console, `console_preferences` pour les préférences de l'interface). Sont persistés les scans TCP exécutés via le noyau (`scan --kind ports`, partie TCP de `scan --kind complete`, TUI choix 2, tâches `tcp_scan` de la console) : session, ports sélectionnés et observations TCP avec état et durée. Les services, l'OS, les constats, l'UDP, `assess`, `discover`, les prompts/réponses IA ne sont pas stockés en base. Les tâches sont conservées sans purge automatique en Phase 1.

Les rapports (`r4-report`) lisent un scan persisté et écrivent un nouveau fichier JSON, texte ou HTML, sans écrasement, avec échappement HTML. La console expose aussi ces rapports via l'API locale (`format=text|json|html`, aperçu ou téléchargement).

## Configuration

`r4-common` lit et écrit `config.toml` dans le répertoire de données utilisateur (même répertoire que `roothacker.db`) ou le chemin `RO0T_CLI_CONFIG_PATH`. Sept clés : `default_profile`, `default_timeout_ms`, `default_concurrency`, `ai_enabled`, `ai_endpoint`, `ai_model`, `auto_update`. Aucun secret n'y est stocké : `NVIDIA_API_KEY` reste en variable d'environnement. La sauvegarde utilise un fichier temporaire et un remplacement contrôlé. La console locale ajoute `console-runtime.json` dans le répertoire de la base (surcharge `RO0T_CONSOLE_RUNTIME_PATH`) ; il contient le jeton de session et doit rester privé (`0600` sous Unix).

## Distribution et mise à jour

Le paquet npm `ro0t-cli` est un distributeur mince (Node.js 18+) autour du binaire Rust :

- `scripts/install.js` : détection de cible, manifeste de release épinglé, téléchargement GitHub Releases, vérification SHA-256, extraction d'un fichier unique, contrôle `ro0t --version`, installation contrôlée dans `vendor/<cible>/` et marqueur `.ro0t-version`.
- `bin/ro0t.js` + `scripts/auto-update.js` (à partir de `0.1.6`) : vérification du registre npm au démarrage, comparaison SemVer, tarball npm vérifié `sha512`, extraction du `release-manifest.json`, archive vérifiée SHA-256, contrôle de version, remplacement atomique, échec sans effet hors ligne ; désactivable par `auto_update=false` ou `RO0T_NO_AUTO_UPDATE`.
- `.github/workflows/` : CI (qualité/tests/archives), release sur tag (builds des quatre cibles, tests natifs et E2E, brouillon de release), publication npm OIDC (trusted publishing, provenance SLSA). Les workflows `ci.yml` et `release.yml` installent Node.js 24 et compilent `web/console` (`npm ci && npm run build`) avant les étapes Rust, avec `RO0T_REQUIRE_CONSOLE=1` pour garantir que les assets de la console sont bien embarqués dans le binaire distribué.

Le détail se trouve dans [DISTRIBUTION.md](DISTRIBUTION.md) et [RELEASING.md](RELEASING.md).

# Architecture

Ro0t_CLI est un workspace Cargo (édition 2024, resolver 3) qui sépare l'application, les contrats métier, le moteur réseau, le stockage, la console locale, le client IA et la distribution. Ce document décrit l'architecture **actuelle** du dépôt : version `0.1.6` publiée, plus la **Ro0t Security Console v1.0** (Lots 1 à 7) intégrée à la branche `main` (pas encore publiée dans `0.1.6`). Les capacités non implémentées (SYN/paquets bruts, évasion, capture, CVE, découverte active illimitée, parité Nmap complète, tray natif Linux/macOS) ne sont pas présentées comme existantes.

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
     |  `ro0t dashboard` / `ro0t stop` / `ro0t autostart` -> r4-web (service + tray)
     |  IA NVIDIA : CLI via curl, console via r4-ai (reqwest)
     |  auto-update côté npm
     v
Console locale (v1.0, Lots 1 à 7)
  r4-web (Axum 0.8 + WebSocket + tray) -> API JSON /api/v1/*, /ws, assets embarqués
     |  gestion des tâches -> r4-jobs (JobManager, max 2 tâches actives, 7 types)
     |  persistance -> r4-storage (schéma v3)
     |  moteur de scan -> r4-core / r4-network (loopback ; LAN sur opt-in explicite)
     |  scripts NSE -> r4-network (bac à sable Lua 5.4)
     |  IA Hub -> r4-ai (catalogue dynamique, coffre XChaCha20-Poly1305)
     v
  web/console (React 19 + TypeScript + Vite + Tailwind), compilé dans
  web/console/dist puis embarqué dans le binaire par r4-web/build.rs
     v
Distribution npm (npm/ro0t-cli) : lanceur, installeur, auto-update
```

Le noyau ne délègue à Nmap ni à aucun autre scanner. Aucun binaire externe n'est utilisé pour les sondes : le moteur réseau est dans `r4-network`. `curl` n'est appelé que pour `ro0t update` et les appels IA de la CLI ; la console passe par `r4-ai` (HTTP Rust) ; `tar` n'est utilisé que par l'installeur/l'auto-update npm. La console locale est servie par le serveur Rust embarqué (`r4-web`), sans serveur externe.

## Rôle des crates

| Crate | Rôle actuel |
|---|---|
| `apps/ro0t` | Bootstrap du binaire `ro0t` : résolution des commandes, confirmations interactives, rendu des sorties et événements, historique/analyse/comparaison, exports, configuration, client IA (curl), menu TUI, lancement/arrêt de la console (`dashboard`, `stop`), autostart, service détaché `__serve`, tests d'intégration CLI |
| `crates/r4-cli` | Définition Clap typée des commandes, sous-commandes et options (dont `--kind`, `--profile`, `--format`, `dashboard`, `stop`, `autostart`, `__serve` masqué) |
| `crates/r4-common` | Configuration TOML locale : clés, valeurs par défaut, validation (URL d'endpoint, profil, bornes), sérialisation et sauvegarde par fichier temporaire |
| `crates/r4-domain` | Modèles et règles : cibles, ports (analyse de listes/plages, profils Quick/Standard, limite 1 024), états TCP/UDP/hôte/constats, cycle de vie des scans, événements, erreurs typées |
| `crates/r4-core` | Orchestration : préparation/validation du plan, exécution, cycle de vie, persistance transactionnelle, port de stockage |
| `crates/r4-platform` | Détection de la plateforme/OS, capacités constatées, inventaire des interfaces via `network-interface` |
| `crates/r4-network` | Moteur réseau : TCP Connect asynchrone Tokio, UDP (un datagramme d'un octet), disponibilité d'hôte, détection de services par bannières assainies, empreinte OS locale, heuristiques défensives sur ports ouverts, scripts NSE en bac à sable Lua 5.4 (`mlua`) |
| `crates/r4-jobs` | Gestionnaire central des tâches de la console : identifiants UUID, 7 types (`tcp_scan`, `udp_scan`, `host_discovery`, `service_scan`, `os_scan`, `complete_scan`, `nse_scan`), états (`queued`, `running`, `cancelling`, `completed`, `failed`, `cancelled`, `interrupted`), progression, configuration, résultats, annulation, limite de 2 tâches actives, diffusion d'événements, reprise au démarrage (tâches inachevées marquées `interrupted`), arrêt avec ou sans `force` |
| `crates/r4-storage` | SQLite via `rusqlite` (bundled) : schéma versionné v3, migrations `PRAGMA user_version` (v1 scans, v2 `console_jobs`/`console_preferences`, v3 `scan_results`, `scan_profiles`, `target_groups`, `conversations`, `messages`, `ai_providers`) |
| `crates/r4-web` | Service local Axum sur `127.0.0.1` : API JSON `/api/v1/*`, WebSocket `/ws`, jeton de session, contrôles `Host`/`Origin`, en-têtes de sécurité/CSP, plans de scan en deux temps, validation LAN opt-in, profils/groupes NSE/historique/rapports/IA, fichiers runtime, audit `audit.jsonl`, tray natif Windows (`tray.rs`), autostart, assets de la console embarqués au build |
| `crates/r4-ai` | Client IA de la console : catalogue dynamique `GET {base}/models`, sélection automatique (score Nemotron 3.5 Bolt) ou manuelle, chat sans streaming, rédaction des secrets, coffre XChaCha20-Poly1305 (`ai-secret.bin`/`ai-vault.key`), validation d'endpoint |
| `crates/r4-report` | Exports des scans persistés en 7 familles de formats : JSON, texte, HTML, XML, style Nmap, grepable et CSV, sans écrasement de fichier |
| `crates/r4-tui` | Rendu du menu texte et analyse des choix (`MenuAction`, `parse_choice`), sans dépendance terminal externe |
| `web/console` | Interface React 19 / TypeScript / Vite 8 / Tailwind 4 de la Ro0t Security Console v1.0 : 14 modules fonctionnels (Accueil, Découverte réseau, Scanner réseau, Scanner de ports, Exploration des hôtes, Exploration des services, Scripts NSE, Constructeur de scans personnalisés, Ro0t AI Hub, Historique, Rapports, Paramètres, Gestion des fournisseurs IA, Stockage local), client API/WS et jeton en mémoire de session |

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
| `mlua` (Lua 5.4, `vendored`) | Bac à sable d'exécution des scripts NSE (`r4-network`) |
| `reqwest` (`rustls`, `json`) | Client HTTP du fournisseur IA dans la console (`r4-ai`) |
| `chacha20poly1305` + `rand` | Coffre chiffré de la clé API (`ai-secret.bin`/`ai-vault.key`) dans `r4-ai` |

Il n'y a **pas** de dépendance de capture de paquets (`pcap`, `etherparse`), d'écoute brute/SYN, de TUI plein écran (`ratatui`, `crossterm`), de barre de progression (`indicatif`) ni de gestionnaire de secrets système (`keyring`) dans ce build. Les appels réseau sortants de la CLI (registre npm pour `ro0t update`, API IA) passent par `curl` ; la console utilise `reqwest` pour l'API IA ; l'auto-update npm utilise `fetch` (Node.js) et `tar`. Le serveur Axum de `r4-web` n'écoute que sur `127.0.0.1` ; les seules requêtes sortantes de la console sont les appels au fournisseur IA configuré par l'utilisateur.

## Console locale (v1.0, Lots 1 à 7)

- **Lancement et service** : `ro0t dashboard [--port 3000] [--no-open]` démarre le service détaché (`ro0t __serve`) sur `127.0.0.1`, attend `console-runtime.json`, affiche un bandeau (service, URL, écoute, tray, arrêt, sécurité) puis ouvre le navigateur sur `http://127.0.0.1:<port>/#ro0t_token=<jeton>`. Fermer le navigateur n'arrête ni le service ni les scans ; une instance existante est réutilisée. Le jeton (64 hexadécimaux) n'est jamais envoyé au serveur dans l'URL. `ro0t stop [--force]` et `ro0t autostart [status|enable|disable]` complètent le cycle de vie.
- **Tray** : icône native sous Windows (FFI Win32, `r4-web/src/tray.rs`) avec menu état/scans actifs/ouvrir/quitter ; « Quitter Ro0t » demande confirmation en listant les scans actifs. Sous Linux/macOS, repli sans icône native (avertissement, service conservé ; source macOS préservée).
- **Frontend embarqué** : `r4-web/build.rs` embarque `web/console/dist` (hors `*.map`) ; `RO0T_REQUIRE_CONSOLE=1` transforme l'absence de build en erreur.
- **API locale** : 14 modules et routes `/api/v1/*` (santé, statut, capacités, interfaces, hôtes/services, audit, autostart, réglages, stockage, plans, tâches, scans/compare, rapports, profils, groupes de cibles, NSE, IA/coffre/conversations, arrêt) — liste complète dans [CONSOLE.md](CONSOLE.md). Toutes les routes hors santé exigent `X-Ro0t-Token`, valident `Host`/`Origin`, et le corps est limité à 64 Kio.
- **Scans** : plan en deux temps (`POST /scan-plans` → `confirmation_token` 10 min → `POST /jobs` 202). 7 types de tâches via `r4-jobs` (2 actives maximum). Cibles : loopback par défaut ; LAN privé uniquement avec `allow_lan=true` + `confirm_authorized=true` (politique `authorized_private_lab`, audit `authorized_lan_scan_queued`) ; public refusé ; méthode `connect` seule (`unsupported_method` sinon) ; CIDR borné à `/22`, 1 024 cibles maximum.
- **Persistance et historique** : schéma v3, liste des scans avec filtres, archivage/étiquette/suppression, comparaison de scans, rapports téléchargeables en 7 formats, profils (6 intégrés + personnalisés) et groupes de cibles.
- **Scripts NSE** : 3 scripts intégrés en lecture seule + scripts Lua personnalisés exécutés dans un bac à sable `mlua` (sortie bornée à 8 000 caractères, exécution auditée).
- **Ro0t AI Hub** : fournisseur configurable, clé chiffrée dans le coffre backend, catalogue de modèles découvert dynamiquement (aucun identifiant codé en dur), sélection automatique Nemotron 3.5 Bolt ou manuelle, activation explicite du contexte de scan, conversations locales, mode hors ligne ; l'IA ne lance aucun scan et n'exécute aucune action.
- **Arrêt** : `POST /api/v1/system/shutdown`, `ro0t stop [--force]` ou confirmation tray ; sans `force`, refus 409 `active_jobs` si des tâches tournent ; avec `force`, annulation puis grâce de 10 s.

Détails complets dans [CONSOLE.md](CONSOLE.md).

## Moteur réseau et garanties

- **Loopback par défaut** : la CLI et le noyau refusent toute cible hors `127.0.0.0/8` et `::1`. Seule exception : la console locale accepte un LAN privé lorsque l'utilisateur fournit explicitement `allow_lan=true` et `confirm_authorized=true` (politique `authorized_private_lab`, audit dédié) ; les cibles publiques restent refusées et le moteur revérifie la cible au lancement.
- **Bornes** : 1 024 ports TCP maximum, 64 ports UDP maximum par lot, timeout `1..30000` ms, concurrence `1..64`. Les doublons sont éliminés et le port `0` refusé. La console étend les ports jusqu'à 65 535 via profils, avec 1 024 cibles et 64 scripts maximum.
- **TCP Connect** : connexions asynchrones Tokio, événements de progression via canaux bornés, gestion d'annulation (les ports non atteints ne sont pas inventés `Closed`).
- **UDP** : un socket par port, envoi d'un unique octet `0x00`, états `Open`/`Closed`/`TimedOut`/`OpenOrFiltered`. Non persistant.
- **Services** : connexion 800 ms, lecture passive 400 ms, sonde HTTP HEAD (ports web) ou `\r\n`, relecture 400 ms, bannière assainie (ANSI/contrôle supprimés, 128 caractères max), signatures SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis. Non persistant.
- **OS local** : heuristique de plateforme de compilation (`Windows`/`Linux`/`macOS`), pas de fingerprint réseau.
- **Constat défensif** : uniquement sur ports réellement observés `Open` parmi 8 correspondances `ROOT-*`, sans base CVE.
- **Disponibilité d'hôte** : boucle locale sondée sur TCP 22/80/443 ; hors loopback, `Uncertain` sans aucune sonde.
- **Énumération d'interfaces** : passive et informative ; aucune sonde sur le LAN ni les sous-réseaux affichés.

## Persistance et rapports

Le schéma SQLite v3 est décrit dans [DATABASE.md](DATABASE.md) : tables v1 (scans TCP loopback), tables v2 (`console_jobs`, `console_preferences`) et tables v3 (console v1.0 : `scan_results`, `scan_profiles`, `target_groups`, `conversations`, `messages`, `ai_providers`). Aucune clé API n'est stockée en base. Les tâches, scans, profils, groupes et conversations sont conservés sans purge automatique ; suppression et archivage sont manuels via l'API ou l'interface.

Les rapports (`r4-report`) lisent un scan persisté : exports CLI JSON/texte/HTML et, pour la console, 7 familles de formats (JSON, texte, HTML, XML, style Nmap, grepable, CSV) par aperçu ou téléchargement, avec échappement HTML et en-tête `nosniff`. Le format style Nmap est un rendu textuel respectant la présentation, pas une compatibilité Nmap revendiquée.

## Configuration

`r4-common` lit et écrit `config.toml` dans le répertoire de données utilisateur (même répertoire que `roothacker.db`) ou le chemin `RO0T_CLI_CONFIG_PATH`. Sept clés : `default_profile`, `default_timeout_ms`, `default_concurrency`, `ai_enabled`, `ai_endpoint`, `ai_model`, `auto_update`. Aucun secret n'y est stocké : `NVIDIA_API_KEY` reste en variable d'environnement côté CLI ; côté console, la clé est chiffrée dans le coffre `ai-secret.bin`/`ai-vault.key`. La sauvegarde utilise un fichier temporaire et un remplacement contrôlé. Le répertoire de données contient aussi `console-runtime.json` (jeton de session, `0600` sous Unix, surcharge `RO0T_CONSOLE_RUNTIME_PATH`), `audit.jsonl` et les scripts NSE personnalisés.

## Distribution et mise à jour

Le paquet npm `ro0t-cli` est un distributeur mince (Node.js 18+) autour du binaire Rust :

- `scripts/install.js` : détection de cible, manifeste de release épinglé, téléchargement GitHub Releases, vérification SHA-256, extraction d'un fichier unique, contrôle `ro0t --version`, installation contrôlée dans `vendor/<cible>/` et marqueur `.ro0t-version`.
- `bin/ro0t.js` + `scripts/auto-update.js` (à partir de `0.1.6`) : vérification du registre npm au démarrage, comparaison SemVer, tarball npm vérifié `sha512`, extraction du `release-manifest.json`, archive vérifiée SHA-256, contrôle de version, remplacement atomique, échec sans effet hors ligne ; désactivable par `auto_update=false` ou `RO0T_NO_AUTO_UPDATE`.
- `.github/workflows/` : CI (qualité/tests/archives), release sur tag (builds des quatre cibles, tests natifs et E2E, brouillon de release), publication npm OIDC (trusted publishing, provenance SLSA). Les workflows `ci.yml` et `release.yml` installent Node.js 24 et compilent `web/console` (`npm ci && npm run build`) avant les étapes Rust, avec `RO0T_REQUIRE_CONSOLE=1` pour garantir que les assets de la console sont bien embarqués dans le binaire distribué.

Le détail se trouve dans [DISTRIBUTION.md](DISTRIBUTION.md) et [RELEASING.md](RELEASING.md).

# Support plateforme

Les statuts sont basés uniquement sur les tests réellement exécutés.

| Fonctionnalité | Implémentée | Testé | Linux | Windows | macOS |
|---|---|---|---|---|---|
| Workspace / CLI | IMPLEMENTED | VERIFIED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| Inventaire d'interfaces et sous-réseaux | IMPLEMENTED | VERIFIED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| Découverte d'hôtes loopback | PARTIAL | VERIFIED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| TCP Connect loopback | IMPLEMENTED | VERIFIED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| UDP loopback (max 64 ports) | IMPLEMENTED | VERIFIED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| Détection de services (bannières) | PARTIAL | VERIFIED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| Empreinte OS (heuristique locale) | PARTIAL | VERIFIED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| Évaluation défensive de vulnérabilités | PARTIAL | VERIFIED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| SQLite: sessions et ports | PARTIAL | VERIFIED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| Exports de rapports JSON, HTML et TXT | PARTIAL | VERIFIED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| TUI (menu interactif) | IMPLEMENTED | TESTED | VERIFIED (CI) | VERIFIED | NOT TESTED |
| IA NVIDIA (client optionnel) | PARTIAL | TESTED | VERIFIED (CI, sans appel réseau) | TESTED | NOT TESTED |
| Lanceur npm (args, stdout/stderr, code de sortie, signaux) | IMPLEMENTED | VERIFIED | VERIFIED (E2E release) | VERIFIED | NOT DISTRIBUTED |
| Installeur npm (téléchargement, SHA-256, extraction, `--version`) | IMPLEMENTED | VERIFIED | VERIFIED (E2E release) | VERIFIED (x64) | NOT DISTRIBUTED |
| Installation globale npm depuis le registre | IMPLEMENTED | VERIFIED | NOT TESTED | VERIFIED (x64) | NOT DISTRIBUTED |
| Mise à jour automatique au lancement (lanceur npm) | IMPLEMENTED | VERIFIED | VERIFIED (tests npm CI, E2E release) | VERIFIED (x64) | NOT DISTRIBUTED |
| Console locale — backend, API, tâches, IA, NSE (v1.0, Lots 1 à 7) | IMPLEMENTED | VERIFIED (CI) | VERIFIED (CI Ubuntu) | VERIFIED (local + CI) | NOT TESTED |
| Console locale — interface React embarquée (v1.0) | IMPLEMENTED | TESTED (build CI + parcours manuel) | TESTED (build CI) | VERIFIED (local + build CI) | NOT TESTED |
| Console — service détaché, `stop`, autostart | IMPLEMENTED | TESTED (partiel) | VERIFIED (CI, fichier XDG non testé) | VERIFIED (local + CI) | NOT TESTED |
| Console — icône tray native | PARTIAL (Windows natif ; repli sans icône ailleurs) | TESTED (unitaire CI, clic réel non automatisé) | NOT IMPLEMENTED (repli) | VERIFIED (local + CI unitaire) | NOT IMPLEMENTED (repli, source préservée) |
| CI / release — assets console embarqués | PARTIAL | VERIFIED (CI) | VERIFIED (CI build + tests ; release non exécutée) | VERIFIED (CI build + tests ; release non exécutée) | NOT DISTRIBUTED |
| Builds et tests natifs de release (quatre cibles) | IMPLEMENTED | VERIFIED | x64 testé ; ARM64 compilé | x64 testé ; ARM64 compilé | NOT DISTRIBUTED |
| Découverte active du LAN (ARP/ICMP/SYN) | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| Découverte d'hôtes console (`host_discovery`) | PARTIAL (sonde TCP Connect sur 22/80/443/445/3389 ; LAN privé uniquement en opt-in explicite, pas de découverte brute) | TESTED | NOT TESTED | VERIFIED (local) | NOT TESTED |
| SYN/ACK/FIN/NULL/Xmas (paquets bruts) | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| Capture de paquets | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| Base CVE / traceroute | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |

`network-interface` rapporte le nom, l'index, l'adresse MAC si disponible, les
adresses IP et les sous-réseaux déduits des masques système. Les états
opérationnels (UP/DOWN) ne sont pas fournis par cette interface et ne sont donc
pas annoncés. Les sondes TCP sont techniquement implémentées uniquement pour
`127.0.0.0/8` et `::1`; l'API du moteur rejette toute autre adresse.

## Statut Windows x64 vérifié localement

- build release `ro0t.exe` (`x86_64-pc-windows-msvc`) ;
- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace`
  (suite complète, dont l'écran d'accueil sans argument) ;
- tests npm : 43 tests passants avec le binaire natif réel, dont installateur
  (téléchargement, SHA-256, extraction, exécution, cas 404/manifeste
  invalide), lanceur E2E (args, `--version`, `--help`, code de sortie,
  binaire manquant) et mise à jour automatique (tarball/archive/manifeste
  invalides, remplacement réel, E2E lanceur qui se met à jour puis exécute la
  nouvelle version) ;
- installation globale avec un paquet source + manifeste injecté et une release
  servie localement, puis vérification dans un **nouveau processus PowerShell**
  : `ro0t --version`, `--help`, `doctor`, `scan` (port local ouvert), `where.exe ro0t` ;
- désinstallation npm vérifiée.

### Console locale (v1.0, Lots 1 à 7) — Windows x64 vérifié localement

- `npm run build` dans `web/console` (TypeScript `tsc --noEmit` + Vite) puis
  compilation du binaire avec `RO0T_REQUIRE_CONSOLE=1` (assets embarqués) ;
- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` et
  `cargo test --workspace` : **130 tests** réussis en CI Ubuntu et **131 tests**
  sous Windows (le test tray Windows-only ne s'exécute pas sous Linux), dont 11
  tests unitaires `r4-web` et 6 tests d'intégration
  `crates/r4-web/tests/console_api.rs` couvrant capacités, profils/groupes,
  historique/comparaison/rapports, NSE, coffre de clé IA et chat IA avec
  fournisseur mock local ;
- tests de cycle de vie : démarrage loopback et arrêt propre, refus
  `Host`/`Origin`/jeton, plan confirmé → tâche → scan/rapport, refus
  non-loopback et opt-in LAN explicite, réglages invalides, bascule de port si
  occupé, `ro0t stop`, refus d'une seconde instance, reprise des tâches
  inachevées, limite de 2 tâches actives, annulation en file, arrêt
  avec/sans `force`, autostart en lecture seule (`status`), tray (tooltip,
  lignes d'état, texte de confirmation) ;
- parcours UI rejoué manuellement dans Chrome headless (2026-12-25 : 15 routes
  sans erreur console, scan loopback en 2 étapes, tâche, historique, rapports
  texte/CSV/HTML, NSE intégré, AI Hub hors ligne) ;
- **non vérifié / limites** : pas de test E2E navigateur automatisé ni de
  clic réel sur l'icône tray ; aucun appel réel au fournisseur NVIDIA (tests
  avec fournisseur mock local) ; aucune mutation réelle de l'autostart dans
  les tests ; icône tray native Windows uniquement (repli sans icône sous
  Linux/macOS, source préservée) ; l'envoi programmable de Ctrl+C sous Windows
  n'a pas pu être vérifié dans l'environnement de test (arrêt validé via
  `ro0t stop` et la confirmation tray/interface) ; sous Windows, les ports
  fermés expirent souvent au lieu d'être refusés immédiatement.

## Statut vérifié via GitHub Actions

- **CI (`.github/workflows/ci.yml`)** : verte sur `ubuntu-latest` et
  `windows-latest` — formatage, Clippy, `cargo check`, `cargo test --workspace`,
  tests npm, construction des quatre archives de distribution
  (`windows-x64`, `windows-arm64`, `linux-x64`, `linux-arm64`) et validation
  du manifeste SHA-256.
- **Release (`v0.2.0`, `.github/workflows/release.yml`)** : run `51847021297`
  vert (6 jobs) — vérification des versions, qualité et tests, builds des
  quatre cibles, tests natifs et tests E2E installateur/lanceur/mise à jour npm
  réussis sur `windows-x64` et `linux-x64`, release GitHub publiée avec les
  quatre archives et `release-manifest.json` (SHA-256 vérifié).
- **Publication npm (`publish-npm.yml`)** : `ro0t-cli@0.2.0` (dist-tag
  `latest`) publié via npm trusted publishing (OIDC, run `51848390709`), avec
  `release-manifest.json` embarqué et attestation de provenance SLSA ;
  installation réelle depuis le registre vérifiée sous Windows x64 dans un
  préfixe temporaire (`npm install --prefix <tmp> ro0t-cli@0.2.0`,
  `ro0t --version` → `ro0t 0.2.0`, `ro0t doctor`).
- **Historique `v0.1.6` (`release.yml` / `publish-npm.yml`)** : vérification des
  versions, qualité et tests, builds des quatre cibles, tests natifs et tests
  E2E installateur/lanceur/mise à jour npm réussis sur `windows-x64` et
  `linux-x64`, puis release GitHub publiée avec les quatre archives et
  `release-manifest.json` ; `ro0t-cli@0.1.6` publié via npm trusted publishing
  (OIDC) avec `release-manifest.json` embarqué et attestation de provenance
  SLSA ; installation globale réelle depuis le registre vérifiée sous Windows
  x64 (`npm install -g ro0t-cli`, `ro0t --version` → `ro0t 0.1.6`,
  `ro0t doctor`) et mise à jour automatique réelle au lancement vérifiée contre
  le registre npm et la release GitHub (`0.1.5 → 0.1.6`, marqueur installé
  simulé en `0.1.5`). Le mécanisme est livré à partir de `0.1.6` ; les
  installations antérieures nécessitent une dernière mise à jour npm manuelle.
- **Console locale (v1.0, Lots 1 à 7)** : CI GitHub Actions verte sur Ubuntu et
  Windows le 2026-12-25 (run `51843657171`) — Node.js 24, `npm ci` et
  `npm run build` dans `web/console`, `RO0T_REQUIRE_CONSOLE=1`, formatage,
  Clippy, `cargo check`, `cargo test --workspace` (**130 tests Linux / 131
  tests Windows**), tests npm et archives de distribution. La console v1.0 est
  publiée dans `0.2.0` via la release `v0.2.0` et le paquet npm `0.2.0`.

## Limites des autres plateformes

- **Windows ARM64 et Linux ARM64** : compilés en multiplateforme et empaquetés
  par le workflow de release ; aucun test n'est exécuté sur ces architectures.
- **macOS x64/arm64** : non distribué. Aucun build macOS, le package npm
  n'autorise que `win32` et `linux`, et l'installeur refuse `darwin` avant
  tout téléchargement.
- La version npm `0.1.3` a été publiée sans `release-manifest.json` et ne peut
  pas installer de binaire ; utiliser `0.1.6` ou plus récent.

## Tests

- **Rust** : `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`.
- **Console** : `cd web/console && npm ci && npm run build` (TypeScript + Vite),
  puis éventuellement `RO0T_REQUIRE_CONSOLE=1 cargo build -p ro0t_cli` pour
  vérifier l'embarquement des assets.
- **npm** : `npm test --prefix npm/ro0t-cli`, et avec le binaire natif réel :
  `RO0T_TEST_BINARY=... RO0T_TEST_PLATFORM=... RO0T_TEST_ARCH=... npm test --prefix npm/ro0t-cli`.
- Les tests SQLite, rapports et console (dont `r4-web`, `r4-storage`, `r4-report`,
  `r4-ai`, `r4-network`, `r4-jobs`, `r4-cli` et `apps/ro0t`) ont été exécutés
  sous Windows et en CI Linux ; aucun test macOS n'a été exécuté.

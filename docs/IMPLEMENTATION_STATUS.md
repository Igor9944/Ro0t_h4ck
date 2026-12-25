# Suivi de l'implémentation

Dernière mise à jour: 2026-12-25 (Lots 1 à 7 de la console locale — poussés sur
`main`, validés par la CI Ubuntu et Windows, publiés dans npm `0.2.0` et la
release GitHub `v0.2.0`).

Les statuts suivent les critères du projet: `NOT STARTED`, `IN PROGRESS`,
`PARTIAL`, `IMPLEMENTED`, `TESTED`, `VERIFIED`. `VERIFIED` signifie que les
tests ou l'exécution ont effectivement été réalisés sur la plateforme indiquée;
une compilation seule ne suffit pas.

## Lots 1 à 7 — Ro0t Security Console v1.0

Toutes les lignes ci-dessous sont **implémentées et validées localement sous
Windows ainsi que par la CI GitHub Actions (Ubuntu et Windows)** le 2026-12-25
(run `51843657171`). Elles sont publiées dans npm `0.2.0` et la release GitHub
`v0.2.0` (voir « Historique de publication npm »).

| Lot | Fonctionnalité | Statut | Emplacement | Preuve / tests | Limites et prochaine étape |
|---|---|---|---|---|---|
| 1 | Console 14 modules actifs (React/TS/Tailwind) | IMPLEMENTED, TESTED (build CI + parcours manuel) | `web/console/src/pages` | `npm run build` (`tsc --noEmit && vite build`) OK en CI Ubuntu/Windows et localement ; endpoints réels couverts par `crates/r4-web/tests/console_api.rs` (exécuté en CI Ubuntu/Windows) ; parcours rejoué manuellement le 2026-12-25 dans Chrome headless (14 routes sans erreur console, scan loopback complet, jobs/historique/rapports, NSE, AI Hub hors ligne) | Pas de test navigateur E2E automatisé dans le dépôt |
| 1 | Backend Axum complet, SQLite v3 | IMPLEMENTED, TESTED (CI Ubuntu/Windows) | `crates/r4-web`, `crates/r4-storage` | 6 tests d'intégration API + 11 tests unitaires `r4-web` ; `cargo test --workspace` → 130 tests Linux / 131 tests Windows | Écoute `127.0.0.1` uniquement |
| 2 | Moteur unifié multi-types (7 tâches) | IMPLEMENTED, TESTED | `crates/r4-domain/src/console.rs`, `crates/r4-web/src/console.rs`, `crates/r4-jobs` | Intégration : `tcp_scan`, `nse_scan`, validation `unsupported_method`, `target_not_allowed`, `too_many_targets` | `syn`, `raw`, évasion non implémentés (méthode `connect` seule) |
| 2 | Constructeur de scans, profils, groupes de cibles | IMPLEMENTED, TESTED | `crates/r4-web/src/console_api.rs`, `crates/r4-storage/src/console_store.rs` | Test CRUD profils/groupes, protection des 6 profils intégrés, PUT/DELETE inexistant → 404 | Profils intégrés non modifiables (comportement voulu) |
| 2 | Découverte réseau / scanner réseau / hôtes | IMPLEMENTED, TESTED (loopback) | `crates/r4-web/src/console_api.rs`, `crates/r4-network` | Requêtes `discovery`/`tcp_scan`/`udp_scan`/`host_discovery` via API ; interfaces exposées | Découverte LAN uniquement avec `allow_lan=true` + `confirm_authorized=true`, audit `authorized_lan_scan_queued` |
| 2 | Détection de services / système | PARTIAL | `crates/r4-network`, `crates/r4-web` | Empreintes de base et heuristique OS locale uniquement | Pas de base CVE, pas d'empreinte distante fiable |
| 2 | Scripts NSE (3 intégrés + Lua personnalisé) | IMPLEMENTED, TESTED (sandbox) | `crates/r4-network/src/nse.rs`, `crates/r4-web/src/console_api.rs` | Test catalogue, CRUD, exécution, refus suppression intégré (403), bornes 128 Kio / 8 000 caractères, audit `nse_script_executed` | Sous-ensemble NSE réduit ; compatibilité Nmap non revendiquée |
| 3 | Historique, filtres, comparaison, archivage, suppression | IMPLEMENTED, TESTED | `crates/r4-web/src/console_api.rs`, `crates/r4-storage` | Test filtres, `/scans/compare`, PATCH archive/label, DELETE, `/hosts`, `/services` | Rétention manuelle uniquement |
| 3 | Rapports 7 formats (json, txt, html, xml, nmap, gnmap, csv) | IMPLEMENTED, TESTED | `crates/r4-web/src/console_api.rs`, `crates/r4-report` | Test des 7 formats, filtre `host`, `download=true`, `nosniff`, format invalide → 400 | Le format « nmap » est un texte de style Nmap, pas une garantie de parité |
| 4 | Ro0t AI Hub — fournisseur NVIDIA et catalogue dynamique | IMPLEMENTED, TESTED (mock local) | `crates/r4-ai`, `crates/r4-web/src/console_api.rs` | Test avec fournisseur mock loopback : `/ai/models`, test de connexion, `/ai/provider` | Aucun appel réel à l'API NVIDIA sans clé utilisateur ; sélection auto Nemotron 3.5 Bolt par score |
| 4 | Coffre de clé backend (XChaCha20-Poly1305) et rédaction | IMPLEMENTED, TESTED | `crates/r4-ai/src/vault.rs`, `crates/r4-web` | Test : aucun secret en clair sur disque/config/audit, `[clé masquée]` dans les erreurs, suppression de clé | Clé jamais renvoyée au navigateur autrement que masquée |
| 4 | Conversations locales, contexte de scan explicite, mode hors ligne | IMPLEMENTED, TESTED | `crates/r4-ai`, `crates/r4-web/src/console_api.rs`, `crates/r4-storage` | Test : 409 `ai_disabled`, 400 `context_activation_required`, 404 scan, suppression en cascade, `/ai/data` préserve la clé | Aucune action système ni lancement de scan par l'IA |
| 5 | Service en arrière-plan, `ro0t dashboard`, tray, `stop`, `autostart` | IMPLEMENTED, TESTED (partiel) | `apps/ro0t/src/bootstrap.rs`, `crates/r4-web/src/tray.rs`, `crates/r4-cli` | Tests unitaires tray (tooltip, lignes d'état, texte de confirmation), tests CLI `dashboard`/`stop` exécutés en CI Ubuntu/Windows, `autostart status` en lecture seule | Icône tray native Windows uniquement ; Linux/macOS sans icône native (service conservé) ; autostart non muté par les tests ; clic réel sur l'icône non automatisé |
| 6 | Sécurité et conformité (voir `SECURITY_MODEL.md`) | IMPLEMENTED, TESTED | `crates/r4-web`, `crates/r4-ai` | Tests d'intégration : auth/Host/Origin, validation, LAN opt-in, rédaction, audit | Évasion/raw/SYN réservés et non implémentés |
| 7 | Documentation (README, CONSOLE, DATABASE, SECURITY_MODEL, AUDIT_PARITE_NMAP) | IMPLEMENTED | `docs/`, `README.md` | Relecture croisée avec le code et les tests | — |

### Preuves de validation (2026-12-25, Windows local + CI Ubuntu/Windows)

- CI GitHub Actions (`ci.yml`, run `51843657171` sur `main`) : **9 jobs verts**
  (Quality Ubuntu/Windows, npm package Ubuntu/Windows, archives de distribution
  linux-x64/linux-arm64/windows-x64/windows-arm64, validation des archives).
- Release `v0.2.0` (`release.yml`, run `51847021297`) : **6 jobs verts**
  (vérification, 4 builds natifs + archives, brouillon publié) — 4 archives et
  `release-manifest.json` publiés, SHA-256 de l'archive Windows vérifié.
- Publication npm (`publish-npm.yml`, run `51848390709`) : `ro0t-cli@0.2.0`
  publié (`latest`, provenance SLSA), installation réelle vérifiée sous
  Windows x64 dans un préfixe temporaire (`ro0t --version` → `ro0t 0.2.0`,
  `ro0t doctor`).
- `cargo fmt --all` : OK.
- `cargo clippy --workspace --all-targets -- -D warnings` : 0 avertissement.
- `cargo test --workspace` : **130 tests réussis sous Linux, 131 sous Windows**
  (le test supplémentaire est `tray::tests::windows_tray_handle_registers_and_closes_cleanly`,
  spécifique à Windows), dont `r4-web` 11 unitaires + 6 tests d'intégration dans
  `crates/r4-web/tests/console_api.rs`, `r4-ai`, `r4-storage`, `r4-network`,
  `r4-jobs` et `apps/ro0t/tests/cli.rs`. Le test de comparaison de scans
  accepte désormais `closed` (RST Linux) ou `filtered` (timeout Windows) pour
  un port fermé.
- `npm run build` dans `web/console` : TypeScript + Vite OK en CI
  Ubuntu/Windows et localement.
- Parcours UI rejoué manuellement dans Chrome headless le 2026-12-25 : 15 routes
  sans erreur console, scan TCP loopback en 2 étapes (plan → confirmation),
  tâche terminée, historique, rapports texte/CSV/HTML, script NSE intégré et
  AI Hub hors ligne. Ce parcours manuel n'est pas un test E2E automatisé.

### Limites honnêtes

- Parité Nmap complète **non atteinte** : pas de SYN/raw sockets, pas
  d'évasion, pas de moteur NSE complet, pas de découverte LAN par défaut.
- Tray natif : Windows uniquement ; sous Linux et macOS le service démarre sans
  icône (repli documenté). Le code source macOS reste conservé.
- Le test de l'IA utilise un fournisseur mock local ; aucun test live NVIDIA
  n'est automatisé.
- Aucun test navigateur E2E automatisé de l'interface React (seuls le build,
  les API et un parcours manuel sont vérifiés).

## Socle existant (avant les Lots 1 à 7)

| Fonctionnalité | Statut | Emplacement | Preuve / tests | Linux | Windows | macOS | Limites et prochaine étape |
|---|---|---|---|---|---|---|---|
| Workspace Rust et CLI | IMPLEMENTED | `Cargo.toml`, `apps/ro0t`, `crates/r4-cli` | `fmt`, `clippy -D warnings`, `cargo test`; CI GitHub Actions | VERIFIED (CI) | VERIFIED | NOT TESTED | macOS non distribué |
| Inventaire d'interfaces | IMPLEMENTED | `crates/r4-platform` | Tests d'énumération et calcul subnet | VERIFIED (CI) | VERIFIED | NOT TESTED | Passif uniquement |
| Découverte d'hôtes loopback | PARTIAL | `crates/r4-network` | Test timeout + non-loopback `Uncertain` | VERIFIED (CI) | VERIFIED | NOT TESTED | Sondes actives hors loopback soumises à opt-in explicite |
| TCP Connect loopback | IMPLEMENTED | `crates/r4-network`, `crates/r4-core` | Tests listener local, classification, annulation | VERIFIED (CI) | VERIFIED | NOT TESTED | Cibles non-loopback refusées sans opt-in |
| TCP SYN/ACK/FIN/NULL/Xmas | NOT STARTED | — | Aucun moteur ni test | NOT TESTED | NOT TESTED | NOT TESTED | Pas de raw sockets ni d'évasion |
| UDP loopback | IMPLEMENTED | `crates/r4-network` | Tests IPv4/IPv6 validation, erreurs, réponse `Open` | VERIFIED (CI) | VERIFIED | NOT TESTED | Max 64 ports, loopback uniquement |
| Détection de services (bannières) | PARTIAL | `crates/r4-network` | Tests assainissement ANSI, SSH passif, HTTP `Server:` | VERIFIED (CI) | VERIFIED | NOT TESTED | Signatures de base uniquement (SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis) |
| Empreinte système | PARTIAL | `crates/r4-network` | Heuristique `cfg!(target_os)` loopback | VERIFIED (CI) | VERIFIED | NOT TESTED | Aucune empreinte distante |
| Évaluation de vulnérabilités | PARTIAL | `crates/r4-network` | Tests ports ouverts uniquement (`assess`/`--kind vulnerabilities`) | VERIFIED (CI) | VERIFIED | NOT TESTED | Heuristiques locales, pas de base CVE |
| Audit complet loopback | IMPLEMENTED | `apps/ro0t` | `scan --kind complete` (TCP persisté + services + OS + heuristiques) | VERIFIED (CI) | VERIFIED | NOT TESTED | Loopback uniquement |
| Configuration TOML (`settings`/`config`) | IMPLEMENTED | `crates/r4-common`, `apps/ro0t` | Tests round-trip, validation, sauvegarde atomique | VERIFIED (CI) | VERIFIED | NOT TESTED | Aucun secret stocké dans TOML |
| TUI interactive par menu | IMPLEMENTED | `crates/r4-tui`, `apps/ro0t` | Tests rendu, parsing choix, EOF | VERIFIED (CI) | VERIFIED | NOT TESTED | Menu texte ; tableau de bord Ratatui non requis |
| NVIDIA AI (client CLI optionnel) | PARTIAL | `apps/ro0t` | Tests payload/parsing JSON, explication port locale | VERIFIED (CI) | TESTED | NOT TESTED | Appel HTTP live non testé sans `NVIDIA_API_KEY` |
| SQLite / historique / `analyze` | IMPLEMENTED | `crates/r4-storage`, `apps/ro0t` | Tests migrations v1→v2→v3, round-trip scans/tâches/préférences, `summarize_scan` | VERIFIED (CI, v1) | VERIFIED | NOT TESTED | Schéma v3 (voir `docs/DATABASE.md`) ; backup/restauration et purge automatique absents |
| Rapports JSON/HTML/TXT | IMPLEMENTED | `crates/r4-report`, `apps/ro0t` | Rendu complet (dont timeout/concurrence/annulé HTML), refus d'écrasement | VERIFIED (CI) | VERIFIED | NOT TESTED | Console : 7 formats (voir ci-dessus) |
| Distribution/installation npm | IMPLEMENTED | `npm/ro0t-cli`, `.github/workflows/*.yml` | CI (4 archives + manifeste), release `v0.2.0` (4 builds, tests natifs x64, E2E npm, 6 jobs verts), publication OIDC `0.2.0` avec provenance, installation réelle depuis npm dans un préfixe temporaire (`ro0t --version` → `ro0t 0.2.0`, `ro0t doctor`) ; historique `v0.1.6` (installation globale vérifiée) | VERIFIED (CI) | VERIFIED (x64) | NON DISTRIBUÉ | `0.1.3` publiée sans manifeste (inutilisable) ; arm64 compilés et empaquetés, sans tests sur ces architectures |
| Mise à jour automatique au lancement | IMPLEMENTED | `npm/ro0t-cli/scripts/auto-update.js`, `npm/ro0t-cli/bin/ro0t.js`, `.ro0t-version` | Tests npm : SemVer, opt-out config/env, registre injoignable, tarball/archive/Manifeste invalides, remplacement réel + E2E lanceur (Windows x64 local et release Linux/Windows) | VERIFIED (CI) | VERIFIED (x64) | NON DISTRIBUÉ | Actif par défaut à partir de `0.1.6` ; `--version`/`--help` hors ligne ; désactivable via `auto_update = false` ou `RO0T_NO_AUTO_UPDATE=1` ; une installation `0.1.5` ou antérieure exige une dernière mise à jour npm manuelle |
| CI / release — assets console embarqués | IMPLEMENTED, TESTED | `.github/workflows/ci.yml`, `.github/workflows/release.yml` | `ci.yml` exécuté vert (run `51843657171`) : build Node 24 + `npm ci && npm run build` puis tests Rust avec `RO0T_REQUIRE_CONSOLE=1` ; `release.yml` vert sur le tag `v0.2.0` (run `51847021297`, 4 cibles, archives + manifeste) ; publication npm `0.2.0` (run `51848390709`) et installation réelle (`ro0t 0.2.0`) | VERIFIED (CI + release) | VERIFIED (CI + release) | NON DISTRIBUÉ | Console publiée dans `0.2.0` ; pas de test E2E navigateur automatisé |
| Traceroute / cartographie / CVE | NOT STARTED | — | Aucun moteur | NOT TESTED | NOT TESTED | NOT TESTED | Hors périmètre actuel |

## Suite prévue

- **Validation croisée** : ajouter des tests navigateur E2E automatisés de
  l'interface React (la CI Ubuntu/Windows valide déjà les Lots 1 à 7).
- **Tray Linux/macOS** : ajouter une icône native (tray-icon/StatusNotifier)
  en conservant le repli actuel sans icône.
- **Parité Nmap** : n'ajouter SYN/raw, évasion ou NSE étendu que sur
  justification, avec environnements de test autorisés dédiés et sans
  revendiquer la parité avant preuves.

Les Lots 1 à 7 (console locale) sont publiés dans le paquet npm `0.2.0` et la
release GitHub `v0.2.0`.

## Historique de publication npm

- `0.1.3` : publiée manuellement sans `release-manifest.json` ; l'installation
  échoue (« no pinned release manifest »).
- `0.1.5` : publiée par `.github/workflows/publish-npm.yml` (trusted publishing
  OIDC) à partir de la release GitHub `v0.1.5` (4 archives + manifeste), avec
  attestation de provenance SLSA ; `npm install -g ro0t-cli` vérifié sous
  Windows x64 (`ro0t --version` → `ro0t 0.1.5`, `ro0t doctor`).
- `0.1.6` : mise à jour automatique au lancement du lanceur npm, validation
  stricte des endpoints IA loopback, comparaison SemVer avec préversions,
  clé `auto_update`, remplacement du binaire avec sauvegarde ; publiée par
  `publish-npm.yml` (OIDC) depuis la release GitHub `v0.1.6` ; installation
  globale vérifiée sous Windows x64 (`ro0t --version` → `ro0t 0.1.6`) et
  mécanisme de mise à jour automatique vérifié au lancement contre le registre
  npm et la release GitHub réels (`0.1.5 → 0.1.6`). Le lanceur auto-actualisable
  apparaît avec `0.1.6` : les installations `0.1.5` ou antérieures nécessitent
  une dernière mise à jour npm manuelle.
- `0.2.0` : Ro0t Security Console v1.0 (Lots 1 à 7) — backend Axum, 14 modules
  React embarqués dans le binaire, SQLite v3, 7 types de tâches, 7 formats de
  rapports, service détaché/tray/`stop`/`autostart`, coffre IA chiffré, NSE en
  bac à sable — publiée par `publish-npm.yml` (OIDC, run `51848390709`) depuis
  la release GitHub `v0.2.0` (workflow release run `51847021297`, 4 archives +
  manifeste) ; installation réelle vérifiée sous Windows x64 dans un préfixe
  temporaire (`ro0t --version` → `ro0t 0.2.0`, `ro0t doctor`).
- Le tag `v0.1.4` (ancien workflow incluant des runners macOS) n'a jamais
  donné de release ; il est remplacé par `v0.1.5`.

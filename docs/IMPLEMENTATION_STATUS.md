# Suivi de l'implémentation

Dernière mise à jour: 2026-12-25.

Les statuts suivent les critères du projet: `NOT STARTED`, `IN PROGRESS`,
`PARTIAL`, `IMPLEMENTED`, `TESTED`, `VERIFIED`. `VERIFIED` signifie que les
tests ou l'exécution ont effectivement été réalisés sur la plateforme indiquée;
une compilation seule ne suffit pas.

| Fonctionnalité | Statut | Emplacement | Preuve / tests | Linux | Windows | macOS | Limites et prochaine étape |
|---|---|---|---|---|---|---|---|
| Workspace Rust et CLI | IMPLEMENTED | `Cargo.toml`, `apps/ro0t`, `crates/r4-cli` | `fmt`, `clippy -D warnings`, `cargo test`; CI GitHub Actions | VERIFIED (CI) | VERIFIED | NOT TESTED | macOS non distribué |
| Inventaire d'interfaces | IMPLEMENTED | `crates/r4-platform` | Tests d'énumération et calcul subnet | VERIFIED (CI) | VERIFIED | NOT TESTED | Passif uniquement |
| Découverte d'hôtes loopback | PARTIAL | `crates/r4-network` | Test timeout + non-loopback `Uncertain` | VERIFIED (CI) | VERIFIED | NOT TESTED | Sondes actives hors loopback interdites |
| TCP Connect loopback | IMPLEMENTED | `crates/r4-network`, `crates/r4-core` | Tests listener local, classification, annulation | VERIFIED (CI) | VERIFIED | NOT TESTED | Cibles non-loopback refusées |
| TCP SYN/ACK/FIN/NULL/Xmas | NOT STARTED | — | Aucun moteur ni test | NOT TESTED | NOT TESTED | NOT TESTED | Pas de raw sockets ni d'évasion |
| UDP loopback | IMPLEMENTED | `crates/r4-network` | Tests IPv4/IPv6 validation, erreurs, réponse `Open` | VERIFIED (CI) | VERIFIED | NOT TESTED | Max 64 ports, loopback uniquement |
| Détection de services (bannières) | PARTIAL | `crates/r4-network` | Tests assainissement ANSI, SSH passif, HTTP `Server:` | VERIFIED (CI) | VERIFIED | NOT TESTED | Signatures de base uniquement (SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis) |
| Empreinte système | PARTIAL | `crates/r4-network` | Heuristique `cfg!(target_os)` loopback | VERIFIED (CI) | VERIFIED | NOT TESTED | Aucune empreinte distante |
| Évaluation de vulnérabilités | PARTIAL | `crates/r4-network` | Tests ports ouverts uniquement (`assess`/`--kind vulnerabilities`) | VERIFIED (CI) | VERIFIED | NOT TESTED | Heuristiques locales, pas de base CVE |
| Audit complet loopback | IMPLEMENTED | `apps/ro0t` | `scan --kind complete` (TCP persisté + services + OS + heuristiques) | VERIFIED (CI) | VERIFIED | NOT TESTED | Loopback uniquement |
| Configuration TOML (`settings`/`config`) | IMPLEMENTED | `crates/r4-common`, `apps/ro0t` | Tests round-trip, validation, sauvegarde atomique | VERIFIED (CI) | VERIFIED | NOT TESTED | Aucun secret stocké dans TOML |
| TUI interactive par menu | IMPLEMENTED | `crates/r4-tui`, `apps/ro0t` | Tests rendu, parsing choix, EOF | VERIFIED (CI) | VERIFIED | NOT TESTED | Menu texte ; tableau de bord Ratatui non requis |
| NVIDIA AI (client optionnel) | PARTIAL | `apps/ro0t` | Tests payload/parsing JSON, explication port locale | VERIFIED (CI) | TESTED | NOT TESTED | Appel HTTP live non testé sans `NVIDIA_API_KEY` |
| SQLite / historique / `analyze` | PARTIAL | `crates/r4-storage`, `apps/ro0t` | Tests migrations, round-trip, `summarize_scan` | VERIFIED (CI) | VERIFIED | NOT TESTED | Schéma v1 ; backup/restauration absents |
| Rapports JSON/HTML/TXT | PARTIAL | `crates/r4-report`, `apps/ro0t` | Rendu complet (dont timeout/concurrence/annulé HTML), refus d'écrasement | VERIFIED (CI) | VERIFIED | NOT TESTED | Limité aux observations TCP loopback |
| Distribution/installation npm | IMPLEMENTED | `npm/ro0t-cli`, `.github/workflows/*.yml` | CI (4 archives + manifeste), release `v0.1.6` (4 builds, tests natifs x64, E2E npm), publication OIDC `0.1.6` avec provenance, installation globale depuis npm (`npm install -g ro0t-cli`, `ro0t --version` → `ro0t 0.1.6`) | VERIFIED (CI) | VERIFIED (x64) | NON DISTRIBUÉ | `0.1.3` publiée sans manifeste (inutilisable) ; arm64 compilés et empaquetés, sans tests sur ces architectures |
| Mise à jour automatique au lancement | IMPLEMENTED | `npm/ro0t-cli/scripts/auto-update.js`, `npm/ro0t-cli/bin/ro0t.js`, `.ro0t-version` | Tests npm : SemVer, opt-out config/env, registre injoignable, tarball/archive/Manifeste invalides, remplacement réel + E2E lanceur (Windows x64 local et release Linux/Windows) | VERIFIED (CI) | VERIFIED (x64) | NON DISTRIBUÉ | Actif par défaut à partir de `0.1.6` ; `--version`/`--help` hors ligne ; désactivable via `auto_update = false` ou `RO0T_NO_AUTO_UPDATE=1` ; une installation `0.1.5` ou antérieure exige une dernière mise à jour npm manuelle |
| Traceroute / cartographie / CVE | NOT STARTED | — | Aucun moteur | NOT TESTED | NOT TESTED | NOT TESTED | Hors périmètre actuel |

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
- Le tag `v0.1.4` (ancien workflow incluant des runners macOS) n'a jamais
  donné de release ; il est remplacé par `v0.1.5`.

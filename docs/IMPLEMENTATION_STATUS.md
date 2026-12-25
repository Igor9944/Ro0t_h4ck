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
| Distribution/installation npm | IMPLEMENTED | `npm/ro0t-cli`, `.github/workflows/*.yml` | CI (4 archives + manifeste), release `v0.1.5` (4 builds, tests natifs x64, E2E npm), tarball npm `0.1.5` vérifié avec manifeste ; publication npm bloquée (trusted publisher npmjs.com non configuré) | VERIFIED (CI) | VERIFIED (local, x64) | NON DISTRIBUÉ | `0.1.3` publiée sans manifeste (inutilisable) ; `0.1.5` pas encore sur npm ; arm64 compilés et empaquetés, sans tests sur ces architectures |
| Traceroute / cartographie / CVE | NOT STARTED | — | Aucun moteur | NOT TESTED | NOT TESTED | NOT TESTED | Hors périmètre actuel |

## Historique de publication npm

- `0.1.3` : publiée manuellement sans `release-manifest.json` ; l'installation
  échoue (« no pinned release manifest »).
- `0.1.5` : release GitHub `v0.1.5` publiée (4 archives + manifeste). Le
  workflow `publish-npm.yml` a validé la release, les SHA-256, les tests et le
  tarball (manifeste inclus), mais le `PUT` npm échoue en `E404` : le trusted
  publisher GitHub Actions doit être configuré sur npmjs.com pour `ro0t-cli`
  (repo `Igor9944/Ro0t_h4ck`, workflow `publish-npm.yml`, environnement
  `npm-publish`). Après cette configuration, relancer le workflow publie
  `0.1.5`.
- Le tag `v0.1.4` (ancien workflow incluant des runners macOS) n'a jamais
  donné de release ; il est remplacé par `v0.1.5`.

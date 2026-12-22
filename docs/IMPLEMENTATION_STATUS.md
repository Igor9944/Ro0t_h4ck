# Suivi de l'implémentation

Dernière mise à jour: 2026-12-22.

Les statuts suivent les critères du projet: `NOT STARTED`, `IN PROGRESS`,
`PARTIAL`, `IMPLEMENTED`, `TESTED`, `VERIFIED`. `VERIFIED` signifie que les
tests ou l'exécution ont effectivement été réalisés sur la plateforme indiquée;
une compilation seule ne suffit pas.

| Fonctionnalité | Statut | Emplacement | Preuve / tests | Linux | Windows | macOS | Limites et prochaine étape |
|---|---|---|---|---|---|---|---|
| Workspace Rust et CLI | IMPLEMENTED | `Cargo.toml`, `apps/ro0t`, `crates/r4-cli` | `fmt`, `clippy -D warnings`, `cargo test` | NOT TESTED | VERIFIED | NOT TESTED | Valider CI Linux/macOS |
| Inventaire d'interfaces | IMPLEMENTED | `crates/r4-platform` | Tests d'énumération et calcul subnet | NOT TESTED | VERIFIED | NOT TESTED | Passif uniquement |
| Découverte d'hôtes loopback | PARTIAL | `crates/r4-network` | Test timeout + non-loopback `Uncertain` | NOT TESTED | VERIFIED | NOT TESTED | Sondes actives hors loopback interdites |
| TCP Connect loopback | IMPLEMENTED | `crates/r4-network`, `crates/r4-core` | Tests listener local, classification, annulation | NOT TESTED | VERIFIED | NOT TESTED | Cibles non-loopback refusées |
| TCP SYN/ACK/FIN/NULL/Xmas | NOT STARTED | — | Aucun moteur ni test | NOT TESTED | NOT TESTED | NOT TESTED | Pas de raw sockets ni d'évasion |
| UDP loopback | IMPLEMENTED | `crates/r4-network` | Tests IPv4/IPv6 validation, erreurs, réponse `Open` | NOT TESTED | VERIFIED | NOT TESTED | Max 64 ports, loopback uniquement |
| Détection de services (bannières) | PARTIAL | `crates/r4-network` | Tests assainissement ANSI, SSH passif, HTTP `Server:` | NOT TESTED | VERIFIED | NOT TESTED | Signatures de base uniquement (SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis) |
| Empreinte système | PARTIAL | `crates/r4-network` | Heuristique `cfg!(target_os)` loopback | NOT TESTED | VERIFIED | NOT TESTED | Aucune empreinte distante |
| Évaluation de vulnérabilités | PARTIAL | `crates/r4-network` | Tests ports ouverts uniquement (`assess`/`--kind vulnerabilities`) | NOT TESTED | VERIFIED | NOT TESTED | Heuristiques locales, pas de base CVE |
| Audit complet loopback | IMPLEMENTED | `apps/ro0t` | `scan --kind complete` (TCP persisté + services + OS + heuristiques) | NOT TESTED | VERIFIED | NOT TESTED | Loopback uniquement |
| Configuration TOML (`settings`/`config`) | IMPLEMENTED | `crates/r4-common`, `apps/ro0t` | Tests round-trip, validation, sauvegarde atomique | NOT TESTED | VERIFIED | NOT TESTED | Aucun secret stocké dans TOML |
| TUI interactive par menu | IMPLEMENTED | `crates/r4-tui`, `apps/ro0t` | Tests rendu, parsing choix, EOF | NOT TESTED | VERIFIED | NOT TESTED | Menu texte ; tableau de bord Ratatui non requis |
| NVIDIA AI (client optionnel) | PARTIAL | `apps/ro0t` | Tests payload/parsing JSON, explication port locale | NOT TESTED | TESTED | NOT TESTED | Appel HTTP live non testé sans `NVIDIA_API_KEY` |
| SQLite / historique / `analyze` | PARTIAL | `crates/r4-storage`, `apps/ro0t` | Tests migrations, round-trip, `summarize_scan` | NOT TESTED | VERIFIED | NOT TESTED | Schéma v1 ; backup/restauration absents |
| Rapports JSON/HTML/TXT | PARTIAL | `crates/r4-report`, `apps/ro0t` | Rendu complet (dont timeout/concurrence/annulé HTML), refus d'écrasement | NOT TESTED | VERIFIED | NOT TESTED | Limité aux observations TCP loopback |
| Distribution/installation npm | PARTIAL | `npm/ro0t-cli`, `.github/workflows/*.yml` | Tests npm + `ro0t.js` LF + install globale épinglée locale | CONFIGURED, NOT RUN | VERIFIED (x64) | CONFIGURED, NOT RUN | Release GitHub et package npm non publiés |
| Traceroute / cartographie / CVE | NOT STARTED | — | Aucun moteur | NOT TESTED | NOT TESTED | NOT TESTED | Hors périmètre actuel |

## Checklist avant publication npm (seule étape restante pour `npm install -g ro0t-cli`)

1. Committer et pousser les changements sur `main` (avec autorisation explicite).
2. Créer et pousser le tag `v0.1.0` pour déclencher `.github/workflows/release.yml` (6 builds natifs + `release-manifest.json` en brouillon).
3. Vérifier les 6 archives et sommes SHA-256, puis publier la release GitHub manuellement.
4. Configurer le trusted publisher npm (OIDC) ou effectuer la publication initiale manuelle protégée par 2FA, puis lancer `.github/workflows/publish-npm.yml`.
5. Vérifier `npm view ro0t-cli version` et `npm install -g ro0t-cli` dans un terminal propre.

# Suivi de l'implémentation

Dernière mise à jour: 2026-12-21.

Les statuts suivent les critères du projet: `NOT STARTED`, `IN PROGRESS`,
`PARTIAL`, `IMPLEMENTED`, `TESTED`, `VERIFIED`. `VERIFIED` signifie que les
tests ou l'exécution ont effectivement été réalisés sur la plateforme indiquée;
une compilation seule ne suffit pas.

| Fonctionnalité | Statut | Emplacement | Preuve / tests | Linux | Windows | macOS | Limites et prochaine étape |
|---|---|---|---|---|---|---|---|
| Workspace Rust et CLI | PARTIAL | `Cargo.toml`, `apps/ro0t`, `crates/r4-cli` | `cargo check`, tests Clap | NOT TESTED | VERIFIED | NOT TESTED | Ajouter CI Linux/macOS |
| Inventaire d'interfaces | IMPLEMENTED | `crates/r4-platform` | Tests d'énumération et calcul subnet | NOT TESTED | VERIFIED | NOT TESTED | Découverte active séparée |
| Découverte active des hôtes | NOT STARTED | `crates/r4-network` | Aucun test de découverte LAN | NOT TESTED | NOT TESTED | NOT TESTED | Sondes actives hors loopback non disponibles |
| TCP Connect loopback | PARTIAL | `crates/r4-network`, `crates/r4-core` | Tests listener local, classification et annulation | NOT TESTED | VERIFIED | NOT TESTED | Cibles non-loopback refusées |
| TCP SYN/ACK/FIN/NULL/Xmas | NOT STARTED | — | Aucun moteur ni test | NOT TESTED | NOT TESTED | NOT TESTED | Pas de raw sockets ni d'évasion |
| UDP | NOT STARTED | — | Aucun moteur ni test | NOT TESTED | NOT TESTED | NOT TESTED | À évaluer dans un environnement contrôlé |
| Détection de services/versions | NOT STARTED | — | Aucun moteur ni fixture | NOT TESTED | NOT TESTED | NOT TESTED | Aucun probe applicatif |
| Empreinte système | NOT STARTED | — | Aucun moteur ni fixture VM | NOT TESTED | NOT TESTED | NOT TESTED | Aucune estimation produite |
| Évaluation de vulnérabilités | NOT STARTED | — | Aucune règle ou source de données | NOT TESTED | NOT TESTED | NOT TESTED | Aucun verdict CVE produit |
| Traceroute/cartographie | NOT STARTED | — | Aucun moteur | NOT TESTED | NOT TESTED | NOT TESTED | Non disponible |
| Plugins | NOT STARTED | — | Aucun runtime ou registre | NOT TESTED | NOT TESTED | NOT TESTED | Non disponible |
| TUI | NOT STARTED | `crates/r4-tui` | Pas d'écran fonctionnel | NOT TESTED | NOT TESTED | NOT TESTED | Crate réservée |
| Progression CLI / événements | PARTIAL | `crates/r4-domain`, `crates/r4-network`, `crates/r4-core` | Événements TCP réels affichés | NOT TESTED | VERIFIED | NOT TESTED | Pas d'animation dédiée ni d'events persistés |
| Orchestration et annulation | PARTIAL | `crates/r4-core` | Tests lifecycle et scan local | NOT TESTED | VERIFIED | NOT TESTED | Les événements d'erreur/partiel restent à compléter |
| SQLite / historique | PARTIAL | `crates/r4-storage`, `apps/ro0t` | Migrations, limites, round-trip fichier, comparaison et scope loopback | NOT TESTED | VERIFIED | NOT TESTED | Schéma v1: scans et ports; backup/restauration absents |
| Rapports JSON/HTML/TXT | PARTIAL | `crates/r4-report`, `apps/ro0t` | Rendu, observations, refus d'écrasement | NOT TESTED | VERIFIED | NOT TESTED | Limité aux résultats TCP loopback |
| NVIDIA AI | NOT STARTED | — | Aucun client ou secret configuré | NOT TESTED | NOT TESTED | NOT TESTED | Optionnel, post-scan uniquement |
| Support multiplateforme | PARTIAL | `crates/r4-platform`, adaptateurs système | Vérification runtime Windows uniquement | NOT TESTED | VERIFIED | NOT TESTED | Exécuter CI et tests sur les trois OS |
| CI automatisée | IMPLEMENTED | `.github/workflows/ci.yml` | Matrice fmt/check/clippy/test/release build; exécution distante en attente | CONFIGURED, NOT RUN | CONFIGURED, NOT RUN | CONFIGURED, NOT RUN | Vérifier le premier run GitHub Actions; aucun test privilégié |
| Performance et benchmarks | PARTIAL | `crates/r4-network` | Concurrence et volumes bornés; pas de benchmark | NOT TESTED | TESTED | NOT TESTED | Ajouter mesures reproductibles locales |
| Distribution/installation | PARTIAL | `npm/ro0t-cli`, workflows de release, `docs/INSTALLATION.md`, `docs/DISTRIBUTION.md` | Tests Node locaux; release native et installation npm non exécutées | CONFIGURED, NOT RUN | CONFIGURED, LOCAL ONLY | CONFIGURED, NOT RUN | Package npm et release non publiés; ne pas annoncer les plateformes avant CI native réussie |
| Lanceur npm et installateur | IMPLEMENTED | `npm/ro0t-cli/bin/ro0t.js`, `scripts/*.js`, tests | 16 tests npm avec binaire Windows réel: install/sha/extraction/exécution, 404/manifeste, lanceur E2E/signaux | NOT RUN | VERIFIED (x64) | NOT RUN | Package/release non publiés; installer testé avec release locale et manifeste injecté |
| Nom public `ro0t`, aide sans argument | IMPLEMENTED | `apps/ro0t`, `crates/r4-cli` | `ro0t` sans args affiche l'aide (exit 0), `Usage: ro0t`, test d'intégration | NOT TESTED | VERIFIED | NOT TESTED | Harmoniser le reste des messages/texte éventuel |
| Listes de ports séparées par espaces (PowerShell) | IMPLEMENTED | `apps/ro0t/src/bootstrap.rs` | test unitaire + scan PowerShell non quoté `8000,22` | NOT TESTED | VERIFIED | NOT TESTED | Documenter les guillemets comme préférence |
| Documentation | PARTIAL | `README.md`, `docs/` | Guides pour les fonctions présentes | NOT TESTED | VERIFIED | NOT TESTED | Guides des moteurs futurs à écrire à leur implémentation |

## Résultats de validation actuels

Sur Windows x64 :

- `cargo fmt --all -- --check`: réussi;
- `cargo clippy --workspace --all-targets -- -D warnings`: réussi;
- `cargo test --workspace`: réussi, 36 tests (dont l'aide `ro0t` sans argument);
- `cargo build --release -p ro0t_cli --bin ro0t`: réussi;
- tests CLI end-to-end loopback: écoute locale détectée comme `Open`, historique,
  consultation, exports JSON/HTML/TXT et refus d'écrasement vérifiés;
- tests npm: 16 passants avec le binaire natif réel, dont installeur
  (téléchargement, SHA-256, extraction unique, `--version`, cas 404/manifeste
  invalide) et lanceur E2E (args, `--version`, `--help`, code de sortie,
  binaire manquant);
- installation globale avec un paquet source + manifeste injecté et release
  locale servie sur HTTP, vérifiée dans un **nouveau processus PowerShell** :
  `ro0t --version`, `--help`, `doctor`, `scan` avec port local ouvert,
  `where.exe ro0t`; désinstallation vérifiée;
- correction et vérification de la liste de ports non quotée par PowerShell
  (`--ports 8000,22`) et de l'aide sans argument (`ro0t`);
- le paquet npm et la release GitHub ne sont pas publiés; aucun `npm publish`
  n'a été exécuté.

Les limites de sécurité et les capacités exactes sont aussi décrites dans
[SECURITY_MODEL.md](./SECURITY_MODEL.md) et [PLATFORM_SUPPORT.md](./PLATFORM_SUPPORT.md).

## Checklist avant publication npm

1. Committer/pousser les changements (avec autorisation explicite).
2. Créer et pousser le tag `v0.1.0`; laisser le workflow de release produire
   les six builds, les tests par cible, l'installeur/lanceur E2E et la release
   brouillon.
3. Inspecter les six archives et `release-manifest.json`, puis publier la
   release GitHub manuellement.
4. Configurer le trusted publisher npm (ou autoriser la première publication
   manuelle protégée par 2FA) et l'environnement GitHub `npm-publish`.
5. Lancer `Publish npm package` avec la version sans `v`; vérifier
   `npm view ro0t-cli version`, une installation dans un environnement propre,
   `ro0t --version`/`doctor`, puis la désinstallation.
6. Mettre à jour la documentation avec le statut réel de chaque plateforme
   après les runs GitHub.

## Continuation recommandée

1. Exécuter le workflow de release sur un tag, vérifier les six jobs natifs,
   puis publier manuellement la release brouillon et le package npm.
2. Étendre SQLite avec de nouvelles migrations uniquement lorsqu'une fonction
   réelle consomme ces données; ajouter ensuite sauvegarde/restauration et
   nettoyage avec tests.
3. Construire une TUI qui expose uniquement l'inventaire local, les scans
   loopback, l'historique et les rapports déjà implémentés.
4. Continuer les guides de support/installation et mesurer les performances
   dans des tests locaux contrôlés.

Les scans actifs restent loopback-only; aucun jalon ne doit contourner cette
limite ni présenter des moteurs réseau non implémentés comme disponibles.

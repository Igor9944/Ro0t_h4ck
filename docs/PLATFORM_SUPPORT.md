# Support plateforme

Les statuts sont basés uniquement sur les tests réellement exécutés.

| Fonctionnalité | Implémentée | Testé | Linux | Windows | macOS |
|---|---|---|---|---|---|
| Workspace / CLI | PARTIAL | VERIFIED | NOT TESTED | VERIFIED | NOT TESTED |
| Inventaire d'interfaces et sous-réseaux | IMPLEMENTED | VERIFIED | NOT TESTED | VERIFIED | NOT TESTED |
| TCP Connect loopback | IMPLEMENTED | VERIFIED | NOT TESTED | VERIFIED | NOT TESTED |
| SQLite: sessions et ports sélectionnés/observés | PARTIAL | TESTED | NOT TESTED | VERIFIED | NOT TESTED |
| Exports de rapports JSON, HTML et TXT | PARTIAL | TESTED | NOT TESTED | VERIFIED | NOT TESTED |
| Lanceur npm (args, stdout/stderr, code de sortie, signaux) | IMPLEMENTED | VERIFIED | NOT RUN | VERIFIED | NOT RUN |
| Installeur npm (téléchargement, SHA-256, extraction, `--version`) | IMPLEMENTED | VERIFIED | NOT RUN | VERIFIED (x64) | NOT RUN |
| Installation globale npm dans un nouveau PowerShell | CONFIGURED | VERIFIED (x64, préfixe temporaire et global) | NOT TESTED | VERIFIED | NOT TESTED |
| Builds et tests natifs de release (six cibles) | CONFIGURED | PARTIAL — Windows x64 local | NOT RUN | PARTIAL — x64 local, ARM64 non run | NOT RUN |
| Découverte active du LAN | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| UDP | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| SYN/ACK/FIN/NULL/Xmas | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| Détection de services | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| Empreinte OS | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| Évaluation de vulnérabilités | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| TUI | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| NVIDIA | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |

`network-interface` rapporte le nom, l'index, l'adresse MAC si disponible, les
adresses IP et les sous-réseaux déduits des masques système. Les états
opérationnels (UP/DOWN) ne sont pas fournis par cette interface et ne sont donc
pas annoncés. Les sondes TCP sont techniquement implémentées uniquement pour
`127.0.0.0/8` et `::1`; l'API du moteur rejette toute autre adresse.

## Statut Windows x64 vérifié localement

- build release `ro0t.exe` (`x86_64-pc-windows-msvc`) ;
- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace`
  (36 tests, dont l'aide sans argument) ;
- tests npm : 16 passants avec le binaire natif réel, dont installateur
  (téléchargement, SHA-256, extraction, exécution, cas 404/manifeste
  invalide) et lanceur E2E (args, `--version`, `--help`, code de sortie,
  binaire manquant) ;
- installation globale avec un paquet source + manifeste injecté et une release
  servie localement, puis vérification dans un **nouveau processus PowerShell**
  : `ro0t --version`, `--help`, `doctor`, `scan` (port local ouvert), `where.exe ro0t` ;
- désinstallation npm vérifiée.

Ces vérifications utilisent un binaire et une release locaux (manifeste
injecté, pas de publication npm). Elles valident la mécanique Windows x64, pas
une publication publiée.

## Limites des autres plateformes

Linux x64/arm64, Windows ARM64 et macOS x64/arm64 sont configurées dans le
workflow de release avec des runners natifs, mais leurs builds/tests n'ont pas
été exécutés sur cet hôte. Le workflow GitHub Actions n'a pas non plus été
lancé depuis cette session : les statuts « CONFIGURED, NOT RUN » restent
valables pour les runs distants.

Aucune de ces plateformes ne doit être déclarée supportée ou publiée avant :
build natif réussi, tests natifs, installateur/lanceur E2E, release GitHub
contenant l'archive et le manifeste, puis publication npm si applicable.

Les tests SQLite et rapports ont été exécutés sous Windows. Les implémentations
utilisent des interfaces portables, mais aucun test Linux/macOS n'a été exécuté;
la compilation seule ne sera pas considérée comme validation de ces
plateformes.

Le workflow `.github/workflows/ci.yml` configure les vérifications Rust et les
tests npm sur Ubuntu/Windows. `.github/workflows/release.yml` ajoute des builds
et tests natifs pour les six cibles et l'installateur/lanceur par cible.

Le package npm n'est ni publié ni installé depuis une release publique. La
première release GitHub est créée en brouillon après réussite des builds; sa
publication et celle du package npm nécessitent des actions manuelles.
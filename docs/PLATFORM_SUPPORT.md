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
| Installation globale npm depuis le registre | IMPLEMENTED | NOT TESTED (0.1.5 pas encore publiée sur npm) | NOT TESTED | NOT TESTED | NOT DISTRIBUTED |
| Builds et tests natifs de release (quatre cibles) | IMPLEMENTED | VERIFIED | x64 testé ; ARM64 compilé | x64 testé ; ARM64 compilé | NOT DISTRIBUTED |
| Découverte active du LAN | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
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
  (suite complète, dont l'aide sans argument) ;
- tests npm : 30 tests passants avec le binaire natif réel, dont installateur
  (téléchargement, SHA-256, extraction, exécution, cas 404/manifeste
  invalide) et lanceur E2E (args, `--version`, `--help`, code de sortie,
  binaire manquant) ;
- installation globale avec un paquet source + manifeste injecté et une release
  servie localement, puis vérification dans un **nouveau processus PowerShell**
  : `ro0t --version`, `--help`, `doctor`, `scan` (port local ouvert), `where.exe ro0t` ;
- désinstallation npm vérifiée.

## Statut vérifié via GitHub Actions

- **CI (`.github/workflows/ci.yml`)** : verte sur `ubuntu-latest` et
  `windows-latest` — formatage, Clippy, `cargo check`, `cargo test --workspace`,
  tests npm, construction des quatre archives de distribution
  (`windows-x64`, `windows-arm64`, `linux-x64`, `linux-arm64`) et validation
  du manifeste SHA-256.
- **Release (`v0.1.5`, `.github/workflows/release.yml`)** : vérification des
  versions, qualité et tests, builds des quatre cibles, tests natifs et tests
  E2E installateur/lanceur npm réussis sur `windows-x64` et `linux-x64`, puis
  release GitHub publiée avec les quatre archives et `release-manifest.json`.
- **Publication npm (`publish-npm.yml`)** : workflow vert jusqu'à l'inspection
  du tarball (qui contient `release-manifest.json`) ; le `PUT` vers le registre
  échoue en `E404` car le trusted publisher GitHub Actions n'est pas encore
  configuré sur npmjs.com pour `ro0t-cli`. Le registre ne contient que `0.1.3`
  (sans manifeste, inutilisable).

## Limites des autres plateformes

- **Windows ARM64 et Linux ARM64** : compilés en multiplateforme et empaquetés
  par le workflow de release ; aucun test n'est exécuté sur ces architectures.
- **macOS x64/arm64** : non distribué. Aucun build macOS, le package npm
  n'autorise que `win32` et `linux`, et l'installeur refuse `darwin` avant
  tout téléchargement.
- La version npm `0.1.3` a été publiée sans `release-manifest.json` et ne peut
  pas installer de binaire ; utiliser `0.1.5` ou plus récent.

## Tests

- **Rust** : `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`.
- **npm** : `npm test --prefix npm/ro0t-cli`, et avec le binaire natif réel :
  `RO0T_TEST_BINARY=... RO0T_TEST_PLATFORM=... RO0T_TEST_ARCH=... npm test --prefix npm/ro0t-cli`.
- Les tests SQLite et rapports ont été exécutés sous Windows et en CI Linux ;
  aucun test macOS n'a été exécuté.

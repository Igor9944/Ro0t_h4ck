# Distribution npm et builds multiplateformes

Ce document décrit l'architecture de distribution de Ro0t_CLI. Le moteur reste
un binaire Rust : le package npm ne contient **aucun moteur réseau réimplémenté
en JavaScript** et ne remplace aucune commande existante.

## Principe

```text
npm install -g ro0t-cli
        |
        +-- postinstall (scripts/install.js)
              |
              +-- détection OS/architecture
              +-- lecture du manifeste de release épinglé (SHA-256)
              +-- téléchargement du seul asset correspondant
              +-- vérification SHA-256
              +-- extraction d'un fichier unique
              +-- exécution de ro0t --version
              +-- installation atomique dans vendor/<cible>/
                     |
                     v
ro0t (bin/ro0t.js)  -->  binaire Rust natif  -->  moteur Rust
```

Le lanceur ne télécharge rien et ne réinstalle rien. L'installation n'a lieu
qu'à `npm install`, `npm update` ou `npm rebuild` du paquet global.

## Arborescence

```text
Ro0t_h4ck/
├── apps/ro0t/                  # binaire Rust : crate ro0t_cli, bin ro0t
├── crates/                     # moteur Rust (r4-cli, r4-core, r4-network, ...)
├── npm/ro0t-cli/               # package de distribution uniquement
│   ├── bin/ro0t.js             # lanceur : transmet args/stdout/stderr/code/signaux
│   ├── scripts/archive.js      # création/inspection/extraction tar (tar.exe sous Windows)
│   ├── scripts/install.js      # postinstall : télécharge, vérifie, installe
│   ├── scripts/resolve-platform.js
│   ├── scripts/verify-binary.js
│   ├── scripts/verify-release.js
│   ├── test/                   # tests unitaires, intégration installateur, E2E lanceur
│   ├── package.json
│   └── README.md
├── .github/workflows/
│   ├── ci.yml                  # qualité Rust + tests npm sur Ubuntu/Windows
│   ├── release.yml             # tag v* -> builds natifs, tests, release brouillon
│   └── publish-npm.yml         # publication manuelle OIDC après release publiée
├── docs/
│   ├── INSTALLATION.md
│   ├── RELEASING.md
│   └── DISTRIBUTION.md
├── Cargo.toml
└── README.md
```

Le binaire n'est pas commité. Le manifeste de release n'est pas commité non plus
avant une release GitHub existante : le workflow de publication l'injecte dans
le package juste avant `npm publish`. Un paquet source sans manifeste refuse
d'installer plutôt que de télécharger un binaire non vérifié.

## Package npm

Le paquet s'appelle `ro0t-cli`, expose le binaire `ro0t`, et sa version est
synchronisée avec `apps/ro0t/Cargo.toml` et `crates/r4-cli/Cargo.toml`.

| Champ | Valeur / rôle |
|---|---|
| `name` | `ro0t-cli` (publié sur npm : https://www.npmjs.com/package/ro0t-cli) |
| `version` | `0.1.5`, identique aux versions Cargo (version de la release `v0.1.5` ; publication npm en attente du trusted publisher) |
| `description` | `Rust-powered network scanner and security auditing CLI.` |
| `bin.ro0t` | `bin/ro0t.js` |
| `os` / `cpu` | quatre cibles natives : win32/linux x64/arm64 |
| `engines.node` | `>=18` (fetch global, `node --test`) |
| `files` | `bin/`, `scripts/`, `release-manifest.json`, README, LICENSE |
| `scripts.postinstall` | `node scripts/install.js` |
| `scripts.test` | `node --test` |

`os`/`cpu` déclare les quatre cibles prévues : win32/linux x64/arm64. La
publication npm est bloquée par le workflow jusqu'à ce que la release GitHub
contienne les quatre archives et le manifeste correspondant ; une cible dont le
build/test n'a pas réussi ne devient donc pas une cible publiée. Le statut réel par plateforme est dans
[PLATFORM_SUPPORT.md](PLATFORM_SUPPORT.md).

Si le nom `ro0t-cli` était déjà pris, l'alternative cohérente est
`@igor9944/ro0t-cli` (scope GitHub du dépôt), avec le même binaire `ro0t`.

## Installateur

`scripts/install.js` exécute, dans cet ordre :

1. lit la version dans `package.json` et la valide (semver) ;
2. détecte la cible via `process.platform`/`process.arch` ;
3. refuse explicitement toute autre OS/architecture ;
4. lit `release-manifest.json` ; sans manifeste, elle abandonne :
   `refusing to download an unverified binary` ;
5. vérifie le manifeste (schéma, version, un seul asset pour la cible, nom
   d'asset et nom de binaire attendus, SHA-256 au format 64 hex) ;
6. télécharge l'asset depuis GitHub Releases, avec timeout 30 s, limite
   100 MiB et suivi de redirection ;
7. vérifie le SHA-256 des octets téléchargés **avant** toute extraction ;
8. inspecte l'archive : elle doit contenir exactement un fichier régulier,
   le binaire attendu, à la racine ; refuse les répertoires, liens et entrées
   multiples ;
9. extrait dans un répertoire temporaire, exécute `ro0t --version` et exige
   exactement `ro0t <version>` ;
10. installe atomiquement (fichier temporaire puis renommage) dans
    `node_modules/ro0t-cli/vendor/<cible>/<binaire>`, puis recommande la
    vérification `--version` ;
11. nettoie le temporaire, même en cas d'erreur.

Aucun binaire non vérifié n'est exécuté ni installé. Le lanceur ne redonne
pas dans la foulée : si le binaire est absent, il affiche une erreur et
suggère `npm install -g ro0t-cli` ou `npm rebuild -g ro0t-cli`.

`RO0T_RELEASES_URL` permet de pointer vers un miroir interne pour les tests ou
un réseau fermé. Le manifeste et les SHA-256 restent épinglés dans le paquet :
la variable ne peut pas remplacer l'intégrité vérifiée.

Erreurs prévues et messages explicites :

| Situation | Message / comportement |
|---|---|
| OS/arch non supporté | `Unsupported platform or architecture: <platform>/<arch>.` |
| Absence de connexion | `Unable to reach release archive ...` |
| Release/asset absent | `... was not found (HTTP 404). The release may not be published yet.` |
| SHA-256 invalide | `SHA-256 mismatch: expected ..., got ...` |
| Téléchargement interrompu/timeout | `... download timed out or was interrupted.` |
| Archive invalide ou payload inattendu | `Release archive must contain only <binary> at its root.` |
| Binaire incompatible/version fausse | `Downloaded binary failed its --version check` / version inattendue |
| Permission d'écriture | message d'installation + suggestion de vérifier `npm config get prefix` |
| Manifeste absent | refus explicite, pas de téléchargement |

## Lanceur `bin/ro0t.js`

- résout `vendor/<cible>/<binaire>` (`ro0t.exe` sous Windows, `ro0t` ailleurs) ;
- vérifie l'existence et le bit exécutable ;
- spawne le binaire avec `stdio: "inherit"` : stdin, stdout, stderr sont
  conservés ;
- transmet tous les arguments sans modification ;
- propage le code de sortie ; sur POSIX, réénonce le signal reçu pour
  conserver le statut d'interruption ;
- installe/retire les handlers SIGINT/SIGTERM/SIGHUP (et SIGBREAK sous Windows)
  et transfère le signal au processus enfant ;
- affiche une erreur explicite si le binaire manque ou n'est pas exécutable.

Le lanceur ne modifie pas les arguments, n'ajoute pas d'options de sécurité et
ne contourne aucun contrôle du moteur Rust.

## Builds, archives et manifeste

Les quatre cibles buildées par le workflow de release :

| Système | Architecture | Binaire | Archive |
|---|---|---|---|
| Windows | x64 | `ro0t.exe` | `ro0t-v<version>-windows-x64.tar.gz` |
| Windows | arm64 | `ro0t.exe` | `ro0t-v<version>-windows-arm64.tar.gz` |
| Linux | x64 | `ro0t` | `ro0t-v<version>-linux-x64.tar.gz` |
| Linux | arm64 | `ro0t` | `ro0t-v<version>-linux-arm64.tar.gz` |

Le manifeste épinglé a ce schéma :

```json
{
  "schemaVersion": 1,
  "version": "0.1.5",
  "assets": [
    {
      "platform": "windows-x64",
      "file": "ro0t-v0.1.5-windows-x64.tar.gz",
      "binary": "ro0t.exe",
      "sha256": "<64 caractères hexadécimaux>"
    }
  ]
}
```

Le workflow `.github/workflows/release.yml` :

1. vérifie que tag, version npm et versions Cargo sont identiques ;
2. exécute `cargo fmt --check`, `cargo clippy -- -D warnings`,
   `cargo test --workspace` et les tests npm ;
3. compile et teste sur chaque runner natif (Windows x64/arm64, Linux
   x64/arm64) ;
4. exécute l'installateur et le lanceur avec le binaire natif de la cible ;
5. packe l'archive, génère `release-manifest.json` avec les SHA-256 ;
6. crée une **release GitHub en brouillon** (pas de publication publique
   automatique) ;
7. le workflow `publish-npm.yml`, déclenché manuellement, vérifie la release
   publiée, les quatre archives, les tests, puis publie avec npm trusted
   publishing/OIDC. Aucun token npm n'est stocké dans le dépôt.

La première publication peut nécessiter une authentification npm manuelle
protégée par 2FA pour créer le package ; ensuite, le trusted publisher OIDC
prend le relais. Voir [RELEASING.md](RELEASING.md).

## Statut de validation réel

- **Windows x64** : tests Rust et npm passants en local et dans GitHub Actions
  CI ; build de release, tests natifs et tests E2E installateur/lanceur
  réussis dans le workflow de release ; installation globale vérifiée
  localement à partir d'un paquet source avec manifeste injecté et une release
  servie localement (`ro0t --version`, `ro0t doctor`).
- **Linux x64** : tests Rust, npm et archives de distribution verts dans
  GitHub Actions CI ; build de release, tests natifs et tests E2E
  installateur/lanceur réussis dans le workflow de release.
- **Windows ARM64 et Linux ARM64** : compilés en multiplateforme et
  empaquetés par le workflow de release (archives et SHA-256 incluses dans la
  release `v0.1.5` et le manifeste npm) ; pas de tests exécutés sur ces
  architectures.
- **Publication npm** : `publish-npm.yml` a validé la release, les SHA-256,
  les tests et le tarball `0.1.5` (qui contient bien `release-manifest.json`),
  mais le `PUT` vers le registre échoue en `E404` tant que le trusted publisher
  GitHub Actions n'est pas configuré sur npmjs.com pour `ro0t-cli`. Le registre
  npm ne contient donc encore que `0.1.3` (sans manifeste, inutilisable).
- **macOS** : non distribué, aucun build.

## Tests

```bash
# Rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# npm (unitaires + intégration, sauf test natif désactivé)
npm test --prefix npm/ro0t-cli

# npm avec le binaire natif réel (Windows x64 ici)
RO0T_TEST_BINARY="$PWD/target/release/ro0t.exe" \
RO0T_TEST_PLATFORM=win32 RO0T_TEST_ARCH=x64 \
  npm test --prefix npm/ro0t-cli
```

Les tests couvrent : détection des quatre cibles, rejet des plateformes inconnues,
SHA-256 (correct et invalide), extraction d'un fichier unique, manifeste
incohérent, asset HTTP 404, téléchargement/vérification/extraction/exécution
du binaire natif, lanceur (args, code de sortie, binaire manquant, signal)
et E2E lanceur avec un binaire réel.

## Mise à jour

```powershell
ro0t update
```

la seule version publique npm et affiche la commande recommandée, sans
installer. L'utilisateur exécute :

```powershell
npm update -g ro0t-cli
```

## Sécurité et limites

- Le package npm est un mécanisme de distribution, pas un moteur.
- Aucune commande shell arbitraire, aucun privilège administrateur automatique,
  aucune désactivation de contrôle Windows, aucune collecte de télémétrie.
- L'installeur n'exécute que le binaire dont le SHA-256 et la version ont été
  vérifiés, et n'extrait qu'un fichier régulier unique.
- Les sondes actives Rust restent limitées à `127.0.0.0/8` et `::1` ; les
  commandes non implémentées conservent leurs messages explicites.
- La vérification repose sur le manifeste embarqué dans le paquet npm et sur
  les releases GitHub. Un utilisateur qui modifie le manifeste ou le paquet
  sort du modèle d'intégrité fourni ; npm et GitHub restent la source de
  confiance du registre/release.
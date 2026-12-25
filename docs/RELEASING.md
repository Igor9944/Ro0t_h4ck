# Préparer une release

## Avant le premier tag

Le numéro de version doit être identique dans :

- `apps/ro0t/Cargo.toml` ;
- `crates/r4-cli/Cargo.toml` ;
- `npm/ro0t-cli/package.json`.

La CI refuse un tag qui ne correspond pas à ces trois versions. Vérifier
localement avant de créer le tag :

```powershell
Push-Location web/console
npm ci
npm run build
Pop-Location
$env:RO0T_REQUIRE_CONSOLE = "1"
cargo build -p ro0t_cli
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm test --prefix npm/ro0t-cli
Push-Location npm/ro0t-cli
npm pack --dry-run
Pop-Location
```

Le workflow `.github/workflows/release.yml` démarre uniquement sur un tag de
version, par exemple `v0.1.6`. Il installe Node.js 24, compile `web/console`
(`npm ci && npm run build`), teste le workspace avec `RO0T_REQUIRE_CONSOLE=1`,
puis compile et exécute les tests sur les runners natifs Windows x64/ARM64 et
Linux x64/ARM64 (quatre cibles ; macOS n'est pas distribué). Chaque cible x64
valide aussi le téléchargement local, l'intégrité, l'extraction et l'exécution
du binaire via l'installateur npm. Un échec bloque la release et empêche le
package d'être publié. Les étapes de compilation des assets console sont en
place dans les workflows et validées par la CI pour les Lots 1 à 7 intégrés à
`main` (CI verte Ubuntu et Windows le 2026-12-25, run `51843657171`) ; la
console v1.0 n'est pas encore publiée dans `0.1.6` et `release.yml` n'a pas
encore été déclenché avec ces lots.

Après avoir commité et poussé les changements avec autorisation, créer et
pousser le tag voulu :

```sh
git tag v0.1.6
git push origin v0.1.6
```

Après réussite des quatre cibles, le workflow crée une **GitHub Release en
brouillon** contenant les archives `ro0t-v<version>-<plateforme>.tar.gz` et
`release-manifest.json`. Chaque cible x64 exécute aussi l'installeur et le
lanceur avec son binaire natif (téléchargement local, SHA-256, extraction,
`--version`, args/code de sortie). Inspecter les quatre builds et les sommes
SHA-256, puis publier le brouillon depuis GitHub seulement après approbation.
Le workflow npm télécharge ensuite ce manifeste et les archives, vérifie les
quatre sommes puis embarque le manifeste dans le package npm publié afin que la
référence SHA-256 ne soit pas obtenue depuis la même URL que l'archive à
installer.

Le paquet source ne contient pas de `release-manifest.json` : il est injecté
au moment de la publication. Un `npm install` du paquet source avant release
échoue donc volontairement avec un message explicite, sans télécharger de
binaire non vérifié.

## Publication npm avec OIDC

Le workflow `.github/workflows/publish-npm.yml` ne se lance que manuellement,
avec la version de la release GitHub déjà publiée. Il vérifie la version Cargo
et npm, exécute les tests et publie avec npm trusted publishing/OIDC; aucun
token npm n'est stocké dans le dépôt ou le workflow.

Configuration requise sur npm :

1. Se connecter sur npmjs.com avec le compte propriétaire du paquet
   (`ro0t_h4ck`), puis ouvrir
   https://www.npmjs.com/package/ro0t-cli/access → **Trusted Publisher** →
   **GitHub Actions** et renseigner exactement :
   - Organization or user : `Igor9944`
   - Repository : `Ro0t_h4ck`
   - Workflow filename : `publish-npm.yml`
   - Environment name : `npm-publish`
2. Autoriser `npm publish` pour ce trusted publisher.
3. Dans les réglages GitHub, configurer l'environnement `npm-publish` avec les
   approbateurs requis et protéger les tags de release.
4. Depuis **Actions → Publish npm package → Run workflow**, fournir la version
   sans `v`, par exemple `0.1.6`.

Un `npm error code E404` / `404 Not Found - PUT https://registry.npmjs.org/ro0t-cli`
à l'étape `npm publish` signifie que ce trusted publisher est absent ou ne
correspond pas exactement à ces quatre valeurs (le registre renvoie 404 pour ne
pas révéler l'existence du paquet). Après la première publication réussie, npm
valide la configuration (le statut « Pending validation » disparaît).

OIDC npm requiert un runner GitHub-hébergé, Node.js 22.14+ et npm CLI 11.5.1+;
le workflow utilise Node.js 24. Si npm ne permet pas de configurer un trusted
publisher avant la création du package, l'initialisation du package doit être
autorisée une première fois par son propriétaire npm. Ne jamais placer un
token npm dans le dépôt; une publication initiale manuelle, si nécessaire,
doit être effectuée depuis une session npm authentifiée et protégée par 2FA,
puis le trusted publisher OIDC doit être configuré pour les publications
suivantes.

## Contrôle après publication

```sh
npm view ro0t-cli version
npm install -g ro0t-cli
ro0t --version
ro0t doctor
```

À partir de la version `0.1.6`, les utilisateurs sont mis à jour
automatiquement au prochain lancement de `ro0t` (le lanceur installe le binaire
vérifié de la release publiée la plus récente). `ro0t update` informe sans rien
modifier et `npm update -g ro0t-cli` resynchronise le paquet npm complet
(lanceur et scripts). Les installations `0.1.5` ou antérieures ne contiennent
pas ce lanceur auto-actualisable : une dernière commande
`npm update -g ro0t-cli` (ou `npm install -g ro0t-cli`) est nécessaire pour
passer à `0.1.6`.

Après publication, vérifier la mise à jour automatique depuis une installation
dotée du lanceur auto-actualisable : remplacer temporairement
`vendor/<cible>/.ro0t-version` par la version précédente, lancer `ro0t doctor`
et vérifier
`ro0t: mise à jour automatique <ancienne> → <version> installée.` puis
`ro0t --version` (nouvelle version) et la disparition du marqueur temporaire
(le binaire vérifié de la version publiée est réinstallé).

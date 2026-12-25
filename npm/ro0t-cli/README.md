# ro0t-cli

Distribution npm du lanceur pour le CLI Rust `ro0t`. Le moteur réseau reste
implémenté en Rust : ce package ne contient aucune réimplémentation Node.js et
ne remplace aucune commande existante.

## État

La release GitHub `v0.1.5` est publiée (quatre archives + manifeste), mais le
registre npm ne contient encore que `ro0t-cli@0.1.3`, inutilisable (publiée
sans `release-manifest.json`). La publication de `0.1.5` par le workflow
`publish-npm.yml` (OIDC) échoue en `E404` tant que le trusted publisher GitHub
Actions n'est pas configuré sur npmjs.com pour ce paquet. Le manifeste
`release-manifest.json` est injecté par ce workflow à partir de la release
`v0.1.5` juste avant `npm publish` ; sans manifeste, l'installation refuse de
télécharger un binaire non vérifié.

```sh
npm install -g ro0t-cli
ro0t --version
ro0t --help
ro0t doctor
ro0t discover
```

Node.js 18+ et npm sont requis. Pas de Rust, Cargo ou Docker.

## Installation et vérification

L'installeur (`scripts/install.js`, lancé par `postinstall`) :

1. détecte l'OS/architecture (`win32`/`linux` x64/arm64 ; `darwin` est refusé avant tout téléchargement) ;
2. lit le manifeste de release épinglé et sélectionne le seul asset correspondant ;
3. télécharge l'archive depuis GitHub Releases (timeout 30 s, 100 MiB max) ;
4. vérifie le SHA-256 avant extraction ;
5. vérifie que l'archive ne contient qu'un fichier régulier, le binaire attendu ;
6. extrait dans un temporaire, lance `ro0t --version` et exige la bonne version ;
7. installe atomiquement dans `vendor/<cible>/` et nettoie le temporaire.

Aucun binaire non vérifié n'est exécuté. Le lanceur (`bin/ro0t.js`) ne
télécharge pas : il localise le binaire, transmet stdin/stdout/stderr, tous
les arguments, le code de sortie et les signaux, et affiche une erreur explicite
si le binaire manque ou n'est pas exécutable.

Sur Windows PowerShell, mettez les listes de ports entre guillemets :
`ro0t scan --target 127.0.0.1 --ports "22,80,443" --yes`. Le CLI accepte aussi
des séparateurs espaces/virgules, mais les guillemets sont plus déterministes.

`ro0t` sans sous-commande affiche l'aide (code 0). Les sondes actives restent
limitées au loopback ; la configuration (`settings`/`config`), le menu
interactif (`tui`), les scans loopback (`ports`, `udp`, `services`, `os`,
`vulnerabilities`, `complete`, `hosts`, `assess`) et l'aide IA (`ai`) sont
disponibles.

## Mise à jour / désinstallation

```sh
ro0t update
npm update -g ro0t-cli
npm uninstall -g ro0t-cli
```

`ro0t update` ne consulte que le registre npm et affiche la commande ; il
n'installe jamais rien automatiquement.

## Tests

```sh
npm test
```

Les tests unitaires couvrent la résolution de plateformes, le SHA-256, les
manifests, l'extraction d'une archive unique, les erreurs 404/manifeste et le
lanceur (args/code de sortie/binaire manquant/signaux).

Avec un binaire natif compilé, les tests d'intégration et le E2E du lanceur
s'exécutent réellement (serveur HTTP local, archive/manifeste temporaires) :

```sh
RO0T_TEST_BINARY="$PWD/target/release/ro0t" \
RO0T_TEST_PLATFORM=linux RO0T_TEST_ARCH=x64 npm test
```

Sous Windows : `target\release\ro0t.exe`, `RO0T_TEST_PLATFORM=win32`,
`RO0T_TEST_ARCH=x64`. Sans `RO0T_TEST_BINARY`, ces tests natifs sont ignorés.

Pour un miroir interne ou un test manuel : `RO0T_RELEASES_URL` (le manifeste
et les SHA-256 restent épinglés dans le paquet).

## Limites

- Sondes actives (TCP, UDP, bannières, vérification d'hôte, heuristiques) :
  loopback uniquement (`127.0.0.0/8` et `::1`).
- Découverte active LAN, paquets bruts (SYN/ACK/FIN/NULL/Xmas), capture de
  paquets et bases CVE : non implémentés.
- macOS non distribué (`os` limité à `win32` et `linux`).
- La version `0.1.3` est inutilisable (manifeste de release absent) ; utiliser `0.1.5` ou plus récent dès sa publication sur npm.
- Voir le dépôt pour le modèle de sécurité, les limites et le statut des
  plateformes.
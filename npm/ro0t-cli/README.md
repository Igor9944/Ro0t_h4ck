# ro0t-cli

Distribution npm du lanceur pour le CLI Rust `ro0t`. Le moteur réseau reste
implémenté en Rust : ce package ne contient aucune réimplémentation Node.js et
ne remplace aucune commande existante.

## État

Le package est publié sur npm (`ro0t-cli`, version `0.1.6`, dist-tag `latest`)
via `.github/workflows/publish-npm.yml` (trusted publishing OIDC) à partir de
la release GitHub `v0.1.6`. Le manifeste `release-manifest.json` est injecté
par ce workflow juste avant `npm publish` ; sans manifeste, l'installation
refuse de télécharger un binaire non vérifié (c'est le cas de la version
`0.1.3`, à ne pas utiliser).

```sh
npm install -g ro0t-cli
ro0t --version
ro0t --help
ro0t doctor
ro0t discover
```

Node.js 18+ et npm sont requis. Pas de Rust, Cargo ou Docker.

Guide d'utilisation complet (commandes, options, TUI, console locale, configuration, IA,
dépannage) : [docs/GUIDE_UTILISATION.md](https://github.com/Igor9944/Ro0t_h4ck/blob/main/docs/GUIDE_UTILISATION.md).
Référence CLI : [docs/CLI_REFERENCE.md](https://github.com/Igor9944/Ro0t_h4ck/blob/main/docs/CLI_REFERENCE.md).
Guide de la console locale : [docs/CONSOLE.md](https://github.com/Igor9944/Ro0t_h4ck/blob/main/docs/CONSOLE.md).

## Installation et vérification

L'installeur (`scripts/install.js`, lancé par `postinstall`) :

1. détecte l'OS/architecture (`win32`/`linux` x64/arm64 ; `darwin` est refusé avant tout téléchargement) ;
2. lit le manifeste de release épinglé et sélectionne le seul asset correspondant ;
3. télécharge l'archive depuis GitHub Releases (timeout 30 s, 100 MiB max) ;
4. vérifie le SHA-256 avant extraction ;
5. vérifie que l'archive ne contient qu'un fichier régulier, le binaire attendu ;
6. extrait dans un temporaire, lance `ro0t --version` et exige la bonne version ;
7. installe atomiquement dans `vendor/<cible>/` (temporaire + sauvegarde sous
   Windows), écrit le marqueur `.ro0t-version` et nettoie le temporaire.

Aucun binaire non vérifié n'est exécuté. Au lancement, le lanceur
(`bin/ro0t.js`) vérifie le registre npm (timeout 2,5 s, échec silencieux hors
ligne) et installe automatiquement le binaire vérifié d'une version publiée
plus récente (voir « Mise à jour »). Il transmet ensuite stdin/stdout/stderr,
tous les arguments, le code de sortie et les signaux, et affiche une erreur
explicite si le binaire manque ou n'est pas exécutable.

Sur Windows PowerShell, mettez les listes de ports entre guillemets :
`ro0t scan --target 127.0.0.1 --ports "22,80,443" --yes`. Le CLI accepte aussi
des séparateurs espaces/virgules, mais les guillemets sont plus déterministes.

`ro0t` sans sous-commande affiche l'écran d'accueil `Ro0t_h4ck` (logo terminal, fonctionnalités et commandes rapides, code 0). Les sondes actives restent
limitées au loopback ; la configuration (`settings`/`config`), le menu
interactif (`tui`), les scans loopback (`ports`, `udp`, `services`, `os`,
`vulnerabilities`, `complete`, `hosts`, `assess`) et l'aide IA (`ai`) sont
disponibles.

La **Ro0t Security Console v1.0** (Lots 1 à 7) est intégrée à la branche `main`
du dépôt (pas encore publiée dans `0.1.6`) : `ro0t dashboard` démarre un service
détaché et sert une interface locale embarquée sur `127.0.0.1` uniquement
(14 modules : découverte réseau, scanners, hôtes, services, scripts NSE,
constructeur de scans, Ro0t AI Hub, historique/comparaison, rapports 7 formats,
paramètres, fournisseurs IA, stockage local ; tray natif Windows ; arrêt par
tray, `ro0t stop` ou l'interface ; autostart optionnel via `ro0t autostart`).

## Mise à jour / désinstallation

```sh
ro0t update
npm update -g ro0t-cli
npm uninstall -g ro0t-cli
```

Mise à jour automatique au lancement (`scripts/auto-update.js`) : sauf pour
`--version`, `-V`, `--help`, `-h`, le lanceur interroge
`https://registry.npmjs.org/ro0t-cli/latest` et, si la version publiée est
plus récente, vérifie le tarball npm (`sha512`), en lit
`release-manifest.json`, télécharge l'archive de release correspondante,
contrôle son SHA-256, l'extrait, exige `ro0t <version>` puis remplace le
binaire dans `vendor/<cible>/` et écrit `.ro0t-version`. En cas d'échec, la
version installée est conservée.

Désactivation : `ro0t config --key auto_update --value false` ou
`RO0T_NO_AUTO_UPDATE=1`. `ro0t update` reste informatif (il n'installe rien) ;
`npm update -g ro0t-cli` resynchronise le paquet npm complet. Ce mécanisme est
livré à partir de `0.1.6` : une installation `0.1.5` ou antérieure doit d'abord
être mise à jour une dernière fois avec `npm update -g ro0t-cli`.

## Tests

```sh
npm test
```

Les tests unitaires couvrent la résolution de plateformes, le SHA-256, les
manifests, l'extraction d'une archive unique, les erreurs 404/manifeste, le
lanceur (args/code de sortie/binaire manquant/signaux) et la mise à jour
automatique (comparaison SemVer, opt-out, registre injoignable, tarball ou
archive corrompus, manifeste absent, remplacement du binaire).

Avec un binaire natif compilé, les tests d'intégration et le E2E du lanceur
s'exécutent réellement (serveur HTTP local, archive/manifeste temporaires) :

```sh
RO0T_TEST_BINARY="$PWD/target/release/ro0t" \
RO0T_TEST_PLATFORM=linux RO0T_TEST_ARCH=x64 npm test
```

Sous Windows : `target\release\ro0t.exe`, `RO0T_TEST_PLATFORM=win32`,
`RO0T_TEST_ARCH=x64`. Sans `RO0T_TEST_BINARY`, ces tests natifs sont ignorés.

Pour un miroir interne ou un test manuel : `RO0T_RELEASES_URL` (archive et
manifeste restent vérifiés) et `RO0T_REGISTRY_URL` (registre npm alternatif
pour la vérification de mise à jour). `RO0T_NO_AUTO_UPDATE=1` désactive la
mise à jour automatique.

## Limites

- Sondes actives (TCP, UDP, bannières, vérification d'hôte, heuristiques) :
  loopback uniquement (`127.0.0.0/8` et `::1`).
- Découverte active LAN, paquets bruts (SYN/ACK/FIN/NULL/Xmas), capture de
  paquets et bases CVE : non implémentés.
- Console locale (v1.0) : écoute `127.0.0.1` uniquement, jeton de session par
  lancement, 2 tâches actives maximum, 7 types de tâches ; LAN privé uniquement
  en opt-in explicite, public refusé ; clé IA stockée chiffrée côté backend
  (fournisseur et IA optionnels, mode hors ligne) ; tray natif Windows
  uniquement ; parité Nmap complète non revendiquée.
- macOS non distribué (`os` limité à `win32` et `linux`).
- La version `0.1.3` est inutilisable (manifeste de release absent) ; utiliser `0.1.6` ou plus récent.
- Voir le dépôt pour le modèle de sécurité, les limites et le statut des
  plateformes.
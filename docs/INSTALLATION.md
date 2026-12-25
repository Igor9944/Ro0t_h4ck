# Installation de Ro0t_CLI

Le guide d'utilisation complet est dans [GUIDE_UTILISATION.md](GUIDE_UTILISATION.md).

Le moteur est un exécutable Rust. npm ne fait que distribuer ce binaire : il
n'y a pas de réimplémentation Node.js, pas de Rust/Cargo ni de Docker à
installer pour l'utilisateur.

> **État actuel : le package `ro0t-cli` est publié sur npm (version `0.1.6`,
> dist-tag `latest`) et la release GitHub `v0.1.6` contient les quatre archives
> et le manifeste.** Les commandes ci-dessous fonctionnent telles quelles. La
> version `0.1.3`, publiée sans manifeste de release, ne peut pas installer de
> binaire : utilisez `0.1.6` ou plus récent.

Prérequis : Node.js 18 ou plus récent et npm. Aucun Rust, Cargo ou Docker.

## Windows — PowerShell, CMD ou Windows Terminal

```powershell
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
ro0t discover
where.exe ro0t
```

Ouvrez un **nouveau terminal** après l'installation si la session courante
ne reconnaît pas encore `ro0t`. Sur une installation npm standard, les
exécutables globaux Windows sont dans le préfixe global (généralement
`%APPDATA%\npm`), déjà présent dans le PATH. Si `where.exe ro0t` ne trouve
rien dans un nouveau terminal :

1. vérifiez le préfixe : `npm config get prefix` ;
2. vérifiez que le dossier est bien dans le PATH (selon votre configuration
   npm ou système) ;
3. n'éditez pas le PATH manuellement si l'installation globale fonctionne
   déjà ; ne le faites que si le dossier du préfixe est réellement absent.

Désinstallation :

```powershell
npm uninstall -g ro0t-cli
```

## Mise à jour et mise à jour automatique

Le lanceur npm (`bin/ro0t.js`) installe automatiquement le binaire vérifié
d'une version plus récente au démarrage de la solution :

1. à chaque lancement de `ro0t` (sauf `--version`, `-V`, `--help`, `-h`), le
   lanceur interroge `https://registry.npmjs.org/ro0t-cli/latest` (timeout
   2,5 s) ;
2. si la version publiée est strictement plus récente que la version installée
   (lue dans `vendor/<cible>/.ro0t-version`, à défaut `package.json`), il
   télécharge le tarball npm et vérifie son intégrité `sha512` fournie par le
   registre ;
3. il extrait de ce tarball uniquement `package/release-manifest.json`, qui
   épingle les SHA-256 des archives GitHub Releases, puis télécharge l'archive
   de la cible, vérifie son SHA-256, l'extrait et exige `ro0t <version>` ;
4. il remplace alors le binaire dans `vendor/<cible>/` et écrit le marqueur
   `.ro0t-version`, puis lance la commande demandée. Un message
   `ro0t: mise à jour automatique <ancienne> → <nouvelle> installée.` est
   affiché sur la sortie d'erreur.

Hors ligne ou si la vérification échoue, le lanceur continue silencieusement
avec le binaire existant (aucune erreur affichée). Si une version plus récente
avait été détectée mais que son installation échoue (archive, contrôle de
version, permissions...), il affiche
`ro0t: mise à jour automatique vers <version> impossible (<erreur>). Version <ancienne> conservée.`
puis lance quand même le binaire existant. Pour afficher les échecs de
vérification : `RO0T_DEBUG_UPDATE=1`. Pour désactiver la mise à jour
automatique :

```powershell
ro0t config --key auto_update --value false
```

ou, ponctuellement, avec la variable d'environnement `RO0T_NO_AUTO_UPDATE=1`.

La mise à jour automatique est active à partir de la version `0.1.6` du lanceur.
Une installation `0.1.5` ou antérieure ne contient pas ce mécanisme : effectuez
une dernière fois `npm update -g ro0t-cli` (ou `npm install -g ro0t-cli`) pour
passer à `0.1.6` ; les releases publiées ensuite seront installées
automatiquement au lancement.

Commandes manuelles :

```powershell
ro0t update
npm update -g ro0t-cli
```

`ro0t update` consulte le registre npm et affiche la dernière version
disponible sans rien modifier. `npm update -g ro0t-cli` resynchronise le
paquet npm complet (lanceur, scripts et binaire) et relance l'installeur.

### Premier scan local

```powershell
ro0t scan --target 127.0.0.1 --ports "22,80,443" --yes
```

Sur Windows PowerShell, mettez la liste de ports entre guillemets : la
version de PowerShell peut transmettre une liste non quotnée comme une
unique chaîne avec des espaces, ou comme plusieurs arguments. Le CLI accepte
aussi les séparateurs espaces/virgules, mais les guillemets sont plus
déterministes. Le port doit être en écoute locale pour être rapporté
`Open` ; un port sans réponse est `TimedOut`, une connexion refusée est
`Closed`.

Les sondes actives ne sont acceptées que sur `127.0.0.0/8` et `::1`. Toute
autre cible est refusée par le moteur, même avec `--yes`.

## Linux

```sh
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
ro0t discover
command -v ro0t
```

Avec un gestionnaire Node par utilisateur (nvm, fnm, volta), le préfixe
global est généralement déjà dans le PATH configuré par ce gestionnaire.

```sh
npm uninstall -g ro0t-cli
```

Exemple de scan local (guillemets recommandés dans les shells interpréteurs
de listes) :

```sh
ro0t scan --target 127.0.0.1 --ports "22,80,443" --yes
```

## macOS — non distribué

macOS (x64 et arm64) n'est pas une plateforme distribuée. Le champ `os` du
package npm n'autorise que `win32` et `linux`, donc npm refuse l'installation
sur macOS (`EBADPLATFORM`) avant tout téléchargement ; l'installeur
(`scripts/install.js`) refuse également `darwin` avec un message explicite.
Aucun binaire macOS n'est publié.

## Vérification après installation

```powershell
ro0t --version     # affiche : ro0t 0.1.6
ro0t --help        # Usage: ro0t <COMMAND>
ro0t doctor        # capacités réellement implémentées/limites
ro0t discover      # interfaces locales, sans sonde LAN
where.exe ro0t     # Windows : chemins des shims ro0t/ro0t.cmd
```

Un scan local doit afficher un `Scan ID` et un état `Completed` ; les
résultats sont consultables avec `ro0t history`, `ro0t results --scan <ID>`
et `ro0t reports --scan <ID> --format json --output <fichier>`. Les
exports refusent d'écraser un fichier existant.

## Comment l'installeur fonctionne

1. détecte l'OS et l'architecture (`win32-x64`, `linux-arm64`, `darwin-arm64`, ...) ;
2. lit le manifeste de release épinglé dans le paquet ;
3. sélectionne l'asset exact pour la cible ;
4. télécharge l'archive depuis GitHub Releases (timeout 30 s, limite 100 MiB) ;
5. vérifie son SHA-256 **avant** extraction ;
6. vérifie que l'archive ne contient qu'un fichier régulier, le binaire attendu ;
7. extrait dans un temporaire, lance `ro0t --version` et exige la bonne version ;
8. installe le binaire dans `node_modules/ro0t-cli/vendor/<cible>/` de façon
   atomique (fichier temporaire, puis sauvegarde/renommage) et écrit le
   marqueur `.ro0t-version`, puis recommande la vérification.

Aucun binaire non vérifié n'est exécuté. Au lancement, le lanceur applique la
mise à jour automatique décrite ci-dessus (sans `curl`) ; si le binaire est
absent, il affiche une erreur et suggère `npm install -g ro0t-cli` ou
`npm rebuild -g ro0t-cli`.

`RO0T_RELEASES_URL` peut pointer vers un miroir interne (tests/réseau fermé) ;
le manifeste et les SHA-256 restent épinglés dans le paquet.

## Erreurs courantes

| Message / situation | Cause et action |
|---|---|
| `Unsupported platform or architecture` | OS/arch non listé (ex. FreeBSD, ia32). Aucune installation. |
| `Unable to reach release archive` / timeout | réseau, pare-feu, proxy, miroir inaccessible. Vérifier la connexion et `RO0T_RELEASES_URL` si miroir. |
| `was not found (HTTP 404)` | tag/asset absent : release GitHub non publiée ou version différente. |
| `SHA-256 mismatch` | téléchargement corrompu ou manifeste incohérent : relancer l'installation ; si ça persiste, signaler. |
| `Release archive must contain only ...` | asset non conforme au format attendu : ne pas utiliser, signaler. |
| `Downloaded binary failed its --version check` | binaire incompatible ou mauvaise version : ne pas utiliser, signaler. |
| Permission / `EACCES` / `EPERM` | préfixe global non inscriptible : vérifier `npm config get prefix`, corriger les droits ou installer pour l'utilisateur. |
| `The ro0t binary is missing ...` | postinstall non exécuté (scripts ignorés) ou installation partielle : `npm rebuild -g ro0t-cli` ou réinstaller. |
| `ro0t: mise à jour automatique vers ... impossible` | la nouvelle release n'a pas pu être vérifiée/téléchargée/remplacée (réseau, droits, binaire en cours d'exécution) : la version installée est conservée ; réessayer plus tard ou `npm update -g ro0t-cli`. |
| `ro0t` n'est pas reconnu | nouveau terminal, préfixe global absent du PATH, ou installation locale au lieu de globale. |

Si npm signale que les scripts d'installation ne sont pas autorisés (npm
récent avec politique `allow-scripts`), autorisez le paquet pour cette
installation (`npm install -g --allow-scripts=ro0t-cli ro0t-cli` selon la
version de npm) ou configurez la politique selon votre organisation, puis
réessayez. L'installeur reste la seule étape qui télécharge du code natif.

## Limites et fonctionnalités non implémentées

- Sondes actives (TCP, UDP, bannières, vérification d'hôte, heuristiques) :
  loopback uniquement (`127.0.0.0/8`, `::1`). Toute autre cible est refusée
  (ou signalée `Uncertain` sans sonde pour `--kind hosts`).
- Découverte active LAN, paquets bruts (SYN/ACK/FIN/NULL/Xmas), capture de
  paquets et base CVE : non implémentés.
- Console locale (v1.0, Lots 1 à 7) : `ro0t dashboard` démarre un
  service détaché qui écoute uniquement sur `127.0.0.1` avec un jeton par
  lancement, limite les tâches à 2 simultanées (7 types de tâches), accepte le
  LAN privé uniquement avec `allow_lan=true` + `confirm_authorized=true`, et
  stocke la clé IA chiffrée côté backend (jamais dans l'interface). Les 14
  modules sont fonctionnels ; la parité Nmap complète n'est pas revendiquée et
  les paquets bruts/évasion restent non implémentés.
- `ro0t update` et le client IA optionnel (`ai --action briefing|explain` sur
  UUID) requièrent `curl` dans le PATH ; Windows 10+ l'inclut. L'explication
  de port (`ro0t ai --action explain --target 22`) fonctionne hors ligne. La
  mise à jour automatique du lanceur npm n'utilise pas `curl`.
- Aucune donnée utilisateur n'est collectée par le package npm ; l'installeur
  et la mise à jour automatique ne téléchargent que l'asset vérifié de la
  release.

## Développement : tester l'installeur sans publier

Les tests automatisés construisent une archive et un manifeste temporaires,
les servent sur HTTP local, puis vérifient le téléchargement, le SHA-256,
l'extraction, l'exécution du binaire et le code de sortie du lanceur. Avec le
binaire natif compilé :

```sh
# depuis la racine du dépôt
cd web/console && npm ci && npm run build && cd ../..
RO0T_REQUIRE_CONSOLE=1 cargo build --release -p ro0t_cli --bin ro0t

RO0T_TEST_BINARY="$PWD/target/release/ro0t" \
RO0T_TEST_PLATFORM=linux RO0T_TEST_ARCH=x64 \
  npm test --prefix npm/ro0t-cli
```

Pour compiler la console locale embarquée (v1.0, intégrée à `main`), Node.js 24 et npm sont requis pour l'étape `web/console` ;
`RO0T_REQUIRE_CONSOLE=1` fait échouer le build si `web/console/dist` est absent
(sinon un HTML de repli « interface non compilée » est embarqué). Le paquet npm
publié `0.1.6` ne contient pas encore la console v1.0.

Sous Windows, utilisez `target\release\ro0t.exe`, `RO0T_TEST_PLATFORM=win32`
et `RO0T_TEST_ARCH=x64`. Le test d'intégration est ignoré automatiquement
sans `RO0T_TEST_BINARY` ; les tests unitaires restent exécutés. Voir
[DISTRIBUTION.md](DISTRIBUTION.md#tests).
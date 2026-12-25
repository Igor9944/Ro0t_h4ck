# Ro0t_CLI

<p align="center">
  <img src="docs/assets/banner.svg" alt="Ro0t_h4ck — Security Console, audit loopback local en Rust" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Igor9944/Ro0t_h4ck/actions/workflows/ci.yml"><img src="https://github.com/Igor9944/Ro0t_h4ck/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI Rust"></a>
  <a href="https://github.com/Igor9944/Ro0t_h4ck/actions/workflows/release.yml"><img src="https://github.com/Igor9944/Ro0t_h4ck/actions/workflows/release.yml/badge.svg" alt="Release"></a>
  <a href="https://www.npmjs.com/package/ro0t-cli"><img src="https://img.shields.io/npm/v/ro0t-cli?color=52f2b0&label=npm" alt="Version npm"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-52f2b0" alt="Licence MIT"></a>
</p>

<p align="center">
  <a href="docs/GUIDE_UTILISATION.md">Guide d'utilisation</a> ·
  <a href="docs/CONSOLE.md">Console locale</a> ·
  <a href="docs/CLI_REFERENCE.md">Référence CLI</a> ·
  <a href="docs/SECURITY_MODEL.md">Sécurité</a> ·
  <a href="https://github.com/Igor9944/Ro0t_h4ck/releases">Releases</a> ·
  <a href="https://www.npmjs.com/package/ro0t-cli">npm</a>
</p>

**Scanner réseau et boîte à outils d'audit défensif en ligne de commande, écrit en Rust — avec une console web locale pour explorer vos résultats.**

Ro0t_CLI veut rendre le scan réseau accessible sans masquer les contraintes techniques : des commandes claires, des profils prêts à l'emploi, une confirmation avant chaque opération active, des résultats lisibles, un historique local et des rapports exportables.

> **État actuel (`0.2.0` publié, console v1.0 incluse)**
>
> - Le paquet npm `ro0t-cli` est publié sur npm (`https://www.npmjs.com/package/ro0t-cli`) ; la release GitHub `v0.2.0` contient quatre archives natives (`windows-x64`, `windows-arm64`, `linux-x64`, `linux-arm64`) et un manifeste SHA-256.
> - **Les sondes actives CLI sont limitées au loopback** (`127.0.0.0/8` et `::1`) ; les noms DNS et les plages CIDR ne sont pas acceptés comme cible CLI. Dans la console, les cibles LAN privées ne sont autorisées que sur opt-in explicite (`allow_lan=true` + `confirm_authorized=true`, audité) ; les cibles publiques restent refusées.
> - macOS n'est pas distribué (code source conservé). La version `0.1.3` est inutilisable (manifeste absent) : utilisez `0.1.6` ou plus récent.
> - La mise à jour automatique du binaire au lancement existe **à partir de `0.1.6`**. Une installation `0.1.5` ou antérieure doit être mise à jour une dernière fois manuellement (`npm update -g ro0t-cli`).
> - **Ro0t Security Console v1.0 (Lots 1 à 7)** est incluse dans la version publiée `0.2.0`, validée par la CI GitHub Actions (Ubuntu et Windows, 2026-12-25) : `ro0t dashboard` démarre un service en arrière-plan persistant avec tray (natif Windows), 14 modules fonctionnels, 7 types de tâches, SQLite v3, historique/comparaison/rapports 7 formats, scripts NSE en bac à sable, Ro0t AI Hub (clé chiffrée côté backend, modèles dynamiques, contexte sur activation explicite) et `ro0t autostart` — voir l'[aperçu](#aperçu--ro0t-security-console-v10).

Le guide pas à pas complet est dans **[docs/GUIDE_UTILISATION.md](docs/GUIDE_UTILISATION.md)**. La référence compacte des commandes et options est dans **[docs/CLI_REFERENCE.md](docs/CLI_REFERENCE.md)** et le guide de la console dans **[docs/CONSOLE.md](docs/CONSOLE.md)**.

---

## Aperçu — Ro0t Security Console v1.0

<p align="center">
  <img src="docs/assets/console-home.png" alt="Accueil de la Ro0t Security Console : état de la console, tâches actives, dernier résultat et activité récente" width="100%">
</p>

**Ro0t Security Console** transforme `ro0t dashboard` en un véritable espace de travail local, servi exclusivement sur `127.0.0.1` et protégé par un jeton de session généré à chaque lancement. Le service tourne en arrière-plan : fermer le navigateur n'arrête ni le service ni les scans actifs.

| Scanner de ports loopback | Tâches en arrière-plan |
|:---:|:---:|
| <img src="docs/assets/console-port-scanner.png" alt="Scanner de ports loopback avec plan à confirmer" width="100%"> | <img src="docs/assets/console-jobs.png" alt="Gestionnaire de tâches avec progression et résultat" width="100%"> |
| **Écran de verrouillage par jeton** | **Historique persistant** |
| <img src="docs/assets/console-lock.png" alt="Écran de verrouillage de la console" width="100%"> | <img src="docs/assets/console-history.png" alt="Historique des scans persistés en SQLite" width="100%"> |

- **14 modules fonctionnels** : Accueil, Découverte réseau, Scanner réseau, Scanner de ports, Exploration des hôtes, Exploration des services, Scripts NSE, Constructeur de scans personnalisés, Ro0t AI Hub, Historique, Rapports, Paramètres, Gestion des fournisseurs IA, Stockage local.
- **Plan en deux temps** : le formulaire prépare un plan validé sans émettre de sonde ; une confirmation explicite (jeton à usage unique, 10 min) crée la tâche. 7 types de tâches : `tcp_scan`, `udp_scan`, `host_discovery`, `service_scan`, `os_scan`, `complete_scan`, `nse_scan`.
- **Tâches persistantes** : chaque analyse reçoit un UUID, progresse en temps réel via WebSocket, peut être annulée et survit à la fermeture du navigateur ou du terminal.
- **Résultats exploitables** : historique filtrable, comparaison de deux scans, archivage/suppression, exploration des hôtes et services, rapports en 7 formats (`json`, `txt`, `html`, `xml`, `nmap`-style, `gnmap`, `csv`).
- **Scripts NSE** : 3 scripts intégrés en lecture seule + scripts Lua personnalisés exécutés en bac à sable (sortie bornée, audit).
- **Ro0t AI Hub optionnel** : clé API stockée chiffrée côté backend et jamais exposée, catalogue de modèles découvert dynamiquement, sélection automatique (Nemotron 3.5 Bolt favorisée par score) ou manuelle, conversations locales supprimables, contexte de scan envoyé uniquement après activation explicite ; la console reste complète sans IA.
- **Cycle de vie persistant** : tray natif sous Windows, `ro0t stop`, `ro0t autostart`, arrêt protégé avec confirmation listant les scans actifs.
- **Transparence et honnêteté** : la route `/api/v1/capabilities` et l'interface exposent les statuts réels (parité Nmap non atteinte : pas de SYN/raw, pas d'évasion, pas d'empreinte OS distante, NSE partiel).

Guide détaillé, API et sécurité : [docs/CONSOLE.md](docs/CONSOLE.md).

---

## Sommaire

- [Aperçu — Ro0t Security Console v1.0](#aperçu--ro0t-security-console-v10)
- [1. Ce que fait Ro0t_CLI aujourd'hui](#1-ce-que-fait-ro0t_cli-aujourdhui)
- [2. Installation et mise à jour](#2-installation-et-mise-à-jour)
- [3. Démarrage rapide](#3-démarrage-rapide)
- [4. Concepts essentiels](#4-concepts-essentiels)
- [5. Commandes CLI](#5-commandes-cli)
- [6. Interface interactive (TUI)](#6-interface-interactive-tui)
- [7. Configuration, fichiers et variables d'environnement](#7-configuration-fichiers-et-variables-denvironnement)
- [8. Intégration IA NVIDIA (optionnelle)](#8-intégration-ia-nvidia-optionnelle)
- [9. Sécurité, portée et limites](#9-sécurité-portée-et-limites)
- [10. Scénarios d'utilisation actuels](#10-scénarios-dutilisation-actuels)
- [11. Architecture technique](#11-architecture-technique)
- [12. État du projet, plateformes et feuille de route](#12-état-du-projet-plateformes-et-feuille-de-route)
- [13. Dépannage](#13-dépannage)
- [14. Développement, tests et distribution](#14-développement-tests-et-distribution)
- [15. Contribution](#15-contribution)
- [16. Licence](#16-licence)

---

## 1. Ce que fait Ro0t_CLI aujourd'hui

Ro0t_CLI n'est **pas un wrapper Nmap** : il ne lance pas Nmap et ne l'exige pas. Le moteur réseau, la validation des plans, la persistance et les rapports sont implémentés en Rust dans ce dépôt.

| Domaine | Disponible dans `0.2.0` | Limites |
|---|---|---|
| Diagnostic | `ro0t doctor` : plateforme, interfaces, moteurs, stockage, IA | Aucune sonde active |
| Inventaire local | `ro0t discover` : interfaces, adresses, MAC, sous-réseaux | Passif uniquement, pas de découverte LAN |
| Vérification d'hôte | `discover --kind hosts`, `scan --kind hosts` | Loopback sondé sur TCP 22/80/443 ; hors loopback = `Uncertain`, aucune sonde |
| Scan TCP | `scan --kind ports`, profils Quick/Standard/Custom, événements temps réel, Ctrl+C | Loopback uniquement, 1 024 ports max, 64 connexions max |
| Scan UDP | `discover --kind udp`, `scan --kind udp` | Loopback uniquement, 64 ports max, un datagramme d'un octet par port |
| Détection de services | `scan --kind services`, utilisée aussi par `assess` et `complete` | Loopback uniquement, signatures de base, bannière assainie (128 caractères max) |
| Empreinte système | `scan --kind os`, utilisée par `assess` et `complete` | Heuristique locale basée sur la plateforme de compilation, pas de fingerprint réseau distant |
| Évaluation défensive | `assess`, `scan --kind vulnerabilities`, utilisée par `complete` | Heuristiques sur ports réellement observés ouverts, aucune base CVE, aucune exploitation |
| Audit complet | `scan --kind complete` | Loopback uniquement ; seule la partie TCP est persistée dans SQLite |
| Historique et analyse | `history`, `analyze`, `results`, `history --compare` | Réservé aux scans TCP persistés (états et ports) |
| Rapports | `reports --format text\|json\|html` | Exporte uniquement les observations TCP persistées ; ne remplace jamais un fichier existant |
| Configuration locale | `settings`, `config` (`config.toml`) | Aucun secret dans le fichier ; sauvegarde par fichier temporaire |
| IA optionnelle (CLI) | `ai --action status\|config\|explain\|briefing` | `NVIDIA_API_KEY` en variable d'environnement ; confirmation avant envoi ; nécessite `curl` pour les appels réseau |
| Interface interactive | `ro0t tui` | Menu texte ligne par ligne, accessible dans un terminal interactif |
| Ro0t Security Console v1.0 | `ro0t dashboard [--port 3000] [--no-open]` : service persistant, tray natif Windows, 14 modules, 7 types de tâches, SQLite v3, NSE en bac à sable, AI Hub optionnel, historique/comparaison/rapports 7 formats | Incluse dans `0.2.0` (validée par la CI Ubuntu/Windows) ; écoute `127.0.0.1` uniquement, jeton par lancement, 2 tâches actives max ; LAN privé sur opt-in explicite uniquement ; parité Nmap non atteinte |
| Arrêt et cycle de vie | `ro0t stop [--force]`, `ro0t autostart [enable\|disable\|status]`, tray « Quitter Ro0t », bouton « Quitter Ro0t » | `--force` requis si des tâches sont actives ; une seule instance console à la fois ; tray natif Windows uniquement (repli sans icône Linux/macOS) |
| Distribution | npm `ro0t-cli`, quatre cibles natives, vérification SHA-256 | macOS non distribué (source conservé) ; mise à jour auto à partir de `0.1.6` ; console v1.0 incluse à partir de `0.2.0` |

**Ce qui n'est pas implémenté dans cette version :** paquets bruts (`SYN`, `ACK`, `FIN`, `NULL`, `Xmas`), manipulation de paquets et évasion, capture de paquets, découverte LAN par défaut (elle exige l'opt-in explicite de la console), empreinte OS distante, base CVE et corrélation de versions, moteur NSE complet/compatibilité Nmap, exploitation ou brute force. Dans la console, la parité Nmap n'est pas revendiquée : la route `/api/v1/capabilities` et l'interface affichent les statuts réels (`implémenté`, `partiellement implémenté`, `non implémenté`, `indisponible sur la plateforme`, `non applicable`). Ces éléments relèvent de la feuille de route et ne doivent pas être supposés disponibles.

**À qui s'adresse l'outil :** débutants qui veulent comprendre les ports et services de leur propre machine sans mémoriser une syntaxe complexe ; étudiants et laboratoires ; administrateurs qui veulent un historique local et des rapports reproductibles ; analystes qui souhaitent un point de départ défensif et scriptable sur loopback.

---

## 2. Installation et mise à jour

### Prérequis

- **Node.js 18 ou plus récent** et npm pour l'installation via npm.
- Aucun Rust, Cargo ou Docker n'est requis pour utiliser le paquet npm : le paquet télécharge le binaire Rust natif vérifié.
- Rust stable et Git si vous compilez depuis les sources ; Node.js 24 et npm sont aussi requis pour compiler la console embarquée (`web/console`).

### Windows (PowerShell, CMD ou Windows Terminal)

```powershell
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
ro0t discover
where.exe ro0t
```

Si `ro0t` n'est pas reconnu, ouvrez un **nouveau terminal**. Vérifiez le préfixe global avec `npm config get prefix` (souvent `%APPDATA%\npm`) et assurez-vous qu'il est dans le PATH. Ne modifiez pas le PATH si l'installation globale fonctionne déjà.

### Linux

```sh
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
ro0t discover
command -v ro0t
```

Avec nvm, fnm ou volta, le préfixe global est normalement déjà configuré dans le PATH du gestionnaire.

### macOS : non distribué

macOS (x64 et arm64) n'est pas une plateforme supportée dans cette version : aucun binaire macOS n'est publié, le champ `os` du paquet npm n'autorise que `win32` et `linux`, et l'installeur refuse `darwin` avant tout téléchargement.

### Ce que fait l'installeur npm

Le paquet `ro0t-cli` ne réimplémente aucun moteur en JavaScript. Son script `postinstall` (`scripts/install.js`) :

1. détecte l'OS et l'architecture (`win32`/`linux`, x64/arm64) ;
2. lit le `release-manifest.json` épinglé dans le paquet (sans manifeste, l'installation refuse de continuer) ;
3. sélectionne le seul asset correspondant à la cible ;
4. télécharge l'archive depuis GitHub Releases (timeout 30 s, limite 100 MiB) ;
5. vérifie le **SHA-256** avant toute extraction ;
6. exige que l'archive contienne exactement un fichier régulier, le binaire attendu ;
7. extrait dans un répertoire temporaire, exécute `ro0t --version` et exige exactement `ro0t <version>` ;
8. remplace le binaire de façon contrôlée dans `node_modules/ro0t-cli/vendor/<cible>/` (fichier temporaire, sauvegarde sous Windows) et écrit le marqueur `.ro0t-version`.

Aucun binaire non vérifié n'est exécuté ou installé. Les détails de distribution sont dans [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md).

### Mise à jour automatique au lancement

À partir de `0.1.6`, le lanceur npm (`bin/ro0t.js` → `scripts/auto-update.js`) vérifie s'il existe une version npm plus récente **avant chaque commande**, sauf pour `--help`, `-h`, `--version` et `-V` qui restent totalement hors ligne.

Déroulement :

1. le lanceur lit la version installée dans `vendor/<cible>/.ro0t-version` (à défaut dans `package.json`) ;
2. il interroge `https://registry.npmjs.org/ro0t-cli/latest` (timeout 2,5 s) et compare les versions avec les règles SemVer (préversions comprises) ;
3. si la version publiée n'est pas strictement plus récente, il lance simplement le binaire ;
4. sinon, il télécharge le tarball npm (limite 10 MiB), vérifie son intégrité `sha512` fournie par le registre, et en extrait uniquement `package/release-manifest.json` ;
5. il télécharge l'archive GitHub Releases de la cible, vérifie son SHA-256 par rapport au manifeste, l'extrait, exécute `ro0t --version` et exige `ro0t <version>` ;
6. il remplace atomiquement le binaire dans `vendor/<cible>/`, écrit `.ro0t-version`, puis lance la commande demandée.

Messages observés :

- succès : `ro0t: mise à jour automatique <ancienne> → <nouvelle> installée.` (sur stderr) ;
- échec après détection d'une version plus récente : `ro0t: mise à jour automatique vers <version> impossible (<erreur>). Version <ancienne> conservée.` Le binaire existant est quand même lancé.

La vérification échoue **silencieusement** hors ligne ou si le registre est injoignable : aucune erreur n'est affichée et la version installée reste utilisable. Pour voir les échecs de vérification : `RO0T_DEBUG_UPDATE=1`.

Désactivation :

```powershell
ro0t config --key auto_update --value false
```

ou ponctuellement :

```powershell
$env:RO0T_NO_AUTO_UPDATE = "1"   # PowerShell
```

```sh
RO0T_NO_AUTO_UPDATE=1 ro0t doctor  # sh/bash
```

`RO0T_NO_AUTO_UPDATE` désactive la mise à jour automatique dès qu'il vaut autre chose que vide, `0`, `false`, `no`, `off` ou `non` (insensible à la casse).

> **Important pour les anciennes versions :** le lanceur auto-actualisable n'existe qu'à partir de `0.1.6`. Une installation `0.1.5` ou antérieure doit effectuer **une dernière fois** `npm update -g ro0t-cli` (ou `npm install -g ro0t-cli`) pour récupérer le nouveau lanceur. Ensuite, les releases suivantes seront installées automatiquement au démarrage.

### Commandes manuelles

```powershell
ro0t update            # indique la dernière version npm disponible (informatif, ne modifie rien)
npm update -g ro0t-cli # resynchronise le paquet npm complet (lanceur, scripts, binaire)
npm uninstall -g ro0t-cli
```

`ro0t update` utilise `curl` pour consulter `https://registry.npmjs.org/ro0t-cli/latest` (timeout 10 s). Il compare la version du binaire courant et affiche l'un des messages suivants : `ro0t <version> est à jour.`, une version plus récente est disponible, ou la version locale est plus récente que la version publiée. Il n'installe rien.

La mise à jour automatique ne réécrit pas le paquet npm (ni les scripts, ni les shims) : elle remplace uniquement le binaire natif. `npm update -g ro0t-cli` reste la commande qui resynchronise le lanceur et les scripts.

Installation, erreurs et dépannage détaillés : [docs/INSTALLATION.md](docs/INSTALLATION.md).

---

## 3. Démarrage rapide

Après installation, voici un parcours complet et sûr sur votre propre machine :

```powershell
# 1. Afficher l'écran d'accueil Ro0t_h4ck (logo terminal, fonctionnalités, commandes rapides)
ro0t

# 2. Vérifier la version et l'environnement
ro0t --version
ro0t doctor

# 3. Afficher les interfaces locales (aucune sonde réseau)
ro0t discover

# 4. Vérifier la disponibilité du loopback (TCP 22/80/443)
ro0t discover --kind hosts --target 127.0.0.1

# 5. Lancer un scan TCP local avec confirmation interactive
ro0t scan --target 127.0.0.1 --kind ports --profile quick
# Répondre o (oui) à la question « Confirmer ce plan local? [o/N] »

# Même chose sans question, pour un script :
ro0t scan --target 127.0.0.1 --kind ports --profile quick --yes

# 6. Consulter l'historique et le dernier scan (remplacer l'UUID par le Scan ID affiché)
ro0t history
ro0t results --scan SCAN_UUID
ro0t analyze --scan SCAN_UUID

# 7. Exporter un rapport
ro0t reports --scan SCAN_UUID --format html --output rapport.html

# 8. Tester les services sur les ports ouverts observés
ro0t scan --target 127.0.0.1 --kind services --ports "80,443,8080" --yes

# 9. Évaluation défensive heuristico locale (--yes obligatoire)
ro0t assess --target 127.0.0.1 --yes
```

Sur Windows PowerShell, entourez systématiquement les listes de ports de guillemets (`--ports "22,80,8000-8010"`).

Le menu interactif est disponible avec `ro0t tui` dans un terminal.

Pour ouvrir la console locale (v1.0, incluse dans `0.2.0`) :

```powershell
ro0t dashboard
# Démarre le service détaché (tray sous Windows) et ouvre http://127.0.0.1:3000
# Fermer le navigateur ou le terminal n'arrête ni le service ni les scans actifs.
# Pour arrêter proprement le service :
ro0t stop
# Si des tâches sont actives et doivent être annulées :
ro0t stop --force
```

Options utiles : `ro0t dashboard --port 5000 --no-open`. La console écoute uniquement `127.0.0.1` et ne sonde que le loopback. Guide complet : [docs/CONSOLE.md](docs/CONSOLE.md).

---

## 4. Concepts essentiels

### 4.1 Cible loopback uniquement

Toutes les sondes actives sont limitées à **`127.0.0.0/8`** (IPv4) et **`::1`** (IPv6). La restriction est appliquée par le moteur (`r4-network`), pas seulement par la CLI : même un appel direct ou `--yes` ne peut pas élargir la portée.

- `--target` attend une **adresse IP littérale**. Un nom d'hôte (`localhost`) ou une plage CIDR (`127.0.0.0/8`, `192.168.1.0/24`) n'est pas accepté pour un scan actif.
- Pour la vérification d'hôte (`--kind hosts`), une adresse hors loopback est acceptée mais **n'est pas sondée** : elle est rapportée `Uncertain`.
- Les interfaces et sous-réseaux listés par `ro0t discover` sont purement informatifs : ils ne déclenchent aucune sonde sur le LAN.

### 4.2 Confirmation et option `--yes`

Les commandes actives affichent d'abord la cible, les ports, le timeout et la concurrence, puis demandent :

```text
Confirmer ce plan local? [o/N]
```

Sont acceptés comme confirmation : `o`, `oui`, `y`, `yes` (insensible à la casse). Toute autre réponse annule l'opération (`scan annulé avant son lancement` ou `opération annulée avant son lancement`).

- `--yes` répond à votre place pour une exécution non interactive ou scriptée. Il ne contourne **jamais** les contrôles de portée, de ports ou de timeout.
- Sans `--yes` dans un contexte non interactif (stdin redirigé, pas de terminal), la commande échoue avec un message explicite du type `confirmation requise; relancez uniquement le scan localhost avec --yes`.
- `assess` en CLI exige explicitement `--yes` (message : `assess nécessite --yes pour confirmer l'évaluation défensive`). Dans la TUI, `assess` pose la question de confirmation à la place.
- `scan --kind hosts` et `discover` ne demandent pas de confirmation (aucune sonde hors des cas passifs/loopback bornés décrits plus bas).

### 4.3 Ports, plages et profils

Syntaxe de `--ports` : ports séparés par des virgules et/ou plages `début-fin`, par exemple `22,80,8000-8010`. Les ports sont triés et dédupliqués. La CLI tolère aussi les espaces comme séparateurs (utile selon les shells), mais les guillemets restent recommandés sous PowerShell.

Les profils prédéfinis sont définis dans `crates/r4-domain` :

| Profil | Ports TCP |
|---|---|
| `quick` (défaut de configuration) | `22, 80, 443, 3000, 5000, 8000, 8080, 8443` |
| `standard` | `21, 22, 23, 25, 53, 80, 110, 139, 143, 443, 445, 3306, 3389, 5432, 5900, 6379, 8000, 8080, 8443, 9000` |
| `custom` | Uniquement via `--ports` ; `--profile custom` sans `--ports` produit l'erreur `--profile custom nécessite --ports` |

Priorité des paramètres :

1. `--ports` fourni → sélection personnalisée (profil affiché `Custom`), même si `--profile` est aussi présent ;
2. sinon `--profile` fourni → ce profil ;
3. sinon le profil par défaut de `config.toml` (`default_profile`, `quick` par défaut).

`--timeout-ms` et `--concurrency` remplacent les valeurs de `config.toml` (`default_timeout_ms` et `default_concurrency`) s'ils sont fournis.

Limites appliquées par le moteur :

- ports : `1` à `65535`, **1 024 ports distincts maximum** pour TCP, **64 ports distincts maximum** pour UDP par lot ;
- timeout : `1` à `30 000` ms ;
- concurrence : `1` à `64` ;
- une sélection vide, un port `0`, une plage inversée ou trop grande sont rejetés avec un message explicite.

### 4.4 États et niveaux de confiance

**TCP Connect (`PortStatus`) :**

| État | Signification |
|---|---|
| `Open` | La connexion TCP a abouti : un service écoute sur ce port. |
| `Closed` | La connexion a été explicitement refusée par la machine. |
| `TimedOut` | Aucune réponse dans le délai imparti. Cela ne prouve ni ouverture ni fermeture (pare-feu, latence, service silencieux). |
| `Unknown` | Autre erreur réseau que refus explicite ou timeout. |

**UDP (`UdpStatus`) :** un unique datagramme d'un octet (`0x00`) est envoyé par port.

| État | Signification |
|---|---|
| `Open` | Un datagramme de réponse a été reçu. |
| `Closed` | Une erreur ICMP « port unreachable » (connexion refusée/réinitialisée) a été reçue. |
| `TimedOut` | Aucune réponse dans le délai imparti. |
| `OpenOrFiltered` | Erreur d'E/S sans conclusion définitive (ni réponse ni refus explicite). |

UDP étant sans connexion, l'absence de réponse ne permet pas de trancher entre port ouvert silencieux et port filtré.

**Disponibilité d'hôte (`HostAvailability`) :**

| État | Signification |
|---|---|
| `Available` | Pour une cible loopback : au moins un des ports 22, 80 ou 443 a répondu `Open` ou `Closed`. Sans cible : adresse d'interface locale listée passivement. |
| `NotObserved` | Cible loopback sondée sur 22/80/443, aucun de ces ports n'a répondu `Open` ni `Closed`. |
| `Uncertain` | Cible hors loopback : aucune sonde envoyée. |

**Niveaux des constats défensifs (`VulnStatus`) :** `Info`, `Low`, `Medium` (les niveaux `High`, `Critical` et `None` existent dans le modèle mais aucun constat heuristique actuel ne les produit). Un constat n'est émis que pour un port réellement observé `Open` ; aucune corrélation CVE n'est effectuée.

### 4.5 Ce qui est conservé et ce qui ne l'est pas

| Commande | Envoie des sondes actives | Demande confirmation | Persisté dans SQLite | Exportable via `reports` |
|---|---|---|---|---|
| `doctor` | Non (énumération locale des interfaces) | Non | Non | Non |
| `discover` (interfaces) | Non | Non | Non | Non |
| `discover --kind hosts` / `scan --kind hosts` | Loopback uniquement (22/80/443) sinon aucune | Non | Non | Non |
| `discover --kind udp` / `scan --kind udp` | Oui, loopback | Oui (ou `--yes`) | Non | Non |
| `scan --kind ports` | Oui, loopback | Oui (ou `--yes`) | **Oui** (session, ports sélectionnés, observations) | **Oui** |
| `scan --kind services` | Oui, loopback | Oui (ou `--yes`) | Non | Non |
| `scan --kind os` | Non (heuristique locale) | Oui (ou `--yes`) | Non | Non |
| `scan --kind vulnerabilities` | Oui, loopback | Oui (ou `--yes`) | Non | Non |
| `scan --kind complete` | Oui, loopback | Oui (ou `--yes`) | **Oui pour la partie TCP** | **Oui (partie TCP)** |
| `assess` | Oui, loopback | `--yes` obligatoire en CLI | Non | Non |
| `ai` | Réseau vers l'endpoint IA si action `briefing`/`explain` sur UUID | Oui (ou `--yes`) sauf `status`, `config` et `explain` sur un port | Non | Non |
| `dashboard` + console | Loopback par défaut ; sondes LAN privées uniquement après opt-in explicite (`allow_lan` + `confirm_authorized`) ; jamais de cibles publiques | Oui (plan à usage unique + confirmation LAN) | **Oui** (v3 : tâches, scans, profils, groupes, conversations) | **Oui** (7 formats) |
| `stop` | Non (arrêt de la console locale) | Oui si tâches actives (`--force`) | Non | Non |
| `autostart` | Non (démarrage auto du service `__serve`) | Non | Non | Non |

---

## 5. Commandes CLI

Commandes disponibles : `doctor`, `discover`, `scan`, `analyze`, `assess`, `history`, `results`, `reports`, `config`, `ai`, `settings`, `tui`, `dashboard`, `stop`, `autostart`, `update`, `help`. Une commande interne masquée `ro0t __serve` est lancée en arrière-plan par `ro0t dashboard` et par l'autostart.

- `ro0t` sans sous-commande affiche l'écran d'accueil `Ro0t_h4ck` (logo terminal, fonctionnalités et commandes rapides) et renvoie le code `0`. Les couleurs ANSI sont utilisées uniquement dans un terminal interactif ; `NO_COLOR` et les sorties redirigées restent en texte brut.
- `ro0t --help`, `ro0t -h` : aide générale ; `ro0t <commande> --help` : aide détaillée de la commande.
- `ro0t --version`, `ro0t -V` : version (`ro0t 0.2.0`).

La référence exhaustive des options est dans [docs/CLI_REFERENCE.md](docs/CLI_REFERENCE.md) ; les explications pas à pas et exemples de sortie sont dans [docs/GUIDE_UTILISATION.md](docs/GUIDE_UTILISATION.md).

### 5.1 `ro0t doctor`

Affiche la plateforme détectée, les capacités réseau (énumération d'interfaces, accès paquets bruts non implémenté, capture non implémentée), les moteurs applicatifs (validation, TCP Connect loopback, découverte distante non implémentée, UDP loopback, détection de services, empreinte OS locale, évaluation défensive), le stockage/configuration et l'état du client IA. Utile pour vérifier une installation.

```powershell
ro0t doctor
```

Aucune option. Les lignes `[✓]` indiquent une capacité disponible, `[ ]` une capacité non implémentée.

### 5.2 `ro0t discover`

```text
ro0t discover [--kind interfaces|hosts|udp] [--target <IP>] [--ports <PORTS>] [--yes]
```

| Option | Défaut | Rôle |
|---|---|---|
| `--kind <KIND>` | `interfaces` | `interfaces`, `hosts` ou `udp` |
| `--target <TARGET>` | aucun | Adresse IP cible ; requis pour `--kind udp`, optionnel pour `hosts` |
| `--ports <PORTS>` | `22,80,443,8080` | Ports pour `--kind udp` uniquement |
| `--yes` | non | Confirme sans question pour `--kind udp` |

**`--kind interfaces` (défaut)** — inventaire passif : nom et index de chaque interface, caractère loopback/interne, adresse MAC si exposée, adresses IP avec préfixe, sous-réseau et capacité d'adresses. Aucune sonde n'est envoyée.

**`--kind hosts`** — sans `--target`, parcourt les interfaces locales et affiche les adresses non-loopback qui y sont configurées, marquées `Available` (passif, aucune sonde). Avec `--target <IP>` :

- cible loopback : sonde TCP Connect sur `22`, `80`, `443` avec un timeout fixe de 800 ms ; `Available` si au moins un port répond `Open` ou `Closed`, sinon `NotObserved` ;
- cible hors loopback : aucun paquet envoyé, résultat `Uncertain` avec la mention `cible hors loopback, aucune sonde envoyée`.

`--ports` et `--yes` ne modifient pas le comportement de `--kind hosts`.

**`--kind udp`** — exige `--target` (sinon `discover --kind udp nécessite --target`). Sonde les ports UDP indiqués (ou `22,80,443,8080` par défaut) sur une cible loopback : timeout fixe 800 ms, concurrence 16, 64 ports maximum. Affiche le plan puis demande confirmation (ou utilise `--yes`). Résultats non persistés.

```powershell
ro0t discover
ro0t discover --kind hosts
ro0t discover --kind hosts --target 127.0.0.1
ro0t discover --kind hosts --target 192.168.1.10   # -> Uncertain, aucune sonde
ro0t discover --kind udp --target 127.0.0.1 --ports "53,123" --yes
```

### 5.3 `ro0t scan`

```text
ro0t scan --target <TARGET> [--kind <KIND>] [--profile <PROFILE>] [--ports <PORTS>]
          [--timeout-ms <MS>] [--concurrency <N>] [--yes]
```

`--target` est obligatoire. Options communes :

| Option | Défaut | Rôle |
|---|---|---|
| `--kind <KIND>` | `ports` | `ports`, `services`, `os`, `vulnerabilities`, `complete`, `udp` ou `hosts` |
| `--profile <PROFILE>` | `config.default_profile` (`quick`) | `quick`, `standard` ou `custom` |
| `--ports <PORTS>` | profil ou défaut `vulnerabilities` | Liste/plages de ports ; voir priorités ci-dessus |
| `--timeout-ms <MS>` | `config.default_timeout_ms` (`800`) | `1` à `30000` |
| `--concurrency <N>` | `config.default_concurrency` (`16`) | `1` à `64` |
| `--yes` | non | Confirmation non interactive |

Détail par type :

- **`ports`** (défaut) — scan TCP Connect loopback. Prépare et valide le plan, demande confirmation, stocke la session dans SQLite, affiche les événements en temps réel (`[i/N] cible:port État (ms)`), le `Scan ID`, le résultat final et la durée. Ctrl+C demande l'arrêt : les ports non atteints ne sont pas enregistrés comme fermés et la session est conservée avec ses observations partielles.
- **`services`** — vérifie d'abord la loopback, demande confirmation, sonde les ports choisis en TCP, puis tente une détection de bannière sur chaque port observé ouvert (lecture passive puis sonde minimale, bannière assainie, signatures SSH, HTTP, FTP, SMTP, POP3, IMAP, Redis). Affiche `cible:port — service (produit version) (confiance N%)` ou `non identifié (confiance N%)`. Non persisté.
- **`os`** — vérifie la loopback, demande confirmation (sauf `--yes`), puis affiche une heuristique locale (`Windows`, `Linux` ou `macOS`, confiance 90 %) calculée à partir de la plateforme de compilation. Aucune sonde réseau, non persisté. Les options de ports/profil/timeout/concurrence ne s'appliquent pas.
- **`vulnerabilities`** — vérifie la loopback, demande confirmation, sonde les ports fournis ou, par défaut, la liste d'évaluation `21,22,23,25,53,80,110,135,139,443,445,3306,5432,6379`. Produit des constats heuristiques uniquement pour les ports observés ouverts parmi `21, 22, 23, 80, 445, 3306, 5432, 6379`, avec remédiation défensive. Aucune base CVE, aucune exploitation, non persisté.
- **`complete`** — vérifie la loopback, affiche le nombre d'interfaces, exécute le scan TCP persistant (confirmation requise), puis enchaîne détection de services sur les ports ouverts, empreinte OS locale et constats défensifs heuristiques. Seule la partie TCP est conservée dans SQLite.
- **`udp`** — exige `--ports` (`--ports requis pour --kind udp`), ignore le profil, vérifie la loopback et les limites UDP, demande confirmation, puis affiche les résultats triés par port. Non persisté.
- **`hosts`** — vérifie la disponibilité via TCP 22/80/443 pour une cible loopback, avec le timeout configuré/fourni ; une cible hors loopback est rapportée `Uncertain` sans sonde. Pas de confirmation, pas de persistance. `--target` reste obligatoire.

Exemples :

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile quick
ro0t scan --target 127.0.0.1 --kind ports --profile standard --yes
ro0t scan --target "::1" --kind ports --ports "22,80,8000-8010" --timeout-ms 1200 --concurrency 8 --yes
ro0t scan --target 127.0.0.1 --kind udp --ports "53,123" --yes
ro0t scan --target 127.0.0.1 --kind services --profile quick --yes
ro0t scan --target 127.0.0.1 --kind os --yes
ro0t scan --target 127.0.0.1 --kind vulnerabilities --ports "21,22,23,80,445,3306,5432,6379" --yes
ro0t scan --target 127.0.0.1 --kind complete --profile standard --yes
ro0t scan --target 127.0.0.1 --kind hosts
```

### 5.4 `ro0t assess`

```text
ro0t assess --target <TARGET> --yes
```

Évaluation défensive d'une cible loopback. **`--yes` est obligatoire en CLI.** La commande :

1. vérifie que la cible est loopback ;
2. énumère les interfaces locales ;
3. vérifie la disponibilité de la cible sur 22/80/443 ;
4. sonde en TCP Connect la liste fixe `21, 22, 23, 25, 53, 80, 110, 135, 139, 443, 445, 3306, 5432, 6379` (timeout 800 ms) ;
5. tente une détection de service sur chaque port ouvert ;
6. affiche l'empreinte OS locale ;
7. calcule et affiche les constats défensifs heuristiques pour les ports ouverts (voir tableau de correspondance dans le guide).

Aucun résultat n'est écrit dans SQLite et aucun rapport n'est généré. Non destructif : aucun exploit, brute force ou modification de configuration.

```powershell
ro0t assess --target 127.0.0.1 --yes
```

### 5.5 Historique, analyse, résultats et rapports

Toutes ces commandes lisent la base SQLite locale des scans TCP persistés.

```powershell
ro0t history [--last <N>]
ro0t history --compare <SCAN_UUID_1> <SCAN_UUID_2>
ro0t analyze --scan <SCAN_UUID>
ro0t results --scan <SCAN_UUID>
ro0t reports --scan <SCAN_UUID> [--format text|json|html] --output <CHEMIN>
```

- **`history`** : affiche par défaut les 10 derniers scans (bornes `1` à `1000` via `--last`). Chaque ligne donne l'UUID, la cible, l'état terminal, le profil, le nombre d'observations et de ports sélectionnés, et la durée. `--compare` compare exactement deux UUID de scans du même hôte loopback : pour chaque port de l'union des ports sélectionnés, affiche `état du premier -> état du second`, avec `Non observé` (port sélectionné sans résultat, par exemple après annulation) ou `Non sélectionné` (port absent du plan de ce scan). Aucune absence n'est assimilée à `Closed`.
- **`analyze`** : résume un scan (état, durée, ports sélectionnés/observés, répartition ouverts/fermés/expirés/inconnus, non observés éventuels, liste triée des ports ouverts).
- **`results`** : affiche l'enregistrement complet (identifiant, cible, profil, état, durée, sélection, observations `cible:port État (ms)`).
- **`reports`** : exporte le scan dans un fichier **qui ne doit pas déjà exister** (`--format` par défaut `text`, choix `text`, `json`, `html`). Les répertoires parents sont créés ; un fichier existant provoque une erreur. Le rapport HTML échappe les champs. Les rapports ne contiennent que les observations TCP persistées : pas de services, OS, constats ou briefings.

```powershell
ro0t history --last 25
ro0t history --compare 11111111-1111-1111-1111-111111111111 22222222-2222-2222-2222-222222222222
ro0t analyze --scan 11111111-1111-1111-1111-111111111111
ro0t results --scan 11111111-1111-1111-1111-111111111111
ro0t reports --scan 11111111-1111-1111-1111-111111111111 --format json --output resultat.json
ro0t reports --scan 11111111-1111-1111-1111-111111111111 --format html --output rapports/audit.html
ro0t reports --scan 11111111-1111-1111-1111-111111111111 --output resultat.txt
```

### 5.6 `ro0t config` et `ro0t settings`

```powershell
ro0t settings
ro0t config
ro0t config --key <CLE>
ro0t config --key <CLE> --value <VALEUR>
```

- `settings` affiche le chemin du fichier de configuration, les sept clés et leur valeur, ainsi que l'état de `NVIDIA_API_KEY` (`définie (masquée)` ou `non définie`).
- `config` sans option liste les clés valides avec leurs valeurs. `--key` seul imprime uniquement la valeur. `--key` + `--value` valide, enregistre et affiche `Enregistré : <clé> = <valeur>`. `--value` sans `--key` est refusé (`--value nécessite --key`).

```powershell
ro0t config --key default_profile --value standard
ro0t config --key default_timeout_ms --value 1200
ro0t config --key default_concurrency --value 24
ro0t config --key auto_update --value false
ro0t config --key ai_enabled --value true
```

Toutes les clés, valeurs par défaut, chemins et variables d'environnement sont détaillés en [section 7](#7-configuration-fichiers-et-variables-denvironnement).

### 5.7 `ro0t ai`

```powershell
ro0t ai --action status
ro0t ai --action config
ro0t ai --action explain --target 22
ro0t ai --action explain --target <SCAN_UUID> [--yes]
ro0t ai --action briefing --target <SCAN_UUID> [--yes]
```

- **`status`** : affiche si l'IA est activée, l'endpoint, le modèle et si `NVIDIA_API_KEY` est définie (masquée). Aucun appel réseau.
- **`config`** : imprime les instructions de configuration sécurisée (variable d'environnement, puis `config --key ai_enabled/ai_model/ai_endpoint`). (L'aide mentionne « non implémenté » par héritage, mais l'action affiche bien ces instructions.)
- **`explain --target <PORT>`** avec un nombre entre 1 et 65535 : explication locale hors ligne d'un port courant (dictionnaire local), sans clé ni activation IA.
- **`explain --target <SCAN_UUID>`** et **`briefing --target <SCAN_UUID>`** : construisent un prompt à partir du scan stocké, l'affichent, demandent confirmation (ou utilisent `--yes`), puis appellent l'endpoint compatible OpenAI configuré via `curl`. Exigent `ai_enabled = true` et `NVIDIA_API_KEY` définie. Aucun secret n'est écrit dans SQLite, les rapports ou `config.toml`.

L'intégration est décrite en [section 8](#8-intégration-ia-nvidia-optionnelle).

### 5.8 `ro0t dashboard`

```text
ro0t dashboard [--port <PORT>] [--no-open]
```

| Option | Défaut | Rôle |
|---|---|---|
| `--port <PORT>` | `3000` | Port d'écoute sur `127.0.0.1` (`0` = port éphémère ; bascule sur le port suivant si occupé, jusqu'à +10) |
| `--no-open` | non | N'ouvre pas le navigateur automatiquement |

Lance la **Ro0t Security Console v1.0** comme **service persistant en arrière-plan** : processus détaché `ro0t __serve`, serveur local sur `127.0.0.1`, jeton de session par lancement placé dans le fragment d'URL `#ro0t_token=...`, fichier d'exécution `console-runtime.json`, ouverture du navigateur sauf `--no-open`, icône tray native sous Windows (repli sans icône sous Linux/macOS). Le terminal peut être fermé et le navigateur aussi : le service et les scans actifs continuent. Si une instance tourne déjà, `ro0t dashboard` la réutilise et rouvre son URL ; une seule instance est possible. Arrêt par tray ou bouton « Quitter Ro0t », `ro0t stop [--force]` (grâce de 10 s pour les tâches actives). Détails : [docs/CONSOLE.md](docs/CONSOLE.md).

### 5.9 `ro0t stop`

```text
ro0t stop [--force]
```

Arrête proprement la console locale en cours d'exécution (lit `console-runtime.json`, vérifie l'instance, appelle `POST /api/v1/system/shutdown` avec le jeton de session, attend jusqu'à 8 s). Sans `--force`, refuse l'arrêt si des tâches sont actives ; `--force` les annule. Sans console active, affiche `Aucune console Ro0t à arrêter: ...`. Détails : [docs/CLI_REFERENCE.md](docs/CLI_REFERENCE.md#ro0t-stop).

### 5.10 `ro0t autostart`

```text
ro0t autostart [status|enable|disable]
```

Active, désactive ou affiche le démarrage automatique du service (`ro0t __serve`) à l'ouverture de session ; `status` est l'action par défaut. Table par plateforme :

| Plateforme | Mécanisme | Emplacement |
|---|---|---|
| Windows | Valeur HKCU Run (session utilisateur, sans élévation) | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, valeur `Ro0tSecurityConsole` |
| Linux | Fichier XDG autostart | `~/.config/autostart/ro0t-console.desktop` (ou `$XDG_CONFIG_HOME`) |
| macOS | LaunchAgent (`RunAtLoad`) | `~/Library/LaunchAgents/com.ro0t.console.plist` |
| Autre | Non supporté | — |

Désactivé par défaut ; le même état est exposé par `GET/PUT /api/v1/service/autostart` et dans les Paramètres de la console.

### 5.11 `ro0t tui`

Ouvre le menu interactif en texte dans un terminal. Exige un terminal interactif, sinon retourne `l'interface TUI nécessite un terminal interactif`. Voir [section 6](#6-interface-interactive-tui).

### 5.12 `ro0t update`

```powershell
ro0t update
```

Consulte le registre npm avec `curl` et affiche si une version plus récente est publiée. **N'installe rien.** Nécessite `curl` dans le PATH (`la vérification nécessite curl, introuvable dans PATH` sinon). Pour installer : laissez le lanceur le faire au prochain démarrage ou exécutez `npm update -g ro0t-cli`.

---

## 6. Interface interactive (TUI)

```powershell
ro0t tui
```

L'interface est un menu texte ligne par ligne (sans dépendance externe ni mode plein écran), réaffiché après chaque action. Saisissez le numéro puis Entrée. `q`, `quit`, `exit` ou EOF quittent également. Un choix invalide affiche `Choix invalide. Entrez un nombre entre 0 et 10.` et réaffiche le menu. Les erreurs d'une action sont affichées (`Erreur : ...`) sans quitter le menu.

```text
┌──────────────────────────────────────────────────────────┐
│                         RO0T_CLI                         │
│         RUST NETWORK SCANNER (LOOPBACK-ONLY)             │
├──────────────────────────────────────────────────────────┤
│  [1] Interfaces locales (passif)                         │
│  [2] Scan TCP loopback                                   │
│  [3] Scan UDP loopback                                   │
│  [4] Évaluation défensive loopback (assess)              │
│  [5] Historique des scans                                │
│  [6] Consulter et analyser un scan                       │
│  [7] Exporter un rapport (JSON / HTML / TXT)             │
│  [8] Paramètres (settings)                               │
│  [9] Diagnostic système (doctor)                         │
│  [10] Statut IA (NVIDIA)                                 │
│                                                          │
│  [0] Quitter                                             │
├──────────────────────────────────────────────────────────┤
│  Engine  : Rust Native (active probes: loopback only)    │
│  Storage : SQLite                                        │
│  AI      : NVIDIA (<statut>)                             │
└──────────────────────────────────────────────────────────┘
Choix [0-10] :
```

| Choix | Action et saisies demandées |
|---|---|
| `1` | Interfaces locales (passif), identique à `ro0t discover` |
| `2` | Scan TCP loopback : cible (`[127.0.0.1]` par défaut), ports (vide = profil par défaut de la config), puis confirmation `[o/N]` ; scan persisté |
| `3` | Scan UDP loopback : cible (`[127.0.0.1]` par défaut), ports UDP obligatoires (ex. `53,123`), puis confirmation |
| `4` | `assess` : cible loopback, puis confirmation ; exécute l'évaluation défensive |
| `5` | Historique des 10 derniers scans |
| `6` | Saisie d'un Scan ID (UUID) : affiche `results` puis `analyze` |
| `7` | Saisie UUID, format `text`/`json`/`html` (défaut `text`, `txt` accepté), chemin de sortie obligatoire ; refuse d'écraser |
| `8` | `settings` |
| `9` | `doctor` |
| `10` | Statut IA NVIDIA |
| `0` (ou `q`, `quit`, `exit`) | Quitter |

Le pied de menu indique le statut IA : `prête` (IA activée + clé présente), `clé présente, désactivée` (clé présente mais IA désactivée) ou `non configurée`. La TUI ne propose pas les actions `discover --kind udp`, `scan --kind services/os/vulnerabilities/complete/hosts`, `ai briefing/explain` ni `ro0t update` ; utilisez la CLI pour ces commandes.

---

## 7. Configuration, fichiers et variables d'environnement

### Emplacements par défaut

Le même répertoire de données contient `config.toml`, `roothacker.db`, `console-runtime.json`, `audit.jsonl`, le coffre de clé IA (`ai-secret.bin` + `ai-vault.key`) et les scripts NSE personnalisés lorsqu'ils existent :

| Système | Répertoire de données | Chemin par défaut |
|---|---|---|
| Windows | `%LOCALAPPDATA%` (repli `%APPDATA%`, puis répertoire courant) | `%LOCALAPPDATA%\Ro0t_CLI\config.toml`, `...\roothacker.db` et `...\console-runtime.json` |
| Linux | `$XDG_DATA_HOME` s'il est absolu (repli `~/.local/share`, puis répertoire courant) | `$XDG_DATA_HOME/Ro0t_CLI/config.toml`, `.../roothacker.db` et `.../console-runtime.json` |
| macOS (binaire compilé localement) | `~/Library/Application Support` (repli répertoire courant) | `.../Ro0t_CLI/config.toml`, `.../roothacker.db` et `.../console-runtime.json` |

Surcharges : `RO0T_CLI_CONFIG_PATH` (fichier de configuration complet), `RO0T_CLI_DB_PATH` (fichier SQLite complet) et `RO0T_CONSOLE_RUNTIME_PATH` (fichier d'exécution de la console). Si le fichier de configuration est absent, les valeurs par défaut s'appliquent ; il est créé (ou réécrit) lors du premier `ro0t config --key ... --value ...`, via un fichier temporaire puis renommage. La console fait passer le schéma SQLite en **version 3** (ajout de `scan_results`, `scan_profiles`, `target_groups`, `conversations`, `messages`, `ai_providers` ; voir [docs/DATABASE.md](docs/DATABASE.md)). La clé API IA de la console n'est **jamais** dans `config.toml` : elle est chiffrée dans le coffre backend du répertoire de données.

### Clés de configuration

| Clé CLI | Valeur par défaut | Validation | Rôle |
|---|---|---|---|
| `default_profile` | `quick` | `quick` ou `standard` | Profil TCP utilisé par `scan`/TUI sans `--profile` ni `--ports` |
| `default_timeout_ms` | `800` | entier `1..30000` | Timeout par port par défaut |
| `default_concurrency` | `16` | entier `1..64` | Concurrence par défaut |
| `ai_enabled` | `false` | booléen (`true`/`false`, aussi `1`/`0`, `oui`/`non`, `yes`/`no`) | Autorise les appels `ai briefing`/`explain` sur UUID |
| `ai_endpoint` | `https://integrate.api.nvidia.com/v1/chat/completions` | URL `https://...` (hôte non vide, port valide optionnel) ou `http://` limité au loopback strict exact (`localhost`, `127.0.0.1`, `[::1]`), sans userinfo ni espace/contrôle | Endpoint compatible OpenAI appelé par `curl` |
| `ai_model` | `meta/llama-3.1-8b-instruct` | non vide, 128 caractères max, sans caractère de contrôle | Modèle envoyé dans la requête IA |
| `auto_update` | `true` | booléen | Autorise le lanceur npm à installer automatiquement une release plus récente au démarrage |

Format du fichier généré :

```toml
# Configuration locale Ro0t_CLI (aucune clé API n'est stockée ici)
# Utilisez la variable d'environnement NVIDIA_API_KEY pour l'intégration IA.

auto_update = true

[scan]
default_profile = "quick"
default_timeout_ms = 800
default_concurrency = 16

[ai]
enabled = false
endpoint = "https://integrate.api.nvidia.com/v1/chat/completions"
model = "meta/llama-3.1-8b-instruct"
```

Le parseur accepte aussi les clés préfixées à la racine (`ai_enabled`, `default_profile`, etc.) et les sections `[scan]`, `[ai]`, `[update]` (pour `auto_update` côté lanceur). Préférez `ro0t config` pour toute modification : la validation et la sauvegarde sont prises en charge. Aucune clé API n'est jamais stockée dans ce fichier.

**Précédence :** les options CLI (`--profile`, `--timeout-ms`, `--concurrency`) ou les saisies TUI priment sur `config.toml`. `auto_update` est lu par le lanceur npm (et peut être désactivé par `RO0T_NO_AUTO_UPDATE`).

### Variables d'environnement

| Variable | Effet |
|---|---|
| `RO0T_CLI_CONFIG_PATH` | Chemin explicite de `config.toml` (CLI Rust et lanceur npm) |
| `RO0T_CLI_DB_PATH` | Chemin explicite de la base SQLite `roothacker.db` |
| `RO0T_CONSOLE_RUNTIME_PATH` | Chemin explicite du fichier d'exécution `console-runtime.json` de la console locale (défaut : répertoire de la base) |
| `NVIDIA_API_KEY` | Clé API NVIDIA lue uniquement dans l'environnement ; transmise à `curl` via stdin ; jamais persistée ; masquée dans `settings`/`ai status` |
| `RO0T_NO_AUTO_UPDATE` | Désactive la mise à jour automatique du lanceur npm si la valeur n'est pas vide/`0`/`false`/`no`/`off`/`non` |
| `RO0T_DEBUG_UPDATE` | Active les journaux de diagnostic de la vérification de mise à jour (même logique de valeur) |
| `RO0T_UPDATE_TIMEOUT_MS` | Nombre positif : remplace le timeout de vérification de 2 500 ms du lanceur |
| `RO0T_REGISTRY_URL` | Base du registre npm utilisée par le lanceur pour l'auto-update (défaut `https://registry.npmjs.org`) ; n'affecte pas `ro0t update` |
| `RO0T_RELEASES_URL` | Base des releases GitHub utilisée par l'installeur et l'auto-update (défaut releases GitHub) ; le manifeste et les SHA-256 restent vérifiés |
| `RUST_LOG` | Filtre de journalisation `tracing` du binaire Rust (défaut `info`) |
| `RO0T_TEST_BINARY`, `RO0T_TEST_PLATFORM`, `RO0T_TEST_ARCH` | Utilisées uniquement par les tests npm natifs (voir [section 14](#14-développement-tests-et-distribution)) |

---

## 8. Intégration IA NVIDIA (optionnelle)

L'IA n'est **jamais** nécessaire au scan, à l'historique ou aux rapports. Elle existe sous deux formes indépendantes : le client CLI optionnel (ci-dessous, `NVIDIA_API_KEY` en variable d'environnement) et le **Ro0t AI Hub** de la console locale (clé chiffrée côté backend, activation explicite du contexte). La console reste entièrement fonctionnelle sans IA.

### Activer

PowerShell :

```powershell
$env:NVIDIA_API_KEY = "nvapi-..."
ro0t config --key ai_enabled --value true
ro0t ai --action status
```

sh/bash :

```sh
export NVIDIA_API_KEY="nvapi-..."
ro0t config --key ai_enabled --value true
ro0t ai --action status
```

La clé n'est lue que dans la variable d'environnement de la session. Elle n'est jamais écrite dans `config.toml`, SQLite ou les rapports. Si vous changez de terminal, redéfinissez-la.

### Utiliser

```powershell
# Explication locale d'un port, sans clé ni activation
ro0t ai --action explain --target 22

# Expliquer un scan enregistré (affiche le prompt, demande [o/N])
ro0t ai --action explain --target SCAN_UUID

# Briefing défensif d'un scan enregistré, sans confirmation interactive
ro0t ai --action briefing --target SCAN_UUID --yes
```

Déroulement d'un appel réseau :

1. vérifie `ai_enabled = true` (sinon : `l'intégration IA est désactivée ; activez-la avec : ro0t config --key ai_enabled --value true`) ;
2. exige `NVIDIA_API_KEY` non vide (sinon : `variable d'environnement NVIDIA_API_KEY absente`) et refuse les caractères de contrôle, guillemets et antislash ;
3. affiche l'endpoint, le modèle et l'intégralité du prompt qui sera envoyé ;
4. demande `Confirmer ? [o/N]` sauf si `--yes` ;
5. appelle l'endpoint avec `curl` (timeout 30 s), en passant la clé d'autorisation via stdin (`--config -`) pour qu'elle n'apparaisse pas dans les arguments du processus ;
6. affiche le contenu texte de la réponse. Le fichier de requête temporaire est supprimé après l'appel.

Le prompt contient le Scan ID, la cible, l'état, la durée, les ports sélectionnés, le résumé des statuts et le détail des observations. Le message système demande à l'assistant de ne jamais confirmer une CVE absente des données fournies. La réponse reste une aide à l'interprétation : les observations techniques du scan font foi.

### Endpoint

Par défaut l'endpoint NVIDIA est `https://integrate.api.nvidia.com/v1/chat/completions` et le modèle `meta/llama-3.1-8b-instruct`. Vous pouvez les changer :

```powershell
ro0t config --key ai_model --value "mon-modele"
ro0t config --key ai_endpoint --value "https://mon-endpoint.exemple/v1/chat/completions"
```

Pour un serveur compatible OpenAI local en HTTP, seules les autorités loopback exactes sont acceptées :

```powershell
ro0t config --key ai_endpoint --value "http://127.0.0.1:8080/v1/chat/completions"
```

Une URL `https://` avec userinfo (`https://user:pass@...`), un port invalide ou une URL `http://` non loopback (y compris `http://127.0.0.1.exemple`) sont refusés à la configuration.

### Explication locale de ports (`explain --target <PORT>`)

Fonctionne hors ligne, sans `NVIDIA_API_KEY` ni `ai_enabled`. Ports documentés localement : `21, 22, 23, 25, 53, 80, 110, 135, 139, 143, 443, 445, 3000, 3306, 3389, 5000, 5432, 5900, 6379, 8000, 8080, 8443, 9000`. Tout autre port affiche `Port <N> : Port non répertorié dans le dictionnaire local de Ro0t_CLI`.

### Dépendance `curl`

Les appels réseau IA (`briefing`, `explain` sur UUID) et `ro0t update` exécutent `curl`, qui doit être dans le PATH (`curl` est fourni avec Windows 10/11 récent). La mise à jour automatique du lanceur npm n'utilise pas `curl` (fetch Node.js + `tar`).

### Ro0t AI Hub de la console

Le backend de la console (`r4-ai` + `r4-web`) propose un fournisseur IA configurable, NVIDIA en priorité (endpoint compatible OpenAI) :

- **Clé backend uniquement** : saisie dans la console ou via `POST /api/v1/ai/key`, chiffrée en XChaCha20-Poly1305 dans `ai-secret.bin` (clé enveloppée dans `ai-vault.key`). Elle n'est jamais renvoyée au navigateur (seulement un indice masqué), ni écrite dans les réponses, `config.toml` ou `audit.jsonl`. Les erreurs du fournisseur sont rédactionnées (`[clé masquée]`). La clé peut être testée, modifiée ou supprimée.
- **Endpoint** : `https://` accepté sur tout hôte ; `http://` uniquement sur loopback strict (`127.0.0.1`, `localhost`, `[::1]`).
- **Modèles dynamiques** : le test de connexion appelle `GET {base}/models` et enregistre le catalogue (trié, dédupliqué). **Aucun identifiant de modèle n'est codé en dur.** En mode `auto`, le backend choisit le meilleur modèle par score (variante Nemotron 3.5 Bolt favorisée) et explique son choix ; en mode `manual`, le modèle doit appartenir au catalogue découvert (`422 model_unavailable` sinon).
- **Activation explicite du contexte** : un message peut être envoyé sans contexte de scan. Pour partager des scans avec NVIDIA, l'utilisateur doit activer explicitement l'IA et sélectionner les scans (`400 context_activation_required`, `400 scan_selection_required`, `400 too_many_scans`) ; l'interface indique clairement le mode cloud (envoi à NVIDIA) ou local/hors ligne.
- **Conversations locales** : stockées dans SQLite, renommables et supprimables une par une ; `DELETE /api/v1/ai/data` efface conversations et messages en conservant la clé.
- **Hors ligne** : sans clé, l'IA reste désactivée (`offline_available=true`) et toute la console (scans, historique, rapports, NSE) fonctionne normalement. L'IA ne lance jamais de scan et n'exécute aucune action système.
- **Validation** : testée avec un fournisseur mock local (catalogue, sélection auto, mode manuel, rédaction, absence de secret en clair sur disque) ; aucun appel NVIDIA live n'est automatisé dans les tests.

---

## 9. Sécurité, portée et limites

- **Portée loopback imposée par le moteur** : en CLI, TCP, UDP, bannières, vérification d'hôte et heuristiques ne ciblent que `127.0.0.0/8` et `::1` ; les noms DNS et CIDR sont refusés comme cibles actives. En console, la politique par défaut est `loopback_only` ; une cible LAN privée exige l'opt-in explicite `allow_lan=true` + `confirm_authorized=true` (politique `authorized_private_lab`, audit `authorized_lan_scan_queued`) et les cibles publiques restent refusées. N'utilisez l'opt-in que sur des réseaux autorisés.
- **Aucun privilège administrateur** n'est requis ni demandé automatiquement ; aucun paquet brut, aucune capture, aucune évasion, aucune exploitation, aucun brute force. Les méthodes raw/SYN et l'évasion restent non implémentées et réservées à d'éventuels environnements de test autorisés.
- **Confirmations** : cible, ports, timeout et concurrence sont affichés avant l'action ; `--yes` ne lève jamais une limite de portée. En console, tout scan passe par un aperçu + jeton de confirmation à usage unique (10 min) et, pour le LAN, par une confirmation d'autorisation dédiée.
- **Bornes** : 1 024 ports TCP (CLI), 64 ports UDP, timeout 1–30 000 ms, concurrence 1–64. En console : 1 024 cibles max, 65 535 ports, 64 scripts, 2 tâches actives simultanées. L'historique CLI est borné à 1 000 entrées par requête (`--last`) ; l'API console borne `limit` à 1 000 pour les scans.
- **Bannières assainies** : les séquences ANSI et caractères de contrôle sont retirés et la bannière est plafonnée à 128 caractères avant affichage/analyse.
- **Constats défensifs uniquement** : émis seulement pour des ports réellement observés ouverts ; pas de base CVE ; ce ne sont pas des preuves d'exploitabilité.
- **Secrets** : `NVIDIA_API_KEY` (CLI) reste en variable d'environnement, est masquée dans les sorties et n'est jamais stockée dans `config.toml`, SQLite ou les rapports. Pour la console, la clé IA est stockée chiffrée côté backend uniquement (jamais exposée au navigateur, jamais journalisée en clair ; `[clé masquée]` dans les erreurs) ; le contexte de scan n'est envoyé à NVIDIA qu'après activation explicite.
- **Console locale v1.0** : écoute `127.0.0.1` uniquement ; jeton de session 64 hexadécimaux par lancement (`X-Ro0t-Token` pour l'API, `?token=` pour `/ws`, `/api/v1/health` seul endpoint public et minimal) ; contrôles `Host`/`Origin`, aucun CORS ; CSP stricte et en-têtes de sécurité ; corps limité à 64 KiB ; confirmation en deux temps ; politique de cible revérifiée par le moteur ; arrêt protégé par jeton ; fichier `console-runtime.json` à protéger (`0600` sous Unix) ; scripts NSE personnalisés exécutés en bac à sable (128 Kio / sortie 8 000 caractères max) ; journal d'audit local `audit.jsonl` sans secret ; autostart limité à la session utilisateur (HKCU/XDG/LaunchAgent), sans élévation.
- **Rapports sans écrasement** : un fichier existant n'est jamais remplacé. Les rapports de la console sont servis par l'API locale (inline ou téléchargement), avec `X-Content-Type-Options: nosniff`.
- **Intégrité de la distribution** : manifeste épinglé, SHA-256 avant extraction, archive à fichier unique, vérification `ro0t --version`, remplacement via fichier temporaire + sauvegarde Windows ; tarball npm vérifié par `sha512` pour l'auto-update. Hors ligne, la vérification échoue sans effet.
- **Données locales** : aucune télémétrie ; la base SQLite, la configuration, le coffre et l'audit restent sur la machine. Seuls les appels IA déclenchés par l'utilisateur (CLI vers l'endpoint configuré, ou console vers le fournisseur configuré après activation) sortent de la machine.

**Limites fonctionnelles assumées :**

- pas de scan d'hôte distant en CLI ni de découverte active LAN par défaut (LAN privé uniquement via l'opt-in explicite de la console, non testé sur laboratoire réel) ;
- pas de résolution DNS en CLI ni de plage CIDR comme cible CLI (la console accepte listes, CIDR bornés `/22`, plages IPv4, exclusions et option DNS) ;
- pas de SYN/ACK/FIN/NULL/Xmas, pas de capture de paquets, pas d'évasion ;
- pas de fingerprint OS réseau distant : seule l'heuristique de plateforme locale existe ;
- détection de services limitée à des signatures de base (SSH, HTTP, FTP, SMTP, POP3, IMAP, Redis) ;
- évaluation de vulnérabilités limitée à des heuristiques de ports ouverts, sans CVE ;
- UDP : un seul datagramme d'un octet, interprétation limitée ;
- historique/rapports CLI : uniquement les scans TCP persistés (la console persiste les résultats unifiés des 7 types de tâches) ;
- NSE : sous-ensemble Lua en bac à sable + 3 scripts intégrés, compatibilité Nmap non revendiquée ; parité Nmap complète non atteinte ;
- console : écoute `127.0.0.1` uniquement, 2 tâches actives maximum, pas de purge automatique, tray natif Windows uniquement (repli sans icône Linux/macOS), pas de test navigateur E2E automatisé, IA testée avec un fournisseur mock local ;
- macOS non distribué (code source conservé) ; ARM64 compilé/empaqueté mais non testé sur ces architectures.

Modèle de sécurité complet : [docs/SECURITY_MODEL.md](docs/SECURITY_MODEL.md).

---

## 10. Scénarios d'utilisation actuels

Tous les scénarios ci-dessous fonctionnent sur la machine locale (`127.0.0.1` ou `::1`).

**A. Vérifier ce qui écoute sur votre poste et conserver une trace**

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile standard
# confirmer avec o
ro0t history
ro0t analyze --scan SCAN_UUID
ro0t reports --scan SCAN_UUID --format html --output rapports/poste.html
```

**B. Identifier les services derrière les ports ouverts**

```powershell
ro0t scan --target 127.0.0.1 --kind services --ports "22,80,3000,3306,5432,6379,8080" --yes
```

**C. Obtenir une vue consolidée locale (TCP + bannières + OS + heuristiques)**

```powershell
ro0t scan --target 127.0.0.1 --kind complete --profile quick --yes
# La partie TCP est consultable via history/results/reports
ro0t assess --target 127.0.0.1 --yes
```

**D. Comparer deux moments (avant/après démarrage d'un service)**

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile quick --yes
# ... démarrer ou arrêter un service local ...
ro0t scan --target 127.0.0.1 --kind ports --profile quick --yes
ro0t history --last 5
ro0t history --compare ANCIEN_UUID RECENT_UUID
```

**E. Demander une synthèse IA d'un scan (optionnel)**

```powershell
$env:NVIDIA_API_KEY = "nvapi-..."
ro0t config --key ai_enabled --value true
ro0t ai --action briefing --target SCAN_UUID
# relire le prompt affiché puis répondre o
```

**F. Automatiser un contrôle non interactif**

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile standard --timeout-ms 500 --yes
ro0t scan --target 127.0.0.1 --kind vulnerabilities --yes
```

**G. Explorer au menu**

```powershell
ro0t tui
```

**H. Auditer les ports locaux depuis la console**

```powershell
ro0t dashboard
# Le service démarre en arrière-plan (tray sous Windows) et le navigateur s'ouvre.
# Dans l'interface : Scanner de ports -> cible 127.0.0.1 -> profil -> analyser -> confirmer
# Suivre la tâche dans Tâches, retrouver le scan dans Historique (comparaison, archivage),
# explorer Hôtes/Services, générer un rapport (7 formats), puis quitter via tray ou « Quitter Ro0t »
ro0t stop
```

Fermer le navigateur ou le terminal ne coupe ni le service ni les scans actifs ; `ro0t dashboard` relancé rouvre l'instance existante. Pour un démarrage automatique à l'ouverture de session : `ro0t autostart enable` (désactivable via `ro0t autostart disable`). Toutes les informations restent dans le même répertoire de données que la CLI (base SQLite v3, configuration, `console-runtime.json`, `audit.jsonl`).

---

## 11. Architecture technique

Workspace Cargo (édition 2024, resolver 3) composé de l'application, de douze crates et de l'interface `web/console` :

```text
Ro0t_h4ck/
├── apps/ro0t/            # binaire ro0t : bootstrap, commandes, confirmations, rendu, IA CLI, TUI, dashboard/stop/autostart
├── crates/
│   ├── r4-cli/           # définition Clap typée des commandes et options (dont dashboard, stop, autostart, __serve)
│   ├── r4-common/        # configuration TOML locale (clés, validation, sauvegarde)
│   ├── r4-domain/        # modèles métier, profils/ports, états, événements, cibles, validation des scans console
│   ├── r4-core/          # préparation/validation du plan, cycle de vie, persistance
│   ├── r4-platform/      # détection OS, capacités, inventaire des interfaces
│   ├── r4-network/       # TCP Connect, UDP, découverte d'hôte, bannières, OS local, heuristiques, bac à sable NSE (Lua)
│   ├── r4-jobs/          # gestionnaire de tâches de la console (7 types, UUID, états, annulation, reprise)
│   ├── r4-ai/            # fournisseur IA (reqwest/rustls), coffre XChaCha20-Poly1305, sélection de modèles, rédaction
│   ├── r4-web/           # serveur Axum local : API /api/v1/*, /ws, jeton, sécurité, tray/autostart, assets embarqués
│   ├── r4-tui/           # rendu du menu texte et analyse des choix (sans dépendance)
│   ├── r4-storage/       # SQLite rusqlite (schéma v3 : scans, console, résultats, profils, groupes, IA)
│   └── r4-report/        # exports JSON, texte et HTML sans écrasement
├── web/console/          # interface React 19 + TypeScript + Vite + Tailwind (build -> dist embarqué)
├── npm/ro0t-cli/         # package npm : lanceur, installeur, auto-update, tests Node
├── docs/                 # guide, référence, console, sécurité, base, parité Nmap, distribution, statut
│   └── assets/           # bannière SVG et captures d'écran de la console
├── .github/workflows/    # CI, release (4 cibles), publication npm OIDC
├── Cargo.toml
└── README.md
```

Dépendances Rust principales (le serveur local Axum de `r4-web` n'émet aucune requête sortante hors appels IA explicites ; `curl` est appelé pour `ro0t update` et l'IA de la CLI) :

| Dépendance | Usage |
|---|---|
| `tokio` | Exécution asynchrone, sockets, signaux, canaux, serveur local |
| `axum` 0.8 (`ws`) | Serveur HTTP/WebSocket local de la console (`r4-web`) |
| `futures-util` | Flux WebSocket dans `r4-web` |
| `clap` (derive) | Analyse des arguments |
| `rusqlite` (bundled) | Stockage SQLite local |
| `network-interface` | Énumération des interfaces |
| `serde`, `serde_json` | Sérialisation, payload IA, JSON de l'API locale |
| `ipnet` | Modèles d'adresses/réseaux |
| `uuid` | Identifiants de scan et de tâches, jeton de session |
| `thiserror`, `anyhow` | Erreurs typées et contexte CLI |
| `tracing`, `tracing-subscriber` | Journalisation |
| `mlua` (Lua 5.4, vendored) | Bac à sable des scripts NSE personnalisés (`r4-network`) |
| `reqwest` (rustls, json) | Client HTTP du fournisseur IA de la console (`r4-ai`) |
| `chacha20poly1305` | Coffre chiffré de la clé IA (`r4-ai`) |

Flux d'un scan TCP :

```text
Arguments CLI (Clap)
  -> chargement config.toml + valeurs par défaut
  -> construction ScanPlan (cible, ports, profil, timeout, concurrence)
  -> validation moteur (loopback, bornes, doublons, port 0)
  -> affichage du plan + confirmation (ou --yes)
  -> moteur TCP Connect Tokio (événements bornés, Ctrl+C)
  -> persistance SQLite atomique (session, ports sélectionnés, observations)
  -> affichage du Scan ID et du résumé
  -> history / results / analyze / reports / ai
```

Flux d'une tâche dans la console (v1.0) :

```text
ro0t dashboard -> processus détaché `ro0t __serve` (tray Windows, service persistant)
  -> GET /api/v1/status + /capabilities + /ws (snapshot, job_updated, scan_event, resync)
Interface web (React embarquée, jeton en sessionStorage)
  -> POST /api/v1/scan-plans (cible(s), kind, profil/ports, options, allow_lan/confirm_authorized)
  -> validation r4-domain (politique loopback_only ou authorized_private_lab) + confirmation_token (usage unique, 10 min)
  -> POST /api/v1/jobs {confirmation_token}
  -> r4-jobs : JobRecord queued -> running (max 2 tâches actives, 7 types de tâches)
  -> r4-core / r4-network (TCP/UDP/découverte/services/OS/NSE bac à sable) + audit éventuel
  -> persistance SQLite v3 (console_jobs, scan_results, profils, groupes, conversations, ai_providers)
  -> GET /api/v1/scans/{id} | /scans/compare | /hosts | /services | /reports/{id}?format=...
  -> Ro0t AI Hub (r4-ai) : clé chiffrée backend, catalogue dynamique, contexte sur activation explicite
  -> arrêt via tray « Quitter Ro0t », POST /api/v1/system/shutdown, ro0t stop ou Ctrl+C
```

Le noyau ne délègue à aucun scanner externe. Les événements de progression passent par des canaux bornés ; les résultats sont enregistrés après exécution ou annulation. Le schéma SQLite v3 persiste les sessions/observations TCP historiques, les tâches (`console_jobs`), préférences (`console_preferences`), résultats unifiés (`scan_results`), profils (`scan_profiles`), groupes (`target_groups`), conversations/messages et fournisseur IA (`ai_providers`) — la clé API restant dans le coffre chiffré hors base (voir [docs/DATABASE.md](docs/DATABASE.md)).

Détails d'architecture : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) et [docs/CONSOLE.md](docs/CONSOLE.md).

---

## 12. État du projet, plateformes et feuille de route

Version publiée courante : **`0.2.0`**, sur npm (`latest`) et sur GitHub Releases (`v0.2.0`), avec provenance SLSA via npm trusted publishing (OIDC). Elle inclut **Ro0t Security Console v1.0 (Lots 1 à 7)**, validée par la CI Ubuntu et Windows le 2026-12-25. La version publiée précédente était `0.1.6`.

### Plateformes

| Cible | État |
|---|---|
| Windows x64 | Distribué ; tests Rust/npm, E2E installateur/lanceur/auto-update et installation réelle `0.2.0` depuis npm vérifiés (`ro0t --version` → `ro0t 0.2.0`) |
| Linux x64 | Distribué ; tests Rust/npm en CI, builds, tests natifs et E2E installateur/lanceur/auto-update vérifiés dans la release |
| Windows ARM64 | Compilé et empaqueté (archive + SHA-256) ; tests non exécutés sur cette architecture |
| Linux ARM64 | Compilé et empaqueté (archive + SHA-256) ; tests non exécutés sur cette architecture |
| macOS x64/arm64 | Non distribué, aucun build |

### Feuille de route (résumé)

**Fait et vérifié (0.1.6, toujours présent dans 0.2.0) :**

- workspace Rust, CLI Clap, `doctor`, inventaire d'interfaces, sous-réseaux ;
- TCP Connect loopback, UDP loopback, profils Quick/Standard/Custom, plages de ports ;
- détection de services par bannières assainies, empreinte OS locale, heuristiques défensives ;
- persistance SQLite, historique, analyse, comparaison, rapports JSON/HTML/TXT ;
- configuration TOML sans secrets, TUI par menu, client IA NVIDIA optionnel ;
- distribution npm multiplateforme vérifiée, auto-update au lancement à partir de `0.1.6`, CI et publication OIDC.

**Ro0t Security Console v1.0 — Lots 1 à 7 (publiée dans `0.2.0` / release `v0.2.0`) :**

- **Lot 1** : serveur local Axum sur `127.0.0.1`, API protégée par jeton, WebSocket, plans en deux temps, 14 modules React fonctionnels, SQLite v3 ;
- **Lot 2** : gestionnaire de tâches `r4-jobs` étendu à 7 types (`tcp_scan`, `udp_scan`, `host_discovery`, `service_scan`, `os_scan`, `complete_scan`, `nse_scan`), 2 tâches actives max, profils/groupes de cibles, constructeur de scans, explorations hôtes/services, scripts NSE (3 intégrés + Lua personnalisé en bac à sable) ;
- **Lot 3** : historique filtré, comparaison, archivage/suppression, rapports 7 formats (`json`, `txt`, `html`, `xml`, `nmap`-style, `gnmap`, `csv`), opt-in LAN privé explicite avec audit ;
- **Lot 4** : NSE en bac à sable et garde-fous ; **raw/SYN/évasion non implémentés** ;
- **Lot 5** : Ro0t AI Hub — coffre chiffré XChaCha20-Poly1305, clé backend masquée/rédactionnée, catalogue dynamique, sélection auto (Nemotron 3.5 Bolt favorisée par score) + manuelle, conversations locales, activation explicite du contexte, mode hors ligne, purge ;
- **Lot 6** : service détaché `__serve`, `ro0t dashboard`, tray natif Windows (repli sans icône Linux/macOS, source macOS conservé), `ro0t stop`, `ro0t autostart` (HKCU/XDG/LaunchAgent), instance unique, port occupé, reprise `interrupted` ;
- **Lot 7** : documentation mise à jour (`README.md`, `docs/CONSOLE.md`, `docs/IMPLEMENTATION_STATUS.md`, `docs/SECURITY_MODEL.md`, `docs/DATABASE.md`, `docs/AUDIT_PARITE_NMAP.md`) ;
- **Validation** : CI GitHub Actions verte sur Ubuntu et Windows le 2026-12-25 (formatage, Clippy, `cargo check`, 130 tests Linux / 131 tests Windows — le test tray Windows-only ne s'exécute pas sous Linux —, build frontend embarqué et archives) ; release GitHub `v0.2.0` publiée (workflow release run `51847021297` : 4 archives natives + `release-manifest.json`, SHA-256 vérifié) et `ro0t-cli@0.2.0` publié sur npm (`latest`, run `51848390709`, provenance SLSA) puis installation réelle vérifiée sous Windows x64 (`ro0t --version` → `ro0t 0.2.0`, `ro0t doctor`) ; localement sous Windows, parcours UI rejoué manuellement dans Chrome headless (15 routes, scan loopback complet en 2 étapes, jobs/historique/rapports, NSE intégré, AI Hub hors ligne) ; pas de test navigateur E2E automatisé, IA validée avec un fournisseur mock local, tray réel non cliqué automatiquement.

**Non implémenté / pistes futures :**

- ajouter des tests navigateur E2E automatisés de l'interface React ;
- découverte LAN par défaut (actuellement uniquement sur opt-in explicite) et tests sur laboratoire autorisé multi-hôtes ;
- méthodes par paquets bruts (SYN/ACK/FIN/NULL/Xmas), manipulation de paquets, évasion, capture de paquets ;
- empreinte OS réseau distante et base de signatures étendue ;
- moteur NSE complet / compatibilité Nmap ;
- base CVE, corrélation de versions, contrôles enrichis ;
- tray natif Linux/macOS (le repli sans icône et la compilation macOS sont conservés) ;
- traceroute, cartographie, sauvegarde/restauration/nettoyage de la base ;
- builds et distribution macOS (et tests ARM64 natifs).

Le suivi détaillé par fonctionnalité et preuve de test est dans [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md) et [docs/PLATFORM_SUPPORT.md](docs/PLATFORM_SUPPORT.md).

---

## 13. Dépannage

| Symptôme / message | Cause probable et action |
|---|---|
| `ro0t` n'est pas reconnu | Nouveau terminal ou préfixe global npm absent du PATH. Vérifier `npm config get prefix` / `where.exe ro0t` (Windows) ou `command -v ro0t` (Linux). |
| `The ro0t binary is missing at ...` | Postinstall non exécuté ou installation partielle : `npm install -g ro0t-cli` ou `npm rebuild -g ro0t-cli`. |
| `The ro0t binary is not executable at ...` | Bit exécutable/permissions perdus : réinstaller avec `npm rebuild -g ro0t-cli`. |
| `Unsupported platform or architecture` ou `EBADPLATFORM` | Cible non distribuée (macOS, architecture inconnue). Utiliser Windows/Linux x64 ou arm64. |
| Installation bloquée par la politique npm `allow-scripts` | Autoriser le script postinstall de `ro0t-cli` selon votre politique npm, puis réessayer (voir [docs/INSTALLATION.md](docs/INSTALLATION.md)). |
| `refusing to download an unverified binary` / manifeste absent | Paquet npm incomplet ou ancienne `0.1.3` : installer `0.1.6` ou plus récent depuis le registre npm. |
| `ro0t: mise à jour automatique vers X impossible (...). Version Y conservée.` | Réseau, droits d'écriture ou binaire verrouillé pendant l'auto-update. La version installée reste utilisable ; réessayer ou `npm update -g ro0t-cli`. |
| Auto-update silencieuse alors qu'une version existe | Vérifier `RO0T_NO_AUTO_UPDATE`, `auto_update` dans `config.toml`, et relancer avec `RO0T_DEBUG_UPDATE=1` pour voir l'erreur de vérification. |
| Ancienne installation `0.1.5` qui ne se met pas à jour seule | Le mécanisme n'existe qu'à partir de `0.1.6` : exécuter une fois `npm update -g ro0t-cli`. |
| `confirmation requise; relancez uniquement le scan localhost avec --yes` (ou `relancez avec --yes`) | Stdin non interactif sans `--yes` : ajouter `--yes` ou lancer dans un terminal. |
| `assess nécessite --yes pour confirmer l'évaluation défensive` | `ro0t assess --target 127.0.0.1 --yes` ; `--yes` est obligatoire en CLI. |
| `scan annulé avant son lancement` / `opération annulée avant son lancement` | Réponse autre que `o`/`oui`/`y`/`yes` à la confirmation : relancer et confirmer. |
| Cible refusée / `active TCP scans are restricted to loopback` | Seules `127.0.0.0/8` et `::1` sont autorisées. Un nom d'hôte ou un CIDR n'est pas une cible valide. |
| `TimedOut` sur des ports locaux | Aucune réponse dans le délai : augmenter `--timeout-ms` ou vérifier qu'un service écoute réellement. Cela ne signifie pas que le port est fermé. |
| `--profile custom nécessite --ports` | Fournir `--ports "22,80"` avec `--profile custom` (ou simplement `--ports`). |
| `--ports requis pour --kind udp` | Le scan UDP n'a pas de profil : fournir explicitement `--ports`. |
| `--profile` ou `--timeout-ms` invalide | Valeurs autorisées : `default_profile` `quick`/`standard` ; timeout `1..30000` ; concurrence `1..64`. |
| `reports` refuse d'écrire | Le fichier de sortie existe déjà : choisir un autre chemin ou supprimer le fichier manuellement. |
| `scan <UUID> not found` | UUID inconnu de la base locale : utiliser `ro0t history` pour obtenir un Scan ID valide ; vérifier `RO0T_CLI_DB_PATH`. |
| `ro0t update` : `la vérification nécessite curl, introuvable dans PATH` | Installer `curl` ou l'ajouter au PATH. L'auto-update du lanceur n'utilise pas `curl`. |
| `l'intégration IA est désactivée ...` | `ro0t config --key ai_enabled --value true`. |
| `variable d'environnement NVIDIA_API_KEY absente` | Définir `NVIDIA_API_KEY` dans le terminal courant. |
| `l'appel IA nécessite curl, introuvable dans PATH` | Installer `curl` / l'ajouter au PATH. |
| `valeur invalide pour ai_endpoint` | Utiliser `https://...` ou `http://localhost` / `http://127.0.0.1` / `http://[::1]` (sans userinfo). |
| `l'interface TUI nécessite un terminal interactif` | Lancer `ro0t tui` dans un vrai terminal (pas dans un pipe ou une redirection). |
| `discover --kind udp nécessite --target` | Ajouter `--target 127.0.0.1` (ou `::1`). |
| `discover --kind hosts --target` sur une IP distante affiche `Uncertain` | Comportement attendu : aucune sonde hors loopback. |
| `history --last doit être compris entre 1 et 1000` | Utiliser une valeur dans `1..1000`. |
| `les deux scans doivent cibler la même adresse loopback` | Comparer uniquement deux scans d'une même cible (`127.0.0.1` avec `127.0.0.1`, `::1` avec `::1`). |
| `une console Ro0t est déjà en cours d'exécution sur 127.0.0.1:<port>` | Une seule instance console à la fois : `ro0t dashboard` réutilise l'instance existante et rouvre son URL ; utilisez `ro0t stop` pour l'arrêter. |
| `Aucune console Ro0t à arrêter: ...` | Aucune console active (fichier d'exécution absent ou périmé nettoyé). Vérifier le port ou le chemin `RO0T_CONSOLE_RUNTIME_PATH`. |
| `ro0t stop` refuse avec `tâche(s) active(s)` | Arrêter la console avec `ro0t stop --force` (ou annuler la tâche dans l'interface/tray) pour interrompre les tâches actives. |
| Bandeau `icône tray native indisponible...` | Normal sous Linux/macOS (ou échec tray sous Windows) : le service reste accessible par l'URL et `ro0t stop`. |
| Console affiche « interface non compilée » | Binaire compilé sans `web/console/dist` : exécuter `cd web/console && npm ci && npm run build`, puis recompiler avec `RO0T_REQUIRE_CONSOLE=1`. |
| `401 unauthorized` / `jeton de session manquant ou invalide` sur l'API locale | Récupérer le jeton dans l'URL `#ro0t_token=...` au démarrage ou relancer `ro0t dashboard` ; un jeton ne vaut que pour une instance. |
| `403 invalid_host` / `invalid_origin` | Appeler l'API uniquement via `http://127.0.0.1:<port>` ou `http://localhost:<port>` (sans autre `Host` ni `Origin`). |
| `422 target_not_allowed` dans la console | Cible hors loopback sans opt-in explicite (`allow_lan=true` + `confirm_authorized=true`) ou cible publique refusée : vérifiez la cible et l'autorisation ; n'utilisez le LAN que sur un réseau autorisé. |
| `422 unsupported_method` | Seule la méthode `connect` est supportée (pas de SYN/raw). |
| `400 ports_required` / `422 too_many_targets` / `422 invalid_plan` | Profil `custom` sans ports, ou limites dépassées (1 024 cibles, 65 535 ports, 64 scripts, timeout `1..30000` ms, concurrence `1..64`). |
| `403 builtin_script` | Les 3 scripts NSE intégrés sont en lecture seule et ne peuvent pas être supprimés. |
| `409 ai_disabled` / `503 ai_key_missing` / `503 ai_model_not_ready` | Activez l'IA, enregistrez et testez une clé, puis résolvez un modèle dans Gestion des fournisseurs IA. |
| `400 context_activation_required` / `400 scan_selection_required` | Activez explicitement le partage de contexte et sélectionnez au moins un scan avant d'envoyer un message avec contexte. |
| `502 provider_test_failed` / `502 ai_provider_error` | Fournisseur injoignable, clé invalide ou erreur distante : vérifiez endpoint/clé (le message affiché est rédactionné). |
| `409 confirmation_expired` / `confirmation_invalid` | Le plan a expiré (10 min) ou déjà été utilisé : relancer l'analyse depuis l'interface pour obtenir un nouveau plan. |
| `409 active_jobs` lors de l'arrêt | Des tâches sont actives : les annuler dans l'interface, ou utiliser `ro0t stop --force` / « Interrompre et quitter ». |
| Le navigateur n'ouvre pas la console | Lancer avec `--no-open` puis ouvrir manuellement l'URL affichée dans le terminal (avec `#ro0t_token=...`), ou vérifier qu'un port suivant n'a pas été choisi (`Note : port ... occupé, bascule sur ...`). |
| L'autostart ne survit pas à la session / `supported=false` | Vérifier `ro0t autostart status` ; Windows utilise HKCU Run (sans élévation), Linux XDG autostart, macOS LaunchAgent ; les autres plateformes ne sont pas supportées. |

---

## 14. Développement, tests et distribution

### Compiler depuis les sources

Prérequis : Git, Rust stable (`rustup`) et Node.js 24 / npm pour compiler la console embarquée.

```powershell
git clone https://github.com/Igor9944/Ro0t_h4ck.git
Set-Location .\Ro0t_h4ck
Set-Location .\web\console
npm ci
npm run build
Set-Location ..\..
$env:RO0T_REQUIRE_CONSOLE = "1"
cargo build --release -p ro0t_cli --bin ro0t
.\target\release\ro0t.exe doctor
```

Sous Linux : `target/release/ro0t`. Sans `npm run build` préalable, le binaire embarque un HTML de repli « interface non compilée » ; `RO0T_REQUIRE_CONSOLE=1` transforme cette absence en erreur de build.

### Vérifications locales

```bash
cd web/console && npm ci && npm run build && cd ../..
RO0T_REQUIRE_CONSOLE=1 cargo build -p ro0t_cli
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
cargo run -p ro0t_cli --bin ro0t -- doctor
```

Sous PowerShell : `$env:RO0T_REQUIRE_CONSOLE = "1"` avant `cargo build -p ro0t_cli`.

Au 2026-12-25, avec les Lots 1 à 7 : la CI GitHub Actions est verte sur Ubuntu et Windows (formatage, Clippy, `cargo check`, `cargo test --workspace` — **130 tests Linux / 131 tests Windows**, dont 11 tests unitaires `r4-web` et 6 tests d'intégration dans `crates/r4-web/tests/console_api.rs` —, `npm run build` dans `web/console` et archives de distribution). Le test supplémentaire sous Windows est `tray::tests::windows_tray_handle_registers_and_closes_cleanly`, spécifique à Windows. Localement sous Windows, `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` et `npm run build` réussissent également.

### Tests npm

```bash
npm test --prefix npm/ro0t-cli
```

Avec le binaire natif compilé, les tests d'intégration installateur, lanceur E2E et auto-update s'exécutent réellement (serveur HTTP local, archives/manifeste temporaires, remplacement de binaire) :

```powershell
$env:RO0T_TEST_BINARY = "$PWD\target\release\ro0t.exe"
$env:RO0T_TEST_PLATFORM = "win32"
$env:RO0T_TEST_ARCH = "x64"
npm test --prefix npm/ro0t-cli
```

```sh
RO0T_TEST_BINARY="$PWD/target/release/ro0t" \
RO0T_TEST_PLATFORM=linux RO0T_TEST_ARCH=x64 \
  npm test --prefix npm/ro0t-cli
```

Sans `RO0T_TEST_BINARY`, les tests natifs sont ignorés tandis que les tests unitaires npm s'exécutent.

### CI, release et publication

- `.github/workflows/ci.yml` : installe Node.js 24, compile `web/console` (`npm ci && npm run build`), puis formatage, Clippy, tests Rust et npm, construction/validation des quatre archives sur Ubuntu et Windows, avec `RO0T_REQUIRE_CONSOLE=1`.
- `.github/workflows/release.yml` (tag `v*`) : installe Node.js 24 et compile `web/console` avant les étapes Rust, vérifie la cohérence des versions (`apps/ro0t/Cargo.toml`, `crates/r4-cli/Cargo.toml`, `npm/ro0t-cli/package.json`), teste, construit les quatre cibles (assets console exigés), exécute les tests natifs installateur/lanceur/auto-update sur x64, puis crée une release GitHub **brouillon** avec archives et `release-manifest.json`.
- `.github/workflows/publish-npm.yml` : déclenchement manuel après publication de la release ; vérifie release/versions/archives puis publie via npm trusted publishing (OIDC) avec `release-manifest.json` injecté et attestation de provenance. Aucun token npm n'est stocké dans le dépôt.

Procédure complète : [docs/RELEASING.md](docs/RELEASING.md) et [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md).

### Documentation du dépôt

- [Guide d'utilisation détaillé](docs/GUIDE_UTILISATION.md)
- [Guide de la console locale](docs/CONSOLE.md)
- [Référence CLI](docs/CLI_REFERENCE.md)
- [Démarrage rapide (développeur)](docs/GETTING_STARTED.md)
- [Installation](docs/INSTALLATION.md)
- [Distribution npm et builds](docs/DISTRIBUTION.md)
- [Préparer une release](docs/RELEASING.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Découverte réseau](docs/NETWORK_DISCOVERY.md)
- [TCP Connect](docs/TCP_SCANNING.md)
- [Base de données](docs/DATABASE.md)
- [Rapports](docs/REPORTS.md)
- [Modèle de sécurité](docs/SECURITY_MODEL.md)
- [Suivi de l'implémentation](docs/IMPLEMENTATION_STATUS.md)
- [Audit et matrice de parité Nmap](docs/AUDIT_PARITE_NMAP.md)
- [Support plateforme](docs/PLATFORM_SUPPORT.md)

---

## 15. Contribution

Les contributions sont bienvenues : moteurs réseau, signatures de services, tests, compatibilité multiplateforme, CLI/TUI, rapports, documentation.

Avant de proposer un changement :

1. respecter l'architecture et les contrats existants des crates ;
2. ajouter ou adapter les tests (Rust et/ou npm selon le périmètre) ;
3. documenter les limites et ne jamais annoncer une capacité non implémentée ou non testée ;
4. ne pas introduire de comportement destructif, d'exploitation, de contournement de portée ou de collecte de secrets ;
5. vérifier `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test --workspace` et `npm test --prefix npm/ro0t-cli`.

---

## 16. Licence

Le dépôt est sous licence **MIT** (voir [LICENSE](LICENSE)).

Les licences des dépendances, signatures et sources de données doivent être vérifiées individuellement avant tout ajout.

---

**Ro0t_CLI — Choisir. Configurer. Vérifier. Scanner. Comprendre.**

*Scanner réseau Rust — sondes actives limitées à localhost.*

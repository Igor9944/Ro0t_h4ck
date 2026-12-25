# Guide d'utilisation Ro0t_CLI

Ce guide explique **en détail** comment installer, configurer et utiliser Ro0t_CLI (`0.1.6` publié), en décrivant le comportement réel des commandes : options, valeurs par défaut, sorties, erreurs, persistance et limites. La **Ro0t Security Console v1.0** (Lots 1 à 7), intégrée à la branche `main` mais pas encore publiée dans `0.1.6`, est décrite aux sections 6.9 à 6.11 et 11.

- Pour une vue d'ensemble et l'architecture : [README.md](../README.md)
- Pour la référence compacte des options : [CLI_REFERENCE.md](CLI_REFERENCE.md)
- Pour la console locale : [CONSOLE.md](CONSOLE.md)
- Pour l'installation et la distribution : [INSTALLATION.md](INSTALLATION.md), [DISTRIBUTION.md](DISTRIBUTION.md)
- Pour le modèle de sécurité : [SECURITY_MODEL.md](SECURITY_MODEL.md)

---

## Table des matières

1. [Avant de commencer : périmètre et principes](#1-avant-de-commencer--périmètre-et-principes)
2. [Installer et mettre à jour](#2-installer-et-mettre-à-jour)
3. [Vérifier l'installation](#3-vérifier-linstallation)
4. [Concepts de base](#4-concepts-de-base)
5. [Premier parcours pas à pas](#5-premier-parcours-pas-à-pas)
6. [Référence détaillée des commandes](#6-référence-détaillée-des-commandes)
   - [6.1 `doctor`](#61-ro0t-doctor)
   - [6.2 `discover`](#62-ro0t-discover)
   - [6.3 `scan`](#63-ro0t-scan)
   - [6.4 `assess`](#64-ro0t-assess)
   - [6.5 `history`, `analyze`, `results`](#65-ro0t-history-analyze-et-results)
   - [6.6 `reports`](#66-ro0t-reports)
   - [6.7 `config` et `settings`](#67-ro0t-config-et-ro0t-settings)
   - [6.8 `ai`](#68-ro0t-ai)
   - [6.9 `dashboard`](#69-ro0t-dashboard)
   - [6.10 `stop`](#610-ro0t-stop)
   - [6.11 `tui`](#611-ro0t-tui)
   - [6.12 `update`](#612-ro0t-update)
7. [Parcours guidés complets](#7-parcours-guidés-complets)
8. [Fichiers, configuration et variables d'environnement](#8-fichiers-configuration-et-variables-denvironnement)
9. [Dépannage détaillé](#9-dépannage-détaillé)
10. [Limites et bonnes pratiques](#10-limites-et-bonnes-pratiques)
11. [Ro0t Security Console (v1.0)](#11-ro0t-security-console-v10)

---

## 1. Avant de commencer : périmètre et principes

Ro0t_CLI est un scanner réseau Rust destiné à l'**auto-évaluation de la machine locale**. Dans la version `0.1.6` :

- les sondes actives (TCP, UDP, bannières, vérification d'hôte, heuristiques) sont **limitées à loopback** : `127.0.0.0/8` et `::1` ;
- une cible doit être une **adresse IP littérale** (`127.0.0.1`, `127.0.0.2`, `::1`...). Les noms DNS et les CIDR ne sont pas acceptés pour un scan actif ;
- toute opération active affiche son plan et demande une confirmation (`o/N`), sauf `--yes` (qui ne contourne jamais les limites) ;
- l'outil est **défensif** : il n'exploite rien, ne force aucun mot de passe, n'utilise pas de paquets bruts, ne capture pas de trafic et n'utilise aucune base CVE ;
- macOS n'est pas distribué ; Windows et Linux x64/arm64 le sont ;
- la mise à jour automatique au lancement n'existe qu'à partir de `0.1.6`.

Ce que vous pouvez faire concrètement : inventorier vos interfaces, savoir quels ports TCP/UDP répondent sur `127.0.0.1`/`::1`, identifier les bannières de services courants, obtenir une empreinte de plateforme locale, lister des constats défensifs sur les ports ouverts, conserver un historique SQLite des scans TCP, comparer deux scans, exporter des rapports et, si vous le souhaitez, demander un commentaire à une IA via une API compatible OpenAI.

---

## 2. Installer et mettre à jour

### 2.1 Installation via npm (recommandée)

Prérequis : Node.js `>= 18` et npm. Aucun outil Rust n'est nécessaire.

**Windows PowerShell :**

```powershell
npm install -g ro0t-cli
ro0t --version
```

**Linux sh/bash :**

```sh
npm install -g ro0t-cli
ro0t --version
```

Le paquet npm est un **distributeur** : son script `postinstall` télécharge le binaire Rust natif correspondant à votre OS/architecture, vérifie son SHA-256 à partir du manifeste inclus dans le paquet, contrôle que l'archive ne contient qu'un seul fichier (le binaire attendu), exécute `ro0t --version` pour confirmer la version, puis l'installe dans `node_modules/ro0t-cli/vendor/<cible>/` avec un marqueur `.ro0t-version`.

Cibles disponibles : `windows-x64`, `windows-arm64`, `linux-x64`, `linux-arm64`. macOS n'est pas distribué.

Si `ro0t` n'est pas reconnu après l'installation, ouvrez un nouveau terminal. Vérifiez `where.exe ro0t` (Windows) ou `command -v ro0t` (Linux) et le préfixe global `npm config get prefix`. Ne modifiez pas le PATH si la commande fonctionne déjà.

En cas d'échec du script `postinstall` (politique npm, réseau), réessayez avec :

```powershell
npm rebuild -g ro0t-cli
```

ou réinstallez `npm install -g ro0t-cli`.

La version npm `0.1.3` est inutilisable (manifeste absent) ; utilisez `0.1.6` ou plus récent.

### 2.2 Mise à jour automatique au lancement

**À partir de `0.1.6`**, chaque lancement de `ro0t` (via le lanceur npm) tente d'abord de mettre à jour le binaire natif :

1. exceptions : `--help`, `-h`, `--version`, `-V` ne déclenchent aucune requête réseau ;
2. le lanceur lit la version installée dans `vendor/<cible>/.ro0t-version` (repli : `package.json`) ;
3. il interroge le registre npm `https://registry.npmjs.org/ro0t-cli/latest` (timeout 2,5 s) ;
4. il compare les versions en SemVer, préversions incluses ; seule une version **strictement plus récente** déclenche une mise à jour ;
5. il télécharge le tarball npm (limite 10 MiB), vérifie son `dist.integrity` (`sha512`), en extrait uniquement `package/release-manifest.json` ;
6. il valide ce manifeste (schéma 1, version publiée, un seul asset pour votre cible), télécharge l'archive GitHub Releases correspondante (limite 100 MiB), vérifie son SHA-256, l'extrait, exécute `ro0t --version` et exige exactement `ro0t <version>` ;
7. il remplace le binaire dans `vendor/<cible>/` (fichier temporaire ; sous Windows, sauvegarde de l'ancien binaire) et écrit `.ro0t-version` ;
8. il affiche sur stderr `ro0t: mise à jour automatique <ancienne> → <nouvelle> installée.` puis exécute la commande demandée avec le nouveau binaire.

En cas d'échec après détection d'une version plus récente (réseau coupé, archive invalide, permissions, fichier verrouillé...), le lanceur affiche :

```text
ro0t: mise à jour automatique vers <version> impossible (<erreur>). Version <ancienne> conservée.
```

et lance quand même le binaire existant. Hors ligne, l'échec de la vérification est **silencieux**. Pour afficher le détail : `RO0T_DEBUG_UPDATE=1`.

**Important :** ce mécanisme n'existe pas dans les versions `0.1.5` ou antérieures. Si vous avez une installation plus ancienne, faites une dernière fois :

```powershell
npm update -g ro0t-cli
```

Ensuite, les mises à jour se feront seules au démarrage.

Désactiver l'auto-update :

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

La variable désactive l'auto-update sauf si elle vaut vide, `0`, `false`, `no`, `off` ou `non` (insensible à la casse). Les autres variables du lanceur (`RO0T_DEBUG_UPDATE`, `RO0T_UPDATE_TIMEOUT_MS`, `RO0T_REGISTRY_URL`, `RO0T_RELEASES_URL`) sont décrites en [section 8.3](#83-variables-denvironnement).

### 2.3 Mise à jour manuelle et désinstallation

```powershell
ro0t update            # affiche si une version npm plus récente existe (informatif, curl requis)
npm update -g ro0t-cli # resynchronise le paquet npm complet (lanceur, scripts, binaire)
npm uninstall -g ro0t-cli
```

L'auto-update ne remplace que le binaire natif : elle ne met pas à jour les scripts ou le lanceur npm. `npm update -g ro0t-cli` reste la commande de resynchronisation complète.

---

## 3. Vérifier l'installation

```powershell
ro0t --version
ro0t --help
ro0t doctor
ro0t discover
```

- `ro0t --version` affiche `ro0t 0.1.6` (ou la version installée).
- `ro0t` sans sous-commande affiche l'écran d'accueil `Ro0t_h4ck` (logo terminal, fonctionnalités et commandes rapides) et renvoie le code `0`. Les couleurs ANSI ne sont émises que dans un terminal interactif ; `NO_COLOR` ou une sortie redirigée donnent la version texte brut.
- `ro0t doctor` vérifie plateforme, moteurs, stockage, configuration et IA.
- `ro0t discover` liste les interfaces sans aucune sonde.

---

## 4. Concepts de base

### 4.1 Cible et portée

- **Cible active** : adresse IP littérale loopback uniquement. L'analyse des arguments de `scan` et `discover --kind udp` attend un `IpAddr` ; un nom comme `localhost` ou un réseau comme `127.0.0.0/8` n'est pas accepté. Le moteur rejette de son côté toute adresse hors `127.0.0.0/8` et `::1`, par exemple avec `active TCP scans are restricted to loopback addresses (127.0.0.0/8 or ::1)`.
- **Hôte hors loopback** : accepté uniquement par les commandes de vérification de disponibilité (`discover --kind hosts --target`, `scan --kind hosts --target`), sans aucune sonde ; résultat `Uncertain`.
- **Interfaces et sous-réseaux** : `discover` et `doctor` les lisent localement de façon passive. Rien n'est envoyé sur le LAN.

### 4.2 Confirmation

Les commandes actives affichent un plan (cible, ports, timeout, concurrence) puis posent la question :

```text
Confirmer ce plan local? [o/N]
```

- Réponses acceptées : `o`, `oui`, `y`, `yes` (insensible à la casse).
- Toute autre réponse annule : `scan annulé avant son lancement` (scan TCP) ou `opération annulée avant son lancement` (autres confirmations).
- `--yes` confirme à votre place. Il ne lève jamais une limite de portée, de nombre de ports ou de timeout.
- Dans un contexte non interactif sans `--yes`, la commande échoue avec un message explicite (par exemple `confirmation requise; relancez uniquement le scan localhost avec --yes`, ou `confirmation requise; relancez avec --yes` pour `os`).
- `assess` en CLI exige obligatoirement `--yes` (`assess nécessite --yes pour confirmer l'évaluation défensive`). Dans le menu TUI, la confirmation est demandée à la place.
- `scan --kind hosts` et `discover` ne demandent rien, car ils n'exécutent que des sondes loopback bornées ou aucune sonde.

### 4.3 Syntaxe des ports

- `--ports` accepte une liste séparée par des virgules, des plages `début-fin`, ou un mélange : `22,80,8000-8010`.
- Les tokens sont nettoyés, triés et dédupliqués.
- Le parseur CLI tolère aussi les espaces comme séparateur ; sous PowerShell, mettez toujours les listes entre guillemets pour éviter toute ambiguïté : `--ports "22,80,8000-8010"`.
- Chaque port doit être compris entre `1` et `65535`. Les erreurs incluent : `la sélection de ports est vide`, `port invalide: ...`, `le port 0 n'est pas valide`, `la sélection dépasse la limite de 1024 ports`.
- Bornes : TCP **1 024 ports distincts max** ; UDP **64 ports max par lot**.
- Timeout : `--timeout-ms` entre `1` et `30000` (défaut config `800`).
- Concurrence : `--concurrency` entre `1` et `64` (défaut config `16`).

### 4.4 Profils

| Profil | Ports |
|---|---|
| `quick` | `22, 80, 443, 3000, 5000, 8000, 8080, 8443` (8 ports) |
| `standard` | `21, 22, 23, 25, 53, 80, 110, 139, 143, 443, 445, 3306, 3389, 5432, 5900, 6379, 8000, 8080, 8443, 9000` (20 ports) |
| `custom` | Uniquement avec `--ports` ; `--profile custom` sans `--ports` donne `--profile custom nécessite --ports` |

Résolution des paramètres du scan TCP :

1. Si `--ports` est fourni, la sélection est `Custom` et les ports sont ceux demandés (même si `--profile` est aussi fourni).
2. Sinon, si `--profile` est fourni, ce profil est utilisé.
3. Sinon, `default_profile` de `config.toml` est utilisé (`quick` par défaut).
4. `--timeout-ms` et `--concurrency` remplacent `default_timeout_ms` et `default_concurrency` de la config s'ils sont fournis.

La listes des ports d'évaluation défensive (`ASSESSMENT_PORTS`) est distincte et fixe : `21, 22, 23, 25, 53, 80, 110, 135, 139, 443, 445, 3306, 5432, 6379` (14 ports). Elle est utilisée par `assess` et comme défaut de `scan --kind vulnerabilities` sans `--ports`.

### 4.5 États et interprétation

**TCP (`PortStatus`) :**

| État | Signification | Précision |
|---|---|---|
| `Open` | Connexion TCP réussie | Un service écoute et accepte |
| `Closed` | Connexion explicitement refusée | La machine a répondu un refus |
| `TimedOut` | Délai dépassé | Ne prouve ni ouverture ni fermeture |
| `Unknown` | Autre erreur réseau | À interpréter avec prudence |

**UDP (`UdpStatus`) :** envoi d'un unique datagramme d'un octet `0x00` par port.

| État | Signification |
|---|---|
| `Open` | Un datagramme de réponse a été reçu |
| `Closed` | Erreur de connexion refusée/réinitialisée (ICMP port unreachable) |
| `TimedOut` | Aucune réponse dans le délai |
| `OpenOrFiltered` | Autre erreur d'E/S, sans conclusion |

**Disponibilité d'hôte (`HostAvailability`) :**

| État | Signification |
|---|---|
| `Available` | Loopback : au moins un port parmi TCP 22, 80, 443 a répondu `Open` ou `Closed`. Sans cible : adresse d'interface locale listée passivement. |
| `NotObserved` | Loopback sondé sur 22/80/443, aucun port n'a répondu `Open` ni `Closed` |
| `Uncertain` | Cible hors loopback : aucune sonde envoyée |

**Constats défensifs (`VulnStatus`) :** `Info`, `Low`, `Medium` (`High`, `Critical`, `None` existent dans le modèle mais ne sont pas produits par les heuristiques actuelles). Un constat n'est émis que pour un port réellement observé ouvert.

### 4.6 Persistance : ce qui est conservé

| Action | Écrit dans SQLite | Détails |
|---|---|---|
| `scan --kind ports` | Oui | Session, ports sélectionnés, observations TCP, durée, état |
| `scan --kind complete` | Oui, partie TCP uniquement | Les services, l'OS et les constats affichés ne sont pas stockés |
| TUI choix `[2]` (scan TCP) | Oui | Même moteur |
| `scan --kind udp`, `services`, `os`, `vulnerabilities`, `hosts` | Non | Affichage uniquement |
| `discover` (tous types) | Non | Affichage uniquement |
| `assess` | Non | Affichage uniquement |
| TUI `[3]` UDP et `[4]` assess | Non | Affichage uniquement |
| `ai` | Non | Aucune donnée IA persistée |

Conséquence : `history`, `results`, `analyze`, `history --compare`, `reports` et `ai briefing/explain` sur UUID ne concernent que les scans TCP persistés (`ports` et partie TCP de `complete`). Un scan annulé (Ctrl+C) reste persisté avec les seules observations reçues et la liste des ports sélectionnés ; les ports non atteints ne sont pas marqués `Closed`.

---

## 5. Premier parcours pas à pas

### Étape 1 : diagnostic

```powershell
ro0t doctor
```

Sortie structurée (extrait réel Windows x64) :

```text
RO0T — SYSTEM DIAGNOSTICS
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
PLATFORM
  Operating System : Windows (x86_64)
NETWORK CAPABILITIES
  [✓] Interface enumeration: Available (8 interface(s) enumerated)
  [ ] Raw packet access: NotImplemented (no raw packet engine is compiled into this application)
  [ ] Packet capture: NotImplemented (packet capture is not implemented)
APPLICATION ENGINES
  [✓] Target and port validation: Implemented
  [✓] TCP Connect (loopback only): Implemented (implemented; non-loopback targets are rejected)
  [ ] Remote network discovery: NotImplemented (active probes are restricted to loopback)
  [✓] UDP scan engine (loopback only): Implemented (implemented; non-loopback targets are rejected)
  [✓] Service detection (loopback only): Implemented (passive/minimal banner grabbing with basic signatures)
  [✓] OS fingerprinting (local host): Implemented (local compile-time platform heuristic only)
  [✓] Defensive assessment (loopback only): Implemented (port-exposure heuristics only; no CVE database)
STORAGE & CONFIG
  [✓] SQLite: Implemented (versioned local schema; initialized on first scan/history/report command)
  [✓] TOML configuration: Implemented (local non-secret settings (config.toml); API keys stay in env vars)
  [✓] Interactive TUI: Implemented (menu-based terminal interface covering loopback engines and history)
AI
  [✓] NVIDIA briefings: Implemented (optional client ready; set NVIDIA_API_KEY and ai_enabled=true)
SYSTEM STATUS
  Foundation ready; active network probes are loopback-only.
```

`doctor` énumère les interfaces locales (passif) et ne sonde rien.

### Étape 2 : inventorier les interfaces (passif)

```powershell
ro0t discover
```

Pour chaque interface : nom, index, type loopback/interne ou interface réseau, MAC si disponible, adresses IP avec préfixe, sous-réseau et nombre d'adresses. Aucun paquet n'est envoyé. Les interfaces et sous-réseaux ne sont pas des cibles de scan dans cette version.

### Étape 3 : vérifier le loopback

```powershell
ro0t discover --kind hosts --target 127.0.0.1
```

La commande sonde uniquement TCP 22, 80 et 443 sur `127.0.0.1` (timeout fixe 800 ms), puis affiche `<ip> — disponibilité : <Available|NotObserved>`. Un port `Closed` compte comme une réponse observée : si un des trois ports est explicitement refusé, le résultat est `Available`. Si les trois expirent, le résultat est `NotObserved`.

### Étape 4 : scan TCP avec confirmation

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile quick
```

La sortie affiche d'abord le plan :

```text
CIBLE LOCALE : 127.0.0.1
PORTS : 22,80,443,3000,5000,8000,8080,8443
Limites : timeout 800 ms, concurrence 16

Confirmer ce plan local? [o/N]
```

Après `o`, l'exécution ressemble à ceci (extrait réel, l'ordre des lignes de progression peut varier) :

```text
Plan confirmé — sonde TCP Connect vers localhost uniquement.
Cible       : 127.0.0.1
Profil      : Quick
Ports       : 22,80,443,3000,5000,8000,8080,8443
Timeout     : 800 ms
Concurrence : 16
Base SQLite : C:\Users\<vous>\AppData\Local\Ro0t_CLI\roothacker.db
Progression : événements reçus du moteur

État : Queued
État : Running
Scan démarré: 8 port(s)
[1/8] 127.0.0.1:80 Open (9 ms)
[2/8] 127.0.0.1:443 Closed (12 ms)
...
Scan terminé: 8 port(s) observé(s)
État : ProcessingResults
État : Persisting
État : Completed

Résultat : Completed
Scan ID  : 3e309fbf-6dbc-43f7-8f79-1f75d983d14e
Hôtes    : 127.0.0.1
Ports observés : 8
Durée : 806 ms.
```

Les lignes `[i/N]` arrivent dans l'ordre d'achèvement des connexions. `Durée` est en millisecondes. Conservez le `Scan ID` pour les commandes suivantes.

Version non interactive (scripts) :

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile quick --yes
```

### Étape 5 : relire et analyser

```powershell
ro0t history
ro0t results --scan 3e309fbf-6dbc-43f7-8f79-1f75d983d14e
ro0t analyze --scan 3e309fbf-6dbc-43f7-8f79-1f75d983d14e
```

### Étape 6 : exporter

```powershell
ro0t reports --scan 3e309fbf-6dbc-43f7-8f79-1f75d983d14e --format html --output rapports/audit-local.html
ro0t reports --scan 3e309fbf-6dbc-43f7-8f79-1f75d983d14e --format json --output rapports/audit-local.json
```

Le fichier ne doit pas exister ; les répertoires parents sont créés.

### Étape 7 : aller plus loin (optionnel)

```powershell
ro0t scan --target 127.0.0.1 --kind services --profile quick --yes
ro0t scan --target 127.0.0.1 --kind os --yes
ro0t scan --target 127.0.0.1 --kind vulnerabilities --yes
ro0t scan --target 127.0.0.1 --kind complete --profile standard --yes
ro0t assess --target 127.0.0.1 --yes
ro0t discover --kind udp --target 127.0.0.1 --ports "53,123" --yes
```

---

## 6. Référence détaillée des commandes

### 6.1 `ro0t doctor`

**Syntaxe :** `ro0t doctor`

Aucune option, aucune cible, aucun accès réseau actif (seule l'énumération des interfaces locales est effectuée). Sections affichées : `PLATFORM`, `NETWORK CAPABILITIES`, `APPLICATION ENGINES`, `STORAGE & CONFIG`, `AI`, `SYSTEM STATUS`.

À retenir :

- `Raw packet access` et `Packet capture` sont `NotImplemented` ;
- `Remote network discovery` est `NotImplemented` (sondes limitées à loopback) ;
- TCP Connect, UDP, détection de services, empreinte OS locale et évaluation défensive sont indiqués `Implemented` dans leur portée loopback/locale ;
- SQLite est initialisé au premier scan/historique/rapport.

### 6.2 `ro0t discover`

**Syntaxe :**

```text
ro0t discover [--kind <interfaces|hosts|udp>] [--target <IP>] [--ports <PORTS>] [--yes]
```

| Option | Valeur par défaut | Description (aide CLI) |
|---|---|---|
| `--kind <KIND>` | `interfaces` | `interfaces` : liste les interfaces locales sans sonder ; `hosts` : énumération des interfaces locales ou vérification loopback avec `--target` ; `udp` : sonde de ports UDP sur loopback |
| `--target <TARGET>` | aucun | Adresse IP cible |
| `--ports <PORTS>` | `22,80,443,8080` | Ports à vérifier sur la cible loopback (utilisé par `udp`) |
| `--yes` | non | Confirmation explicite (utilisée par `udp`) |

#### `--kind interfaces` (défaut)

Passif. Affiche `INTERFACES LOCALES — aucune sonde réseau n'est envoyée`, puis pour chaque interface :

- `nom (index N, loopback/interne|interface réseau)` ;
- `MAC : ...` si exposée ;
- `IP : adresse/préfixe` pour chaque adresse ;
- `Sous-réseau : réseau (capacité d'adresses: N)`.

Si aucune interface n'est signalée : `Aucune interface n'a été signalée par le système.` Si aucune adresse IP n'est exposée : `Aucune adresse IP signalée.`.

#### `--kind hosts`

Deux modes :

1. **Sans `--target`** : énumère les adresses IP des interfaces locales qui ne sont ni internes ni loopback (par exemple `192.168.x.x`, `fe80::...`) et les affiche avec `— disponibilité : Available`. C'est passif : aucune sonde n'est envoyée ; `Available` signifie ici « adresse locale listée », pas « hôte testé ». Si aucune adresse n'est trouvée : `Aucun hôte observé.`.
2. **Avec `--target <IP>`** : vérifie la disponibilité par TCP Connect sur les ports fixes `22`, `80`, `443`, timeout fixe `800 ms`.
   - Cible loopback : sonde réellement exécutée ; résultat `Available` si au moins un des trois ports répond `Open` ou `Closed`, sinon `NotObserved`.
   - Cible hors loopback : aucune sonde ; résultat `Uncertain` avec le texte `cible hors loopback, aucune sonde envoyée`.

`--ports` et `--yes` sont sans effet pour `hosts`.

Exemples :

```powershell
ro0t discover
ro0t discover --kind hosts
ro0t discover --kind hosts --target 127.0.0.1
ro0t discover --kind hosts --target 192.168.1.20
```

#### `--kind udp`

Exige `--target` : sans lui, erreur `discover --kind udp nécessite --target`. Les ports proviennent de `--ports` (défaut `22,80,443,8080`), triés/dédupliqués, 64 maximum.

Comportement : vérifie la cible loopback, affiche le plan (`CIBLE LOCALE`, `PORTS`, `Limites`), demande confirmation (sauf `--yes`), puis sonde chaque port avec un datagramme d'un octet `0x00` (timeout `800 ms`, concurrence `16`). Affiche `Scan UDP — cible`, `Ports :`, `Timeout :`, puis une ligne par port trié : `cible:port État (ms)`. Aucune persistance SQLite.

Exemples :

```powershell
ro0t discover --kind udp --target 127.0.0.1 --ports "53,123" --yes
ro0t discover --kind udp --target "::1" --ports "53" --yes
```

### 6.3 `ro0t scan`

**Syntaxe :**

```text
ro0t scan --target <TARGET> [--kind <KIND>] [--profile <PROFILE>] [--ports <PORTS>]
          [--timeout-ms <MS>] [--concurrency <N>] [--yes]
```

`--target` est obligatoire. Valeurs de `--kind` : `ports` (défaut), `services`, `os`, `vulnerabilities`, `complete`, `udp`, `hosts`.

| Option | Défaut | Description |
|---|---|---|
| `--kind` | `ports` | Moteur ou type d'opération |
| `--profile` | `config.default_profile` (`quick`) | `quick`, `standard`, `custom` |
| `--ports` | selon profil (ou liste d'évaluation pour `vulnerabilities`) | Ports/plages ; requis pour `udp` ; prioritaire sur le profil |
| `--timeout-ms` | `config.default_timeout_ms` (`800`) | `1..30000` |
| `--concurrency` | `config.default_concurrency` (`16`) | `1..64` |
| `--yes` | non | Confirme sans interaction |

Le plan est validé par le moteur avant toute sonde. Un plan invalide est rejeté (`scan plan rejected: ...`), par exemple cible non loopback, sélection vide, plus de 1 024 ports TCP, port 0, timeout ou concurrence hors bornes.

#### 6.3.1 `--kind ports` — scan TCP Connect

Étapes :

1. validation du plan (cible loopback, ports, timeout, concurrence) ;
2. affichage du plan et confirmation (`--yes` ou prompt `Confirmer ce plan local? [o/N]`) ;
3. ouverture de la base SQLite et création de la session ;
4. exécution asynchrone de connexions TCP Connect (par défaut `800 ms`, concurrence `16`), avec événements :
   - `État : Queued`, `État : Running` ;
   - `Scan démarré: N port(s)` ;
   - `[terminés/total] cible:port État (N ms)` au fil de l'eau ;
   - `Scan terminé: N port(s) observé(s)` ;
   - `État : ProcessingResults`, `État : Persisting`, `État : Completed` ;
5. résumé final : `Résultat : Completed`, `Scan ID : <UUID>`, `Hôtes : <cible>`, `Ports observés : N`, `Durée : N ms.`.

Chaque port sélectionné reçoit un état parmi `Open`, `Closed`, `TimedOut`, `Unknown`, sauf interruption. En cas de `Ctrl+C`, le message `Annulation demandée; arrêt des connexions en cours...` est affiché, la session est annulée et sauvegardée avec les observations déjà reçues ; les ports non atteints ne sont pas enregistrés comme fermés. Le résultat final indique l'annulation.

Un scan `ports` est **persisté** et donc visible dans `history`, `results`, `analyze`, `compare`, `reports` et utilisable par `ai briefing/explain`.

Exemples :

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile quick
ro0t scan --target 127.0.0.1 --kind ports --profile standard --yes
ro0t scan --target 127.0.0.1 --kind ports --ports "22,80,8000-8010" --timeout-ms 1000 --concurrency 8 --yes
ro0t scan --target "::1" --kind ports --profile quick --yes
```

#### 6.3.2 `--kind services` — détection de bannières

Vérifie la cible loopback (`la détection de services est limitée au loopback (127.0.0.0/8 ou ::1)`), résout les ports (CLI/config/profil), demande confirmation (sauf `--yes`), puis :

1. sonde les ports en TCP Connect pour identifier ceux qui sont ouverts ;
2. affiche `Ports ouverts observés : N` ;
3. pour chaque port ouvert, tente une détection de service et affiche :
   `cible:port — <service> (<produit version>) (confiance N%)`, ou `non identifié (confiance 0%)` / sans parenthèses produit selon le cas.

Fonctionnement de la détection (`r4-network`) :

- connexion TCP avec timeout `800 ms` ;
- lecture passive de la bannière (timeout `400 ms`) ;
- si aucune bannière : envoi d'une sonde minimale (`HEAD / HTTP/1.0\r\nHost: localhost\r\n\r\n` pour les ports web `80, 3000, 5000, 8000, 8080, 8081, 8888, 9000`, sinon `\r\n`), puis nouvelle lecture (timeout `400 ms`) ;
- assainissement : suppression des séquences ANSI, des caractères de contrôle, normalisation des espaces, troncature à 128 caractères ;
- signatures et confiances :

| Signature | Service | Confiance |
|---|---|---|
| `SSH-` | SSH | 90 % |
| `HTTP/1.` ou `HTTP/2` | HTTP (extraction éventuelle de `Server:` produit/version) | 85 % |
| `220 ... FTP` | FTP | 80 % |
| `220 ... SMTP`/`ESMTP` | SMTP | 80 % |
| `+OK` | POP3 | 75 % |
| `* OK` | IMAP | 75 % |
| `+PONG` | Redis | 70 % |
| bannière générique | première ligne assainie | 40 % |
| aucune bannière | non identifié | 20 % |
| échec de connexion | non identifié | 0 % |

Aucune persistance SQLite : les résultats de services ne sont pas exportables via `reports`.

Exemple :

```powershell
ro0t scan --target 127.0.0.1 --kind services --ports "22,80,3000,3306,5432,6379,8080" --yes
```

#### 6.3.3 `--kind os` — empreinte locale

Vérifie la loopback (`l'empreinte OS locale est limitée au loopback (127.0.0.0/8 ou ::1)`). Sans `--yes`, affiche `CIBLE LOCALE : <cible> (heuristique OS locale sans sonde réseau)` puis `Confirmer ? [o/N]`. Affiche ensuite :

```text
Empreinte OS locale : <Windows|Linux|macOS|...> (confiance 90%)
```

(confiance `10%` pour une plateforme inconnue). L'heuristique repose sur la plateforme de compilation du binaire, pas sur une observation réseau. `--ports`, `--profile`, `--timeout-ms` et `--concurrency` sont ignorés. Aucune persistance.

```powershell
ro0t scan --target 127.0.0.1 --kind os --yes
```

#### 6.3.4 `--kind vulnerabilities` — constats défensifs

Vérifie la loopback (`l'évaluation défensive est limitée au loopback (127.0.0.0/8 ou ::1)`), demande confirmation (sauf `--yes`), sonde les ports (ceux fournis via `--ports`, sinon `ASSESSMENT_PORTS`), puis affiche `Ports ouverts observés : N` et `Constats défensifs heuristiques : M`. Chaque constat est affiché sous la forme :

```text
  [Sévérité] ID — description (remédiation)
```

(ou `vérifier manuellement` si aucune remédiation n'est associée).

Correspondance exacte des constats émis pour un port observé ouvert :

| Port ouvert | ID | Sévérité | Description |
|---|---|---|---|
| 21 | `ROOT-FTP-001` | `Low` | Service FTP en clair observé |
| 22 | `ROOT-SSH-001` | `Info` | Service SSH observé — vérifier le durcissement |
| 23 | `ROOT-TELNET-001` | `Medium` | Service Telnet en clair observé |
| 80 | `ROOT-HTTP-001` | `Info` | Service HTTP en clair observé |
| 445 | `ROOT-SMB-001` | `Low` | Service SMB observé |
| 3306 | `ROOT-MYSQL-001` | `Info` | Port MySQL/MariaDB observé |
| 5432 | `ROOT-PG-001` | `Info` | Port PostgreSQL observé |
| 6379 | `ROOT-REDIS-001` | `Low` | Port Redis observé |

Aucun constat pour les autres ports ouverts (y compris 25, 53, 110, 135, 139, 443). Aucune base CVE, aucun test d'exploit, aucune persistance.

```powershell
ro0t scan --target 127.0.0.1 --kind vulnerabilities --yes
ro0t scan --target 127.0.0.1 --kind vulnerabilities --ports "21,22,23,80,445" --yes
```

#### 6.3.5 `--kind complete` — audit consolidé loopback

Vérifie la loopback (`l'audit complet est limité au loopback (127.0.0.0/8 ou ::1)`), affiche `Audit complet loopback — <cible>` et `Interfaces locales énumérées : N`, puis enchaîne :

1. **scan TCP** selon le profil/ports/timeout/concurrence demandés, avec confirmation et **persistance SQLite** ;
2. liste des ports ouverts triés et détection de service sur chacun (`Services détectés (ports ouverts : N)`), erreurs de détection ignorées ;
3. empreinte OS locale ;
4. constats défensifs heuristiques sur les ports ouverts (`Constats défensifs heuristiques : M`, lignes `[Sévérité] ID — description`).

Les étapes 2 à 4 sont affichées mais **non stockées** ; seule la partie TCP est disponible dans l'historique et les rapports.

```powershell
ro0t scan --target 127.0.0.1 --kind complete --profile quick --yes
ro0t scan --target 127.0.0.1 --kind complete --ports "22,80,443,3306,5432,6379" --timeout-ms 1000 --yes
```

#### 6.3.6 `--kind udp` — sonde UDP loopback

Comportement :

- exige `--ports` : sinon erreur `--ports requis pour --kind udp` ;
- ignore `--profile` ; les ports sont la sélection CLI ;
- validation : cible loopback, ports non vides, **64 ports max**, pas de port 0, timeout `1..30000`, concurrence `1..64`, pas de doublons ;
- demande confirmation (affichage du plan puis `[o/N]`, sauf `--yes`) ;
- pour chaque port, ouvre un socket UDP (`0.0.0.0:0` ou `[::]:0`), envoie un unique octet `0x00`, attend la réponse jusqu'au timeout ;
- états : `Open` (réponse reçue), `Closed` (connexion refusée/réinitialisée = ICMP unreachable), `TimedOut` (expiration), `OpenOrFiltered` (autre erreur d'E/S) ;
- affichage `Scan UDP — cible`, `Ports :`, `Timeout :`, puis résultats triés par port : `cible:port État (ms)`.

Aucune persistance SQLite. `--ports` est obligatoire même pour tester un seul port.

```powershell
ro0t scan --target 127.0.0.1 --kind udp --ports "53,123,161" --yes
ro0t scan --target "::1" --kind udp --ports "53" --timeout-ms 1500 --concurrency 4 --yes
```

#### 6.3.7 `--kind hosts` — vérification de disponibilité

`--target` reste obligatoire. Appelle la vérification d'hôte avec le timeout configuré ou fourni via `--timeout-ms` (défaut `800 ms`). Pour une cible loopback, sonde TCP 22, 80 et 443 ; `Available` si au moins un port répond `Open` ou `Closed`, sinon `NotObserved`. Pour une cible hors loopback, aucune sonde n'est envoyée et le résultat est `Uncertain` avec la mention `(cible hors loopback, aucune sonde envoyée)`. Pas de confirmation, pas de persistance ; `--ports`, `--profile`, `--concurrency` et `--yes` sont ignorés.

```powershell
ro0t scan --target 127.0.0.1 --kind hosts
ro0t scan --target 192.168.1.10 --kind hosts --timeout-ms 1200
```

### 6.4 `ro0t assess`

**Syntaxe :** `ro0t assess --target <TARGET> --yes`

`--yes` est **obligatoire** en CLI, sinon la commande s'arrête immédiatement : `assess nécessite --yes pour confirmer l'évaluation défensive`. Les options `--ports`, `--profile`, `--timeout-ms`, `--concurrency` n'existent pas pour cette commande.

Déroulement :

1. contrôle loopback (`assess est limité aux adresses loopback (127.0.0.0/8 ou ::1)`) ;
2. énumération des interfaces locales ;
3. affichage `Évaluation défensive — <cible>` et `Interfaces locales énumérées : N` ;
4. vérification de disponibilité de la cible (TCP 22/80/443, timeout 800 ms) : `Hôte <ip> : <Available|NotObserved>` ;
5. scan TCP Connect de la liste fixe `ASSESSMENT_PORTS` (`21, 22, 23, 25, 53, 80, 110, 135, 139, 443, 445, 3306, 5432, 6379`), timeout `800 ms`, concurrence `14` ;
6. affichage `Ports ouverts observés : N` et détection de service sur les ports ouverts (les échecs de détection sont ignorés) ;
7. affichage de l'empreinte OS locale ;
8. affichage `Constats défensifs heuristiques : M` puis chaque constat `[Sévérité] ID — description` (sans la remédiation détaillée ici).

Aucune écriture SQLite, aucun rapport, aucune modification du système. Les constats sont ceux du tableau de la section 6.3.4.

```powershell
ro0t assess --target 127.0.0.1 --yes
ro0t assess --target "::1" --yes
```

### 6.5 `ro0t history`, `analyze` et `results`

#### `ro0t history`

**Syntaxe :** `ro0t history [--last <N>]` ou `ro0t history --compare <SCAN_ID_1> <SCAN_ID_2>`

- `--last <N>` : nombre de scans affichés, défaut `10`, bornes `1..1000` ; sinon erreur `--last doit être compris entre 1 et 1000`.
- `--compare` : attend exactement deux identifiants ; `--last` est alors ignoré.

Mode liste : affiche `Historique — <chemin base>` puis, pour chaque scan TCP persisté (du plus récent au plus ancien), une ligne :

```text
<UUID>  <cible>  <État>  <Profil>  N observation(s) / M port(s) sélectionné(s)  T ms
```

S'il n'y a aucun scan : `Aucun scan enregistré.`.

Mode comparaison :

1. charge les deux scans ; si l'un est inconnu : `scan <uuid> not found in <chemin>` ;
2. exige la même cible : sinon `les deux scans doivent cibler la même adresse loopback` ;
3. affiche `Comparaison TCP — cible <ip>`, `Ancien : <uuid1> (<état>)`, `Récent : <uuid2> (<état>)` ;
4. parcourt l'union triée des ports sélectionnés des deux scans et affiche pour chaque port :
   `port <N> : <état scan 1> -> <état scan 2>`.

Valeurs d'état par port : état observé (`Open`, `Closed`, `TimedOut`, `Unknown`), `Non observé` si le port était sélectionné mais n'a pas de résultat (par exemple après annulation), `Non sélectionné` s'il n'était pas dans le plan du scan. Un port non observé n'est jamais présenté comme fermé.

```powershell
ro0t history
ro0t history --last 25
ro0t history --compare 11111111-1111-1111-1111-111111111111 22222222-2222-2222-2222-222222222222
```

#### `ro0t analyze --scan <UUID>`

Charge le scan et affiche :

```text
Analyse — <cible>
État : <État>
Durée : <T> ms
Ports sélectionnés : <N>
Ports observés : <M>
  Ouverts : <n>
  Fermés : <n>
  Expirés : <n>
  Inconnus : <n>
  Non observés : <n>        (affiché uniquement si n > 0)
Ports ouverts : p1,p2,...    (affiché uniquement s'il y a des ports ouverts, triés)
```

`Expirés` correspond à `TimedOut`, `Inconnus` à `Unknown`. L'UUID inconnu produit l'erreur `scan <uuid> not found in <chemin>`.

```powershell
ro0t analyze --scan 11111111-1111-1111-1111-111111111111
```

#### `ro0t results --scan <UUID>`

Affiche l'enregistrement complet du scan :

```text
Identifiant : <UUID>
Cible       : <cible>
Profil      : <Profil>
État        : <État>
Durée       : <T> ms
Ports       : <N> sélectionné(s)
Sélection   : p1,p2,...
Observés    : <M>
  <cible>:<port> <État> (<ms>)
  ...
```

Les observations sont listées avec leur état et leur durée. Un UUID inconnu produit la même erreur `scan <uuid> not found`.

```powershell
ro0t results --scan 11111111-1111-1111-1111-111111111111
```

### 6.6 `ro0t reports`

**Syntaxe :** `ro0t reports --scan <SCAN> [--format <text|json|html>] --output <OUTPUT>`

| Option | Défaut | Description |
|---|---|---|
| `--scan <SCAN>` | obligatoire | UUID d'un scan TCP persisté |
| `--format <FORMAT>` | `text` | `text`, `json` ou `html` |
| `--output <OUTPUT>` | obligatoire | Chemin de sortie ; **ne doit pas exister** |

Comportement :

- charge le scan dans la base (erreur `scan <uuid> not found` s'il est absent) ;
- crée les répertoires parents si nécessaire ;
- écrit dans un nouveau fichier uniquement : si le chemin existe déjà, l'écriture échoue et le fichier n'est pas modifié ;
- affiche `Rapport créé : <chemin>`.

Contenu : uniquement les données du scan TCP persisté (identifiant, cible, profil, état, horodatages, durée, ports sélectionnés, observations). Ni les services, ni l'OS, ni les constats, ni les prompts IA, ni les clés ne sont inclus. Le format HTML échappe les valeurs dynamiques.

```powershell
ro0t reports --scan 11111111-1111-1111-1111-111111111111 --output rapport.txt
ro0t reports --scan 11111111-1111-1111-1111-111111111111 --format json --output rapports/scan.json
ro0t reports --scan 11111111-1111-1111-1111-111111111111 --format html --output rapports/scan.html
```

Pour réécrire un rapport, choisissez un nouveau chemin ou supprimez explicitement l'ancien fichier vous-même.

### 6.7 `ro0t config` et `ro0t settings`

#### `ro0t settings`

Aucune option. Affiche :

```text
Paramètres locaux — <chemin config.toml>
  default_profile = <valeur>
  default_timeout_ms = <valeur>
  default_concurrency = <valeur>
  ai_enabled = <true|false>
  ai_endpoint = <url>
  ai_model = <modèle>
  auto_update = <true|false>
  NVIDIA_API_KEY = définie (masquée) | non définie
```

La clé API n'est jamais affichée. Le fichier de configuration peut ne pas exister encore : les valeurs par défaut sont alors utilisées et le chemin est celui où il sera créé.

#### `ro0t config`

**Syntaxes :**

```text
ro0t config
ro0t config --key <KEY>
ro0t config --key <KEY> --value <VALUE>
```

- Sans option : affiche `Clés de configuration valides (<chemin>) :` puis chaque `clé = valeur` (les chaînes sont affichées sans guillemets).
- `--key` seul : imprime uniquement la valeur.
- `--key` + `--value` : valide, enregistre et affiche `Enregistré : <clé> = <valeur>`.
- `--value` sans `--key` : erreur `--value nécessite --key`.
- Clé inconnue : erreur `clé de configuration inconnue: <clé> (clés valides: default_profile, default_timeout_ms, default_concurrency, ai_enabled, ai_endpoint, ai_model, auto_update)`.
- Valeur invalide : message explicite de validation (par exemple un profil hors `quick`/`standard`, un timeout hors `1..30000`, une concurrence hors `1..64`, un modèle de plus de 128 caractères ou un endpoint refusé avec la raison `doit être une URL https:// (ou http://localhost / http://127.0.0.1 / http://[::1])`).

Toutes les clés et règles :

| Clé | Défaut | Valeurs acceptées |
|---|---|---|
| `default_profile` | `quick` | `quick` ou `standard` (normalisé en minuscules) |
| `default_timeout_ms` | `800` | entier `1..30000` |
| `default_concurrency` | `16` | entier `1..64` |
| `ai_enabled` | `false` | booléen (`true`/`false`, `1`/`0`, `oui`/`non`, `yes`/`no`, insensible à la casse) |
| `ai_endpoint` | `https://integrate.api.nvidia.com/v1/chat/completions` | URL `https://` avec hôte non vide et port valide optionnel, sans userinfo (`@`) ni caractère d'espace/contrôle ; ou `http://` uniquement pour `localhost`, `127.0.0.1` ou `[::1]` (avec port optionnel valide) |
| `ai_model` | `meta/llama-3.1-8b-instruct` | non vide, `<= 128` caractères, sans caractère de contrôle |
| `auto_update` | `true` | booléen (lu par le lanceur npm) |

Validation de `ai_endpoint` en détail :

- `https://` : hôte non vide, port optionnel valide (`1..65535`, au plus 5 chiffres), chemin et query autorisés, userinfo `@` interdit, IPv6 entre crochets accepté ;
- `http://` : autorisé uniquement si l'autorité est exactement `localhost`, `127.0.0.1` ou `[::1]` (avec port optionnel valide), sans userinfo ni suffixe trompeur (par exemple `127.0.0.1.exemple` est refusé) ;
- tout autre schéma ou format est refusé.

Le fichier `config.toml` ne contient jamais `NVIDIA_API_KEY`. La sauvegarde passe par un fichier temporaire puis remplacement (l'ancien fichier est retiré d'abord sous Windows).

Exemples :

```powershell
ro0t config
ro0t config --key default_profile
ro0t config --key default_profile --value standard
ro0t config --key default_timeout_ms --value 1500
ro0t config --key default_concurrency --value 32
ro0t config --key ai_enabled --value true
ro0t config --key ai_endpoint --value "http://127.0.0.1:8080/v1/chat/completions"
ro0t config --key auto_update --value false
ro0t settings
```

**Précédence :** les options CLI ou saisies TUI remplacent les valeurs de configuration pour le scan en cours. `auto_update` est lu par le lanceur npm au démarrage (et peut être neutralisé par `RO0T_NO_AUTO_UPDATE`).

### 6.8 `ro0t ai`

**Syntaxe :**

```text
ro0t ai --action <briefing|explain|status|config> [--target <TARGET>] [--yes]
```

| Option | Description |
|---|---|
| `--action` | Obligatoire : `briefing`, `explain`, `status` ou `config` |
| `--target` | Scan ID (UUID) ou numéro de port selon l'action |
| `--yes` | Confirme l'envoi des données à l'API sans prompt |

#### `--action status`

Affiche :

```text
Intégration IA NVIDIA :
  Activée        : <oui|non>
  Endpoint       : <ai_endpoint>
  Modèle         : <ai_model>
  NVIDIA_API_KEY : <définie (masquée)|non définie>
```

Aucun appel réseau, aucune clé révélée.

#### `--action config`

Affiche les instructions de configuration sécurisée :

```text
Configuration sécurisée de NVIDIA AI :
  1. Définissez la clé dans votre environnement :
     PowerShell : $env:NVIDIA_API_KEY = "nvapi-..."
     sh/bash    : export NVIDIA_API_KEY="nvapi-..."
  2. Activez et ajustez l'intégration via ro0t config :
     ro0t config --key ai_enabled --value true
     ro0t config --key ai_model --value <modèle actuel>
     ro0t config --key ai_endpoint --value <endpoint actuel>
```

(L'aide CLI indique « non implémenté » pour cette action ; c'est un libellé d'aide obsolète, l'action affiche bien les instructions ci-dessus.)

#### `--action explain --target <PORT>`

Si `--target` est un entier entre `1` et `65535`, la commande affiche une explication locale hors ligne et s'arrête, **sans vérifier** `ai_enabled` ni `NVIDIA_API_KEY`. Ports du dictionnaire local :

| Port | Explication locale |
|---|---|
| 21 | FTP (non chiffré) |
| 22 | SSH |
| 23 | Telnet |
| 25 | SMTP |
| 53 | DNS |
| 80 | HTTP |
| 110 | POP3 |
| 135 | MSRPC |
| 139 | NetBIOS |
| 143 | IMAP |
| 443 | HTTPS |
| 445 | SMB |
| 3000 | Application web de développement (Node, Grafana...) |
| 3306 | MySQL/MariaDB |
| 3389 | RDP |
| 5000 | API/développement (Flask, ASP.NET...) |
| 5432 | PostgreSQL |
| 5900 | VNC |
| 6379 | Redis |
| 8000 | HTTP/API de développement |
| 8080 | HTTP alternatif / proxy |
| 8443 | HTTPS alternatif |
| 9000 | Application (PHP-FPM, SonarQube, MinIO...) |

Tout autre port : `Port <N> : Port non répertorié dans le dictionnaire local de Ro0t_CLI`.

```powershell
ro0t ai --action explain --target 22
ro0t ai --action explain --target 6379
```

#### `--action explain --target <SCAN_UUID>` et `--action briefing --target <SCAN_UUID>`

Conditions préalables pour un appel réseau :

- `--target` obligatoire : pour `briefing`, absence → `--target <SCAN_UUID> requis pour briefing` ; pour `explain`, absence → `--target <SCAN_UUID ou PORT> requis pour explain` ;
- pour `briefing`, l'UUID doit être valide (`--target doit être un Scan ID (UUID) valide`) ; pour `explain`, une valeur qui n'est ni un port ni un UUID produit `--target doit être un numéro de port (1-65535) ou un Scan ID (UUID)` ;
- le scan doit exister dans la base (sinon `scan <uuid> not found ...`) ;
- `ai_enabled = true` : sinon `l'intégration IA est désactivée ; activez-la avec : ro0t config --key ai_enabled --value true` ;
- `NVIDIA_API_KEY` non vide : sinon `variable d'environnement NVIDIA_API_KEY absente` ;
- clé sans caractère de contrôle, guillemet ni antislash : sinon `NVIDIA_API_KEY contient des caractères non autorisés`.

Ensuite :

1. le prompt est construit à partir du scan (identifiant, cible, état, durée, ports sélectionnés, comptage des états, détail `port:État (ms)`). Le message système demande à l'assistant de rester défensif et de ne jamais confirmer une CVE absente des données fournies ; le prompt demande une réponse concise en français ;
2. la commande affiche l'endpoint, le modèle et **tout le prompt** avant envoi :

   ```text
   Données qui seront transmises à <endpoint> (modèle <model>) :
   ---
   <prompt>
   ---
   ```

3. sans `--yes`, elle demande `Confirmer ? [o/N]` (réponses `o`, `oui`, `y`, `yes` ; sinon `opération annulée avant son lancement`) ;
4. elle écrit un fichier JSON temporaire de requête (`ro0t-ai-<uuid>.json` dans le répertoire temporaire), puis exécute :

   ```text
   curl --silent --show-error --max-time 30 --config - \
        --header "Content-Type: application/json" \
        --data-binary @<fichier-temporaire> \
        --write-out "\n%{http_code}" <endpoint>
   ```

   L'en-tête `Authorization: Bearer <clé>` est fourni via stdin (`--config -`), afin que la clé n'apparaisse pas dans la ligne de commande du processus ;
5. le fichier temporaire est supprimé ;
6. elle lit la réponse JSON et affiche `choices[0].message.content`.

Erreurs possibles : `l'appel IA nécessite curl, introuvable dans PATH`, `impossible de joindre l'API NVIDIA: <stderr>`, `l'API NVIDIA a répondu avec le code HTTP <code>`, `réponse JSON invalide de l'API NVIDIA`, `réponse NVIDIA sans contenu exploitable`.

Le payload envoyé contient le modèle configuré, le message système et le prompt, `temperature: 0.2` et `max_tokens: 512`. Aucune donnée du prompt ni réponse n'est écrite dans SQLite ou les rapports.

Exemples :

```powershell
$env:NVIDIA_API_KEY = "nvapi-..."
ro0t config --key ai_enabled --value true
ro0t ai --action explain --target 11111111-1111-1111-1111-111111111111
ro0t ai --action briefing --target 11111111-1111-1111-1111-111111111111 --yes
```

Sans clé API, le client et les erreurs de validation sont testés, mais l'appel HTTP réel vers NVIDIA n'a pas été vérifié dans ce dépôt.

### 6.9 `ro0t dashboard`

**Syntaxe :** `ro0t dashboard [--port <PORT>] [--no-open]`

Démarre la **Ro0t Security Console v1.0** sous forme de service détaché (`ro0t __serve --port <PORT>`), persistant après la fermeture du terminal et du navigateur.

| Option | Défaut | Rôle |
|---|---|---|
| `--port <PORT>` | `3000` | Port d'écoute sur `127.0.0.1` ; `0` = port éphémère ; si occupé, le service essaie les ports suivants (jusqu'à +10) |
| `--no-open` | non | N'ouvre pas le navigateur |

Comportement au démarrage :

1. si une instance saine existe déjà : elle est réutilisée (`Service  : déjà actif, instance existante réutilisée`), même URL et même jeton, navigateur rouvert sauf `--no-open` ;
2. sinon, un fichier d'exécution périmé est remplacé et le service est lancé en arrière-plan (sans fenêtre sous Windows) ;
3. un jeton de session (64 caractères hexadécimaux) est généré par lancement ;
4. le service écrit `console-runtime.json` à côté de la base (`0600` sous Unix) puis l'écoute sur `127.0.0.1:<port>` ;
5. la commande attend le fichier (jusqu'à 12 s), affiche la bannière `Ro0t Security Console` (`Service`, `URL`, éventuellement `Note : port <demandé> occupé, bascule sur <port>`, `Écoute`, `Tray`, `Arrêt`, `Sécurité`, `Note : fermer le navigateur n'arrête ni le service ni les scans actifs.`) puis `Le service continue en arrière-plan; ce terminal peut être fermé.` ;
6. ouvre le navigateur sur `http://127.0.0.1:<port>/#ro0t_token=<jeton>` (sauf `--no-open`).

Sous Windows, une icône tray apparaît : clic gauche pour rouvrir le tableau de bord, clic droit pour l'état, les scans actifs, `Ouvrir` et `Quitter Ro0t` (confirmation listant les scans actifs). Sous Linux/macOS, le service fonctionne sans icône native (avertissement explicite). Arrêt : tray → « Quitter Ro0t », bouton « Quitter Ro0t » dans l'interface, ou `ro0t stop [--force]`. La console accepte le LAN privé uniquement avec `allow_lan=true` + `confirm_authorized=true` ; les cibles publiques restent refusées. Détails : [CONSOLE.md](CONSOLE.md). Erreurs : `impossible de démarrer le service local Ro0t`, `impossible d'écouter sur 127.0.0.1:<port>: ...`, `aucun port disponible sur 127.0.0.1 à partir de <port>: ...`.

### 6.10 `ro0t stop`

**Syntaxe :** `ro0t stop [--force]`

Arrête proprement la console locale en cours d'exécution :

1. lit `console-runtime.json` (ou le chemin `RO0T_CONSOLE_RUNTIME_PATH`) ;
2. vérifie que l'instance répond toujours (`GET /api/v1/health` + `instance_id`) ;
3. envoie `POST /api/v1/system/shutdown` avec le jeton de session ;
4. attend jusqu'à 8 secondes la disparition effective du serveur, puis supprime le fichier d'exécution.

Sans `--force`, l'arrêt est refusé si des tâches sont actives : `<n> tâche(s) active(s) sur la console locale (port <port>); utilisez \`ro0t stop --force\` pour les interrompre`. Avec `--force`, les tâches actives sont annulées puis la console s'arrête (`Console Ro0t arrêtée (port <port>).` et `<n> tâche(s) active(s) interrompue(s).`). Sans console active : `Aucune console Ro0t à arrêter: aucune console locale en cours d'exécution` ou `Aucune console Ro0t à arrêter: aucune console active sur le port <port>`. Jeton refusé : `jeton d'instance refusé par la console locale`.

### 6.11 `ro0t autostart`

**Syntaxe :** `ro0t autostart [status|enable|disable]` (défaut : `status`)

Active ou désactive le lancement automatique du service local (`<exe> __serve`) à l'ouverture de session. Désactivé par défaut, sans élévation de privilèges :

| Plateforme | Mécanisme |
|---|---|
| Windows | Valeur `Ro0tSecurityConsole` dans `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |
| Linux | Fichier `$XDG_CONFIG_HOME/autostart/ro0t-console.desktop` (ou `~/.config/autostart/...`) |
| macOS | `~/Library/LaunchAgents/com.ro0t.console.plist` (LaunchAgent `RunAtLoad`) |
| Autres | Non supporté (`supported=false`) |

Le même état est exposé par `GET /api/v1/service/autostart` et modifiable dans **Paramètres** (`PUT /api/v1/service/autostart`).

### 6.12 `ro0t tui`

**Syntaxe :** `ro0t tui` (aucune option)

Exige un terminal interactif ; sinon erreur `l'interface TUI nécessite un terminal interactif`. L'interface est un menu texte ligne par ligne, réaffiché après chaque action :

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

Le statut IA affiché est `prête` (activée + clé présente), `clé présente, désactivée` (clé présente mais `ai_enabled=false`) ou `non configurée`.

Saisies et comportement :

| Choix | Déroulement |
|---|---|
| `1` | Affiche les interfaces locales (passif), comme `ro0t discover` |
| `2` | Demande `Cible loopback [127.0.0.1] : ` (Entrée = `127.0.0.1` ; IP invalide → `adresse IP invalide`), puis `Ports (vide = profil par défaut) : ` (Entrée = profil/timeout/concurrence de la config ; sinon ports personnalisés). Affiche le plan, demande `Confirmer ce plan local? [o/N]`, exécute le scan TCP et le persiste |
| `3` | Demande la cible loopback, puis `Ports UDP (ex. 53,123) : ` (obligatoire), utilise le timeout/concurrence de la config, affiche le plan et demande confirmation, exécute le scan UDP (non persisté) |
| `4` | Demande la cible loopback, vérifie la loopback, demande `Confirmer ? [o/N]`, exécute `assess` |
| `5` | Affiche les 10 derniers scans (`history`) |
| `6` | Demande `Scan ID (UUID) : ` (`Scan ID invalide` sinon), affiche `results` puis une ligne vide puis `analyze` |
| `7` | Demande l'UUID, `Format [text/json/html] (text) : ` (vide/`text`/`txt`/`json`/`html` ; sinon `format invalide : <valeur>`), `Chemin du fichier de sortie : ` (obligatoire). Exporte sans écraser |
| `8` | Affiche `settings` |
| `9` | Affiche `doctor` |
| `10` | Affiche le statut IA (comme `ai --action status`) |
| `0` (ou `q`, `quit`, `exit`, EOF) | Quitte |

Un choix invalide affiche `Choix invalide. Entrez un nombre entre 0 et 10.`. Une erreur dans une action affiche `Erreur : <message>` puis réaffiche le menu (la session n'est pas quittée). Une ligne vide est affichée après chaque action.

La TUI ne couvre pas `discover --kind hosts/udp`, `scan --kind services/os/vulnerabilities/complete/hosts`, `history --compare`, `ai briefing/explain`, `ro0t update`, `ro0t dashboard` ni `ro0t stop` : utilisez la CLI pour ces commandes. La TUI exige un terminal interactif ; elle n'est pas scriptable.

### 6.13 `ro0t update`

**Syntaxe :** `ro0t update` (aucune option)

Commande **informative** : elle n'installe, ne télécharge et ne modifie rien. Elle exécute :

```text
curl --silent --show-error --location --max-time 10 --write-out "\n%{http_code}" \
     https://registry.npmjs.org/ro0t-cli/latest
```

L'URL est fixe (elle n'utilise pas `RO0T_REGISTRY_URL`, réservée au lanceur npm et à l'installeur). Erreurs possibles :

- `curl` absent : `la vérification nécessite curl, introuvable dans PATH` ;
- échec curl : `impossible de joindre le registre npm via curl: <stderr>` ;
- HTTP 404 : `ro0t-cli n'est pas encore publié sur npm` ;
- autre code HTTP : `le registre npm a répondu avec le code HTTP <code>` ;
- JSON invalide ou version absente : message explicite.

Comparaison de la version courante du binaire avec la version `latest` :

- égales : `ro0t <courante> est à jour.` ;
- locale plus récente : `ro0t <courante> est plus récent que la dernière version npm publiée (<latest>).` ;
- version npm strictement plus récente (ou non analysable) :

  ```text
  Version npm disponible : <latest> (version actuelle : <courante>).
  Mettez à jour avec : npm update -g ro0t-cli
  Le lanceur npm installe automatiquement les nouvelles versions au prochain démarrage.
  ```

Pour appliquer la mise à jour : relancer `ro0t` (auto-update à partir de `0.1.6`) ou exécuter `npm update -g ro0t-cli` (resynchronise tout le paquet npm). Une installation `0.1.5` ou antérieure doit passer une fois par `npm update -g ro0t-cli`.

---

## 7. Parcours guidés complets

### 7.1 Audit local simple et rapport

Objectif : connaître les ports ouverts sur `127.0.0.1` et conserver un rapport.

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile standard
# répondre o
ro0t history
ro0t analyze --scan <SCAN_ID>
ro0t reports --scan <SCAN_ID> --format html --output rapports/poste.html
```

Variante non interactive :

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile standard --yes
```

À lire dans la sortie : `Open` = service en écoute ; `Closed` = refus explicite ; `TimedOut` = pas de réponse dans le délai (augmenter `--timeout-ms` pour tester). Les lignes `[i/N]` indiquent la progression et la durée par port.

### 7.2 Connaître les services derrière les ports ouverts

```powershell
ro0t scan --target 127.0.0.1 --kind services --ports "22,80,3000,3306,5432,6379,8080" --yes
```

Exemple de ligne de résultat : `127.0.0.1:80 — HTTP (nginx 1.24.0) (confiance 85%)`. La détection s'appuie sur la bannière ou une requête HTTP HEAD minimale ; un service silencieux ou non répertorié apparaît `non identifié` avec une confiance faible ou nulle. Les bannières sont assainies avant affichage.

### 7.3 Vue consolidée (`complete`) vs `assess`

- `scan --kind complete --profile quick --yes` : scan TCP persisté + services + OS locale + constats, pratique pour un rapport complet.
- `assess --target 127.0.0.1 --yes` : évaluation défensive sur une liste fixe de 14 ports, sans persistance, avec services/OS/constats.

```powershell
ro0t scan --target 127.0.0.1 --kind complete --profile standard --yes
ro0t assess --target 127.0.0.1 --yes
```

Les constats défensifs sont des indices (par exemple « Telnet en clair observé ») et non des preuves d'exploitabilité. Aucune base CVE n'est consultée.

### 7.4 Comparer deux états

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile quick --yes
# démarrer ou arrêter un service local
ro0t scan --target 127.0.0.1 --kind ports --profile quick --yes
ro0t history --last 5
ro0t history --compare <ANCIEN_UUID> <RECENT_UUID>
```

La comparaison exige la même cible et affiche chaque port de l'union des sélections avec `ancien -> récent`. Elle ne suppose jamais qu'un port non observé est fermé (`Non observé` ou `Non sélectionné`).

### 7.5 UDP local

```powershell
ro0t discover --kind udp --target 127.0.0.1 --ports "53,123" --yes
ro0t scan --target 127.0.0.1 --kind udp --ports "53,123,161" --timeout-ms 1000 --yes
```

Un `TimedOut` UDP est fréquent sans service ; il ne permet pas de conclure fermé. Un `Closed` reçu (ICMP unreachable) indique qu'aucun service n'écoute. Aucun résultat UDP n'est persisté.

### 7.6 Synthèse IA d'un scan

```powershell
$env:NVIDIA_API_KEY = "nvapi-..."
ro0t config --key ai_enabled --value true
ro0t ai --action status
ro0t ai --action briefing --target <SCAN_ID>
# relire le prompt, répondre o
```

Pour un endpoint compatible OpenAI local en HTTP, limité au loopback strict :

```powershell
ro0t config --key ai_endpoint --value "http://127.0.0.1:8080/v1/chat/completions"
ro0t config --key ai_model --value "mon-modele"
```

La clé n'est jamais enregistrée. L'option `--yes` évite le prompt de confirmation mais le prompt envoyé reste imprimé avant l'appel.

### 7.7 Automation sans interaction

```powershell
ro0t scan --target 127.0.0.1 --kind ports --profile standard --timeout-ms 500 --concurrency 32 --yes
ro0t scan --target 127.0.0.1 --kind vulnerabilities --yes
ro0t assess --target 127.0.0.1 --yes
```

Sans `--yes`, les commandes actives échouent si l'entrée n'est pas un terminal. La confirmation n'est jamais contournable pour autant : `--yes` reste soumis aux contrôles de loopback et de bornes.

### 7.8 Exploration au menu

```powershell
ro0t tui
```

Utilisez `[2]` pour un scan TCP (persisté), `[5]` pour l'historique, `[6]` et `[7]` pour analyser/exporter, `[9]` pour le diagnostic.

---

## 8. Fichiers, configuration et variables d'environnement

### 8.1 Chemins par défaut

| Système | Répertoire de données | `config.toml` | Base SQLite |
|---|---|---|---|
| Windows | `%LOCALAPPDATA%` (repli `%APPDATA%`, puis répertoire courant) | `<données>\Ro0t_CLI\config.toml` | `<données>\Ro0t_CLI\roothacker.db` |
| Linux | `$XDG_DATA_HOME` s'il est absolu (repli `~/.local/share`, puis répertoire courant) | `<données>/Ro0t_CLI/config.toml` | `<données>/Ro0t_CLI/roothacker.db` |
| macOS (build local) | `~/Library/Application Support` (repli répertoire courant) | `<données>/Ro0t_CLI/config.toml` | `<données>/Ro0t_CLI/roothacker.db` |

- `RO0T_CLI_CONFIG_PATH` remplace le chemin du fichier de configuration (lu par la CLI Rust et par le lanceur npm pour `auto_update`).
- `RO0T_CLI_DB_PATH` remplace le chemin de la base SQLite.
- `RO0T_CONSOLE_RUNTIME_PATH` remplace le chemin de `console-runtime.json` (fichier d'exécution de la console locale, créé à côté de la base par défaut).
- Si `config.toml` est absent, les valeurs par défaut s'appliquent ; le fichier est créé lors du premier `config --key ... --value ...`.
- Lorsque la console locale tourne, SQLite passe en schéma v3 (`scan_results`, `scan_profiles`, `target_groups`, `conversations`, `messages`, `ai_providers`, en plus des tables v1/v2) ; la CLI et la console partagent la même base et les mêmes scans. Le répertoire de données contient aussi `console-runtime.json`, `audit.jsonl`, le coffre IA chiffré `ai-secret.bin`/`ai-vault.key` et les scripts NSE personnalisés. Aucune clé API n'est écrite dans `config.toml` ni en base.

### 8.2 Format `config.toml`

Fichier généré (les commentaires peuvent varier selon la version) :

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

Correspondance entre clés CLI et fichiers :

| Clé CLI (`config`, `settings`) | Emplacement dans `config.toml` |
|---|---|
| `auto_update` | racine `auto_update` (le lanceur accepte aussi `[scan]` et `[update]`) |
| `default_profile` | `[scan] default_profile` (ou racine) |
| `default_timeout_ms` | `[scan] default_timeout_ms` (ou racine) |
| `default_concurrency` | `[scan] default_concurrency` (ou racine) |
| `ai_enabled` | `[ai] enabled` |
| `ai_endpoint` | `[ai] endpoint` |
| `ai_model` | `[ai] model` |

Le parseur de la CLI accepte les sections `[scan]` et `[ai]` ainsi que les clés préfixées à la racine (`ai_enabled`, `default_profile`, ...). Préférez toujours `ro0t config` pour éviter les erreurs de syntaxe et bénéficier de la validation. Les commentaires, les booléens (`true`/`false`, `1`/`0`, `oui`/`non`, `yes`/`no`) et les chaînes entre guillemets ou non sont pris en charge.

Second exemple de valeurs : `[ai] enabled = true`, `endpoint = "http://localhost:11434/v1/chat/completions"`, `model = "mon-modele"`.

### 8.3 Variables d'environnement

| Variable | Portée | Rôle |
|---|---|---|
| `RO0T_CLI_CONFIG_PATH` | CLI + lanceur npm | Chemin explicite de `config.toml` |
| `RO0T_CLI_DB_PATH` | CLI | Chemin explicite de la base SQLite |
| `RO0T_CONSOLE_RUNTIME_PATH` | CLI (`dashboard`/`stop`) | Chemin explicite du fichier d'exécution `console-runtime.json` |
| `NVIDIA_API_KEY` | CLI (`ai`) | Clé API transmise à `curl` via stdin ; jamais persistée ni affichée en clair |
| `RO0T_NO_AUTO_UPDATE` | lanceur npm | Désactive l'auto-update si valeur ≠ vide/`0`/`false`/`no`/`off`/`non` |
| `RO0T_DEBUG_UPDATE` | lanceur npm | Journalise les échecs de vérification d'auto-update (même logique booléenne) |
| `RO0T_UPDATE_TIMEOUT_MS` | lanceur npm | Nombre positif (entier ou décimal) : timeout de vérification, défaut `2500` ms |
| `RO0T_REGISTRY_URL` | lanceur npm (auto-update) | Base du registre npm, défaut `https://registry.npmjs.org` ; `ro0t update` ne l'utilise pas |
| `RO0T_RELEASES_URL` | installeur npm + lanceur npm | Base des releases GitHub ; le manifeste et les SHA-256 restent vérifiés |
| `RUST_LOG` | binaire Rust | Filtre `tracing` (défaut `info`) |
| `RO0T_TEST_BINARY`, `RO0T_TEST_PLATFORM`, `RO0T_TEST_ARCH` | tests npm natifs | Chemin du binaire, plateforme et architecture simulés pour les tests |

Exemples :

```powershell
$env:RO0T_CLI_CONFIG_PATH = "C:\temp\ro0t-config.toml"
$env:RO0T_CLI_DB_PATH = "C:\temp\ro0t-test.db"
$env:RO0T_DEBUG_UPDATE = "1"
$env:RO0T_UPDATE_TIMEOUT_MS = "5000"
ro0t doctor
```

```sh
RO0T_CLI_DB_PATH="$PWD/test.db" RO0T_NO_AUTO_UPDATE=1 ro0t history
```

Pour la mise à jour automatique, les détails d'intégrité et les messages sont dans la [section 2.2](#22-mise-à-jour-automatique-au-lancement) et dans [DISTRIBUTION.md](DISTRIBUTION.md).

---

## 9. Dépannage détaillé

| Message / symptôme | Cause | Solution |
|---|---|---|
| `ro0t : commande introuvable` / non reconnu | Préfixe npm global absent du PATH ou terminal non rouvert | Nouveau terminal ; vérifier `npm config get prefix`, `where.exe ro0t` / `command -v ro0t` |
| `The ro0t binary is missing at <chemin>` | Postinstall non exécuté ou binaire supprimé | `npm rebuild -g ro0t-cli` ou `npm install -g ro0t-cli` |
| `The ro0t binary is not executable at <chemin>` | Permissions exécutables perdues | `npm rebuild -g ro0t-cli` |
| `Unsupported platform or architecture` | macOS ou architecture non publiée | Utiliser Windows/Linux x64 ou arm64 |
| `refusing to download an unverified binary` | `release-manifest.json` absent du paquet (ex. `0.1.3`) | Installer `0.1.6` ou plus récent depuis npm |
| Installation refusée par `allow-scripts` / script ignoré | Politique npm bloquant `postinstall` | Autoriser le script de `ro0t-cli` selon votre politique npm puis réinstaller |
| `ro0t: mise à jour automatique vers X impossible (...). Version Y conservée.` | Échec réseau/intégrité/permissions pendant l'auto-update | La version Y reste utilisable ; vérifier réseau/antivirus/verrou, réessayer ou `npm update -g ro0t-cli` |
| Pas de mise à jour automatique alors qu'une nouvelle version existe | Auto-update désactivé ou silencieux hors ligne | Vérifier `RO0T_NO_AUTO_UPDATE` et `ro0t config --key auto_update` ; relancer avec `RO0T_DEBUG_UPDATE=1` |
| Installation `0.1.5` qui ne s'auto-met pas à jour | Mécanisme absent avant `0.1.6` | Une fois : `npm update -g ro0t-cli` |
| `confirmation requise; relancez uniquement le scan localhost avec --yes` | STDIN non interactif sans `--yes` | Ajouter `--yes` ou exécuter dans un terminal |
| `confirmation requise; relancez avec --yes` | `scan --kind os` sans `--yes` et sans terminal | Ajouter `--yes` |
| `assess nécessite --yes pour confirmer l'évaluation défensive` | `assess` CLI sans `--yes` | Ajouter `--yes` |
| `scan annulé avant son lancement` / `opération annulée avant son lancement` | Réponse autre que `o`/`oui`/`y`/`yes` | Relancer et confirmer |
| `active TCP scans are restricted to loopback addresses (127.0.0.0/8 or ::1)` (ou équivalent par moteur) | Cible hors loopback | Utiliser une adresse loopback (`127.x.x.x` ou `::1`) |
| `la détection de services est limitée au loopback ...` / `l'empreinte OS locale est limitée au loopback ...` / `l'évaluation défensive est limitée au loopback ...` / `l'audit complet est limité au loopback ...` / `assess est limité aux adresses loopback ...` | Cible non loopback | Cibler `127.0.0.1`, un autre `127.x`, ou `::1` |
| Nom de machine ou CIDR refusé | `--target` attend une IP littérale | Résoudre vous-même le nom et fournir `127.0.0.1` / `::1` ; aucune plage CIDR acceptée |
| `la sélection de ports est vide` / `port invalide` / `le port 0 n'est pas valide` / `la sélection dépasse la limite de 1024 ports` | Syntaxe ou borne de ports | Corriger `--ports` ; TCP max 1024, UDP max 64 |
| `--profile custom nécessite --ports` | Profil `custom` sans ports | Fournir `--ports "22,80"` |
| `--ports requis pour --kind udp` | Scan UDP sans ports | Fournir `--ports` |
| `discover --kind udp nécessite --target` | `discover --kind udp` sans cible | Ajouter `--target 127.0.0.1` ou `::1` |
| `--last doit être compris entre 1 et 1000` | Valeur hors bornes | Utiliser `1..1000` |
| `scan <uuid> not found in <chemin>` | UUID absent de la base locale | `ro0t history` pour un UUID valide ; vérifier `RO0T_CLI_DB_PATH` |
| `les deux scans doivent cibler la même adresse loopback` | Comparaison de cibles différentes | Comparer deux scans de la même cible |
| Rapport impossible / fichier déjà présent | `reports` refuse d'écraser | Choisir un nouveau chemin ou supprimer l'ancien fichier manuellement |
| `ro0t update` : `la vérification nécessite curl, introuvable dans PATH` ou `impossible de joindre le registre npm via curl` | `curl` absent ou réseau bloqué | Installer/ajouter `curl` au PATH ; vérifier le réseau (l'auto-update npm n'utilise pas `curl`) |
| `l'intégration IA est désactivée ...` | `ai_enabled = false` | `ro0t config --key ai_enabled --value true` |
| `variable d'environnement NVIDIA_API_KEY absente` | Clé non définie dans le terminal courant | `export NVIDIA_API_KEY=...` / `$env:NVIDIA_API_KEY = "..."` |
| `NVIDIA_API_KEY contient des caractères non autorisés` | Clé avec guillemets, antislash ou caractère de contrôle | Recopier la clé sans ces caractères |
| `l'appel IA nécessite curl, introuvable dans PATH` | `curl` absent | Installer/ajouter `curl` au PATH |
| `l'API NVIDIA a répondu avec le code HTTP <code>` | Clé invalide, modèle/endpoint incorrect, quota | Vérifier la clé, `ai_model`, `ai_endpoint` |
| `impossible de joindre l'API NVIDIA: ...` | Réseau/proxy/DNS/endpoint injoignable | Vérifier la connectivité et l'endpoint |
| `réponse JSON invalide de l'API NVIDIA` / `réponse NVIDIA sans contenu exploitable` | Endpoint non compatible OpenAI ou réponse vide | Vérifier que l'endpoint renvoie `choices[0].message.content` |
| Clé refusée à la configuration d'`ai_endpoint` | URL non conforme | Utiliser `https://...` ou `http://localhost` / `http://127.0.0.1` / `http://[::1]` avec port valide, sans userinfo |
| `clé de configuration inconnue` | Nom de clé erroné | Utiliser une des 7 clés listées par `ro0t config` |
| `l'interface TUI nécessite un terminal interactif` | `ro0t tui` lancé sans TTY | Lancer dans un terminal réel |
| `Choix invalide. Entrez un nombre entre 0 et 10.` | Entrée TUI hors `0..10` | Saisir un numéro valide (`q`/`quit`/`exit` pour quitter) |
| `adresse IP invalide` dans la TUI | Cible saisie non IP | Saisir `127.0.0.1` ou `::1` |
| `format invalide : ...` dans la TUI | Format hors `text`/`txt`/`json`/`html` | Choisir un format listé |
| Ports `TimedOut` en nombre | Délai trop court ou service silencieux | Augmenter `--timeout-ms` (max 30000) ; vérifier qu'un service écoute |
| `une console Ro0t est déjà en cours d'exécution sur 127.0.0.1:<port>` | Une seule instance console à la fois | Utiliser l'interface existante ou `ro0t stop` avant de relancer `ro0t dashboard` |
| `Aucune console Ro0t à arrêter: ...` | Aucune console active ou fichier d'exécution périmé | Vérifier que `ro0t dashboard` tourne et le chemin `RO0T_CONSOLE_RUNTIME_PATH` |
| `ro0t stop` : `<n> tâche(s) active(s) ...` | Tâches actives sans `--force` | Annuler les tâches dans l'interface ou relancer avec `ro0t stop --force` |
| `impossible d'écouter sur 127.0.0.1:<port>` / `aucun port disponible...` | Port occupé et aucun port libre dans la plage +10 | Libérer un port ou préciser `--port` |
| Console affiche « interface non compilée » | Binaire compilé sans `web/console/dist` | `cd web/console && npm ci && npm run build` puis recompiler avec `RO0T_REQUIRE_CONSOLE=1` |
| API locale : `401` / `jeton de session manquant ou invalide` | Jeton absent, expiré (nouvelle instance) ou mauvais en-tête | Utiliser `X-Ro0t-Token` avec le jeton de l'URL `#ro0t_token=...` de l'instance courante |
| API locale : `403 invalid_host` / `invalid_origin` | Requête avec un `Host`/`Origin` non loopback | Appeler via `http://127.0.0.1:<port>` ou `http://localhost:<port>` |
| Console : `422 target_not_allowed` / `400 invalid_target` | Cible hors loopback ou adresse invalide | Utiliser `127.0.0.1`, un autre `127.x`, `::1` ou `localhost` |
| Console : `409 confirmation_expired` / `confirmation_invalid` | Plan expiré (10 min) ou déjà consommé | Relancer l'analyse pour obtenir un nouveau plan |
| Console : `409 active_jobs` à l'arrêt | Tâches actives | Annuler les tâches, ou « Interrompre et quitter » / `ro0t stop --force` |

---

## 10. Limites et bonnes pratiques

### 10.1 Limites fonctionnelles actuelles

- **Loopback seulement** pour toute sonde active ; aucune découverte active du réseau local, aucun scan d'hôte distant, aucune résolution DNS de cible, aucun CIDR.
- **Pas de paquets bruts** : uniquement TCP Connect et un datagramme UDP d'un octet ; pas de SYN/ACK/FIN/NULL/Xmas, pas de capture.
- **Détection de services** : signatures de base (SSH, HTTP, FTP, SMTP, POP3, IMAP, Redis) et bannière assainie tronquée à 128 caractères. Les protocoles personnalisés/TLS ne sont pas déchiffrés (une bannière TLS n'est généralement pas interprétable comme HTTP).
- **Empreinte OS** : uniquement la plateforme de compilation (`Windows`/`Linux`/`macOS`), pas de fingerprint réseau.
- **Évaluation défensive** : 8 constats heuristiques possibles, aucun CVE, aucune exploitation.
- **UDP** : un seul datagramme d'un octet par port, 64 ports max ; réponse ou refus ICMP seulement. `TimedOut` n'équivaut pas à fermé.
- **Persistance** : uniquement les scans TCP (`ports`, partie TCP de `complete`, TUI choix 2). Les services, l'OS, les constats, l'UDP, `assess`, `discover` et l'IA ne sont pas stockés.
- **Rapports** : uniquement les observations TCP persistées ; jamais d'écrasement de fichier.
- **TUI** : menu ligne par ligne (pas de plein écran), sous-ensemble des commandes, terminal interactif obligatoire.
- **IA** : optionnelle, nécessite `curl`, la clé dans l'environnement, `ai_enabled=true` et une confirmation explicite ; l'appel HTTP réel n'a pas été testé sans clé dans ce dépôt.
- **Distribution** : Windows/Linux x64 et arm64 ; macOS non distribué ; ARM64 compilé/empaqueté mais non testé sur ces architectures.
- **SQLite** : pas de commande de sauvegarde, restauration ou purge ; vous pouvez copier/supprimer manuellement le fichier `roothacker.db` (hors processus en cours). Une annulation de scan conserve les observations partielles. En schéma v3, les tâches, scans, profils, groupes et conversations sont conservés sans purge automatique ; suppression et archivage sont manuels via l'API ou l'interface.
- **Console locale (v1.0)** : écoute `127.0.0.1` uniquement, jeton par lancement, 2 tâches actives maximum, 7 types de tâches ; cibles loopback par défaut, LAN privé uniquement en opt-in explicite (`allow_lan=true` + `confirm_authorized=true`), public refusé, méthode `connect` seule ; IA optionnelle avec clé chiffrée côté backend et catalogue de modèles découvert dynamiquement ; 14 modules fonctionnels ; tray natif Windows uniquement (repli sans icône sous Linux/macOS) ; parité Nmap complète non revendiquée ; HTTP en IPv4 loopback uniquement (même si un scan peut cibler `::1`).

### 10.2 Bonnes pratiques

1. **Rester sur ses propres machines** : l'outil est conçu pour l'auto-évaluation loopback. Ne cherchez pas à contourner la portée ; elle est appliquée par le moteur.
2. **Lire le plan avant de confirmer** : cible, ports, timeout et concurrence sont affichés. `--yes` sert aux scripts, pas à éviter la réflexion.
3. **Commencer petit** : `quick` puis `standard`, ou une plage personnalisée pour un service précis.
4. **Interpréter `TimedOut` avec prudence** : ce n'est pas une preuve de fermeture, surtout en UDP.
5. **Utiliser une base/config de test** via `RO0T_CLI_DB_PATH` et `RO0T_CLI_CONFIG_PATH` pour les expérimentations ou les démonstrations, afin de ne pas mélanger vos scans réels.
6. **Ne pas mettre de secrets dans `config.toml`** : seule la variable d'environnement `NVIDIA_API_KEY` est lue par l'IA. Ne partagez pas de rapports ou prompts contenant des informations sensibles de votre machine.
7. **Vérifier les sorties avant de conclure** : la détection de services est heuristique et les constats défensifs ne sont pas des vulnérabilités confirmées.
8. **Mettre à jour avec `npm update -g ro0t-cli`** périodiquement si vous voulez aussi les nouveautés du lanceur/scripts ; l'auto-update ne remplace que le binaire.
9. **Pour rapporter un problème** : noter la version (`ro0t --version`), l'OS, la commande exacte, le message d'erreur et éventuellement `RO0T_DEBUG_UPDATE=1` pour les soucis de mise à jour.
10. **Console locale** : ne partagez pas l'URL contenant `#ro0t_token=...`, protégez `console-runtime.json` (il contient le jeton de session), protégez le coffre IA `ai-secret.bin`/`ai-vault.key`, n'activez le LAN que sur un réseau que vous êtes autorisé à tester, et arrêtez le service par le tray (« Quitter Ro0t ») ou `ro0t stop`.

---

## 11. Ro0t Security Console (v1.0)

`ro0t dashboard` démarre un service local détaché et ouvre une interface complète dans le navigateur, servie uniquement sur `127.0.0.1` par le binaire Ro0t (assets React/TypeScript embarqués). Fermer le navigateur ou le terminal n'arrête ni le service ni les scans. Le guide détaillé (sécurité, API, dépannage, développement) est dans [CONSOLE.md](CONSOLE.md) ; voici l'essentiel.

### 11.1 Navigation

| Section | Module | État v1.0 |
|---|---|---|
| Vue d'ensemble | Accueil | Fonctionnel (état du service, capacités, derniers scans, raccourcis) |
| Découverte & analyse | Découverte réseau | Fonctionnel (interfaces passives, découverte d'hôtes TCP, opt-in LAN explicite) |
| Découverte & analyse | Scanner réseau | Fonctionnel (plans multi-cibles bornés, CIDR/plages/exclusions, profils) |
| Découverte & analyse | Scanner de ports | Fonctionnel (TCP/UDP, plan en deux temps → tâche → résultat) |
| Découverte & analyse | Explorateur des hôtes, Explorateur des services | Fonctionnels (hôtes et services issus des scans persistés) |
| Découverte & analyse | Scripts NSE | Fonctionnel (3 scripts intégrés en lecture seule + scripts Lua personnalisés en bac à sable) |
| Découverte & analyse | Constructeur de scans personnalisés | Fonctionnel (profils, groupes de cibles, types de tâches, options) |
| Intelligence | Ro0t AI Hub | Fonctionnel (conversations locales, contexte de scan sur activation explicite, mode hors ligne) |
| Intelligence | Gestion des fournisseurs IA | Fonctionnel (endpoint, clé chiffrée backend masquée/testable/supprimable, catalogue dynamique, sélection auto ou manuelle) |
| Activité | Tâches | Fonctionnel (7 types, 2 actives max, progression WS, annulation) |
| Activité | Historique | Fonctionnel (filtres, détail, comparaison, archivage, étiquette, suppression) |
| Activité | Rapports | Fonctionnel (7 formats : JSON, texte, HTML, XML, style Nmap, grepable, CSV) |
| Système | Paramètres | Fonctionnel (réglages, autostart, état du service) |
| Système | Stockage local | Fonctionnel (chemins, tailles, base SQLite v3) |

Le pied de page et `/api/v1/capabilities` affichent l'état réel, y compris les limites (parité Nmap non complète, méthodes brutes non implémentées).

### 11.2 Parcours type

1. `ro0t dashboard` : le service démarre en arrière-plan, la bannière affiche l'URL et l'état du tray, le navigateur s'ouvre avec le jeton dans le fragment d'URL ; la console l'extrait et le conserve en `sessionStorage`.
2. **Scanner de ports** ou **Scanner réseau** : choisir cible(s), profil (`quick`, `standard`, `top100`, `full`, `service`, `discovery`, `custom` ou profil enregistré), ports, timeout et concurrence ; pour un LAN privé, cocher explicitement l'opt-in autorisé.
3. L'interface affiche le plan et demande confirmation (`confirmation_token` valable 10 min). Confirmer crée une tâche (2 tâches actives max, progression temps réel via WebSocket, annulation possible) ; la navigation dans l'interface n'interrompt pas les scans.
4. Le scan terminé apparaît dans **Historique** (filtres, comparaison, archivage, étiquette) et ses rapports sont consultables/téléchargeables dans **Rapports**.
5. **Scripts NSE** permet de lancer un script intégré ou personnalisé sur un port ; **Ro0t AI Hub** permet, après configuration du fournisseur et activation explicite du contexte, d'analyser des scans sélectionnés (l'IA ne lance aucun scan).
6. **Paramètres** modifie les réglages et l'autostart ; **Stockage local** affiche les chemins et tailles (base, configuration, runtime, audit, coffre IA).
7. **Quitter Ro0t** (tray, bouton de l'interface ou `ro0t stop`) : la confirmation liste les scans actifs ; sans `force`, l'arrêt est refusé tant qu'il reste des tâches actives ; avec `force`, elles sont annulées puis le service s'arrête proprement.

### 11.3 Sécurité et limites

- Écoute `127.0.0.1` uniquement ; `Host` et `Origin` contrôlés ; jeton de session par lancement (`X-Ro0t-Token`, `?token=` pour `/ws`) ; CSP stricte, en-têtes de sécurité, corps limité à 64 Kio ; aucune requête sortante sauf appels au fournisseur IA configuré.
- Plan à usage unique (10 min, 64 plans en attente max) ; loopback par défaut, LAN privé uniquement avec `allow_lan=true` + `confirm_authorized=true` (audit `authorized_lan_scan_queued`), public refusé ; méthode `connect` seule (`unsupported_method` sinon).
- Clé API stockée chiffrée côté backend (XChaCha20-Poly1305), jamais renvoyée à l'interface, masquée dans les erreurs ; conversations locales supprimables ; `/api/v1/ai/data` efface les conversations en conservant la clé.
- Arrêt protégé : `409 active_jobs` sans `force` ; avec `force`, annulation et grâce de 10 s ; fichier runtime supprimé à l'arrêt propre.
- Audit local `audit.jsonl` sans secret ; tâches inachevées marquées `interrupted` au redémarrage ; aucune purge automatique.
- Limites honnêtes : pas de SYN/paquets bruts/évasion/capture, pas de base CVE, découverte LAN non brute, sous-ensemble NSE réduit, parité Nmap non revendiquée, tray natif Windows uniquement, IA validée localement avec un fournisseur mock (aucun appel NVIDIA réel dans les tests), aucun test E2E navigateur automatisé.

---

*Fin du guide d'utilisation. Voir [README.md](../README.md) pour la synthèse, [CLI_REFERENCE.md](CLI_REFERENCE.md) pour la liste compacte des options et [CONSOLE.md](CONSOLE.md) pour la console locale.*

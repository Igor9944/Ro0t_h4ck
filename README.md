# Ro0t_CLI

**Scanner réseau et boîte à outils d'audit défensif en ligne de commande, écrit en Rust.**

Ro0t_CLI veut rendre le scan réseau accessible sans masquer les contraintes techniques : des commandes claires, des profils prêts à l'emploi, une confirmation avant chaque opération active, des résultats lisibles, un historique local et des rapports exportables.

> **État actuel (`0.1.6`)**
>
> - Le paquet npm `ro0t-cli` est publié sur npm (`https://www.npmjs.com/package/ro0t-cli`) ; la release GitHub `v0.1.6` contient quatre archives natives (`windows-x64`, `windows-arm64`, `linux-x64`, `linux-arm64`) et un manifeste SHA-256.
> - **Toutes les sondes actives sont limitées au loopback** (`127.0.0.0/8` et `::1`). Les noms DNS et les plages CIDR ne sont pas acceptés comme cible de scan actif.
> - macOS n'est pas distribué. La version `0.1.3` est inutilisable (manifeste absent) : utilisez `0.1.6` ou plus récent.
> - La mise à jour automatique du binaire au lancement existe **à partir de `0.1.6`**. Une installation `0.1.5` ou antérieure doit être mise à jour une dernière fois manuellement (`npm update -g ro0t-cli`).

Le guide pas à pas complet est dans **[docs/GUIDE_UTILISATION.md](docs/GUIDE_UTILISATION.md)**. La référence compacte des commandes et options est dans **[docs/CLI_REFERENCE.md](docs/CLI_REFERENCE.md)**.

---

## Sommaire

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

| Domaine | Disponible dans `0.1.6` | Limites |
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
| IA optionnelle | `ai --action status\|config\|explain\|briefing` | `NVIDIA_API_KEY` en variable d'environnement ; confirmation avant envoi ; nécessite `curl` pour les appels réseau |
| Interface interactive | `ro0t tui` | Menu texte ligne par ligne, accessible dans un terminal interactif |
| Distribution | npm `ro0t-cli`, quatre cibles natives, vérification SHA-256 | macOS non distribué ; mise à jour auto à partir de `0.1.6` |

**Ce qui n'est pas implémenté dans cette version :** découverte active du LAN / multi-hôtes, scans d'adresses distantes, paquets bruts (`SYN`, `ACK`, `FIN`, `NULL`, `Xmas`), capture de paquets, traceroute et cartographie réseau, base CVE et corrélation de versions, exploitation ou brute force. Ces éléments relèvent de la feuille de route et ne doivent pas être supposés disponibles.

**À qui s'adresse l'outil :** débutants qui veulent comprendre les ports et services de leur propre machine sans mémoriser une syntaxe complexe ; étudiants et laboratoires ; administrateurs qui veulent un historique local et des rapports reproductibles ; analystes qui souhaitent un point de départ défensif et scriptable sur loopback.

---

## 2. Installation et mise à jour

### Prérequis

- **Node.js 18 ou plus récent** et npm pour l'installation via npm.
- Aucun Rust, Cargo ou Docker n'est requis pour utiliser le paquet npm : le paquet télécharge le binaire Rust natif vérifié.
- Rust stable et Git uniquement si vous compilez depuis les sources.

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
# 1. Vérifier la version et l'environnement
ro0t --version
ro0t doctor

# 2. Afficher les interfaces locales (aucune sonde réseau)
ro0t discover

# 3. Vérifier la disponibilité du loopback (TCP 22/80/443)
ro0t discover --kind hosts --target 127.0.0.1

# 4. Lancer un scan TCP local avec confirmation interactive
ro0t scan --target 127.0.0.1 --kind ports --profile quick
# Répondre o (oui) à la question « Confirmer ce plan local? [o/N] »

# Même chose sans question, pour un script :
ro0t scan --target 127.0.0.1 --kind ports --profile quick --yes

# 5. Consulter l'historique et le dernier scan (remplacer l'UUID par le Scan ID affiché)
ro0t history
ro0t results --scan SCAN_UUID
ro0t analyze --scan SCAN_UUID

# 6. Exporter un rapport
ro0t reports --scan SCAN_UUID --format html --output rapport.html

# 7. Tester les services sur les ports ouverts observés
ro0t scan --target 127.0.0.1 --kind services --ports "80,443,8080" --yes

# 8. Évaluation défensive heuristico locale (--yes obligatoire)
ro0t assess --target 127.0.0.1 --yes
```

Sur Windows PowerShell, entourez systématiquement les listes de ports de guillemets (`--ports "22,80,8000-8010"`).

Le menu interactif est disponible avec `ro0t tui` dans un terminal.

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

---

## 5. Commandes CLI

Commandes disponibles : `doctor`, `discover`, `scan`, `analyze`, `assess`, `history`, `results`, `reports`, `config`, `ai`, `settings`, `tui`, `update`, `help`.

- `ro0t` sans sous-commande affiche l'aide et renvoie le code `0`.
- `ro0t --help`, `ro0t -h` : aide générale ; `ro0t <commande> --help` : aide détaillée de la commande.
- `ro0t --version`, `ro0t -V` : version (`ro0t 0.1.6`).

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

### 5.8 `ro0t tui`

Ouvre le menu interactif en texte dans un terminal. Exige un terminal interactif, sinon retourne `l'interface TUI nécessite un terminal interactif`. Voir [section 6](#6-interface-interactive-tui).

### 5.9 `ro0t update`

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

Le même répertoire de données contient `config.toml` et `roothacker.db` :

| Système | Répertoire de données | Chemin par défaut |
|---|---|---|
| Windows | `%LOCALAPPDATA%` (repli `%APPDATA%`, puis répertoire courant) | `%LOCALAPPDATA%\Ro0t_CLI\config.toml` et `...\roothacker.db` |
| Linux | `$XDG_DATA_HOME` s'il est absolu (repli `~/.local/share`, puis répertoire courant) | `$XDG_DATA_HOME/Ro0t_CLI/config.toml` et `.../roothacker.db` |
| macOS (binaire compilé localement) | `~/Library/Application Support` (repli répertoire courant) | `.../Ro0t_CLI/config.toml` et `.../roothacker.db` |

Surcharges : `RO0T_CLI_CONFIG_PATH` (fichier de configuration complet) et `RO0T_CLI_DB_PATH` (fichier SQLite complet). Si le fichier de configuration est absent, les valeurs par défaut s'appliquent ; il est créé (ou réécrit) lors du premier `ro0t config --key ... --value ...`, via un fichier temporaire puis renommage.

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

L'IA n'est **jamais** nécessaire au scan, à l'historique ou aux rapports. Elle sert uniquement à commenter un scan déjà enregistré.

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

---

## 9. Sécurité, portée et limites

- **Portée loopback imposée par le moteur** : TCP, UDP, bannières, vérification d'hôte et heuristiques ne ciblent que `127.0.0.0/8` et `::1`. Les noms DNS et CIDR sont refusés comme cibles actives.
- **Aucun privilège administrateur** n'est requis ni demandé automatiquement ; aucun paquet brut, aucune capture, aucune évasion, aucune exploitation, aucun brute force.
- **Confirmations** : cible, ports, timeout et concurrence sont affichés avant l'action ; `--yes` ne lève jamais une limite de portée.
- **Bornes** : 1 024 ports TCP, 64 ports UDP, timeout 1–30 000 ms, concurrence 1–64. L'historique est borné à 1 000 entrées par requête (`--last`).
- **Bannières assainies** : les séquences ANSI et caractères de contrôle sont retirés et la bannière est plafonnée à 128 caractères avant affichage/analyse.
- **Constats défensifs uniquement** : émis seulement pour des ports réellement observés ouverts ; pas de base CVE ; ce ne sont pas des preuves d'exploitabilité.
- **Secrets** : `NVIDIA_API_KEY` reste en variable d'environnement, est masquée dans les sorties et n'est jamais stockée dans `config.toml`, SQLite ou les rapports.
- **Rapports sans écrasement** : un fichier existant n'est jamais remplacé.
- **Intégrité de la distribution** : manifeste épinglé, SHA-256 avant extraction, archive à fichier unique, vérification `ro0t --version`, remplacement via fichier temporaire + sauvegarde Windows ; tarball npm vérifié par `sha512` pour l'auto-update. Hors ligne, la vérification échoue sans effet.
- **Données locales** : aucune télémétrie ; la base SQLite et la configuration restent sur la machine.

**Limites fonctionnelles assumées :**

- pas de scan d'hôte distant ni de découverte active LAN ;
- pas de résolution DNS ni de plage CIDR comme cible ;
- pas de SYN/ACK/FIN/NULL/Xmas, pas de capture de paquets ;
- pas de fingerprint OS réseau distant : seule l'heuristique de plateforme locale existe ;
- détection de services limitée à des signatures de base (SSH, HTTP, FTP, SMTP, POP3, IMAP, Redis) ;
- évaluation de vulnérabilités limitée à des heuristiques de ports ouverts, sans CVE ;
- UDP : un seul datagramme d'un octet, interprétation limitée ;
- historique/rapports : uniquement les scans TCP persistés ;
- macOS non distribué ; ARM64 compilé/empaqueté mais non testé sur ces architectures.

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

---

## 11. Architecture technique

Workspace Cargo (édition 2024, resolver 3) composé de l'application et de neuf crates :

```text
Ro0t_h4ck/
├── apps/ro0t/            # binaire ro0t : bootstrap, commandes, confirmations, rendu, IA, TUI
├── crates/
│   ├── r4-cli/           # définition Clap typée des commandes et options
│   ├── r4-common/        # configuration TOML locale (clés, validation, sauvegarde)
│   ├── r4-domain/        # modèles métier, profils/ports, états, événements, cibles
│   ├── r4-core/          # préparation/validation du plan, cycle de vie, persistance
│   ├── r4-platform/      # détection OS, capacités, inventaire des interfaces
│   ├── r4-network/       # TCP Connect, UDP, découverte d'hôte, bannières, OS local, heuristiques
│   ├── r4-tui/           # rendu du menu texte et analyse des choix (sans dépendance)
│   ├── r4-storage/       # SQLite rusqlite (schéma v1, migrations, sessions/ports)
│   └── r4-report/        # exports JSON, texte et HTML sans écrasement
├── npm/ro0t-cli/         # package npm : lanceur, installeur, auto-update, tests Node
├── docs/                 # guide, référence, sécurité, distribution, statut
├── .github/workflows/    # CI, release (4 cibles), publication npm OIDC
├── Cargo.toml
└── README.md
```

Dépendances Rust principales (aucune dépendance réseau HTTP côté Rust : `curl` est appelé pour `ro0t update` et l'IA) :

| Dépendance | Usage |
|---|---|
| `tokio` | Exécution asynchrone, sockets, signaux, canaux |
| `clap` (derive) | Analyse des arguments |
| `rusqlite` (bundled) | Stockage SQLite local |
| `network-interface` | Énumération des interfaces |
| `serde`, `serde_json` | Sérialisation, payload IA, JSON |
| `ipnet` | Modèles d'adresses/réseaux |
| `uuid` | Identifiants de scan |
| `thiserror`, `anyhow` | Erreurs typées et contexte CLI |
| `tracing`, `tracing-subscriber` | Journalisation |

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

Le noyau ne délègue à aucun scanner externe. Les événements de progression passent par des canaux bornés ; les résultats TCP sont enregistrés après exécution ou annulation. Le schéma SQLite v1 ne persiste que les sessions, ports sélectionnés et observations TCP (voir [docs/DATABASE.md](docs/DATABASE.md)).

Détails d'architecture : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

---

## 12. État du projet, plateformes et feuille de route

Version courante : **`0.1.6`**, publiée sur npm (`latest`) et sur GitHub Releases (`v0.1.6`), avec provenance SLSA via npm trusted publishing (OIDC).

### Plateformes

| Cible | État |
|---|---|
| Windows x64 | Distribué ; tests Rust/npm, E2E installateur/lanceur/auto-update et installation globale réelle vérifiés |
| Linux x64 | Distribué ; tests Rust/npm en CI, builds, tests natifs et E2E installateur/lanceur/auto-update vérifiés dans la release |
| Windows ARM64 | Compilé et empaqueté (archive + SHA-256) ; tests non exécutés sur cette architecture |
| Linux ARM64 | Compilé et empaqueté (archive + SHA-256) ; tests non exécutés sur cette architecture |
| macOS x64/arm64 | Non distribué, aucun build |

### Feuille de route (résumé)

**Fait et vérifié dans `0.1.6` :**

- workspace Rust, CLI Clap, `doctor`, inventaire d'interfaces, sous-réseaux ;
- TCP Connect loopback, UDP loopback, profils Quick/Standard/Custom, plages de ports ;
- détection de services par bannières assainies, empreinte OS locale, heuristiques défensives ;
- persistance SQLite, historique, analyse, comparaison, rapports JSON/HTML/TXT ;
- configuration TOML sans secrets, TUI par menu, client IA NVIDIA optionnel ;
- distribution npm multiplateforme vérifiée, auto-update au lancement à partir de `0.1.6`, CI et publication OIDC.

**Non implémenté / pistes futures :**

- découverte active du LAN et scans multi-hôtes/hors loopback ;
- méthodes par paquets bruts (SYN/ACK/FIN/NULL/Xmas), capture de paquets ;
- empreinte OS réseau distante et base de signatures étendue ;
- base CVE, corrélation de versions, contrôles enrichis ;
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

---

## 14. Développement, tests et distribution

### Compiler depuis les sources

Prérequis : Git et Rust stable (`rustup`).

```powershell
git clone https://github.com/Igor9944/Ro0t_h4ck.git
Set-Location .\Ro0t_h4ck
cargo build --release -p ro0t_cli --bin ro0t
.\target\release\ro0t.exe doctor
```

Sous Linux : `target/release/ro0t`.

### Vérifications locales

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
cargo run -p ro0t_cli --bin ro0t -- doctor
```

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

- `.github/workflows/ci.yml` : formatage, Clippy, tests Rust et npm, construction/validation des quatre archives sur Ubuntu et Windows.
- `.github/workflows/release.yml` (tag `v*`) : vérifie la cohérence des versions (`apps/ro0t/Cargo.toml`, `crates/r4-cli/Cargo.toml`, `npm/ro0t-cli/package.json`), teste, construit les quatre cibles, exécute les tests natifs installateur/lanceur/auto-update sur x64, puis crée une release GitHub **brouillon** avec archives et `release-manifest.json`.
- `.github/workflows/publish-npm.yml` : déclenchement manuel après publication de la release ; vérifie release/versions/archives puis publie via npm trusted publishing (OIDC) avec `release-manifest.json` injecté et attestation de provenance. Aucun token npm n'est stocké dans le dépôt.

Procédure complète : [docs/RELEASING.md](docs/RELEASING.md) et [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md).

### Documentation du dépôt

- [Guide d'utilisation détaillé](docs/GUIDE_UTILISATION.md)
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

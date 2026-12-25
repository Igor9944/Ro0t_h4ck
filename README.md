# Ro0t_CLI

### Le scan réseau et l'audit de sécurité rendus accessibles à tous, grâce à Rust.

> **Un outil de scanning indépendant, pensé pour simplifier les opérations de reconnaissance et d'analyse réseau sans obliger l'utilisateur à mémoriser des dizaines de commandes, d'options ou de scripts.**

**Ro0t_CLI** est un projet de scanner réseau en ligne de commande, développé principalement en **Rust**. Son objectif est de proposer une expérience simple pour les débutants, tout en conservant des options avancées pour les utilisateurs expérimentés.

L'idée est simple : au lieu de devoir connaître précisément la syntaxe d'un outil comme Nmap, ses options ou ses scripts, l'utilisateur choisit ce qu'il souhaite examiner — découverte du réseau, scan de ports, identification des services, détection du système ou évaluation de vulnérabilités — puis configure les paramètres utiles dans une interface guidée.

Ro0t_CLI doit transformer ces choix en un plan d'analyse compréhensible, afficher ce qui va être effectué, demander la validation de l'utilisateur et présenter les résultats dans un format clair.

**Le projet vise à développer son propre moteur réseau en Rust. Il ne s'agit pas d'un wrapper Nmap : l'application n'a pas vocation à appeler l'exécutable Nmap ni à exiger son installation.** Nmap constitue une référence fonctionnelle pour étudier les grandes familles de fonctionnalités et comparer les résultats en laboratoire, pas une dépendance d'exécution.

---

## Installation npm (distribution globale)

Le moteur reste en Rust. Le package npm ne fournit qu'un lanceur et un installeur qui téléchargent le binaire natif de la release, vérifié par SHA-256.

> Le package `ro0t-cli` est publié sur le registre npm (version actuelle : `0.1.6`). L'installation télécharge le binaire natif de la release GitHub correspondante, vérifié par SHA-256. Au lancement, le lanceur npm installe automatiquement le binaire vérifié d'une version plus récente si une nouvelle release est publiée (`ro0t --version` et `ro0t --help` restent hors ligne). La version `0.1.3`, publiée sans manifeste de release, ne peut pas installer de binaire : utilisez `0.1.6` ou plus récent.

### Windows — PowerShell, CMD ou Windows Terminal

```powershell
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
ro0t discover
where.exe ro0t
```

Désinstaller :

```powershell
npm uninstall -g ro0t-cli
```

Mettre à jour :

```powershell
ro0t update            # indique la dernière version npm disponible
npm update -g ro0t-cli # resynchronise aussi le paquet npm (lanceur + scripts)
```

Le lanceur npm vérifie le registre au démarrage et installe automatiquement le
binaire vérifié d'une version plus récente : lancer n'importe quelle commande
`ro0t` suffit donc après la publication d'une release (mécanisme actif à partir
de `0.1.6` ; pour une installation `0.1.5` ou antérieure, exécutez une dernière
fois `npm update -g ro0t-cli`). Pour désactiver cette
mise à jour automatique : `ro0t config --key auto_update --value false` ou
`RO0T_NO_AUTO_UPDATE=1` dans l'environnement. Détails :
[docs/INSTALLATION.md](docs/INSTALLATION.md#mise-à-jour-et-mise-à-jour-automatique).

Ouvrez un nouveau terminal après l'installation si nécessaire. Si `where.exe ro0t` ne trouve rien, vérifiez `npm config get prefix` ; ne modifiez pas le PATH manuellement si l'installation globale fonctionne déjà.

### Linux

```sh
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
ro0t discover
command -v ro0t
```

```sh
npm uninstall -g ro0t-cli
```

### macOS — pas encore distribué

macOS (x64 et arm64) n'est pas encore distribué : le workflow de build exclut délibérément les cibles macOS, et l'installeur npm refuse d'installer sur macOS avec un message explicite avant tout téléchargement. La commande `npm install -g ro0t-cli` sur macOS échoue donc avec une erreur claire plutôt que d'installer un binaire non vérifié. Cette limitation sera levée lorsque les builds macOS seront ajoutés et validés dans `.github/workflows/release.yml`.

Plateformes distribuées : `windows-x64`, `windows-arm64`, `linux-x64`, `linux-arm64` (4 cibles, pas de macOS).

Node.js 18+ et npm sont requis ; Rust, Cargo et Docker ne le sont pas. Le guide détaillé (Windows/Linux/macOS, erreurs, PATH, limites) est dans [docs/INSTALLATION.md](docs/INSTALLATION.md), et l'architecture de distribution dans [docs/DISTRIBUTION.md](docs/DISTRIBUTION.md).

---

## Sommaire

- [Installation npm](#installation-npm-distribution-globale)
- [1. Pourquoi Ro0t_CLI ?](#1-pourquoi-root_cli-)
- [2. La vision du projet](#2-la-vision-du-projet)
- [3. À qui s'adresse Ro0t_CLI ?](#3-à-qui-sadresse-root_cli-)
- [4. Ce que Ro0t_CLI cherche à simplifier](#4-ce-que-root_cli-cherche-à-simplifier)
- [5. Fonctionnalités prévues](#5-fonctionnalités-prévues)
- [6. Profils de scan : choisir une action plutôt qu'une commande](#6-profils-de-scan--choisir-une-action-plutôt-quune-commande)
- [7. Comment utiliser Ro0t_CLI ?](#7-comment-utiliser-root_cli-)
- [8. Exemples d'utilisation](#8-exemples-dutilisation)
- [9. Interface CLI et interface TUI](#9-interface-cli-et-interface-tui)
- [10. Résultats, historique et rapports](#10-résultats-historique-et-rapports)
- [11. Briefings avec NVIDIA AI](#11-briefings-avec-nvidia-ai)
- [12. Architecture technique](#12-architecture-technique)
- [13. Sécurité et utilisation responsable](#13-sécurité-et-utilisation-responsable)
- [14. État du projet](#14-état-du-projet)
- [15. Feuille de route](#15-feuille-de-route)
- [16. Installation et développement](#16-installation-et-développement)
- [17. Contribution](#17-contribution)
- [18. Licence](#18-licence)

---

## 1. Pourquoi Ro0t_CLI ?

Les outils de reconnaissance et de scan réseau sont puissants, mais leur utilisation peut être intimidante lorsqu'on débute.

Un utilisateur qui souhaite simplement découvrir les appareils présents sur son réseau ou identifier les ports ouverts d'une machine doit souvent apprendre :

- la syntaxe des commandes ;
- les options de scan ;
- les différences entre les méthodes TCP et UDP ;
- les paramètres de temporisation et de performance ;
- les options de détection des services et des systèmes ;
- les scripts et leurs catégories ;
- les formats de sortie et les méthodes d'interprétation des résultats.

Cette maîtrise demande du temps. Une mauvaise combinaison d'options peut également produire des résultats incomplets, difficiles à comprendre ou inadaptés au besoin réel.

### Le problème que Ro0t_CLI veut résoudre

**Permettre à une personne qui ne connaît pas encore les commandes ou les scripts de scan de réaliser une analyse pertinente en choisissant simplement l'objectif recherché et quelques paramètres.**

L'utilisateur ne devrait pas avoir à connaître la syntaxe interne du moteur pour effectuer une opération courante.

### L'approche choisie

Ro0t_CLI place le besoin de l'utilisateur au premier plan :

| Au lieu de devoir… | L'utilisateur pourra… |
|---|---|
| Mémoriser une commande complexe | Choisir « Découverte du réseau » |
| Connaître toutes les options de ports | Choisir les ports ou un profil prédéfini |
| Connaître les paramètres de détection de services | Activer « Identifier les services et leurs versions » |
| Composer manuellement une analyse complète | Choisir « Audit complet » et examiner le plan proposé |
| Lire uniquement une sortie brute | Consulter un tableau de résultats compréhensible |
| Refaire les mêmes configurations | Enregistrer et réutiliser un profil |
| Interpréter seul un long résultat | Demander un briefing explicatif à NVIDIA AI après le scan |

L'objectif n'est pas de cacher les détails techniques aux utilisateurs avancés. Il est de les rendre **facultatifs** : le mode guidé facilite les premières utilisations, tandis que le mode avancé donne accès aux options détaillées.

---

## 2. La vision du projet

Ro0t_CLI veut réunir dans un seul outil les fonctions essentielles d'un scanner réseau moderne, tout en proposant une expérience plus accessible.

### Principes directeurs

1. **Simplicité** — l'utilisateur choisit l'objectif de son analyse plutôt que de mémoriser toutes les commandes.
2. **Transparence** — avant le lancement, l'outil explique les opérations prévues, la cible et les paramètres retenus.
3. **Contrôle humain** — aucune analyse ne démarre sans validation explicite dans le mode interactif par défaut.
4. **Autonomie** — le moteur de scan doit fonctionner sans fournisseur d'IA et sans Nmap installé.
5. **Fiabilité** — les résultats doivent reposer sur des observations réelles et afficher leurs limites ou leur niveau de confiance.
6. **Évolutivité** — chaque moteur doit pouvoir évoluer indépendamment et accueillir de nouvelles fonctionnalités.
7. **Multiplateforme** — l'architecture vise Linux, Windows et macOS, en tenant compte des différences techniques entre ces systèmes.
8. **Pédagogie** — les résultats doivent aider l'utilisateur à comprendre ce qui a été détecté, sans prétendre remplacer une formation en réseau ou en cybersécurité.

### Un outil pour apprendre autant que pour analyser

Ro0t_CLI doit accompagner l'utilisateur dans sa progression. Un débutant peut commencer avec un profil simple, puis ouvrir les détails pour découvrir les paramètres appliqués et comprendre les résultats.

Un utilisateur expérimenté peut directement utiliser les commandes, sélectionner les protocoles, personnaliser les plages de ports et ajuster les paramètres de son analyse.

---

## 3. À qui s'adresse Ro0t_CLI ?

### Débutants en réseau et en cybersécurité

Pour celles et ceux qui découvrent le scanning et souhaitent comprendre leur réseau sans apprendre immédiatement toutes les options d'un outil spécialisé.

### Étudiants et personnes en formation

Pour réaliser des travaux pratiques dans un laboratoire, observer les ports et services d'une machine de test et mieux comprendre les résultats d'une analyse.

### Administrateurs système et réseau

Pour effectuer des vérifications ciblées, conserver un historique et suivre l'évolution des services exposés sur les systèmes dont ils ont la responsabilité.

### Analystes et équipes de sécurité

Pour disposer d'une interface de reconnaissance et d'évaluation réseau, avec des options avancées, des résultats structurés et des rapports réutilisables.

### Passionnés de technologies et de systèmes

Pour explorer les possibilités du scanning réseau dans un environnement personnel ou un laboratoire autorisé.

---

## 4. Ce que Ro0t_CLI cherche à simplifier

La fonctionnalité centrale est une **couche de simplification des analyses**.

L'utilisateur sélectionne une intention, par exemple :

- « Je veux savoir quels appareils sont connectés à mon réseau local. »
- « Je veux connaître les ports ouverts sur cette machine. »
- « Je veux identifier les services qui utilisent ces ports. »
- « Je veux obtenir une estimation du système d'exploitation. »
- « Je veux examiner les services et rechercher des vulnérabilités connues. »
- « Je veux effectuer une analyse complète d'une cible autorisée. »

Ro0t_CLI transforme ensuite cette demande en un **plan de scan**. Ce plan contient notamment :

- les cibles sélectionnées ;
- le périmètre réseau ;
- les moteurs qui seront utilisés ;
- les protocoles concernés ;
- les ports à examiner ;
- les options de détection ;
- les limites de concurrence et les délais ;
- les privilèges éventuellement requis ;
- les limites connues de la plateforme.

Avant le lancement, le plan est présenté à l'utilisateur. Celui-ci peut le valider, revenir en arrière ou modifier les paramètres.

### Mode guidé et mode avancé

**Mode guidé :** l'utilisateur choisit une action, une cible et un profil. Ro0t_CLI sélectionne des paramètres raisonnables et les explique.

**Mode avancé :** l'utilisateur contrôle davantage de paramètres : protocoles, ports, types de scan pris en charge, délais, concurrence, détection des services et autres options disponibles.

Le mode guidé ne doit pas masquer les limites techniques. Le mode avancé ne doit pas permettre de contourner les vérifications de périmètre et de sécurité.

---

## 5. Fonctionnalités prévues

> Les fonctions ci-dessous décrivent la cible fonctionnelle du projet. Elles ne doivent pas être considérées comme déjà disponibles tant qu'elles ne sont pas implémentées et validées par des tests. Consulter la section [État du projet](#14-état-du-projet).

### 5.1. Découverte du réseau — Network Discovery

Identifier les hôtes accessibles dans un périmètre donné.

Dans la version actuelle, `discover` sans `--target` (ou `discover --kind hosts`
sans `--target`) liste uniquement les interfaces locales, leurs adresses et
leurs sous-réseaux, sans envoyer de sonde sur le LAN. Avec
`discover --kind hosts --target <IP>`, une cible loopback est vérifiée par
sondes TCP Connect bornées (`22, 80, 443`) et une cible hors loopback n'est
pas sondée (`Uncertain`). `discover --kind udp --target <IP>` sonde des ports
UDP sur loopback uniquement après confirmation (ou `--yes`).

Fonctions prévues :

- détection des interfaces réseau locales ;
- affichage des adresses IP et des masques ;
- calcul du sous-réseau ;
- découverte d'hôtes sur un réseau autorisé ;
- méthodes de découverte adaptées aux capacités de la plateforme ;
- identification des adresses MAC lorsqu'elles sont accessibles ;
- résolution des noms d'hôtes lorsque possible ;
- inventaire des appareils détectés ;
- sélection d'un ou plusieurs appareils pour une analyse complémentaire.

Exemple d'expérience recherchée : sélectionner l'interface réseau, vérifier le sous-réseau proposé, lancer la découverte, puis afficher la liste des hôtes trouvés.

La découverte ne garantit pas que tous les appareils seront visibles. Les VLAN, les règles de pare-feu, l'isolation Wi-Fi, les équipements inactifs et les limitations du système peuvent influencer les résultats.

### 5.2. Scan de ports — Port Scanning

Identifier les ports et leur état sur une cible autorisée.

**Limite de la version actuelle :** les moteurs TCP Connect et UDP ne sondent
que `127.0.0.0/8` et `::1` (IPv4 et IPv6). Ils n'exécutent pas de scans sur
les hôtes ou sous-réseaux distants. Les profils Quick, Standard et Custom
affichent leurs ports avant confirmation ; le scan UDP (max 64 ports par lot)
demande également une confirmation ou `--yes` et rapporte les états `Open`,
`OpenOrFiltered`, `Closed` et `TimedOut`.

Fonctions prévues :

- sélection d'un port précis ;
- sélection de plusieurs ports ;
- sélection d'une plage de ports ;
- analyse des ports TCP ;
- analyse des ports UDP ;
- sélection de profils prédéfinis ;
- configuration des délais et limites de concurrence ;
- présentation des états observés.

États de ports normalisés envisagés :

- `open` ;
- `closed` ;
- `filtered` ;
- `open|filtered` ;
- `closed|filtered` ;
- `unknown`.

Les états incertains doivent rester distincts des états confirmés. L'absence de réponse ne doit pas être interprétée automatiquement comme la preuve qu'un port est ouvert ou fermé.

### 5.3. Détection des services — Service Detection

Identifier les services accessibles sur les ports détectés.

**État actuel :** une détection par bannière passive puis sonde minimale
(loopback uniquement, bannières assainies contre les séquences de contrôle)
est implémentée dans `r4-network` et utilisée par `ro0t assess`, avec des
signatures de base pour SSH, HTTP (`Server:`), FTP, SMTP, POP3, IMAP et Redis.
La couverture complète des protocoles ci-dessous reste un objectif.

Exemples de protocoles à prendre en charge progressivement :

- HTTP et HTTPS ;
- SSH ;
- FTP ;
- DNS ;
- SMTP ;
- SMB ;
- MySQL ;
- PostgreSQL ;
- Redis ;
- LDAP ;
- SNMP ;
- RDP ;
- TLS et d'autres protocoles documentés.

Lorsque les éléments observés le permettent, le moteur pourra identifier le produit et sa version. Chaque identification devra présenter un niveau de confiance et, lorsque possible, les éléments qui la justifient.

### 5.4. Détection du système — OS Fingerprinting

Estimer le système d'exploitation à partir de caractéristiques réseau observables.

**État actuel :** seule une heuristique locale basée sur la plateforme de
compilation (`Windows`, `Linux`, `macOS`) est disponible pour le loopback
(utilisée par `ro0t assess`). Aucune empreinte réseau active sur des hôtes
distants n'est implémentée.

Les résultats pourront inclure :

- famille de système estimée ;
- système ou version possible lorsque cela est suffisamment justifié ;
- niveau de confiance ;
- éléments techniques ayant contribué à l'estimation.

Une estimation ne doit pas être présentée comme une certitude.

### 5.5. Évaluation des vulnérabilités — Vulnerability Assessment

Aider à identifier les services, versions et configurations qui méritent une vérification de sécurité.

**État actuel :** `ro0t assess --target 127.0.0.1 --yes` effectue des
contrôles défensifs heuristiques uniquement sur les ports observés ouverts
(21, 22, 23, 80, 445, 3306, 5432, 6379) : aucun constat n'est fabriqué pour
un port fermé. Aucune base CVE ni corrélation de versions n'est encore
implémentée.

Fonctions prévues :

- corrélation des services et versions avec des références de vulnérabilités ;
- correspondance avec des identifiants CVE ;
- prise en compte des versions corrigées et des conditions d'affectation ;
- vérifications de configuration non destructives ;
- classification de sévérité ;
- conservation des preuves ;
- recommandations défensives.

**Une version détectée ne suffit pas, à elle seule, à confirmer une vulnérabilité.** Ro0t_CLI devra distinguer une correspondance potentielle, un résultat à vérifier et un constat effectivement confirmé par les éléments disponibles.

Les premières versions privilégieront les vérifications non destructives. Les tests d'exploitation, les opérations destructives et les tentatives de brute force ne font pas partie des profils standards.

### 5.6. Cartographie et traceroute

Fonctions envisagées :

- identification des sauts réseau ;
- étude du chemin vers une cible ;
- représentation des relations entre hôtes découverts ;
- export des informations de topologie.

### 5.7. Options avancées et extensions

L'architecture doit permettre d'ajouter progressivement des fonctions avancées : support IPv6, autres protocoles, méthodes de scan spécialisées et modules de détection supplémentaires.

Les fonctionnalités avancées seront affichées comme indisponibles si le système, les permissions ou les dépendances requises ne sont pas présents.

---

## 6. Profils de scan : choisir une action plutôt qu'une commande

Les profils sont au cœur de l'expérience utilisateur. Ils doivent proposer des configurations compréhensibles sans obliger l'utilisateur à connaître la syntaxe réseau.

| Profil | Objectif | Résultat attendu |
|---|---|---|
| **Discovery** | Découvrir les appareils accessibles | Liste d'hôtes détectés |
| **Quick** | Effectuer une vérification ciblée | Résultats sur un ensemble limité de ports |
| **Standard** | Réaliser une analyse TCP générale | États des ports sélectionnés |
| **Full TCP** | Examiner l'ensemble des ports TCP | Inventaire TCP plus complet |
| **UDP** | Examiner les ports UDP sélectionnés | Réponses et états UDP interprétés |
| **Services** | Identifier les services accessibles | Protocoles, produits et versions possibles |
| **OS Detection** | Estimer le système d'exploitation | Empreinte et niveau de confiance |
| **Vulnerability** | Évaluer les services détectés | Constats potentiels et éléments justificatifs |
| **Complete Audit** | Enchaîner plusieurs moteurs | Rapport consolidé selon les capacités disponibles |
| **Custom** | Définir les options manuellement | Analyse personnalisée |

Le nom d'un profil ne garantit pas une couverture identique sur toutes les plateformes. Le plan affichera les moteurs réellement disponibles avant le lancement.

Dans la version actuelle, Quick, Standard et Custom sont disponibles pour des
ports TCP de localhost uniquement ; le scan UDP loopback est disponible via
`--kind udp --ports ...` (max 64 ports) et l'évaluation défensive heuristique
loopback via `assess --target <loopback> --yes`. Les profils Discovery de LAN,
Full TCP, `scan --kind services`, OS distant et Complete Audit restent des
objectifs.

### Exemple de parcours guidé

1. L'utilisateur sélectionne **Port Scanning**.
2. Il indique une adresse IP ou sélectionne un hôte déjà découvert.
3. Il choisit **Quick**, **Standard**, **Full TCP** ou **Custom**.
4. Ro0t_CLI affiche les ports et options concernés.
5. L'utilisateur vérifie le périmètre et confirme.
6. Le moteur effectue l'analyse.
7. Les résultats sont enregistrés et affichés.
8. L'utilisateur peut consulter les détails ou demander un briefing NVIDIA AI.

---

## 7. Comment utiliser Ro0t_CLI ?

Ro0t_CLI est prévu pour fonctionner de deux manières complémentaires.

### 7.1. Interface interactive — TUI

Une interface terminal interactive par menu (`ro0t tui`) est implémentée dans
`crates/r4-tui` sans dépendance externe. Elle donne accès aux capacités
réellement disponibles : interfaces locales, scans TCP et UDP loopback,
évaluation défensive (`assess`), historique, consultation/analyse, export de
rapports, paramètres locaux (`settings`), diagnostic (`doctor`) et statut IA.
Elle exige un terminal interactif et retourne une erreur explicite dans un
contexte non interactif.

Exemple de menu cible :

```text
┌──────────────────────────────────────────────────────────┐
│                      RO0T_CLI                             │
│             RUST NETWORK SECURITY SCANNER                 │
├──────────────────────────────────────────────────────────┤
│                                                          │
│  [1] Network Discovery                                   │
│  [2] Port Scanning                                       │
│  [3] Service & Version Detection                         │
│  [4] Operating System Detection                          │
│  [5] Vulnerability Assessment                            │
│  [6] Network Mapping                                     │
│  [7] Complete Audit                                      │
│  [8] Advanced Scan Options                               │
│                                                          │
│  [9] Scan History                                        │
│  [10] Reports                                            │
│  [11] Settings                                           │
│  [0] Exit                                                │
│                                                          │
├──────────────────────────────────────────────────────────┤
│  Engine : Rust Native                                    │
│  Storage: SQLite                                         │
│  AI     : NVIDIA (optional)                              │
└──────────────────────────────────────────────────────────┘
```

*Maquette illustrative de l'interface visée ; elle ne signifie pas que tous ces écrans sont déjà implémentés.*

### 7.2. Ligne de commande classique — CLI

Les utilisateurs qui préfèrent écrire directement leurs commandes pourront accéder aux fonctions par des sous-commandes.

Commandes disponibles dans la version actuelle :

```bash
# Afficher l'aide
ro0t --help

# Vérifier l'environnement
ro0t doctor

# Lister les interfaces et sous-réseaux locaux (sans envoyer de sonde)
ro0t discover

# Vérifier une cible loopback (TCP 22/80/443) ou lister les interfaces sans --target
ro0t discover --kind hosts --target 127.0.0.1

# Vérifier quelques ports TCP sur localhost après confirmation
ro0t scan --target 127.0.0.1 --kind ports --profile quick

# Même vérification avec ports choisis
ro0t scan --target 127.0.0.1 --kind ports --ports 22,80,8000-8010

# Sonder des ports UDP sur localhost (confirmation requise ou --yes, max 64 ports)
ro0t scan --target 127.0.0.1 --kind udp --ports 53,123 --yes
ro0t discover --kind udp --target 127.0.0.1 --ports 53,123 --yes

# Évaluation défensive heuristique sur localhost uniquement (--yes requis)
ro0t assess --target 127.0.0.1 --yes

# Aide des commandes et profils
ro0t scan --help

# Consulter l'historique et analyser un scan enregistré
ro0t history
ro0t history --last 10
ro0t history --compare SCAN_UUID_1 SCAN_UUID_2
ro0t analyze --scan SCAN_UUID

# Lire les résultats d'un scan (remplacer par le Scan ID affiché)
ro0t results --scan SCAN_UUID

# Exporter sans écraser un fichier existant
ro0t reports --scan SCAN_UUID --format html --output rapport.html

# Vérifier le statut, la configuration, un briefing ou l'explication d'un port/scan
ro0t ai --action status
ro0t ai --action config
ro0t ai --action explain --target 22
# ro0t ai --action briefing --target SCAN_UUID --yes (nécessite NVIDIA_API_KEY + ai_enabled=true)

# Gérer la configuration TOML locale (sans secrets)
ro0t settings
ro0t config
ro0t config --key default_timeout_ms --value 1200

# Ouvrir l'interface interactive dans le terminal
ro0t tui

# Vérifier si une nouvelle version npm est publiée (le lanceur npm l'installe aussi automatiquement au démarrage)
ro0t update
```

**Limite de sécurité actuelle :** les sondes actives sont acceptées uniquement sur `127.0.0.0/8` et `::1`. Les scans d'autres machines ou de sous-réseaux ne sont pas disponibles. `discover` sans cible ne transmet aucun paquet : il liste les interfaces et sous-réseaux configurés localement. Tous les modes `scan --kind ports|udp|services|os|vulnerabilities|complete|hosts` fonctionnent en loopback (avec confirmation ou `--yes`) ; `assess` exige `--yes`. Les paramètres non secrets (`config.toml`), la TUI par menu, l'explication locale de ports (`ai --action explain --target <PORT>`) et le client NVIDIA optionnel (`NVIDIA_API_KEY` en variable d'environnement, jamais stockée en clair, confirmation requise avant envoi) sont disponibles. La découverte active LAN, les paquets bruts (SYN/ACK/FIN/NULL/Xmas), la capture de paquets et la base CVE restent non implémentés.

### 7.3. Paramètres d'une analyse

Selon le moteur et le profil sélectionnés, les paramètres pourront inclure :

| Paramètre | Description |
|---|---|
| Target | Adresse IP loopback uniquement pour les sondes actives |
| Profile | Profil prédéfini ou personnalisé |
| Ports | Ports ou plages de ports à examiner |
| Protocol | TCP, UDP ou protocole pris en charge |
| Detection | Services, versions ou système d'exploitation |
| Timeout | Délai d'attente |
| Concurrency | Nombre maximal de tâches simultanées |
| Retries | Nombre de nouvelles tentatives, selon le moteur |
| Interface | Interface réseau à utiliser, si nécessaire |
| Output | Format et emplacement du rapport |

La version actuelle ne résout pas les noms d'hôtes et n'accepte pas les plages CIDR pour les sondes actives. Les opérations réseau sont limitées à l'adresse loopback.

---

## 8. Exemples d'utilisation

Les scans d'autres hôtes décrits ci-dessous sont des objectifs futurs, pas des capacités présentes. Dans cette version, la découverte énumère uniquement les interfaces locales et les sondes TCP ciblent exclusivement localhost.

### Scénario A — Découvrir les appareils de son laboratoire

**Objectif futur :** obtenir une liste d'appareils accessibles dans un réseau de laboratoire.

**Disponible aujourd'hui :** `ro0t discover` affiche les interfaces et sous-réseaux présents sur la machine, sans sondes actives sur le LAN.

Parcours :

1. Ouvrir Ro0t_CLI.
2. Choisir « Network Discovery ».
3. Sélectionner l'interface réseau.
4. Examiner le sous-réseau proposé.
5. Confirmer le périmètre.
6. Lancer la découverte.
7. Consulter les hôtes trouvés.
8. Sélectionner un hôte pour une analyse de ports distincte.

### Scénario B — Trouver les ports accessibles d'une machine

**Objectif futur :** connaître les ports accessibles sur un serveur de laboratoire distant.

**Disponible aujourd'hui :** analyser des ports TCP et UDP sur `127.0.0.1` ou `::1` uniquement.

Parcours :

1. Choisir « Port Scanning ».
2. Entrer la cible autorisée.
3. Sélectionner le profil « Standard » ou « Full TCP ».
4. Examiner les paramètres proposés.
5. Confirmer l'analyse.
6. Consulter les ports et leurs états.

### Scénario C — Comprendre les services détectés

**Objectif :** aller au-delà de la liste des ports.

Parcours :

1. Sélectionner un hôte déjà analysé.
2. Choisir « Service & Version Detection ».
3. Vérifier les sondes et contrôles prévus.
4. Lancer l'analyse.
5. Consulter les protocoles et versions éventuellement identifiés.
6. Examiner les niveaux de confiance et les preuves.

### Scénario D — Obtenir une synthèse après un audit

**Objectif :** comprendre rapidement un rapport technique.

Parcours :

1. Terminer une analyse autorisée.
2. Enregistrer les résultats dans SQLite.
3. Ouvrir le rapport.
4. Demander un briefing NVIDIA AI, si l'intégration est configurée.
5. Vérifier les observations et recommandations générées.

Le briefing est une aide à l'interprétation. Les résultats techniques originaux restent la référence.

---

## 9. Interface CLI et interface TUI

### CLI — simplicité et automatisation

La CLI permet d'exécuter le diagnostic, d'afficher l'inventaire local, de
lancer tous les modes loopback (`ports`, `udp`, `services`, `os`,
`vulnerabilities`, `complete`, `hosts`, `assess`), de gérer la configuration
TOML locale (`settings`, `config`), d'ouvrir le menu interactif (`tui`), de
conserver et analyser les observations TCP dans SQLite (`history`, `results`,
`analyze`), d'exporter des rapports JSON, HTML ou TXT et d'utiliser l'aide IA
(`ai --action status|config|explain|briefing`). Les paquets bruts, la
découverte active LAN et la corrélation CVE restent non implémentés.

### TUI — interface interactive par menu

`ro0t tui` fournit un menu interactif sans dépendance externe couvrant les
fonctions réellement implémentées (interfaces, TCP/UDP loopback, `assess`,
historique, consultation/analyse, export de rapports, `settings`, `doctor`,
statut IA). Un tableau de bord plein écran animé (Ratatui) reste envisageable
en évolution future.

### Animations et progression

Ro0t_CLI prévoit une expérience terminal soignée, avec :

- animation de démarrage ;
- indicateurs de chargement ;
- spinners ;
- barres de progression ;
- compteurs de cibles, ports ou tâches traités ;
- état des moteurs ;
- temps écoulé ;
- messages de succès, avertissement et erreur.

Les animations doivent refléter l'activité réelle du moteur. Un pourcentage ne sera affiché que si l'avancement peut être mesuré. Si le travail restant est inconnu, l'application utilisera un spinner ou un indicateur indéterminé.

Les animations ne doivent pas ralentir le scan. Une sortie statique doit rester disponible pour les terminaux non interactifs, les journaux et les redirections de sortie.

---

## 10. Résultats, historique et rapports

Les scans TCP loopback terminés ou annulés sont enregistrés dans une base SQLite
locale versionnée. Les ports sélectionnés et les observations reçues sont
stockés séparément afin qu'une annulation ne transforme pas les ports non
atteints en résultats négatifs.

### Informations à conserver

Selon les fonctions utilisées :

- identifiant de l'analyse ;
- date et heure ;
- cible et périmètre ;
- profil et options ;
- plateforme et capacités détectées ;
- hôtes découverts ;
- ports et états ;
- services et versions possibles ;
- estimations de système d'exploitation ;
- constats de sécurité ;
- éléments de preuve ;
- durée et statut ;
- version du moteur ;
- avertissements et erreurs.

### Historique

Les commandes `history`, `analyze`, `results` et `reports` permettent de
retrouver les scans, d'afficher la répartition des statuts et des ports
ouverts, d'examiner les observations persistées et d'exporter un rapport.
`history --compare` compare les observations de deux scans du même hôte
loopback; un port non testé est affiché comme « Non observé » ou
« Non sélectionné », sans le classer comme fermé. Les événements détaillés et
les résultats des moteurs non implémentés restent à développer.

### Formats d'export prévus

- JSON : export structuré ;
- HTML : rapport lisible dans un navigateur ;
- TXT : résumé simple dans un terminal ou un éditeur.

Les rapports contiennent uniquement le plan et les observations réellement
disponibles. L'export refuse de remplacer un fichier existant. Les limites
actuelles et les commandes détaillées sont documentées dans
[docs/REPORTS.md](docs/REPORTS.md) et [docs/DATABASE.md](docs/DATABASE.md).

Les clés API et autres secrets ne doivent jamais être enregistrés en clair dans la base de données ou dans les rapports.

---

## 11. Briefings avec NVIDIA AI

Ro0t_CLI utilisera **NVIDIA comme unique fournisseur d'intelligence artificielle**.

L'IA n'est pas le moteur de scan. Elle n'est pas nécessaire pour découvrir les hôtes, analyser les ports ou identifier les services.

Son rôle est limité à la production d'un briefing **après les tests**, à partir des résultats structurés du moteur.

### Ce que NVIDIA AI pourra faire

- résumer les résultats ;
- expliquer les ports et services observés ;
- présenter les constats importants ;
- expliquer les limites et incertitudes ;
- aider à prioriser les vérifications ;
- proposer des recommandations défensives ;
- générer une synthèse destinée à un lecteur non spécialiste.

### Ce que NVIDIA AI ne doit pas faire

- démarrer ou piloter un scan ;
- changer les cibles ;
- exécuter des commandes ;
- modifier les résultats du moteur ;
- transformer une vulnérabilité potentielle en vulnérabilité confirmée sans preuve ;
- remplacer l'analyse technique par une réponse générée.

### Configuration prévue

Depuis les paramètres, l'utilisateur pourra :

- activer ou désactiver NVIDIA AI ;
- ajouter une clé API ;
- remplacer la clé ;
- tester la connexion ;
- supprimer la clé ;
- sélectionner un modèle disponible ;
- choisir la langue et le niveau de détail des briefings.

La clé API sera stockée dans le gestionnaire de secrets du système lorsque celui-ci est disponible, et non en clair dans SQLite.

### Respect de la confidentialité

Les résultats de scan restent locaux par défaut. Avant toute transmission à l'API NVIDIA, Ro0t_CLI doit expliquer quelles informations seront envoyées et demander une confirmation, sauf préférence explicite définie par l'utilisateur.

Si NVIDIA est indisponible ou si aucune clé n'est configurée, les scans, l'historique et les rapports techniques doivent continuer à fonctionner normalement.

---

## 12. Architecture technique

Ro0t_CLI est conçu comme un workspace Rust composé de modules spécialisés.

### Architecture prévue

```text
ro0t_cli/
├── apps/ro0t/              # CLI, commandes et rendu
├── crates/
│   ├── r4-cli/             # Arguments Clap typés
│   ├── r4-common/          # Configuration TOML locale (sans secrets)
│   ├── r4-domain/          # Modèles métier
│   ├── r4-core/            # Validation et cycle de vie
│   ├── r4-platform/        # OS, capacités et interfaces locales
│   ├── r4-network/         # Moteurs loopback-only (TCP, UDP, bannières, OS local, évaluation)
│   ├── r4-tui/             # Menu interactif terminal (sans dépendance externe)
│   ├── r4-storage/         # SQLite et migration versionnée
│   └── r4-report/          # Exports JSON, HTML et TXT
└── docs/                   # Guides et état réel de l'implémentation
```

### Technologies envisagées

| Technologie | Utilisation |
|---|---|
| Rust | Langage principal |
| Tokio | Traitement asynchrone |
| Clap | Interface en ligne de commande |
| Ratatui | Interface terminal interactive |
| Crossterm | Gestion du terminal |
| Indicatif | Animations et progression CLI |
| pcap | Capture de paquets selon la plateforme |
| etherparse | Analyse et construction de paquets |
| socket2 | Sockets avancées |
| network-interface | Découverte des interfaces |
| Serde | Sérialisation |
| TOML | Configuration |
| SQLite / rusqlite | Historique local des scans et observations |
| reqwest | Communication HTTP avec NVIDIA |
| keyring | Stockage sécurisé de la clé API |
| tracing | Journalisation |

Les versions seront choisies et vérifiées lors de l'implémentation. Certaines fonctionnalités réseau pourront nécessiter des composants ou permissions propres à chaque système, par exemple Npcap sous Windows ou les mécanismes de capture disponibles sur Linux et macOS.

### Flux général d'une analyse

```text
Choix de l'utilisateur
        |
        v
Validation de la cible et du périmètre
        |
        v
Vérification des capacités de la plateforme
        |
        v
Présentation du plan de scan
        |
        v
Confirmation de l'utilisateur
        |
        v
Orchestrateur Rust
        |
        v
Moteur(s) de scan sélectionné(s)
        |
        v
Normalisation des résultats
        |
        v
Enregistrement SQLite
        |
        +--------------------------+
        |                          |
        v                          v
Rapport technique          Briefing NVIDIA AI
        |                          |
        +------------+-------------+
                     |
                     v
              Résultat final
```

---

## 13. Sécurité et utilisation responsable

Ro0t_CLI est destiné à l'apprentissage, à l'administration et à l'audit de systèmes et réseaux pour lesquels l'utilisateur dispose d'une autorisation.

L'utilisateur est responsable de vérifier qu'il a le droit d'analyser une cible.

### Règles de fonctionnement

- afficher clairement les cibles et le périmètre ;
- demander une confirmation avant une analyse dans le mode interactif par défaut ;
- empêcher l'élargissement silencieux du périmètre ;
- appliquer des limites de concurrence et des délais raisonnables ;
- gérer l'annulation d'une opération ;
- vérifier les capacités et les privilèges avant un scan spécialisé ;
- protéger les secrets et les données enregistrées ;
- signaler les résultats incertains ;
- privilégier les contrôles de vulnérabilités non destructifs.

Les exemples de ce README sont fournis à des fins de documentation. Ils ne donnent pas l'autorisation d'analyser des systèmes tiers.

---

## 14. État du projet

Ro0t_CLI est un projet en cours de conception et de développement. La vision et l'architecture cible sont décrites dans ce document ; la présence d'une fonctionnalité dans la liste ne signifie pas qu'elle est déjà implémentée.

Cette section devra être mise à jour à chaque version publiée.

| Domaine | Objectif | État |
|---|---|---|
| Architecture Rust | Cargo Workspace et contrats entre modules | Implémenté — 9 crates actives |
| CLI | Diagnostic, inventaire, scans/audit loopback, config, TUI, IA | Implémenté — vérifié sous Windows |
| TUI | Menu interactif terminal (`ro0t tui`) | Implémenté — vérifié sous Windows |
| Configuration TOML | `settings` et `config` sans secrets | Implémenté — tests round-trip et sauvegarde atomique |
| Mise à jour | Mise à jour automatique au lancement du lanceur npm ; `ro0t update` informe | Implémenté — tests npm et E2E Windows ; CI Linux |
| Animations | Progression réelle et spinners | Partiel (événements temps réel TCP) |
| Interfaces et sous-réseaux | Inventaire local, sans sondes LAN | Implémenté — vérifié sous Windows |
| Network Discovery active | Hôtes du LAN | Loopback uniquement (`--kind hosts --target <loopback>`) ; non-loopback non sondé |
| TCP Connect | Ports TCP de localhost | Implémenté — tests locaux vérifiés sous Windows |
| UDP Scanner | Analyse UDP | Implémenté (loopback uniquement, IPv4/IPv6, max 64 ports) — vérifié sous Windows |
| Service Detection | Identification des services | Partiel (loopback, bannières assainies, signatures SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis) |
| OS Fingerprinting | Empreintes système | Partiel (heuristique locale de compilation uniquement) |
| Vulnerability Assessment | Évaluation non destructive | Partiel (heuristiques sur ports ouverts via `assess`/`--kind vulnerabilities` ; aucune base CVE) |
| SQLite | Historique et persistance des scans TCP loopback | Partiel — tests SQLite et intégration Windows |
| Reports | Exports JSON, HTML, TXT d'observations TCP loopback | Partiel — tests de rendu et de création sans écrasement |
| NVIDIA AI | Briefings post-scan et explications | Client implémenté (`NVIDIA_API_KEY` + consentement ; appel réseau live non testé sans clé) |
| Linux | Compatibilité testée | Vérifié via GitHub Actions CI (Rust + npm + archives) |
| Windows | Compatibilité testée | Vérifié (Rust + npm + installation globale locale épinglée + CI) |
| macOS | Compatibilité testée | Non distribué (aucun build macOS) |

Le détail par fonctionnalité, les fichiers concernés, les tests et l'état
plateforme par plateforme sont suivis dans
[docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md). Les statuts ne
passent à **VERIFIED** qu'après une vérification concrète.

---

## 15. Feuille de route

### Phase 0 — Fondations

- Initialisation du workspace Rust.
- Modèles métier et gestion des erreurs.
- Configuration TOML.
- Journalisation.
- Abstraction multiplateforme.
- Commande de diagnostic `doctor`.

### Phase 1 — Découverte réseau

- [x] Inventaire local des interfaces et calcul des sous-réseaux.
- [ ] Découverte active d'hôtes distants (non disponible dans la version actuelle).
- [ ] Stockage des résultats.

### Phase 2 — Scan de ports

- [x] TCP Connect loopback-only.
- [x] Scan UDP loopback-only (IPv4/IPv6, max 64 ports, confirmation requise).
- [x] Classification des états observés.
- [x] Profils Quick, Standard et Custom pour localhost.
- [ ] Méthodes reposant sur les paquets bruts selon les capacités de la plateforme.

### Phase 3 — Détection des services

- [x] Lecture de bannières assainies et signatures de base en loopback (SSH, HTTP, FTP, SMTP, POP3, IMAP, Redis).
- [ ] Reconnaissance étendue des protocoles et des versions.

### Phase 4 — Empreintes des systèmes

- [x] Heuristique locale de plateforme (loopback uniquement).
- [ ] Collecte de caractéristiques réseau distantes et base d'empreintes.

### Phase 5 — Évaluation des vulnérabilités

- [x] Contrôles défensifs heuristiques sur ports observés ouverts (loopback uniquement).
- [ ] Corrélation CVE et base de règles étendue.

### Phase 6 — Fonctions avancées

- IPv6.
- Traceroute.
- Protocoles supplémentaires.
- Options avancées et extensions.

### Phase 7 — Expérience utilisateur

- TUI complète.
- Animations du CLI.
- Tableau de bord dynamique.
- Gestion des profils.

### Phase 8 — Stockage et rapports

- **Partiel:** SQLite versionnée, historique, consultation et comparaison de
  scans TCP loopback.
- **Partiel:** exports JSON, HTML et TXT pour les observations TCP loopback.
- À poursuivre: sauvegarde/restauration, nettoyage, événements complets et
  rapports enrichis par les moteurs à venir.

### Phase 9 — NVIDIA AI

- Gestion de la clé.
- Connexion à l'API NVIDIA.
- Génération des briefings après les tests.

### Phase 10 — Stabilisation et distribution

- Tests Linux, Windows et macOS.
- CI.
- Documentation d'installation.
- Builds et packages.
- Vérification des performances.

La parité fonctionnelle avec les principales capacités de Nmap constitue un objectif à long terme. Elle devra être évaluée moteur par moteur et plateforme par plateforme, sans annoncer de fonctionnalité non testée.

---

## 16. Installation et développement

### Installation npm

Le paquet npm `ro0t-cli` est publié sur le registre npm (version actuelle :
`0.1.6`, dist-tag `latest`, provenance SLSA via OIDC). Un tag GitHub `v0.1.6`
déclenche `.github/workflows/release.yml`, qui vérifie que les versions
correspondent (`package.json` et les deux `Cargo.toml`), formate le code,
lance Clippy et les tests Rust, puis construit et teste les quatre cibles
natives distribuées avant de créer une release GitHub en brouillon :

- `windows-x64` (x86_64-pc-windows-msvc)
- `windows-arm64` (aarch64-pc-windows-msvc)
- `linux-x64` (x86_64-unknown-linux-gnu)
- `linux-arm64` (aarch64-unknown-linux-gnu)

La release brouillon est publiée manuellement, puis
`.github/workflows/publish-npm.yml` vérifie la release publiée et les quatre
sommes SHA-256 avant de publier le paquet via npm trusted publishing (OIDC,
sans token npm stocké dans le dépôt).

macOS n'est pas une cible distribuée : le workflow de release ne construit
aucun binaire macOS et l'installeur npm refuse d'installer sur macOS avant
tout téléchargement.

Installation Windows :

```powershell
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
ro0t discover
where.exe ro0t
```

Installation Linux :

```sh
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
command -v ro0t
```

macOS : non distribué. Le paquet ne publie aucun binaire macOS et
l'installeur refuse d'installer sur `darwin` (cf. `scripts/resolve-platform.js`
et `scripts/install.js` dans le paquet `ro0t-cli`). Ne pas considérer macOS
comme supporté.

Cette distribution nécessite Node.js 18 ou plus récent et npm ; elle ne
demande ni Rust, ni Cargo, ni Docker. L'installeur choisit le binaire
correspondant à la plateforme, vérifie son SHA-256 avec le manifeste épinglé
avant extraction, n'accepte qu'une archive contenant un seul fichier régulier,
exécute `ro0t --version` et installe le résultat de façon atomique. Au
lancement, le lanceur vérifie le registre npm (2,5 s maximum, échec silencieux
hors ligne) et, si une version plus récente est publiée, télécharge le paquet
npm, contrôle son intégrité `sha512`, lit le `release-manifest.json` qu'il
contient, télécharge l'archive de release correspondante, vérifie son SHA-256,
l'extrait, exige `ro0t <version>` puis remplace le binaire dans `vendor/`.
`ro0t --version` et `ro0t --help` restent hors ligne. La mise à jour
automatique se désactive avec `ro0t config --key auto_update --value false`
ou `RO0T_NO_AUTO_UPDATE=1`. Le lanceur transmet args/stdout/stderr/code de
sortie/signaux au binaire Rust.

Désinstallation :

```powershell
npm uninstall -g ro0t-cli
```

Mise à jour : à partir de la version `0.1.6`, le lanceur installe
automatiquement une nouvelle release publiée au prochain lancement (une
installation `0.1.5` ou antérieure exige une dernière fois
`npm update -g ro0t-cli`) ; `ro0t update` consulte le registre npm et affiche
la version disponible ; `npm update -g ro0t-cli` resynchronise le paquet npm
complet (lanceur et scripts).

Sur Windows, si `ro0t` n'est pas reconnu dans un nouveau terminal, vérifiez
le préfixe global avec `npm config get prefix` (souvent
`%APPDATA%\npm`) ; ne modifiez pas le PATH manuellement si l'installation
globale fonctionne déjà. Les erreurs courantes et le comportement de
l'installeur sont détaillés dans [docs/INSTALLATION.md](docs/INSTALLATION.md);
l'architecture, le modèle de vérification et le statut des plateformes dans
[docs/DISTRIBUTION.md](docs/DISTRIBUTION.md).

Les builds et tests natifs (Rust, npm installateur/lanceur E2E) ont réussi
dans GitHub Actions pour `windows-x64` et `linux-x64` ; `windows-arm64` et
`linux-arm64` sont compilés en multiplateforme et empaquetés par le même
workflow. La release GitHub `v0.1.6` et le paquet npm `ro0t-cli@0.1.6`
correspondants sont publiés. macOS reste non distribué.

### Compiler depuis les sources

Pour le développement local, installer Git et Rust stable depuis
<https://rustup.rs/>, puis cloner et compiler le dépôt :

```powershell
git clone https://github.com/Igor9944/Ro0t_h4ck.git
Set-Location .\Ro0t_h4ck
cargo build --release -p ro0t_cli --bin ro0t
.\target\release\ro0t.exe doctor
```

Sous Linux ou macOS, le binaire compilé se trouve à
`target/release/ro0t`; utilisez `cargo build --release -p ro0t_cli --bin ro0t`.

Sans publier, on peut tester l'installeur avec un binaire et un manifeste
temporaires (tests automatisés) :

```powershell
cargo build --release -p ro0t_cli --bin ro0t
$env:RO0T_TEST_BINARY = "$PWD\target\release\ro0t.exe"
$env:RO0T_TEST_PLATFORM = "win32"
$env:RO0T_TEST_ARCH = "x64"
npm test --prefix npm/ro0t-cli
```

### Documentation technique actuelle

- [Démarrage rapide](docs/GETTING_STARTED.md)
- [Installation npm](docs/INSTALLATION.md)
- [Distribution npm et builds](docs/DISTRIBUTION.md)
- [Préparer une release](docs/RELEASING.md)
- [Référence CLI](docs/CLI_REFERENCE.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Découverte réseau](docs/NETWORK_DISCOVERY.md)
- [TCP Connect](docs/TCP_SCANNING.md)
- [Base de données](docs/DATABASE.md)
- [Rapports](docs/REPORTS.md)
- [Suivi de l'implémentation](docs/IMPLEMENTATION_STATUS.md)
- [Modèle de sécurité](docs/SECURITY_MODEL.md)
- [Support plateforme](docs/PLATFORM_SUPPORT.md)

### Vérifications pour les développeurs

Depuis la racine du dépôt :

```bash
# Formater le code
cargo fmt --all -- --check

# Vérifier le workspace
cargo check --workspace

# Exécuter les vérifications Clippy
cargo clippy --workspace --all-targets -- -D warnings

# Exécuter les tests Rust (y compris le help sans argument)
cargo test --workspace

# Compiler l'application
cargo build --workspace --release

# Afficher les capacités détectées
cargo run -p ro0t_cli --bin ro0t -- doctor
```

Tests npm, avec le binaire natif réel pour l'installeur et le lanceur :

```powershell
npm test --prefix npm/ro0t-cli
$env:RO0T_TEST_BINARY = "$PWD\target\release\ro0t.exe"
$env:RO0T_TEST_PLATFORM = "win32"
$env:RO0T_TEST_ARCH = "x64"
npm test --prefix npm/ro0t-cli
```

Sans `RO0T_TEST_BINARY`, les tests natifs d'installateur/lanceur sont
ignorés ; les tests unitaires npm restent exécutés.

Le workflow GitHub Actions `.github/workflows/ci.yml` exécute ces mêmes étapes
sur Ubuntu et Windows pour les pull requests et les pushes sur `main`, ainsi
que les tests npm et la construction/validation des quatre archives de
distribution. `.github/workflows/release.yml` s'exécute sur un tag de version
et build/teste les quatre cibles natives avant de créer une release brouillon.

---

## 17. Contribution

Les contributions sont les bienvenues lorsque les règles du dépôt seront publiées.

Les contributions pourront notamment concerner :

- les moteurs réseau ;
- les signatures de services ;
- les tests de protocoles ;
- la compatibilité multiplateforme ;
- l'interface CLI et TUI ;
- les rapports ;
- les améliorations de documentation.

Toute contribution doit :

1. respecter l'architecture et les interfaces existantes ;
2. inclure des tests adaptés ;
3. documenter les limitations ;
4. respecter les licences des dépendances et données ;
5. ne pas introduire de comportement destructif ou non autorisé.

Avant de contribuer, consulter les consignes du dépôt et ouvrir une discussion sur les changements importants.

---

## 18. Licence

Le dépôt utilise la licence MIT.

Les licences des bibliothèques, bases de signatures, règles et sources de données devront être vérifiées individuellement. Le projet ne doit pas incorporer de code ou de données dont les conditions de redistribution ne sont pas respectées.

---

## Conclusion

**Ro0t_CLI veut rendre le scanning réseau plus accessible sans simplifier à l'excès la réalité technique.**

Un débutant doit pouvoir choisir une opération, définir une cible, sélectionner un profil et comprendre les résultats sans connaître toutes les commandes, options ou scripts d'un outil spécialisé.

Un utilisateur avancé doit pouvoir accéder aux paramètres détaillés, contrôler le périmètre, examiner les preuves et personnaliser ses analyses.

Le projet poursuit donc deux objectifs complémentaires : faciliter l'utilisation des outils de scan et développer un moteur réseau Rust indépendant, modulaire et multiplateforme.

**Choisir. Configurer. Vérifier. Scanner. Comprendre.**

*Ro0t_CLI — Network scanning made accessible.*

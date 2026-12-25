# Ro0t Security Console

**Ro0t Security Console** est l'interface locale de Ro0t (`ro0t dashboard`),
servie par le binaire Rust sur `http://127.0.0.1:3000` par défaut. Le serveur
écoute **uniquement sur le loopback** (`127.0.0.1`) et ne peut pas être exposé
sur le réseau. Les sondes actives ciblent le loopback par défaut ; les cibles
LAN privées ne sont autorisées que sur opt-in explicite (`allow_lan=true` et
`confirm_authorized=true`).

Ce document décrit le comportement réel de la console v1.0 (Lots 1 à 7,
intégrée à la branche `main`, validée par la CI Ubuntu et Windows le
2026-12-25, non publiée dans `0.1.6`). Les 14 modules de la
spécification sont fonctionnels.

- Vue d'ensemble et installation : [README.md](../README.md)
- Guide CLI : [GUIDE_UTILISATION.md](GUIDE_UTILISATION.md)
- Référence des commandes : [CLI_REFERENCE.md](CLI_REFERENCE.md)
- Modèle de sécurité : [SECURITY_MODEL.md](SECURITY_MODEL.md)
- Base de données : [DATABASE.md](DATABASE.md)
- Audit de parité Nmap : [AUDIT_PARITE_NMAP.md](AUDIT_PARITE_NMAP.md)

---

## Sommaire

1. [Démarrage, tray et arrêt](#1-démarrage-tray-et-arrêt)
2. [Sécurité de la console locale](#2-sécurité-de-la-console-locale)
3. [Premier usage pas à pas](#3-premier-usage-pas-à-pas)
4. [Modules de la console](#4-modules-de-la-console)
5. [Tâches en arrière-plan et persistance](#5-tâches-en-arrière-plan-et-persistance)
6. [Paramètres, stockage et fichiers](#6-paramètres-stockage-et-fichiers)
7. [API locale](#7-api-locale)
8. [Limites](#8-limites)
9. [Dépannage](#9-dépannage)
10. [Développement et tests](#10-développement-et-tests)

---

## 1. Démarrage, tray et arrêt

### 1.1 Lancer la console

```powershell
ro0t dashboard
```

```sh
ro0t dashboard --port 3000 --no-open
```

| Option | Défaut | Rôle |
|---|---|---|
| `--port <PORT>` | `3000` | Port d'écoute sur `127.0.0.1` ; `0` = port éphémère choisi par l'OS ; si le port est occupé, les ports suivants sont essayés jusqu'à `port + 10` |
| `--no-open` | non | N'ouvre pas le navigateur (utile en terminal distant, CI ou test) |

`ro0t dashboard` démarre le service **en arrière-plan** (processus détaché
`ro0t __serve`), attend le fichier d'exécution (jusqu'à 12 s), affiche un
bandeau puis ouvre le navigateur. Le terminal peut ensuite être fermé :

```text
Ro0t Security Console
  Service  : démarré en arrière-plan (persistant)
  URL      : http://127.0.0.1:3000/#ro0t_token=<jeton>
  Écoute   : 127.0.0.1:3000 (loopback uniquement)
  Tray     : icône dans la zone de notification
  Arrêt    : icône tray → « Quitter Ro0t », ou `ro0t stop`
  Sécurité : jeton de session requis; ne partagez pas cette URL.
  Note     : fermer le navigateur n'arrête ni le service ni les scans actifs.

Le service continue en arrière-plan; ce terminal peut être fermé.
```

- Le navigateur s'ouvre automatiquement (sauf `--no-open`) sur l'URL contenant
  le jeton de session dans le fragment `#ro0t_token=...`.
- Le jeton est **unique à chaque lancement** : relancer le service invalide
  l'ancien jeton et les onglets ouverts basculent sur l'écran de verrouillage.
- Si le port demandé est occupé, la console bascule sur le port suivant libre
  et affiche `Note : port 3000 occupé, bascule sur 3001`.
- Si une console Ro0t est **déjà en cours d'exécution** (fichier d'exécution
  valide et serveur vivant), `ro0t dashboard` réutilise l'instance existante
  (`Service : déjà actif, instance existante réutilisée`) et rouvre son URL. Il
  n'y a jamais deux instances simultanées.
- Un fichier d'exécution périmé (crash ou arrêt forcé du processus) est détecté
  par une vérification de santé et remplacé au lancement suivant.

### 1.2 Icône de zone de notification (tray)

- **Windows** : icône tray native. Clic gauche ou entrée « Ouvrir » : rouvre le
  tableau de bord dans le navigateur. Le menu affiche l'état du service
  (version, port, nombre de scans actifs) ; « Quitter Ro0t » ouvre une
  confirmation listant les scans actifs (`N scan(s) actif(s) seront
  interrompu(s)`) avant l'arrêt.
- **Linux et macOS** : pas d'icône tray native dans cette version ; le service
  démarre quand même et reste accessible par l'URL et `ro0t stop`. Le bandeau
  l'indique (`icône tray native indisponible...`).
- Fermer le navigateur n'arrête **ni le service ni les scans actifs** ; cliquer
  à nouveau sur l'icône (ou relancer `ro0t dashboard`) rouvre le tableau de
  bord.

### 1.3 Arrêter la console

Trois moyens équivalents :

1. **Icône tray → « Quitter Ro0t »** (Windows) ou **bouton `Quitter Ro0t`**
   dans l'interface : la confirmation liste les scans actifs et permet
   d'annuler chaque tâche ou de choisir **`Interrompre et quitter`**. Le
   serveur refuse un arrêt sans `force` (HTTP 409 `active_jobs`) tant que des
   tâches sont actives.
2. **`ro0t stop`** depuis un terminal :

   ```powershell
   ro0t stop            # refuse si des tâches sont actives
   ro0t stop --force    # annule les tâches actives puis arrête la console
   ```

   Messages possibles : `Console Ro0t arrêtée (port <port>).`, complété par
   `<n> tâche(s) active(s) interrompue(s).` si des tâches ont été annulées ;
   `<n> tâche(s) active(s) sur la console locale (port <port>); utilisez
   \`ro0t stop --force\` pour les interrompre` en cas de refus ; `Aucune console
   Ro0t à arrêter: <détail>.` si rien ne tourne.
3. **Ctrl+C** dans un terminal exécutant le service au premier plan : arrête
   proprement le serveur, annule puis attend les tâches (grâce maximale de
   10 secondes ; au-delà, elles sont marquées `interrupted`).

Dans tous les cas :

- les tâches actives sont annulées (ou marquées `interrupted` après la grâce
  de 10 s) ;
- les scans, résultats et l'historique restent dans SQLite ;
- le fichier d'exécution `console-runtime.json` est supprimé s'il appartient à
  l'instance arrêtée ;
- le jeton de session est invalidé ;
- aucun processus orphelin n'est laissé (service et tray sont arrêtés
  ensemble).

### 1.4 Démarrage automatique optionnel (autostart)

Désactivé par défaut. Commandes :

```text
ro0t autostart status     # défaut
ro0t autostart enable
ro0t autostart disable
```

| Plateforme | Mécanisme | Emplacement |
|---|---|---|
| Windows | Valeur HKCU Run (session utilisateur, sans élévation) | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, valeur `Ro0tSecurityConsole` = `"<exe>" __serve` |
| Linux | Fichier XDG autostart | `$XDG_CONFIG_HOME` ou `~/.config/autostart/ro0t-console.desktop` |
| macOS | LaunchAgent (`RunAtLoad`) | `~/Library/LaunchAgents/com.ro0t.console.plist` |
| Autre | Non supporté (`supported=false`) | — |

`GET /api/v1/service/autostart` expose le même état (`supported`, `enabled`,
`mechanism`, `location`, `note`) ; `PUT` permet de l'activer ou le désactiver
depuis les Paramètres.

---

## 2. Sécurité de la console locale

- **Écoute strictement loopback** : le serveur n'écoute que sur `127.0.0.1`
  (IPv4). Aucune interface réseau externe n'est ouverte.
- **Jeton de session par lancement** : 64 caractères hexadécimaux aléatoires
  (deux UUID v4). L'URL l'ouvre via le fragment `#ro0t_token=...`, qui n'est
  jamais envoyé au serveur ; l'interface le retire immédiatement de l'URL et le
  conserve uniquement dans `sessionStorage` de l'onglet (repli mémoire).
- **API protégée** : toutes les routes `/api/v1/*` exigent l'en-tête
  `X-Ro0t-Token` (comparaison à temps constant), sauf `GET /api/v1/health` qui
  renvoie uniquement un condensé minimal (`status`, `service`, `version`,
  `instance_id`). Le WebSocket `/ws` exige `?token=<jeton>`.
- **Validation Host et Origin** : seuls `127.0.0.1:<port>` et
  `localhost:<port>` (et les origines `http://` correspondantes) sont acceptés,
  ce qui bloque le DNS rebinding et les requêtes inter-sites. Aucun en-tête
  CORS permissif n'est émis.
- **En-têtes de sécurité** sur toutes les réponses : `X-Content-Type-Options:
  nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`,
  `Permissions-Policy: camera=(), microphone=(), geolocation=()`,
  `Cache-Control: no-store`, et une `Content-Security-Policy` restrictive.
- **Corps de requête limité à 64 Kio** ; les routes inconnues sous `/api/*`
  renvoient une erreur JSON 404.
- **Confirmation en deux temps** : le lancement d'un scan exige d'abord
  `POST /api/v1/scan-plans` (aperçu validé + jeton de confirmation à usage
  unique, valable 10 minutes, 64 plans en attente maximum), puis
  `POST /api/v1/jobs` avec ce jeton.
- **Périmètre imposé côté serveur** : politique `loopback_only` par défaut
  (`422 target_not_allowed` hors loopback). Opt-in LAN explicite :
  `allow_lan=true` **et** `confirm_authorized=true` → politique
  `authorized_private_lab` et audit `authorized_lan_scan_queued`. Les cibles
  publiques restent refusées. Méthode `connect` uniquement (`422
  unsupported_method` sinon) ; pas de SYN/raw ni d'évasion.
- **Scripts NSE** : trois scripts intégrés en lecture seule, scripts Lua
  personnalisés exécutés en bac à sable (128 Kio max, sortie 8 000 caractères
  max), audit `nse_script_executed`.
- **Clé IA backend uniquement** : stockée chiffrée (XChaCha20-Poly1305) dans le
  répertoire de données, jamais renvoyée ni journalisée en clair
  (`[clé masquée]` dans les erreurs), jamais dans `config.toml`. Le contexte de
  scan n'est envoyé à NVIDIA qu'après activation explicite.
- **Journal d'audit** : `audit.jsonl` dans le répertoire de données (scans LAN
  autorisés, scripts NSE, changements IA, suppressions). Aucun secret.
- **Arrêt protégé** : `POST /api/v1/system/shutdown` exige le jeton ; sans
  `force`, il répond `409 active_jobs` tant que des tâches sont actives.
- **Fichier d'exécution** : `console-runtime.json` contient le jeton de
  session, le port, le PID, l'identifiant d'instance et la version ;
  permissions `0600` sous Unix ; il est supprimé à l'arrêt propre. Ne le
  partagez pas et ne le versionnez pas.

Le détail du modèle de sécurité figure dans [SECURITY_MODEL.md](SECURITY_MODEL.md).

---

## 3. Premier usage pas à pas

1. Lancer `ro0t dashboard`.
2. Le navigateur s'ouvre sur `http://127.0.0.1:3000/#ro0t_token=...` ;
   l'interface retire le jeton de l'URL et affiche l'**Accueil**.
3. Ouvrir **Discovery / Scanner réseau** pour une découverte loopback, ou
   **Scanner de ports** pour un scan TCP.
4. Choisir la cible (`127.0.0.1`, `::1` ou `localhost`), le profil (6 profils
   intégrés, profil personnalisé, ou profil enregistré) et les options
   (protocole, ports exclus, timeout, concurrence, retries, délai, détection de
   services/OS, scripts NSE).
5. L'aperçu du plan affiche la cible, le profil, les ports, la politique et un
   jeton de confirmation valable 10 minutes.
6. Confirmer : la tâche est créée (`202 Accepted`), progresse en temps réel via
   WebSocket.
7. Naviguer ou fermer l'onglet : la tâche continue côté serveur. La page
   **Tâches** permet de suivre, annuler ou inspecter une tâche.
8. Retrouver le résultat dans **Historique** (filtres, comparaison, archivage,
   suppression), **Exploration des hôtes**, **Exploration des services** ou
   **Rapports** (7 formats).
9. Optionnel : configurer **Gestion des fournisseurs IA** puis **Ro0t AI Hub**
   pour analyser un scan après activation explicite du contexte.
10. Quitter proprement via tray → **`Quitter Ro0t`** ou `ro0t stop`.

Si vous ouvrez l'URL sans jeton (ou après un redémarrage du service), l'écran
de verrouillage permet de coller l'URL complète affichée dans le terminal ou
uniquement le jeton.

---

## 4. Modules de la console

14 modules répartis en 5 sections (plus la page **Tâches** `/jobs`) :

| Section | Module | Route | État |
|---|---|---|---|
| Vue d'ensemble | **Accueil** | `/` | Actif |
| Découverte & analyse | **Découverte réseau** | `/network/discovery` | Actif |
| Découverte & analyse | **Scanner réseau** | `/network/scanner` | Actif |
| Découverte & analyse | **Scanner de ports** | `/port-scanner` | Actif |
| Découverte & analyse | **Exploration des hôtes** | `/hosts` | Actif |
| Découverte & analyse | **Exploration des services** | `/services` | Actif |
| Découverte & analyse | **Scripts NSE** | `/nse` | Actif |
| Découverte & analyse | **Constructeur de scans personnalisés** | `/scan-builder` | Actif |
| Intelligence | **Ro0t AI Hub** | `/ai-hub` (alias `/assistant`) | Actif |
| Activité | **Historique** | `/history` | Actif |
| Activité | **Rapports** | `/reports` | Actif |
| Intelligence | **Gestion des fournisseurs IA** | `/ai-providers` | Actif |
| Système | **Paramètres** | `/settings` | Actif |
| Système | **Stockage local** | `/storage` | Actif |
| Activité | Tâches (gestionnaire central) | `/jobs` | Actif |

### 4.1 Accueil

- État de la console (version, port, PID, instance, uptime, schéma SQLite,
  politique de cible, chemins, état d'embarquement de l'interface).
- Cartes de synthèse : scans, tâches, tâches actives, dernier résultat, état
  des capacités (`/api/v1/capabilities`, parité Nmap honnête, état tray).
- **Tâches actives**, **Dernier résultat**, **Activité récente**, accès rapides.

### 4.2 Découverte réseau

- Affiche les interfaces locales (`GET /api/v1/network/interfaces`).
- Lance une **découverte d'hôtes** (`host_discovery`) ou une découverte réseau
  (`discovery`) sur le loopback par défaut. Pour une cible LAN privée, l'écran
  exige la case d'autorisation (`allow_lan` + `confirm_authorized`) et rappelle
  que seuls les réseaux autorisés doivent être testés.
- Les sondes restent la découverte d'hôtes / TCP connect existantes ; aucune
  sonde brute.

### 4.3 Scanner réseau

- Vue synthétique des hôtes et services observés (`/hosts`, `/services`) et
  lancement d'un scan réseau (profils `discovery`, `quick`, `standard`, `top100`,
  `full`, `service`, personnalisé ou enregistré).
- Affiche la politique (`loopback_only` ou `authorized_private_lab`) et les
  avertissements associés.

### 4.4 Scanner de ports

- Lance des tâches `tcp_scan`, `udp_scan` ou `service_scan` (selon protocole et
  détection choisis) avec aperçu obligatoire avant lancement.
- Profils intégrés : `quick` (Rapide), `standard` (Standard), `top100`,
  `full` (65 535 ports TCP), `service` (Services), `discovery` (Découverte) ;
  `custom` (ports requis) ou profil enregistré.
- Options : timeout (`1..30000` ms), concurrence (`1..64`), retries, délai,
  résolution DNS, détection de services/OS (partielles), cible(s), cibles
  exclues, ports exclus.
- Le jeton de confirmation est à usage unique ; toute modification ou relance
  de l'aperçu en génère un nouveau.

### 4.5 Exploration des hôtes

- Liste les hôtes issus des résultats persistés (`GET /api/v1/hosts`) avec
  recherche et détail (ports ouverts, services, dernière observation).
- Filtre par scan ou période selon les paramètres exposés par l'API.

### 4.6 Exploration des services

- Liste les services détectés (`GET /api/v1/services`) : adresse, port,
  protocole, nom de service, produit/version/bannière éventuels.
- Propose le lancement d'une analyse ciblée (`service_scan` / `nse_scan`) avec
  aperçu et confirmation.

### 4.7 Scripts NSE

- Catalogue : 3 scripts intégrés en lecture seule (`ro0t-http-title`,
  `ro0t-http-headers`, `ro0t-service-banner`) + scripts Lua personnalisés.
- Édition/création/suppression de scripts personnalisés (identifiant 1..64
  caractères sans séparateur de chemin, source ≤ 128 Kio contenant `action` et
  `portrule`). Suppression d'un script intégré refusée (403 `builtin_script`).
- Exécution unitaire (`POST /api/v1/nse/run`) sur un hôte/port avec paramètres
  optionnels ; sortie bornée à 8 000 caractères ; audit.
- Limites et compatibilité Nmap affichées dans l'interface (`limits`).

### 4.8 Constructeur de scans personnalisés

- Compose toutes les options d'un scan (type de tâche, cibles, exclusions,
  profil/protocole/ports, timeouts, retries, délai, DNS, détections, scripts,
  catégories/arguments, intensité, IP source) et produit un aperçu validé +
  confirmation.
- Gestion des **profils enregistrés** (`/api/v1/profiles`) et des **groupes de
  cibles** (`/api/v1/target-groups`) : création, modification, suppression. Les
  6 profils intégrés ne sont pas modifiables/supprimables.

### 4.9 Ro0t AI Hub

- Conversations locales multi-fils (créer, renommer, supprimer), historique des
  messages, envoi de messages avec ou sans contexte de scan.
- **Activation explicite** requise avant tout envoi de contexte de scan à
  NVIDIA : sélection des scans à partager (bornée par l'API), confirmation
  claire du mode cloud ; les erreurs sont rédactionnées et le mode hors ligne
  reste disponible sans clé.
- Aucun scan n'est lancé et aucune action système n'est exécutée par l'IA.
- Boutons de suppression de conversation et de purge des données IA
  (`DELETE /api/v1/ai/data`, clé conservée).

### 4.10 Historique

- Liste filtrable des résultats (`GET /api/v1/scans?limit&kind&state&query&
  archived&from_unix_ms&to_unix_ms`) : type, état, recherche, archivés,
  période.
- Détail d'un scan : configuration, résumé, hôtes, ports, services, résultat
  brut.
- **Archivage / étiquetage** (`PATCH /api/v1/scans/{id}`) et **suppression**
  (`DELETE /api/v1/scans/{id}`).
- **Comparaison** de deux scans (`GET /api/v1/scans/compare?left=&right=`) :
  hôtes et ports ajoutés/retirés/modifiés, services changés.

### 4.11 Rapports

- Génération et aperçu d'un rapport pour un scan dans **7 formats** :
  `json`, `txt` (text), `html`, `xml`, `nmap` (texte de style Nmap),
  `gnmap` (grepable), `csv`.
- Filtre d'hôte optionnel (`host=`) et téléchargement (`download=true`) ;
  nom `ro0t-scan-<id>.<ext>`.

### 4.12 Paramètres

- Réglages de la console via `GET/PUT /api/v1/settings` (`default_profile`,
  `default_timeout_ms`, `default_concurrency`, `auto_update`, etc.) — mêmes
  validation et fichier `config.toml` que la CLI ; valeurs invalides refusées
  (`400 invalid_setting`).
- **Service** : état et activation/désactivation de l'autostart
  (`/api/v1/service/autostart`), affichage du mécanisme et de l'emplacement.
- **IA** : mode activé/hors ligne, endpoint, mode de modèle (`auto`/`manual`),
  clé masquée avec possibilité de tester, modifier ou supprimer (jamais
  affichée en clair).

### 4.13 Gestion des fournisseurs IA

- Configuration du fournisseur (NVIDIA en priorité ; endpoints compatibles
  OpenAI, endpoint `https://` ou `http://` loopback strict uniquement).
- Saisie de la clé API côté backend (stockée chiffrée), test de connexion,
  récupération dynamique du catalogue de modèles (`GET /{base}/models`).
- Mode **automatique** : sélection du meilleur modèle par score (Nemotron 3.5
  Bolt favorisé) ; mode **manuel** : choix restreint au catalogue découvert.
- Affichage du résultat du dernier test (statut, message rédactionné), de
  l'indice de clé et du modèle résolu.

### 4.14 Stockage local

- Statistiques : scans, tâches, résultats, préférences, conversations,
  taille de la base (`.db` + `-wal` + `-shm`), version du schéma (v3), chemins.
- Présence du fichier d'exécution, du coffre de clé et du journal d'audit,
  avertissements associés.
- Actions de purge IA et note de rétention (pas de purge automatique).

---

## 5. Tâches en arrière-plan et persistance

- **Types de tâches** (`kind`) : `tcp_scan`, `udp_scan`, `host_discovery`,
  `service_scan`, `os_scan`, `complete_scan`, `nse_scan`.
- **Identifiant** : UUID v4 par tâche, conservé en SQLite avec sa création, son
  démarrage, sa fin, sa progression, sa configuration et son résultat.
- **Survie à la navigation, à la fermeture du navigateur et du terminal** :
  les tâches s'exécutent dans le service en arrière-plan ; fermer l'onglet ou
  le terminal ne les interrompt pas. Rouvrir le tableau de bord réaffiche
  l'état courant.
- **Reprise au démarrage** : si le processus s'arrête brutalement, les tâches
  encore `queued`, `running` ou `cancelling` sont marquées `interrupted` à
  l'ouverture suivante de la base (`mark_interrupted_jobs`). Elles ne sont pas
  relancées automatiquement.
- **Annulation** : coopérative ; les observations déjà reçues sont conservées et
  persistées ; les ports non atteints ne sont pas inventés `Closed`.
- **Arrêt du serveur** : sans `force`, refusé (`409 active_jobs`) si des tâches
  sont actives ; avec `force`, annulation puis attente jusqu'à 10 s, puis
  marquage `interrupted`.
- **Résultats** : chaque tâche terminée produit un résultat structuré
  (`scan_results`) exploité par l'historique, la comparaison, les rapports, les
  explorations et l'IA.
- **Rétention** : pas de purge automatique ; listes API bornées (tâches :
  `?limit=` 1..200, défaut 50 ; scans : `?limit=` 1..1000, défaut 100).

---

## 6. Paramètres, stockage et fichiers

La console réutilise la **même base SQLite** (`roothacker.db`) et le **même
fichier de configuration** (`config.toml`) que la CLI :

| Élément | Chemin par défaut | Surcharge |
|---|---|---|
| Base SQLite | `<données>/Ro0t_CLI/roothacker.db` | `RO0T_CLI_DB_PATH` |
| Configuration | `<données>/Ro0t_CLI/config.toml` | `RO0T_CLI_CONFIG_PATH` |
| Fichier d'exécution | `console-runtime.json` dans le répertoire de la base | `RO0T_CONSOLE_RUNTIME_PATH` |
| Coffre de clé IA | `ai-secret.bin` + `ai-vault.key` dans le répertoire de données | — |
| Journal d'audit | `audit.jsonl` dans le répertoire de données | — |
| Scripts NSE personnalisés | répertoire NSE de données (`<nse_dir>/<id>.lua`) | — |

Le schéma SQLite passe en **version 3** (voir [DATABASE.md](DATABASE.md)) et
ajoute `scan_results`, `scan_profiles`, `target_groups`, `conversations`,
`messages` et `ai_providers`. Les scans créés par la CLI restent visibles dans
la console et inversement.

La console n'expose pas de commande de sauvegarde, restauration ou purge
intégrale : sauvegardez `roothacker.db` (et, si présents, `-wal`/`-shm`) hors
processus en cours, ou utilisez `RO0T_CLI_DB_PATH` pour isoler des tests.

---

## 7. API locale

Toutes les routes sont sous `http://127.0.0.1:<port>`. Sauf `GET
/api/v1/health`, elles exigent l'en-tête `X-Ro0t-Token: <jeton>` ; les erreurs
renvoient un JSON `{"error":{"code":"...","message":"..."}}`.

### 7.1 Système et état

| Méthode | Route | Rôle |
|---|---|---|
| `GET` | `/api/v1/health` | Santé minimale (sans jeton) |
| `GET` | `/api/v1/status` | État complet (version, PID, port, uptime, schéma, scans, tâches, chemins) |
| `GET` | `/api/v1/capabilities` | Plateforme, tray, parité Nmap (9 lignes), 14 modules, méthodes brutes, sécurité, notes |
| `GET` | `/api/v1/network/interfaces` | Interfaces locales (passif) |
| `GET` | `/api/v1/audit` | Journal d'audit |
| `GET` | `/api/v1/settings` / `PUT` | Configuration (`config.toml`) |
| `GET` | `/api/v1/service/autostart` / `PUT` | État / activation du démarrage automatique |
| `GET` | `/api/v1/storage` | Informations de stockage et rétention |
| `POST` | `/api/v1/system/shutdown` | `{"force": false}` ; `409 active_jobs` si tâches actives |
| `GET` | `/ws?token=<jeton>` | WebSocket : `snapshot`, `job_updated`, `scan_event`, `resync` |

### 7.2 Plans, tâches et scans

| Méthode | Route | Rôle |
|---|---|---|
| `POST` | `/api/v1/scan-plans` | Valide un plan (legacy ou unifié : `kind`, `target`/`targets`, `exclude_targets`, `allow_lan`, `confirm_authorized`, `profile`, `ports`, `exclude_ports`, `protocol`, `timeout_ms`, `max_concurrency`, `retries`, `delay_ms`, `resolve_dns`, `service_detection`, `os_detection`, `scan_method`, `scripts`, `script_categories`, `script_args`, `intensity`, `source_ip`) → `confirmation_token` + aperçu |
| `GET` | `/api/v1/jobs?limit=N` | Liste des tâches |
| `POST` | `/api/v1/jobs` | Crée une tâche depuis `{"confirmation_token":"..."}` (`202 Accepted`) |
| `GET` | `/api/v1/jobs/{id}` | Détail d'une tâche |
| `POST` | `/api/v1/jobs/{id}/cancel` | Annule une tâche active (`409 job_not_active` sinon) |
| `GET` | `/api/v1/scans?limit&kind&state&query&archived&from_unix_ms&to_unix_ms` | Liste filtrée des résultats |
| `GET` | `/api/v1/scans/compare?left=<id>&right=<id>` | Comparaison de deux scans |
| `GET` | `/api/v1/scans/{id}` | Détail d'un scan |
| `PATCH` | `/api/v1/scans/{id}` | Archive / étiquette (`archived`, `label`) |
| `DELETE` | `/api/v1/scans/{id}` | Supprime un scan |
| `GET` | `/api/v1/hosts` | Hôtes observés |
| `GET` | `/api/v1/services` | Services observés |
| `GET` | `/api/v1/reports/{id}?format=...&download=true&host=...` | Rapport (`json`, `text`, `html`, `xml`, `normal`, `grepable`, `csv`) |

### 7.3 Profils, groupes de cibles et NSE

| Méthode | Route | Rôle |
|---|---|---|
| `GET` / `POST` | `/api/v1/profiles` | Liste / création d'un profil |
| `GET` / `PUT` / `DELETE` | `/api/v1/profiles/{id}` | Détail / mise à jour / suppression (intégrés protégés) |
| `GET` / `POST` | `/api/v1/target-groups` | Liste / création d'un groupe |
| `PUT` / `DELETE` | `/api/v1/target-groups/{id}` | Mise à jour / suppression |
| `GET` | `/api/v1/nse/scripts` | Catalogue, dossier, catégories, limites |
| `POST` | `/api/v1/nse/scripts` | Création d'un script personnalisé |
| `GET` / `PUT` / `DELETE` | `/api/v1/nse/scripts/{id}` | Détail / mise à jour / suppression (`403 builtin_script`) |
| `POST` | `/api/v1/nse/run` | Exécute un script sur un hôte/port |

### 7.4 IA

| Méthode | Route | Rôle |
|---|---|---|
| `GET` | `/api/v1/ai/status` | État IA, clé configurée, mode hors ligne, divulgations |
| `GET` / `PUT` | `/api/v1/ai/provider` | Configuration du fournisseur |
| `POST` / `DELETE` | `/api/v1/ai/key` | Enregistre (chiffrée, jamais renvoyée) / supprime la clé |
| `POST` | `/api/v1/ai/test` | Teste la connexion et récupère les modèles |
| `GET` | `/api/v1/ai/models` | Catalogue découvert et modèle résolu |
| `GET` / `POST` | `/api/v1/ai/conversations` | Liste / création de conversation |
| `GET` / `PATCH` / `DELETE` | `/api/v1/ai/conversations/{id}` | Détail / renommage / suppression |
| `GET` / `POST` | `/api/v1/ai/conversations/{id}/messages` | Historique / envoi d'un message |
| `DELETE` | `/api/v1/ai/data` | Supprime conversations et messages (clé conservée) |

Côté fournisseur, le backend appelle `GET {base}/models` et
`POST {base}/chat/completions` (champs `model`, `messages`, `temperature`,
`top_p`, `max_tokens`, `stream: false`). Aucun identifiant de modèle n'est codé
en dur.

Codes d'erreur notables : `400 invalid_profile`, `invalid_target`,
`ports_required`, `invalid_ports`, `confirmation_required`, `invalid_setting`,
`invalid_format`, `invalid_compare`, `invalid_limit`, `invalid_endpoint`,
`invalid_model_mode`, `invalid_api_key`, `invalid_nse_script`,
`context_activation_required`, `scan_selection_required`, `invalid_scan_id`,
`too_many_scans`, `empty_patch`, `invalid_record` ; `401 unauthorized` ;
`403 invalid_host`, `invalid_origin`, `builtin_script` ; `404 not_found`,
`job_not_found` ; `409 confirmation_invalid`, `confirmation_expired`,
`job_not_active`, `active_jobs`, `ai_disabled` ; `422 invalid_plan`,
`target_not_allowed`, `unsupported_method`, `too_many_targets`,
`model_unavailable`, `nse_script_not_found` (400) ; `502 provider_test_failed`,
`ai_provider_error` ; `503 shutting_down`, `ai_key_missing`, `ai_model_not_ready`.

Exemple avec `curl` (le jeton se trouve dans l'URL affichée par `ro0t
dashboard`, ou dans `console-runtime.json`) :

```sh
curl -s -H "X-Ro0t-Token: $RO0T_TOKEN" http://127.0.0.1:3000/api/v1/status
```

---

## 8. Limites

- **Parité Nmap non atteinte** : TCP Connect seul ; pas de SYN/raw, pas
  d'évasion, pas de moteur NSE complet (sous-ensemble Lua + 3 scripts
  intégrés), détection de services/OS partielle, pas de base CVE.
- **Loopback par défaut** : les cibles LAN privées exigent l'opt-in explicite
  (`allow_lan` + `confirm_authorized`) et ne doivent être utilisées que sur des
  réseaux autorisés ; les cibles publiques restent refusées.
- **Tray natif Windows uniquement** ; Linux/macOS fonctionnent sans icône
  (service accessible par URL et `ro0t stop`). Le code source macOS est
  conservé.
- **Deux tâches actives simultanées** maximum ; les autres attendent en file.
- **IA optionnelle** : testée avec un fournisseur mock local ; aucun appel live
  NVIDIA n'est automatisé. Aucune action système ni lancement de scan par l'IA.
- **Pas de sauvegarde/restauration ni purge automatique** de la base.
- **Interface servie sur IPv4 `127.0.0.1` uniquement** ; les cibles de scan
  peuvent être `::1`.
- **Interface embarquée** : build avec `RO0T_REQUIRE_CONSOLE=1` pour exiger les
  assets ; sinon page de repli (`console_embedded: false`).
- **Pas de test navigateur E2E automatisé dans le dépôt** : le build
  TypeScript/Vite, les API et un parcours manuel dans Chrome headless
  (2026-12-25 : 15 routes, scan loopback complet, jobs/historique/rapports,
  NSE, AI Hub hors ligne) sont vérifiés, sans test automatisé des parcours
  visuels.

---

## 9. Dépannage

| Symptôme / message | Cause et action |
|---|---|
| `une console Ro0t est déjà en cours d'exécution sur 127.0.0.1:<port>...` | Une instance tourne déjà : `ro0t dashboard` la réutilise ; sinon `ro0t stop` (ou `--force`) |
| `<n> tâche(s) active(s) sur la console locale (port <port>); utilisez \`ro0t stop --force\`...` | Arrêt refusé sans `--force` : annulez les tâches dans la confirmation tray/interface ou utilisez `ro0t stop --force` |
| `Aucune console Ro0t à arrêter: aucune console locale en cours d'exécution` | Aucun fichier d'exécution ou instance déjà arrêtée |
| `Aucune console Ro0t à arrêter: aucune console active sur le port <port>` | Fichier d'exécution périmé : nettoyé automatiquement |
| `Note : port <demandé> occupé, bascule sur <port>` | Port pris : utilisez l'URL affichée (le port réel y figure) |
| `aucun port disponible sur 127.0.0.1 à partir de <port>` | Les ports à partir du port demandé sont occupés : relancez avec `--port` ou `--port 0` |
| Bandeau `icône tray native indisponible...` | Normal sous Linux/macOS (ou si le tray échoue sous Windows) : le service reste accessible par URL et `ro0t stop` |
| Écran « Console arrêtée » ou « Session verrouillée » après relance | Le jeton change à chaque lancement : rouvrez l'URL complète ou collez le nouveau jeton |
| `401 unauthorized` | Jeton absent, invalide ou issu d'un lancement précédent : recopiez l'URL/jeton du terminal ou de `console-runtime.json` |
| `403 invalid_host` / `invalid_origin` | Requête avec `Host`/`Origin` non local : utilisez `http://127.0.0.1:<port>` ou `http://localhost:<port>` |
| `409 confirmation_invalid` / `confirmation_expired` | Jeton de plan déjà utilisé ou expiré (10 min) : relancez l'aperçu |
| `422 target_not_allowed` | Cible hors loopback sans opt-in (`allow_lan=true` + `confirm_authorized=true`) ou cible publique : vérifiez la cible et l'autorisation |
| `422 unsupported_method` | Seule la méthode `connect` est supportée |
| `422 too_many_targets` / `invalid_plan` | Dépassez pas 1 024 cibles, 65 535 ports, 64 scripts, timeout `1..30000` ms, concurrence `1..64` |
| `400 ports_required` | Profil `custom` sans ports : indiquez une liste de ports |
| `403 builtin_script` | Tentative de suppression d'un script NSE intégré : non supprimable |
| `409 ai_disabled` / `503 ai_key_missing` / `503 ai_model_not_ready` | Activez l'IA / enregistrez et testez une clé / résolvez un modèle |
| `400 context_activation_required` / `scan_selection_required` | Activez explicitement le partage de contexte et sélectionnez au moins un scan |
| `502 provider_test_failed` / `502 ai_provider_error` | Fournisseur injoignable ou erreur : vérifiez endpoint/clé (message rédactionné dans l'interface) |
| `l'interface non compilée` (page de repli) | Binaire compilé sans `web/console/dist` : `npm ci && npm run build` dans `web/console` puis recompilez avec `RO0T_REQUIRE_CONSOLE=1` |
| `écoute impossible` / port occupé de façon persistante | Vérifiez le port (`netstat -ano \| findstr :3000`, `ss -ltnp`), ou relancez avec `--port 3001` |
| Ports `TimedOut` nombreux | Comportement normal sur Windows pour un port fermé : augmentez le timeout |

---

## 10. Développement et tests

### 10.1 Prérequis frontend

L'interface est une application **React 19 + TypeScript + Vite 8 + Tailwind CSS
4** (`lucide-react` pour les icônes) située dans `web/console`, embarquée dans
le binaire Rust par `crates/r4-web/build.rs` (fichiers de `web/console/dist`
inclus, hors `*.map`).

```bash
cd web/console
npm ci
npm run build        # tsc --noEmit && vite build
npm run dev          # serveur de développement sur 127.0.0.1:5173, proxy /api et /ws vers 127.0.0.1:3000
npm run typecheck
```

Pour un build Rust exigeant les assets réels (recommandé, utilisé en CI et en
release) :

```bash
cd web/console && npm ci && npm run build
cd ../..
RO0T_REQUIRE_CONSOLE=1 cargo build -p ro0t_cli
```

Sans `web/console/dist`, le build Rust réussit localement mais embarque une page
de repli (`CONSOLE_EMBEDDED=false`) ; avec `RO0T_REQUIRE_CONSOLE=1`, il échoue
avec un message explicite.

En mode développement (`npm run dev`), lancez `ro0t dashboard --no-open` en
parallèle : le proxy Vite relaie `/api` et `/ws` vers le port `3000` ; ouvrez
ensuite l'URL avec le jeton du terminal.

### 10.2 Tests

- **Rust** (workspace complet, 131 tests au 2026-12-25) :

  ```bash
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```

  Couvrent notamment : démarrage loopback et arrêt propre, en-têtes de sécurité,
  refus Host/Origin/jeton, plan confirmé + tâche + scan + rapport, rejet des
  plans non loopback et des paramètres invalides, bascule de port occupé,
  client d'arrêt `ro0t stop`, refus d'une seconde instance, reprise des tâches
  interrompues, file d'attente et annulation, aller-retour SQLite et
  préférences, test CLI `ro0t dashboard` + `ro0t stop`, ainsi que les 6 tests
  d'intégration `crates/r4-web/tests/console_api.rs` : capacités/interfaces/
  audit/autostart, profils et groupes de cibles, historique/comparaison/
  rapports 7 formats, NSE (catalogue, CRUD, bac à sable, audit), coffre de clé
  IA et rédaction (aucun secret en clair sur disque), chat IA (activation
  explicite du contexte, isolement des secrets, purge).
- **Frontend** : `npm run build` dans `web/console` (vérification TypeScript et
  build Vite).
- **CI et release** : `.github/workflows/ci.yml` et
  `.github/workflows/release.yml` installent Node.js 24, exécutent `npm ci` et
  `npm run build` dans `web/console`, puis compilent et testent avec
  `RO0T_REQUIRE_CONSOLE=1`. `ci.yml` a été exécuté vert sur Ubuntu et Windows
  le 2026-12-25 (run `51843657171`) pour les Lots 1 à 7 ; `release.yml` n'a
  pas encore été déclenché pour la console.

# Référence CLI

Cette référence décrit la syntaxe, les options, les valeurs par défaut et les limites des commandes réellement disponibles dans Ro0t_CLI `0.1.6` publié, complété sur la branche `main` (validée par la CI Ubuntu/Windows, non publiée dans `0.1.6`) par la console locale v1.0 (`dashboard` en service détaché, `stop`, `autostart`). Pour les explications pas à pas, les sorties et les erreurs : [GUIDE_UTILISATION.md](GUIDE_UTILISATION.md). Pour la vue d'ensemble : [README.md](../README.md).

- `ro0t` sans sous-commande affiche l'écran d'accueil `Ro0t_h4ck` (logo terminal, fonctionnalités et commandes rapides) et renvoie le code `0` ; couleurs ANSI uniquement dans un terminal interactif (`NO_COLOR` et sorties redirigées = texte brut).
- `ro0t --help` / `-h` : aide générale ; `ro0t <commande> --help` : aide de la commande.
- `ro0t --version` / `-V` : version (`ro0t 0.1.6`).
- Sous-commandes : `doctor`, `discover`, `scan`, `analyze`, `assess`, `history`, `results`, `reports`, `config`, `ai`, `settings`, `tui`, `dashboard`, `stop`, `autostart`, `update`, `help` (plus `__serve`, commande interne masquée lancée par `dashboard`).

## Aperçu des commandes

| Commande | Fonction | Persiste dans SQLite | Confirmation |
|---|---|---|---|
| `ro0t doctor` | Diagnostic plateforme, moteurs, stockage, IA | Non | Non |
| `ro0t discover` (défaut `interfaces`) | Inventaire passif des interfaces | Non | Non |
| `ro0t discover --kind hosts` | Adresses d'interface non loopback (passif) | Non | Non |
| `ro0t discover --kind hosts --target <IP>` | Vérification TCP 22/80/443 loopback ; hors loopback `Uncertain` sans sonde | Non | Non |
| `ro0t discover --kind udp --target <IP> [--ports ...]` | Sonde UDP loopback | Non | Oui / `--yes` |
| `ro0t scan --target <IP> --kind ports ...` | Scan TCP Connect loopback | **Oui** | Oui / `--yes` |
| `ro0t scan --target <IP> --kind udp --ports ...` | Scan UDP loopback | Non | Oui / `--yes` |
| `ro0t scan --target <IP> --kind services ...` | Bannières sur ports ouverts loopback | Non | Oui / `--yes` |
| `ro0t scan --target <IP> --kind os ...` | Empreinte OS locale (compilation) | Non | Oui / `--yes` |
| `ro0t scan --target <IP> --kind vulnerabilities ...` | Constats défensifs heuristiques | Non | Oui / `--yes` |
| `ro0t scan --target <IP> --kind complete ...` | Audit loopback consolidé (TCP persisté) | **TCP uniquement** | Oui / `--yes` |
| `ro0t scan --target <IP> --kind hosts` | Disponibilité d'hôte (22/80/443 ; hors loopback `Uncertain`) | Non | Non |
| `ro0t assess --target <IP> --yes` | Évaluation défensive loopback | Non | `--yes` obligatoire |
| `ro0t history [--last N]` | Derniers scans TCP persistés | Lit | Non |
| `ro0t history --compare UUID1 UUID2` | Comparaison de deux scans TCP d'un même hôte | Lit | Non |
| `ro0t analyze --scan UUID` | Résumé d'un scan | Lit | Non |
| `ro0t results --scan UUID` | Détail d'un scan | Lit | Non |
| `ro0t reports --scan UUID --output CHEMIN [--format ...]` | Export JSON/texte/HTML sans écrasement | Lit | Non |
| `ro0t config` / `ro0t config --key K [--value V]` | Lit/écrit la configuration TOML locale | Non | Non |
| `ro0t settings` | Affiche la configuration et l'état de la clé IA (masquée) | Non | Non |
| `ro0t ai --action status\|config\|explain\|briefing` | IA optionnelle NVIDIA | Non | Oui pour les appels réseau / `--yes` |
| `ro0t tui` | Menu interactif en terminal | Selon action | Selon action |
| `ro0t dashboard [--port 3000] [--no-open]` | Démarre le service local détaché (tray inclus), attend le fichier d'exécution puis ouvre le navigateur | Scans, tâches, profils, conversations via SQLite | Jeton de confirmation en deux temps dans l'interface |
| `ro0t stop [--force]` | Arrête proprement le service local | Non (état des tâches) | `--force` requis si des tâches sont actives |
| `ro0t autostart [status\|enable\|disable]` | Démarrage automatique optionnel du service à l'ouverture de session | Non | Non |
| `ro0t update` | Vérification informative de la version npm (curl) | Non | Non |

Sur Windows PowerShell, mettez les listes de ports entre guillemets : `--ports "22,80,443"`.

## `ro0t doctor`

Aucune option. Affiche `PLATFORM`, `NETWORK CAPABILITIES`, `APPLICATION ENGINES`, `STORAGE & CONFIG`, `AI`, `SYSTEM STATUS`. Les sondes distantes, paquets bruts et capture de paquets sont `NotImplemented`.

## `ro0t discover`

```text
ro0t discover [--kind <interfaces|hosts|udp>] [--target <TARGET>] [--ports <PORTS>] [--yes]
```

| Option | Défaut | Description |
|---|---|---|
| `--kind <KIND>` | `interfaces` | `interfaces` (passif), `hosts` (adresses locales ou vérification loopback), `udp` (sonde UDP loopback) |
| `--target <TARGET>` | aucun | Adresse IP ; obligatoire pour `udp`, optionnelle pour `hosts` |
| `--ports <PORTS>` | `22,80,443,8080` | Ports UDP pour `--kind udp` |
| `--yes` | non | Confirmation explicite pour `--kind udp` |

Comportement :

- `interfaces` : aucune sonde. Nom, index, loopback/interne, MAC si exposée, IP/préfixe, sous-réseau et capacité d'adresses.
- `hosts` sans `--target` : affiche les adresses IP d'interface ni internes ni loopback avec `disponibilité : Available` (passif, aucune sonde).
- `hosts --target <IP>` : sonde TCP Connect sur `22`, `80`, `443` (timeout fixe 800 ms) si la cible est loopback → `Available` si au moins un port répond `Open` ou `Closed`, sinon `NotObserved`. Cible hors loopback → `Uncertain`, aucune sonde. `--ports` et `--yes` ignorés.
- `udp` : exige `--target` (`discover --kind udp nécessite --target`). Timeout fixe 800 ms, concurrence 16, 64 ports max, un datagramme d'un octet `0x00` par port ; confirmation ou `--yes`.

## `ro0t scan`

```text
ro0t scan --target <TARGET> [--kind <KIND>] [--profile <PROFILE>] [--ports <PORTS>]
          [--timeout-ms <MS>] [--concurrency <N>] [--yes]
```

`--target` obligatoire (adresse IP littérale). `--kind` : `ports` (défaut), `services`, `os`, `vulnerabilities`, `complete`, `udp`, `hosts`.

| Option | Défaut | Description |
|---|---|---|
| `--kind <KIND>` | `ports` | Type de scan / moteur |
| `--profile <PROFILE>` | `config.default_profile` (`quick`) | `quick`, `standard` ou `custom` |
| `--ports <PORTS>` | profil (ou `ASSESSMENT_PORTS` pour `vulnerabilities`) | Liste/plages `22,80,8000-8010` ; requis pour `udp` ; prioritaire sur `--profile` ; `--profile custom` exige `--ports` |
| `--timeout-ms <MS>` | `config.default_timeout_ms` (`800`) | `1..30000` |
| `--concurrency <N>` | `config.default_concurrency` (`16`) | `1..64` |
| `--yes` | non | Confirmation non interactive |

Profils :

- `quick` : `22, 80, 443, 3000, 5000, 8000, 8080, 8443`
- `standard` : `21, 22, 23, 25, 53, 80, 110, 139, 143, 443, 445, 3306, 3389, 5432, 5900, 6379, 8000, 8080, 8443, 9000`
- `custom` : uniquement via `--ports`

Liste fixe d'évaluation (`ASSESSMENT_PORTS`, utilisée par `assess` et défaut de `scan --kind vulnerabilities`) : `21, 22, 23, 25, 53, 80, 110, 135, 139, 443, 445, 3306, 5432, 6379`.

Comportement par `--kind` :

- `ports` : validation moteur (loopback, bornes), plan, confirmation (`--yes` ou `Confirmer ce plan local? [o/N]`), scan TCP Connect, événements, résumé `Scan ID`/durée, **persistance SQLite**. Ctrl+C annule, conserve les observations reçues et n'invente pas de `Closed`.
- `services` : contrôle loopback, plan/confirmation, TCP Connect des ports choisis, bannières assainies (128 caractères max, sondes HTTP HEAD ou `\r\n`, timeouts 800/400 ms) et signatures SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis. Non persisté.
- `os` : contrôle loopback, confirmation (`--yes` ou `Confirmer ? [o/N]`), heuristique locale de plateforme (confiance 90 %, 10 % si inconnue). Aucune sonde réseau ; options de ports/timeout ignorées ; non persisté.
- `vulnerabilities` : contrôle loopback, confirmation, TCP Connect des ports fournis ou `ASSESSMENT_PORTS`, constats pour les ports ouverts parmi `21, 22, 23, 80, 445, 3306, 5432, 6379` (IDs `ROOT-*`), remédiation affichée. Non persisté.
- `complete` : contrôle loopback, interfaces, scan TCP persistant (confirmation), services sur ports ouverts, OS local, constats défensifs. Seule la partie TCP est persistée.
- `udp` : `--ports` requis (`--ports requis pour --kind udp`), profil ignoré, 64 ports max, confirmation, un datagramme d'un octet par port ; états `Open`, `Closed`, `TimedOut`, `OpenOrFiltered`. Non persisté.
- `hosts` : vérification de disponibilité avec le timeout configuré/fourni (défaut 800 ms) ; loopback sondé sur 22/80/443 ; hors loopback `Uncertain` sans sonde. Pas de confirmation, pas de persistance ; `--ports`, `--profile`, `--concurrency`, `--yes` ignorés.

## `ro0t assess`

```text
ro0t assess --target <TARGET> --yes
```

`--yes` est obligatoire en CLI (`assess nécessite --yes pour confirmer l'évaluation défensive`). Cible loopback uniquement. Enchaîne : interfaces locales, disponibilité hôte (22/80/443, 800 ms), TCP Connect de `ASSESSMENT_PORTS` (timeout 800 ms, concurrence 14), détection de services sur ports ouverts, empreinte OS locale, constats défensifs heuristiques. Non persisté.

## `ro0t history`, `analyze`, `results`

```text
ro0t history [--last <N>]
ro0t history --compare <SCAN_UUID_1> <SCAN_UUID_2>
ro0t analyze --scan <SCAN_UUID>
ro0t results --scan <SCAN_UUID>
```

- `--last <N>` : défaut `10`, bornes `1..1000` (`--last doit être compris entre 1 et 1000`). `--compare` exige exactement deux UUID, même cible (`les deux scans doivent cibler la même adresse loopback`), et affiche chaque port de l'union des sélections sous la forme `ancien -> récent`, avec `Non observé` ou `Non sélectionné` au lieu de supposer `Closed`.
- `analyze` : état, durée, ports sélectionnés/observés, `Ouverts`, `Fermés`, `Expirés` (`TimedOut`), `Inconnus` (`Unknown`), `Non observés` (si > 0), liste des ports ouverts.
- `results` : identifiant, cible, profil, état, durée, nombre de ports sélectionnés, sélection, observations `cible:port État (ms)`.
- UUID inconnu : `scan <uuid> not found in <chemin>`.

## `ro0t reports`

```text
ro0t reports --scan <SCAN> [--format <text|json|html>] --output <OUTPUT>
```

| Option | Défaut | Description |
|---|---|---|
| `--scan <SCAN>` | obligatoire | UUID d'un scan TCP persisté |
| `--format <FORMAT>` | `text` | `text`, `json`, `html` |
| `--output <OUTPUT>` | obligatoire | Chemin de sortie ; doit ne pas exister |

Crée les répertoires parents, refuse d'écraser un fichier existant, échappe les champs HTML, affiche `Rapport créé : <chemin>`. Contient uniquement les observations TCP persistées. La TUI accepte aussi l'alias `txt`.

## `ro0t config` et `ro0t settings`

```text
ro0t config
ro0t config --key <KEY>
ro0t config --key <KEY> --value <VALUE>
ro0t settings
```

| Clé | Défaut | Validation |
|---|---|---|
| `default_profile` | `quick` | `quick` ou `standard` |
| `default_timeout_ms` | `800` | entier `1..30000` |
| `default_concurrency` | `16` | entier `1..64` |
| `ai_enabled` | `false` | booléen (`true`/`false`, `1`/`0`, `oui`/`non`, `yes`/`no`) |
| `ai_endpoint` | `https://integrate.api.nvidia.com/v1/chat/completions` | `https://...` avec hôte non vide, port valide optionnel, sans userinfo ni espace/contrôle ; ou `http://` uniquement pour `localhost`, `127.0.0.1`, `[::1]` (port valide optionnel) |
| `ai_model` | `meta/llama-3.1-8b-instruct` | non vide, 128 caractères max, sans caractère de contrôle |
| `auto_update` | `true` | booléen (lu par le lanceur npm) |

- `config` sans option liste les clés/valeurs ; `--key` seul imprime la valeur ; `--key --value` valide, enregistre et affiche `Enregistré : <clé> = <valeur>`. `--value` sans `--key` : `--value nécessite --key`. Clé inconnue : `clé de configuration inconnue: <clé> (clés valides: default_profile, default_timeout_ms, default_concurrency, ai_enabled, ai_endpoint, ai_model, auto_update)`.
- `settings` affiche le chemin, les 7 clés et `NVIDIA_API_KEY = définie (masquée)` ou `non définie`.
- Aucune clé API n'est stockée dans `config.toml`.

## `ro0t ai`

```text
ro0t ai --action <briefing|explain|status|config> [--target <TARGET>] [--yes]
```

| Action | `--target` | Réseau | Notes |
|---|---|---|---|
| `status` | ignoré | Non | Activée oui/non, endpoint, modèle, clé définie/masquée |
| `config` | ignoré | Non | Affiche les instructions sécurisées (`NVIDIA_API_KEY` + `config`) |
| `explain` | port `1..65535` | Non | Dictionnaire local hors ligne, sans clé ni activation |
| `explain` | UUID de scan | Oui (curl) | Explique un scan ; prompt affiché ; confirmation ou `--yes` |
| `briefing` | UUID de scan (obligatoire) | Oui (curl) | Briefing défensif ; prompt affiché ; confirmation ou `--yes` |

Appels réseau : exigent `ai_enabled = true`, `NVIDIA_API_KEY` non vide et sans caractères interdits (`"`, `\`, contrôle), `curl` dans le PATH, puis affichent le prompt complet avant `Confirmer ? [o/N]` (ou `--yes`). La clé est transmise à `curl` via stdin (`--config -`). Timeout `curl` : 30 s. Erreurs : `l'intégration IA est désactivée ; activez-la avec : ro0t config --key ai_enabled --value true`, `variable d'environnement NVIDIA_API_KEY absente`, `l'appel IA nécessite curl, introuvable dans PATH`, `impossible de joindre l'API NVIDIA: <stderr>`, `l'API NVIDIA a répondu avec le code HTTP <code>`, `réponse JSON invalide de l'API NVIDIA`, `réponse NVIDIA sans contenu exploitable`.

## `ro0t tui`

Aucune option ; exige un terminal interactif (`l'interface TUI nécessite un terminal interactif`). Menu texte ligne par ligne :

| Choix | Action |
|---|---|
| `1` | Interfaces locales (passif) |
| `2` | Scan TCP loopback (cible défaut `127.0.0.1`, ports vides = profil config, confirmation, persistance) |
| `3` | Scan UDP loopback (cible défaut `127.0.0.1`, ports obligatoires, confirmation) |
| `4` | Évaluation défensive loopback (`assess`, confirmation) |
| `5` | Historique (10 derniers scans) |
| `6` | Consulter et analyser un scan (UUID) |
| `7` | Exporter un rapport (UUID, format `text`/`txt`/`json`/`html`, chemin neuf) |
| `8` | Paramètres (`settings`) |
| `9` | Diagnostic (`doctor`) |
| `10` | Statut IA (NVIDIA) |
| `0` (ou `q`, `quit`, `exit`, EOF) | Quitter |

Un choix invalide affiche `Choix invalide. Entrez un nombre entre 0 et 10.`.

## `ro0t dashboard`

```text
ro0t dashboard [--port <PORT>] [--no-open]
```

| Option | Défaut | Description |
|---|---|---|
| `--port <PORT>` | `3000` | Port d'écoute sur `127.0.0.1` ; `0` = port éphémère ; si le port est occupé, le service essaie les ports suivants jusqu'à `port + 10` |
| `--no-open` | non | N'ouvre pas le navigateur |

Démarre la **Ro0t Security Console v1.0** (interface React/TypeScript embarquée dans le binaire) sous forme de **service détaché** (`ro0t __serve --port <PORT>`, sans fenêtre sous Windows), servie uniquement sur `127.0.0.1`. La commande rend la main une fois le service prêt ; le service et le tray (Windows) continuent en arrière-plan et le terminal peut être fermé.

- Si une instance saine existe déjà (fichier d'exécution valide et serveur joignable), elle est **réutilisée** : bannière `Service  : déjà actif, instance existante réutilisée`, même URL, même jeton ; le navigateur est rouvert sauf `--no-open` (une seule instance à la fois).
- Un fichier d'exécution périmé est remplacé par la nouvelle instance.
- Un jeton de session de 64 caractères hexadécimaux est généré pour ce lancement et placé dans l'URL `http://127.0.0.1:<port>/#ro0t_token=<jeton>` (fragment jamais envoyé au serveur).
- Le fichier d'exécution `console-runtime.json` est écrit à côté de la base (`0600` sous Unix) avec `instance_id`, `pid`, `port`, `token`, `started_at_unix_ms`, `version`.
- Le service attend l'écriture du fichier (jusqu'à 12 s), affiche la bannière `Ro0t Security Console` avec `Service`, `URL`, éventuellement `Note : port <demandé> occupé, bascule sur <port>`, `Écoute`, `Tray` (icône Windows, ou repli explicite sous Linux/macOS), `Arrêt`, `Sécurité`, `Note : fermer le navigateur n'arrête ni le service ni les scans actifs.`, puis `Le service continue en arrière-plan; ce terminal peut être fermé.`
- Le navigateur est ouvert sauf avec `--no-open`.
- Sous Windows, l'icône tray ouvre le tableau de bord au clic gauche ; le clic droit affiche état, scans actifs, `Ouvrir` et `Quitter Ro0t` (confirmation listant les scans actifs). Sous Linux/macOS, le service fonctionne sans icône native (avertissement `icône tray native indisponible...`).

Arrêt : icône tray → « Quitter Ro0t », bouton « Quitter Ro0t » dans l'interface, ou `ro0t stop [--force]`. Un arrêt sans `force` est refusé tant que des tâches sont actives. Le fichier d'exécution est supprimé à l'arrêt propre.

API locale : `GET /api/v1/health` est public (condensé minimal) ; toutes les autres routes exigent `X-Ro0t-Token` et valident `Host`/`Origin` (corps limité à 64 Kio, en-têtes de sécurité). La clé du fournisseur IA est stockée chiffrée côté backend, jamais exposée à l'interface. Détails complets : [CONSOLE.md](CONSOLE.md).

Erreurs possibles : `impossible de démarrer le service local Ro0t`, `impossible de lancer le service local en arrière-plan`, `impossible d'écouter sur 127.0.0.1:<port>: ...`, `aucun port disponible sur 127.0.0.1 à partir de <port>: ...`.

## `ro0t stop`

```text
ro0t stop [--force]
```

| Option | Défaut | Description |
|---|---|---|
| `--force` | non | Annule les tâches actives avant d'arrêter la console |

Lit le fichier d'exécution (`console-runtime.json`, surcharge `RO0T_CONSOLE_RUNTIME_PATH`), vérifie que l'instance enregistrée répond toujours (`/api/v1/health` + `instance_id`), puis envoie `POST /api/v1/system/shutdown` avec le jeton de session.

Messages :

- succès : `Console Ro0t arrêtée (port <port>).` et, si des tâches ont été annulées, `<n> tâche(s) active(s) interrompue(s).` ;
- tâches actives sans `--force` : `<n> tâche(s) active(s) sur la console locale (port <port>); utilisez \`ro0t stop --force\` pour les interrompre` ;
- aucune console : `Aucune console Ro0t à arrêter: aucune console locale en cours d'exécution` ou `Aucune console Ro0t à arrêter: aucune console active sur le port <port>` (fichier périmé nettoyé) ;
- jeton refusé : `jeton d'instance refusé par la console locale`.

L'arrêt attend jusqu'à 8 secondes la disparition effective du serveur, puis supprime le fichier d'exécution.

## `ro0t autostart`

```text
ro0t autostart [status|enable|disable]
```

| Action | Description |
|---|---|
| `status` (défaut) | Affiche si le démarrage automatique est supporté et activé, le mécanisme et son emplacement |
| `enable` | Active le lancement du service (`<exe> __serve`) à l'ouverture de session |
| `disable` | Désactive et retire l'entrée |

Désactivé par défaut, sans élévation de privilèges :

| Plateforme | Mécanisme |
|---|---|
| Windows | Valeur `Ro0tSecurityConsole` dans `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` = `"<exe>" __serve` |
| Linux | Fichier `$XDG_CONFIG_HOME/autostart/ro0t-console.desktop` (ou `~/.config/autostart/...`) |
| macOS | `~/Library/LaunchAgents/com.ro0t.console.plist` (LaunchAgent `RunAtLoad`) |
| Autres | Non supporté (`supported=false`) |

Le même état est exposé par `GET /api/v1/service/autostart` et modifiable dans **Paramètres** (`PUT`).

## `ro0t update`

Aucune option. Exécute `curl` (timeout 10 s) sur `https://registry.npmjs.org/ro0t-cli/latest` (URL fixe). Informatif uniquement : n'installe rien, ne modifie rien. Messages : `ro0t <version> est à jour.`, version locale plus récente, ou version npm disponible avec `npm update -g ro0t-cli` et mention de l'auto-update. Nécessite `curl` (`la vérification nécessite curl, introuvable dans PATH`). L'auto-update du lanceur npm n'utilise pas `curl`.

## Limites du plan de scan

- Cible active : adresse IP littérale loopback seulement (`127.0.0.0/8` ou `::1`). Noms DNS et CIDR refusés comme cibles actives.
- Ports TCP : `1-65535`, maximum 1 024 ports distincts.
- Ports UDP : `1-65535`, maximum 64 ports distincts par lot.
- Timeout : `1` à `30 000` millisecondes.
- Concurrence : `1` à `64`.
- `--yes` contourne uniquement la question interactive ; il ne contourne jamais les contrôles de portée ou de bornes.
- Découverte active LAN (ARP/ICMP/SYN), paquets bruts (SYN/ACK/FIN/NULL/Xmas), évasion, capture de paquets, base CVE, traceroute et exploitation : non implémentés.
- Console locale (`dashboard`) : écoute `127.0.0.1` uniquement, jeton de session par lancement, 2 tâches actives maximum, 7 types de tâches (`tcp_scan`, `udp_scan`, `host_discovery`, `service_scan`, `os_scan`, `complete_scan`, `nse_scan`) ; cibles loopback par défaut, LAN privé uniquement en opt-in explicite (`allow_lan=true` + `confirm_authorized=true`), public refusé, méthode `connect` seule, 1 024 cibles et 64 scripts maximum. Les 14 modules de l'interface sont fonctionnels ; l'IA est optionnelle (fournisseur mock testé, aucun appel NVIDIA réel validé). Tray natif Windows uniquement (repli sans icône sous Linux/macOS).
- macOS : source préservée, non distribué (aucun build ni test macOS).

## Variables d'environnement

| Variable | Rôle |
|---|---|
| `RO0T_CLI_CONFIG_PATH` | Chemin explicite de `config.toml` (CLI et lanceur npm) |
| `RO0T_CLI_DB_PATH` | Chemin explicite de la base SQLite |
| `RO0T_CONSOLE_RUNTIME_PATH` | Chemin explicite du fichier d'exécution `console-runtime.json` (défaut : répertoire de la base) |
| `NVIDIA_API_KEY` | Clé API pour `ai` (jamais persistée) |
| `RO0T_NO_AUTO_UPDATE` | Désactive l'auto-update du lanceur npm (valeur autre que vide/`0`/`false`/`no`/`off`/`non`) |
| `RO0T_DEBUG_UPDATE` | Active les journaux de diagnostic d'auto-update |
| `RO0T_UPDATE_TIMEOUT_MS` | Timeout de vérification de l'auto-update (défaut 2500 ms) |
| `RO0T_REGISTRY_URL` | Base du registre npm pour le lanceur (auto-update) |
| `RO0T_RELEASES_URL` | Base des releases GitHub (installeur + auto-update ; manifeste et SHA-256 toujours vérifiés) |
| `RUST_LOG` | Filtre de journalisation `tracing` |
| `RO0T_TEST_BINARY`, `RO0T_TEST_PLATFORM`, `RO0T_TEST_ARCH` | Tests npm natifs uniquement |

## Fichiers par défaut

`config.toml` et `roothacker.db` sont stockés dans le répertoire de données utilisateur (`Ro0t_CLI`) : Windows `%LOCALAPPDATA%` (repli `%APPDATA%`), Linux `$XDG_DATA_HOME` absolu ou `~/.local/share`, macOS build local `~/Library/Application Support`, repli répertoire courant. La console locale ajoute dans le répertoire de la base `console-runtime.json` (surcharge `RO0T_CONSOLE_RUNTIME_PATH`), `audit.jsonl`, le coffre IA `ai-secret.bin`/`ai-vault.key`, les scripts NSE personnalisés et fait passer le schéma SQLite en version 3 (`scan_results`, `scan_profiles`, `target_groups`, `conversations`, `messages`, `ai_providers`, en plus des tables v1/v2). Aucune clé API n'est écrite dans `config.toml` ni dans la base.

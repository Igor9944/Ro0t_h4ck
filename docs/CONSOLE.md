# Ro0t Security Console — Phase 1

**Ro0t Security Console** est l'interface locale de Ro0t Security Console (`ro0t dashboard`), servie par le binaire Rust sur `http://127.0.0.1:3000` par défaut. Elle est **strictement limitée au loopback** (`127.0.0.1`) et ne peut pas être exposée sur le réseau.

Ce document décrit le comportement **réel** de la Phase 1 (version `0.1.6` du workspace). Les modules Découverte réseau, Scanner réseau, Explorateur de services, Explorateur d'hôtes (Phase 2) et Assistant IA / Fournisseurs IA (Phase 3) sont présents dans la navigation permanente mais affichent pour l'instant une page de présentation : ils ne sont pas encore fonctionnels.

- Vue d'ensemble et installation : [README.md](../README.md)
- Guide CLI : [GUIDE_UTILISATION.md](GUIDE_UTILISATION.md)
- Référence des commandes : [CLI_REFERENCE.md](CLI_REFERENCE.md)
- Modèle de sécurité : [SECURITY_MODEL.md](SECURITY_MODEL.md)

---

## Sommaire

1. [Démarrage et arrêt](#1-démarrage-et-arrêt)
2. [Sécurité de la console locale](#2-sécurité-de-la-console-locale)
3. [Premier usage pas à pas](#3-premier-usage-pas-à-pas)
4. [Modules de la console](#4-modules-de-la-console)
5. [Tâches en arrière-plan et persistance](#5-tâches-en-arrière-plan-et-persistance)
6. [Paramètres, stockage et fichiers](#6-paramètres-stockage-et-fichiers)
7. [API locale (Phase 1)](#7-api-locale-phase-1)
8. [Limites de la Phase 1](#8-limites-de-la-phase-1)
9. [Dépannage](#9-dépannage)
10. [Développement et tests](#10-développement-et-tests)

---

## 1. Démarrage et arrêt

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

La commande est **au premier plan** : elle doit rester ouverte tant que la console tourne. Au démarrage, elle affiche notamment :

```text
Ro0t Security Console
  URL      : http://127.0.0.1:3000/#ro0t_token=<jeton>
  Écoute   : 127.0.0.1:3000 (loopback uniquement)
  Base     : <chemin>\roothacker.db
  Config   : <chemin>\config.toml
  Runtime  : <chemin>\console-runtime.json
  Arrêt    : bouton « Quitter Ro0t », `ro0t stop`, ou Ctrl+C
  Sécurité : jeton de session requis; ne partagez pas cette URL.

Console prête. Laissez ce terminal ouvert.
```

- Le navigateur s'ouvre automatiquement (sauf `--no-open`) sur l'URL contenant le jeton de session dans le fragment `#ro0t_token=...`.
- Le jeton est **unique à chaque lancement** : relancer la console invalide l'ancien jeton et les onglets ouverts basculent sur l'écran de verrouillage.
- Si le port demandé est occupé par un autre programme, la console bascule sur le port suivant libre et affiche `Note : port 3000 occupé, bascule sur 3001`.
- Si une console Ro0t est **déjà en cours d'exécution** (fichier d'exécution valide et serveur vivant), `ro0t dashboard` refuse de démarrer avec `une console Ro0t est déjà en cours d'exécution sur 127.0.0.1:<port>; utilisez \`ro0t stop\` ou l'interface existante`. Il n'y a jamais deux instances simultanées.
- Un fichier d'exécution périmé (crash ou arrêt forcé du processus) est détecté par une vérification de santé et remplacé au lancement suivant.

### 1.2 Arrêter la console

Trois moyens équivalents :

1. **Bouton `Quitter Ro0t`** (barre latérale ou en-tête de l'interface) : ouvre la boîte de dialogue d'arrêt.
   - Sans tâche active : confirme l'arrêt propre du serveur ; la console affiche ensuite l'écran « Console arrêtée » et le jeton devient inutilisable.
   - Avec des tâches actives : la boîte de dialogue les liste, permet d'**annuler chaque tâche** ou de choisir **`Interrompre et quitter`**. Le serveur refuse un arrêt sans `force` (HTTP 409 `active_jobs`) tant que des tâches sont actives.
   - La boîte de dialogue rappelle les commandes terminal `ro0t stop` et `ro0t stop --force`, avec un bouton de copie.
2. **`ro0t stop`** depuis un autre terminal :

   ```powershell
   ro0t stop            # refuse si des tâches sont actives
   ro0t stop --force    # annule les tâches actives puis arrête la console
   ```

   Messages possibles : `Console Ro0t arrêtée (port <port>).`, complété par `<n> tâche(s) active(s) interrompue(s).` si des tâches ont été annulées ; `<n> tâche(s) active(s) sur la console locale (port <port>); utilisez \`ro0t stop --force\` pour les interrompre` en cas de refus ; `Aucune console Ro0t à arrêter: <détail>.` si rien ne tourne.
3. **Ctrl+C** dans le terminal qui exécute `ro0t dashboard` : arrête proprement le serveur, les tâches sont annulées puis attendues (grâce maximale de 10 secondes ; au-delà, elles sont marquées `interrupted`), puis le processus affiche `Console arrêtée proprement.` et rend la main.

Dans tous les cas :

- les tâches actives sont annulées (ou marquées `interrupted` après la grâce de 10 s) ;
- les scans TCP déjà terminés et l'historique restent dans SQLite ;
- le fichier d'exécution `console-runtime.json` est supprimé s'il appartient à l'instance arrêtée ;
- le jeton de session est invalidé.

---

## 2. Sécurité de la console locale

- **Écoute strictement loopback** : le serveur n'écoute que sur `127.0.0.1` (IPv4). Aucune interface réseau externe n'est ouverte, aucun accès LAN.
- **Jeton de session par lancement** : 64 caractères hexadécimaux aléatoires (deux UUID v4). L'URL l'ouvre via le fragment `#ro0t_token=...`, qui n'est jamais envoyé au serveur ; l'interface le retire immédiatement de l'URL et le conserve uniquement dans `sessionStorage` de l'onglet (repli mémoire si indisponible).
- **API protégée** : toutes les routes `/api/v1/*` exigent l'en-tête `X-Ro0t-Token` (comparaison à temps constant), sauf `GET /api/v1/health` qui renvoie uniquement un condensé minimal (`status`, `service`, `version`, `instance_id`). Le WebSocket `/ws` exige `?token=<jeton>`.
- **Validation Host et Origin** : seuls `127.0.0.1:<port>` et `localhost:<port>` (et les origines `http://` correspondantes) sont acceptés, ce qui bloque le DNS rebinding et les requêtes inter-sites. Aucun en-tête CORS permissif n'est émis.
- **En-têtes de sécurité** sur toutes les réponses : `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, `Permissions-Policy: camera=(), microphone=(), geolocation=()`, `Cache-Control: no-store`, et une `Content-Security-Policy` restrictive (`default-src 'self'`, `script-src 'self'`, `connect-src 'self' ws://127.0.0.1:* ws://localhost:*`, `object-src 'none'`, `base-uri 'none'`, `frame-ancestors 'none'`, `form-action 'self'`).
- **Corps de requête limité à 64 Kio** ; les routes inconnues sous `/api/*` renvoient une erreur JSON 404.
- **Confirmation en deux temps** : le lancement d'un scan exige d'abord `POST /api/v1/scan-plans` (aperçu validé + jeton de confirmation à usage unique, valable 10 minutes, 64 plans en attente maximum), puis `POST /api/v1/jobs` avec ce jeton. Un jeton déjà utilisé ou expiré est refusé (`409 confirmation_invalid` / `confirmation_expired`).
- **Périmètre loopback imposé côté serveur** : un plan dont la cible n'est pas loopback est refusé en `422 target_not_allowed` ; le moteur (`r4-core` / `r4-network`) revérifie la portée avant toute sonde.
- **Arrêt protégé** : `POST /api/v1/system/shutdown` exige le jeton ; sans `force`, il répond `409 active_jobs` tant que des tâches sont actives.
- **Fichier d'exécution** : `console-runtime.json` contient le jeton de session, le port, le PID, l'identifiant d'instance et la version ; permissions `0600` sous Unix ; il est supprimé à l'arrêt propre. Ne le partagez pas et ne le versionnez pas.
- **Aucune clé API en Phase 1** : la console ne demande, ne stocke et n'expose aucune clé de fournisseur IA. La section IA des Paramètres est en lecture seule ; l'AI Hub complet (clés côté backend uniquement) arrive en Phase 3.
- **Aucune requête externe** : l'interface et l'API servent uniquement des ressources embarquées dans le binaire et des données locales ; aucune télémétrie.

Le détail du modèle de sécurité figure dans [SECURITY_MODEL.md](SECURITY_MODEL.md).

---

## 3. Premier usage pas à pas

1. Lancer `ro0t dashboard` et laisser le terminal ouvert.
2. Le navigateur s'ouvre sur `http://127.0.0.1:3000/#ro0t_token=...` ; l'interface retire le jeton de l'URL, le mémorise pour l'onglet et affiche l'**Accueil**.
3. Ouvrir **Scanner de ports** dans la section « Découverte & analyse ».
4. Choisir la cible (`127.0.0.1`, `::1` ou `localhost`, qui est converti en `127.0.0.1`), le profil (`Rapide`, `Standard` ou `Personnalisé` avec une liste de ports) et éventuellement le timeout et la concurrence.
5. Cliquer sur l'aperçu du plan : la cible, les ports, le timeout, la concurrence et la politique `loopback_only` sont affichés avec un jeton de confirmation valable 10 minutes.
6. Confirmer le lancement : la tâche est créée (`202 Accepted`), démarre en arrière-plan et son état progresse en temps réel via WebSocket.
7. Naviguer librement entre les modules ou fermer l'onglet : la tâche continue côté serveur. La page **Tâches** permet de suivre la progression, consulter la configuration et le résultat, ou annuler une tâche active.
8. Une fois le scan terminé, retrouver le scan dans **Historique des scans**, le détail des ports dans **Rapports** (aperçu et téléchargement `txt`, `json` ou `html`).
9. Quitter proprement via **`Quitter Ro0t`**, `ro0t stop`, ou Ctrl+C.

Si vous ouvrez l'URL sans jeton (ou après un redémarrage de la console), l'écran de verrouillage permet de coller l'URL complète affichée dans le terminal ou uniquement le jeton.

---

## 4. Modules de la console

Navigation permanente (14 entrées réparties en 5 sections) :

| Section | Module | Route | Statut Phase 1 |
|---|---|---|---|
| Vue d'ensemble | **Accueil** | `/` | Actif |
| Découverte & analyse | Découverte réseau | `/network/discovery` | Page de présentation — Phase 2 |
| Découverte & analyse | Scanner réseau | `/network/scanner` | Page de présentation — Phase 2 |
| Découverte & analyse | **Scanner de ports** | `/port-scanner` | Actif |
| Découverte & analyse | Explorateur de services | `/services` | Page de présentation — Phase 2 |
| Découverte & analyse | Explorateur d'hôtes | `/hosts` | Page de présentation — Phase 2 |
| Activité | **Tâches** | `/jobs` | Actif |
| Activité | **Historique des scans** | `/history` | Actif |
| Activité | **Rapports** | `/reports` | Actif |
| Intelligence | Assistant IA | `/assistant` | Page de présentation — Phase 3 |
| Intelligence | Fournisseurs IA | `/ai-providers` | Page de présentation — Phase 3 |
| Système | **Paramètres** | `/settings` | Actif |
| Système | **Stockage local** | `/storage` | Actif |

Deux boutons flottants complètent l'interface : **`Assistant IA`** (marqué `P3`, ouvre la page de présentation Phase 3) et le bouton d'aide de l'en-tête.

### 4.1 Accueil

- État de la console (version, port, PID, instance, uptime, schéma SQLite, politique `loopback_only`, chemins de la base et de la configuration, état d'embarquement de l'interface).
- Cartes de synthèse : nombre de scans, tâches, tâches actives, dernier résultat.
- **Tâches actives** avec progression ; **Dernier résultat** ; **Activité récente** (derniers scans).
- **Accès rapide** vers le scanner de ports, les tâches, l'historique, les rapports, les paramètres et le stockage.
- Bandeau de feuille de route rappelant que les modules Phase 2/3 sont déjà visibles dans la navigation mais pas encore actifs, et note de sécurité (loopback uniquement, jeton de session).

### 4.2 Scanner de ports

Seul générateur de sondes actives de la Phase 1 : scan **TCP Connect loopback** exécuté comme tâche en arrière-plan.

- Cibles proposées : `127.0.0.1`, `::1`, `localhost` (converti en `127.0.0.1`).
- Profils : `Rapide` (`quick`), `Standard` (`standard`), `Personnalisé` (`custom`, ports requis, 1 024 ports maximum).
- Timeout : `1..30000` ms (défaut issu de `config.toml`, `800`) ; concurrence : `1..64` (défaut `16`).
- Aperçu du plan obligatoire avant lancement : affiche la cible, le profil, le nombre et la liste des ports, le timeout, la concurrence, la politique `loopback_only`, un avertissement et la durée de validité du jeton de confirmation (10 minutes).
- Le jeton de confirmation est à usage unique : toute modification ou relance de l'aperçu génère un nouveau jeton.
- Validation côté client et côté serveur : cible IP littérale ou `localhost`, cible loopback obligatoire (`422 target_not_allowed`), profils valides, ports valides, bornes moteur (`422 invalid_plan`).
- Les erreurs API sont affichées dans l'interface (bannière d'erreur) et les succès via des notifications.

### 4.3 Tâches

Gestionnaire central des tâches (`r4-jobs`), alimenté par l'API et le WebSocket :

- liste des tâches (50 par défaut, 200 maximum via `?limit=`), filtres par statut et recherche, actualisation manuelle, détail d'une tâche via le paramètre d'URL `?job=<uuid>` ;
- statuts : `queued`, `running`, `cancelling`, `completed`, `failed`, `cancelled`, `interrupted` ;
- progression (`progress_completed` / `progress_total`), configuration complète (`config_json`), résultat (`result_json`), erreur éventuelle, identifiant du scan persisté (`scan_id`) ;
- **annulation** d'une tâche `queued` ou `running` : passage en `cancelling`, arrêt coopératif, les ports non atteints ne sont pas inventés `Closed` ; une tâche déjà terminale renvoie `409 job_not_active` ;
- au maximum **2 tâches sondent simultanément** ; les autres restent `queued` en attente d'un créneau (le nombre de tâches actives est visible dans la barre latérale et l'en-tête) ;
- les mises à jour arrivent en temps réel (`job_updated`, `scan_event`) ; en cas de retard du flux, un message `resync` invite le client à recharger l'état ; la connexion se rétablit automatiquement après une coupure.

### 4.4 Historique des scans

- Liste les scans TCP persistés dans SQLite (aperçu via `/api/v1/scans`, 20 par défaut, 200 maximum), avec recherche et filtre « ports ouverts uniquement ».
- Détail d'un scan via `?scan=<uuid>` : cible, profil, état, durée, ports sélectionnés, observations et ports ouverts.
- Un scan annulé reste conservé avec ses observations partielles et les ports sélectionnés non atteints (`Non observé`).

### 4.5 Rapports

- Sélection d'un scan persisté et d'un format : `Texte` (`txt`), `JSON` ou `HTML`.
- Aperçu du rapport (les rapports HTML sont prévisualisés dans un cadre isolé) et téléchargement via `GET /api/v1/reports/<scan>?format=...&download=true` (nom `ro0t-report-<uuid>.<ext>`).
- Les rapports contiennent uniquement les observations TCP persistées (pas de services, d'OS, de constats ni de contenu IA).

### 4.6 Paramètres

Édition de quatre clés de `config.toml` via `PUT /api/v1/settings` :

| Clé | Valeurs | Défaut |
|---|---|---|
| `default_profile` | `quick`, `standard` (ou `custom` si déjà configuré) | `quick` |
| `default_timeout_ms` | entier `1..30000` | `800` |
| `default_concurrency` | entier `1..64` | `16` |
| `auto_update` | booléen (lu par le lanceur npm) | `true` |

- Boutons : `Recharger depuis le disque`, `Réinitialiser` (revient aux valeurs enregistrées sans sauvegarder), `Enregistrer les paramètres`.
- Les champs `ai_enabled`, `ai_endpoint` et `ai_model` sont affichés en **lecture seule** avec une note Phase 3 : aucune clé IA n'est gérée en Phase 1.
- La modification passe par le même fichier `config.toml` et la même validation que `ro0t config` ; les valeurs invalides sont refusées (`400 invalid_setting`).

### 4.7 Stockage local

- Statistiques : nombre de scans, de tâches, de préférences, taille de la base (fichier + `-wal` + `-shm`), version du schéma, chemins de la base et de la configuration.
- Fichier d'exécution `console-runtime.json` : présence signalée, avertissement indiquant qu'il contient le jeton de session, permissions `0600` sous Unix et suppression à l'arrêt propre.
- État de la console embarquée : `embedded` (assets compilés dans le binaire) ou mode développement avec page de repli.
- Note de rétention : conservation locale SQLite sans purge automatique en Phase 1.

### 4.8 Modules Phase 2 et Phase 3 (non actifs)

Les pages suivantes sont des **pages de présentation** décrivant les fonctionnalités prévues et renvoyant vers les modules actifs. Elles n'exécutent aucune action tant que la phase correspondante n'est pas livrée :

- **Phase 2** : Découverte réseau, Scanner réseau, Explorateur de services, Explorateur d'hôtes. L'ouverture opt-in au réseau local privé (RFC1918) n'est pas disponible en Phase 1.
- **Phase 3** : Assistant IA (chat multi-conversations, streaming, arrêt, profils, bibliothèque de prompts, base de connaissances locale, contexte de scan explicite) et Fournisseurs IA (NVIDIA en priorité, endpoints compatibles OpenAI `/v1/chat/completions` et `/v1/models`, clés conservées côté backend, jamais exposées au navigateur). L'assistant ne pourra lancer aucun scan ni exécuter d'action système.

---

## 5. Tâches en arrière-plan et persistance

- **Identifiant** : UUID v4 par tâche, conservé en SQLite avec sa création, son démarrage, sa fin, sa progression, sa configuration et son résultat.
- **Survie à la navigation et à la fermeture du navigateur** : les tâches s'exécutent dans le processus serveur; fermer l'onglet ou naviguer ne les interrompt pas. Rouvrir l'interface (avec un jeton valide) réaffiche l'état courant.
- **Reprise au démarrage** : si le processus s'arrête brutalement, les tâches encore `queued`, `running` ou `cancelling` sont marquées `interrupted` à l'ouverture suivante de la base (`mark_interrupted_jobs`), avec horodatage de fin. Elles ne sont pas relancées automatiquement.
- **Annulation** : le drapeau d'annulation est propagé au moteur TCP ; les observations déjà reçues sont conservées et persistées dans le scan lorsque la tâche s'achève.
- **Arrêt du serveur** : sans `force`, un serveur avec tâches actives refuse l'arrêt (`409 active_jobs`) ; avec `force` (ou via `ro0t stop --force` / `Ctrl+C`), les tâches sont annulées, attendues jusqu'à 10 secondes, puis marquées `interrupted` si elles ne se terminent pas.
- **Rétention** : aucune purge automatique en Phase 1 ; l'API de liste est bornée (tâches : `?limit=` 1..200, défaut 50 ; scans : `?limit=` 1..200, défaut 20).

---

## 6. Paramètres, stockage et fichiers

La console réutilise la **même base SQLite** (`roothacker.db`) et le **même fichier de configuration** (`config.toml`) que la CLI :

| Élément | Chemin par défaut | Surcharge |
|---|---|---|
| Base SQLite | `<données>/Ro0t_CLI/roothacker.db` | `RO0T_CLI_DB_PATH` |
| Configuration | `<données>/Ro0t_CLI/config.toml` | `RO0T_CLI_CONFIG_PATH` |
| Fichier d'exécution | `console-runtime.json` dans le répertoire de la base | `RO0T_CONSOLE_RUNTIME_PATH` |

Le schéma SQLite passe en **version 2** (voir [DATABASE.md](DATABASE.md)) et ajoute `console_jobs` et `console_preferences`. Les scans créés depuis la console sont visibles par `ro0t history`, `ro0t analyze`, `ro0t results` et `ro0t reports`, et inversement.

En Phase 1, la console n'expose pas encore de commandes de sauvegarde, restauration ou purge : sauvegardez `roothacker.db` (et, si présents, `-wal`/`-shm`) hors processus en cours, ou utilisez `RO0T_CLI_DB_PATH` pour isoler des tests.

---

## 7. API locale (Phase 1)

Toutes les routes sont sous `http://127.0.0.1:<port>`. Sauf `GET /api/v1/health`, elles exigent l'en-tête `X-Ro0t-Token: <jeton>` ; les erreurs renvoient un JSON `{"error":{"code":"...","message":"..."}}` (avec `active_jobs` pour le code `active_jobs`).

| Méthode | Route | Rôle |
|---|---|---|
| `GET` | `/api/v1/health` | Santé minimale (sans jeton) : `status`, `service`, `version`, `instance_id` |
| `GET` | `/api/v1/status` | État complet : version, PID, port, uptime, schéma, scans, tâches actives, dernier scan, chemins, `console_embedded` |
| `GET` | `/api/v1/settings` | Configuration courante et chemin de `config.toml` |
| `PUT` | `/api/v1/settings` | Met à jour `default_profile`, `default_timeout_ms`, `default_concurrency`, `auto_update` (champs inconnus refusés) |
| `GET` | `/api/v1/storage` | Informations de stockage, chemins, taille de la base, note de rétention |
| `POST` | `/api/v1/scan-plans` | Valide un plan (`target`, `profile`, `ports`, `timeout_ms`, `max_concurrency`) et renvoie `confirmation_token`, `expires_in_seconds` et l'aperçu `plan` |
| `GET` | `/api/v1/jobs?limit=N` | Liste des tâches (défaut 50, max 200) |
| `POST` | `/api/v1/jobs` | Crée une tâche à partir de `{"confirmation_token":"..."}` (`202 Accepted`) |
| `GET` | `/api/v1/jobs/{id}` | Détail d'une tâche |
| `POST` | `/api/v1/jobs/{id}/cancel` | Annule une tâche active (`409 job_not_active` sinon) |
| `GET` | `/api/v1/scans?limit=N` | Liste des scans persistés (défaut 20, max 200) |
| `GET` | `/api/v1/scans/{id}` | Détail d'un scan |
| `GET` | `/api/v1/reports/{id}?format=text\|json\|html&download=true` | Rapport d'un scan (`Content-Disposition` inline ou attachment) |
| `POST` | `/api/v1/system/shutdown` | `{"force": false}` ; `409 active_jobs` sans `force` si des tâches sont actives ; `503 shutting_down` après demande |
| `GET` | `/ws?token=<jeton>` | Flux WebSocket : `snapshot`, `job_updated`, `scan_event`, `resync` |

Codes d'erreur notables : `400 invalid_profile` / `invalid_target` / `ports_required` / `invalid_ports` / `confirmation_required` / `invalid_setting` / `invalid_format`, `401 unauthorized`, `403 invalid_host` / `invalid_origin`, `404 not_found` / `job_not_found`, `409 confirmation_invalid` / `confirmation_expired` / `job_not_active` / `active_jobs`, `422 invalid_plan` / `target_not_allowed`, `503 shutting_down`.

Exemple avec `curl` (le jeton se trouve dans l'URL affichée par `ro0t dashboard`, ou dans `console-runtime.json`) :

```sh
curl -s -H "X-Ro0t-Token: $RO0T_TOKEN" http://127.0.0.1:3000/api/v1/status
```

---

## 8. Limites de la Phase 1

- **Loopback strict** : serveur et sondes limités à la machine locale ; aucune exposition LAN, aucune découverte active du LAN ni opt-in RFC1918 (Phase 2).
- **Un seul type de tâche** : scan TCP Connect (`tcp_scan`). UDP, services, empreinte OS, évaluation défensive et audit complet ne sont pas encore disponibles dans la console (ils restent disponibles en CLI/TUI).
- **Deux tâches simultanées** maximum en sondage ; les autres attendent en file.
- **Pas de gestion IA** : aucun fournisseur, aucune clé, aucun appel réseau IA depuis la console avant la Phase 3.
- **Pas de purge/sauvegarde** intégrée de la base ; pas de suppression manuelle d'une tâche ou d'un scan dans l'interface.
- **Interface servie sur IPv4 `127.0.0.1` uniquement** : `http://localhost:<port>` fonctionne côté navigateur (résolution loopback), mais le serveur n'écoute pas sur `::1` en tant que serveur HTTP ; les cibles de scan peuvent en revanche être `::1`.
- **Interface embarquée** : le binaire distribué doit être compilé avec `web/console/dist` présent (la CI et la release imposent `RO0T_REQUIRE_CONSOLE=1`). Un build local sans assets compile une page de repli expliquant la marche à suivre (`console_embedded: false`).
- **Ctrl+C** : l'arrêt propre par signal est implémenté côté Rust (signal `ctrl_c`, annulation des tâches, suppression du fichier d'exécution) ; l'arrêt par `ro0t stop`, le bouton `Quitter Ro0t` et les tests d'intégration sont vérifiés.

---

## 9. Dépannage

| Symptôme / message | Cause et action |
|---|---|
| `une console Ro0t est déjà en cours d'exécution sur 127.0.0.1:<port>...` | Une instance tourne déjà : utilisez l'interface existante, `ro0t stop` (ou `ro0t stop --force`), ou fermez l'ancienne console |
| `<n> tâche(s) active(s) sur la console locale (port <port>); utilisez \`ro0t stop --force\`...` | Arrêt refusé sans `--force` : annulez les tâches dans la boîte de dialogue `Quitter Ro0t`, ou exécutez `ro0t stop --force` |
| `Aucune console Ro0t à arrêter: aucune console locale en cours d'exécution` | Aucun fichier d'exécution ou instance déjà arrêtée : rien à faire |
| `Aucune console Ro0t à arrêter: aucune console active sur le port <port>` | Fichier d'exécution périmé : il a été nettoyé automatiquement |
| `Note : port <demandé> occupé, bascule sur <port>` | Le port demandé était pris : utilisez l'URL affichée (le port réel y figure) |
| `aucun port disponible sur 127.0.0.1 à partir de <port>` | Les 11 ports à partir du port demandé sont occupés : relancez avec `--port` ou `--port 0` |
| Écran « Console arrêtée » ou « Session verrouillée » après relance | Le jeton change à chaque lancement : rouvrez l'URL complète affichée dans le terminal, ou collez le nouveau jeton dans l'écran de verrouillage |
| `401 unauthorized` / écran de verrouillage | Jeton absent, invalide ou issu d'un lancement précédent : recopiez l'URL/jeton du terminal ou de `console-runtime.json` |
| `403 invalid_host` / `invalid_origin` | Requête avec un en-tête `Host` ou `Origin` non local : utilisez exactement `http://127.0.0.1:<port>` ou `http://localhost:<port>` |
| `409 confirmation_invalid` / `confirmation_expired` | Jeton de plan déjà utilisé ou expiré (10 min) : relancez l'aperçu du plan dans le scanner de ports |
| `422 target_not_allowed` | Cible hors `127.0.0.0/8` et `::1` : la Phase 1 n'autorise que le loopback |
| `422 invalid_plan` | Ports/timeout/concurrence hors bornes moteur : respectez 1 024 ports TCP max, timeout `1..30000` ms, concurrence `1..64` |
| `l'interface non compilée` (page de repli) | Binaire compilé sans `web/console/dist` : exécutez `npm ci && npm run build` dans `web/console` puis recompilez avec `RO0T_REQUIRE_CONSOLE=1` |
| `écoute impossible` / port occupé de façon persistante | Vérifiez le port avec `netstat -ano | findstr :3000` (Windows) ou `ss -ltnp` (Linux), ou relancez avec `--port 3001` |
| Ports `TimedOut` nombreux dans l'historique | Comportement normal sur Windows pour un port fermé : augmentez le timeout ou vérifiez le service local |

---

## 10. Développement et tests

### 10.1 Prérequis frontend

L'interface est une application **React 19 + TypeScript + Vite + Tailwind CSS 4** située dans `web/console`, embarquée dans le binaire Rust par `crates/r4-web/build.rs` (les fichiers de `web/console/dist` sont inclus, hors `*.map`).

```bash
cd web/console
npm ci
npm run build        # tsc --noEmit && vite build
npm run dev          # serveur de développement sur 127.0.0.1:5173, proxy /api et /ws vers 127.0.0.1:3000
npm run typecheck
```

Pour un build Rust exigeant les assets réels (recommandé, utilisé en CI et en release) :

```bash
cd web/console && npm ci && npm run build
cd ../..
RO0T_REQUIRE_CONSOLE=1 cargo build -p ro0t_cli
```

Sans `web/console/dist`, le build Rust réussit localement mais embarque une page de repli (`CONSOLE_EMBEDDED=false`) ; avec `RO0T_REQUIRE_CONSOLE=1`, il échoue avec un message explicite.

En mode développement (`npm run dev`), lancez `ro0t dashboard --no-open` en parallèle : le proxy Vite relaie `/api` et `/ws` vers le port `3000` ; ouvrez ensuite l'URL avec le jeton du terminal.

### 10.2 Tests

- **Rust** (crates `r4-web`, `r4-jobs`, `r4-storage`, application `ro0t`) :

  ```bash
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```

  Couvrent notamment : démarrage loopback et arrêt propre, en-têtes de sécurité et rapports, refus Host/Origin/jeton, plan confirmé + tâche + scan + rapport, rejet des plans non loopback et des paramètres invalides, bascule de port occupé, client d'arrêt `ro0t stop`, refus d'une seconde instance, reprise des tâches interrompues au démarrage, file d'attente et annulation des tâches, aller-retour SQLite et préférences, test d'intégration CLI `ro0t dashboard` + `ro0t stop`.
- **Frontend** : `npm run build` dans `web/console` (vérification TypeScript et build Vite).
- **CI et release** : `.github/workflows/ci.yml` et `.github/workflows/release.yml` installent Node.js 24, exécutent `npm ci` et `npm run build` dans `web/console`, puis compilent et testent avec `RO0T_REQUIRE_CONSOLE=1`.

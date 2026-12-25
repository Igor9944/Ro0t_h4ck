# Base de données SQLite

## Emplacement

La base porte le nom `roothacker.db`. Par défaut:

- Windows: `%LOCALAPPDATA%\Ro0t_CLI\roothacker.db`;
- macOS: `~/Library/Application Support/Ro0t_CLI/roothacker.db`;
- Linux: `$XDG_DATA_HOME/Ro0t_CLI/roothacker.db`, ou
  `~/.local/share/Ro0t_CLI/roothacker.db`.

Définissez `RO0T_CLI_DB_PATH` pour utiliser un chemin spécifique. Le fichier
n'est pas ajouté au dépôt Git. La console locale ajoute `console-runtime.json`
dans le même répertoire (surcharge `RO0T_CONSOLE_RUNTIME_PATH`).

## Schéma actuel : version 3

`r4-storage` applique les migrations au premier accès, dans une transaction
SQLite, et enregistre la version avec `PRAGMA user_version`. Les clés étrangères
sont activées sur chaque connexion et les écritures utilisent une transaction.
Le journal est en mode WAL. Une base créée par une version plus récente que
`SCHEMA_VERSION` est refusée (`NewerSchema`).

### Tables v1 (scans)

- `scan_sessions`: cible loopback, profil, limites, horodatages, durée et état
  terminal;
- `selected_ports`: ports prévus dans le plan, y compris ceux non atteints après
  annulation;
- `ports`: uniquement les réponses réellement reçues du moteur.

Un enregistrement ne peut contenir que des cibles loopback et des observations
correspondant à cette cible. Les états des ports sans preuve suffisante ne sont
pas convertis en `Open` ou `Closed`.

### Tables v2 (console locale)

La migration `1 → 2` (`PRAGMA user_version = 2`) ajoute deux tables sans
modifier ni recréer les tables v1 :

- `console_jobs`: tâches en arrière-plan de la console :
  `id` (UUID), `kind` (`tcp_scan`, `udp_scan`, `host_discovery`,
  `service_scan`, `os_scan`, `complete_scan`, `nse_scan`),
  `status` contraint à `queued`, `running`, `cancelling`, `completed`,
  `failed`, `cancelled`, `interrupted`, `progress_completed`,
  `progress_total`, `config_json`, `result_json`, `error`, `scan_id`,
  horodatages de création, démarrage, fin et mise à jour. Index
  `idx_console_jobs_created_at` et `idx_console_jobs_status`.
- `console_preferences`: préférences clé/valeur de l'interface
  (`key`, `value`, `updated_at_unix_ms`), sans secret.

### Tables v3 (console v1.0, Lots 1 à 7)

La migration `2 → 3` (`PRAGMA user_version = 3`) ajoute les tables suivantes
sans modifier les tables v1/v2 :

- `scan_results`: résultats de scans unifiés (tous types de tâches) :
  `id`, `job_id`, `kind`, `state`, `cancelled`, `target_spec`, `policy`
  (`loopback_only` ou `authorized_private_lab`), `config_json`,
  `result_json`, `summary_json`, compteurs `host_count`, `open_port_count`,
  `service_count`, `archived`, `label`, horodatages. Index
  `idx_scan_results_started_at`, `idx_scan_results_kind`,
  `idx_scan_results_archived`. Alimente `/api/v1/scans`, la comparaison et
  les rapports.
- `scan_profiles`: profils de scan enregistrés (`id`, `name`, `description`,
  `ports`, `protocol`, `builtin`, horodatages). Six profils intégrés sont
  insérés par la migration (`quick`, `standard`, `top100`, `full`, `service`,
  `discovery`) avec `builtin = 1` ; ils ne sont ni modifiables ni supprimables
  via l'API (400 `invalid_record`).
- `target_groups`: groupes de cibles nommés (`id`, `name`, `targets`,
  `exclude_targets`, horodatages).
- `conversations`: conversations locales de l'AI Hub (`id`, `title`,
  horodatages).
- `messages`: messages d'une conversation (`id`,
  `conversation_id REFERENCES conversations(id) ON DELETE CASCADE`, `role`
  contraint à `system`, `user`, `assistant`, `error`, `content`, `model`,
  `context_json`, `created_at_unix_ms`). Index
  `idx_messages_conversation`.
- `ai_providers`: configuration du fournisseur IA (`id`, `name`, `kind`,
  `endpoint`, `model_mode` `auto`/`manual`, `model_selected`, `model_resolved`,
  `model_reason`, `key_hint`, `last_test_status`, `last_test_at_unix_ms`,
  `last_test_message`, `models_json`, `models_fetched_at_unix_ms`,
  `updated_at_unix_ms`). **Aucune clé API n'est stockée en base** : seule la
  clé chiffrée du coffre (`ai-secret.bin`) et son emballage
  (`ai-vault.key`) existent dans le répertoire de données ; `key_hint` ne
  contient qu'un indice masqué.

Les autres tables mentionnées dans la feuille de route (événements détaillés,
plugins) ne sont pas créées comme des placeholders; elles seront ajoutées avec
leurs fonctionnalités effectives et une nouvelle migration.

## Cycle d'écriture

Après la confirmation et l'exécution, le noyau passe par `PROCESSING_RESULTS`
puis `PERSISTING`. La session et ses observations sont ajoutées atomiquement.
En cas d'erreur SQLite, la commande signale l'échec; elle ne présente pas le
scan comme entièrement sauvegardé. Les scans annulés enregistrent seulement les
ports effectivement observés ainsi que la liste des ports sélectionnés.

Pour la console, `JobManager` (crate `r4-jobs`) persiste chaque tâche :
- `queued` à l'enfilement (`POST /api/v1/jobs` après confirmation du plan) ;
- `running` au démarrage (2 tâches actives simultanées maximum) ;
- `cancelling` pendant une annulation demandée, puis `cancelled` (ou
  `cancelled` avec l'erreur `annulé avant le démarrage` si la tâche était
  encore en file) ;
- `completed` avec `result_json` et `scan_id`, ou `failed` avec `error` ;
- au démarrage du serveur, toute tâche non terminale est marquée
  `interrupted` (reprise après arrêt brutal) ;
- lors d'un arrêt forcé, les tâches restantes après la grâce de 10 secondes
  sont marquées `interrupted` avec l'erreur `arrêt du serveur demandé`.

Le schéma ne comporte pas encore de commande de sauvegarde/restauration ni de
purge automatique : les scans, résultats, tâches, profils, groupes et
conversations sont conservés localement sans rétention automatique jusqu'à
suppression manuelle via l'API ou l'interface (archivage et suppression des
scans, suppression des conversations, `DELETE /api/v1/ai/data`). Les listes
API sont bornées (`MAX_JOB_HISTORY = 200`, `/api/v1/scans` : `limit` de 1 à
1 000 ; `MAX_HISTORY_LIMIT = 1 000` pour la CLI). Les migrations existantes
sont conservées; une évolution du schéma doit ajouter une nouvelle version
(`v1 → v2 → v3`) au lieu de modifier silencieusement une migration déjà
publiée. La migration `2 → 3` est couverte par les tests de `r4-storage` et par
les tests d'intégration `crates/r4-web/tests/console_api.rs` (base neuve en
v3).

## Commandes

```text
ro0t history
ro0t history --last 10
ro0t history --compare <UUID_1> <UUID_2>
ro0t results --scan <UUID>
```

La limite est de 1 000 lignes par requête d'historique. La comparaison est
limitée à deux scans de la même adresse loopback et affiche les états observés,
`Non observé` (sélectionné mais aucune réponse enregistrée) ou
`Non sélectionné`. L'absence de réponse n'est jamais assimilée à une fermeture.
Les scans créés par la console sont visibles avec les mêmes commandes.

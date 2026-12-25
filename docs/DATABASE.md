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

## Schéma actuel : version 2

`r4-storage` applique les migrations au premier accès, dans une transaction
SQLite, et enregistre la version avec `PRAGMA user_version`. Les clés étrangères
sont activées sur chaque connexion et les écritures utilisent une transaction.

### Tables v1 (scans)

- `scan_sessions`: cible loopback, profil, limites, horodatages, durée et état
  terminal;
- `selected_ports`: ports prévus dans le plan, y compris ceux non atteints après
  annulation;
- `ports`: uniquement les réponses réellement reçues du moteur.

Un enregistrement ne peut contenir que des cibles loopback et des observations
correspondant à cette cible. Les états des ports sans preuve suffisante ne sont
pas convertis en `Open` ou `Closed`.

### Tables v2 (console locale, Phase 1)

La migration `1 → 2` (`PRAGMA user_version = 2`) ajoute deux tables sans
modifier ni recréer les tables v1 :

- `console_jobs`: tâches en arrière-plan de la console :
  `id` (UUID), `kind` (`tcp_scan` en Phase 1), `status` contraint à
  `queued`, `running`, `cancelling`, `completed`, `failed`, `cancelled`,
  `interrupted`, `progress_completed`, `progress_total`, `config_json`,
  `result_json`, `error`, `scan_id`, horodatages de création, démarrage, fin et
  mise à jour. Index `idx_console_jobs_created_at` et
  `idx_console_jobs_status`. Une tâche terminée avec succès exige un
  `result_json`.
- `console_preferences`: préférences clé/valeur de l'interface
  (`key`, `value`, `updated_at_unix_ms`), sans secret.

Les autres tables mentionnées dans la feuille de route (hôtes découverts,
services, constats, événements détaillés, rapports, plugins) ne sont pas créées
comme des placeholders; elles seront ajoutées avec leurs fonctionnalités
effectives et une nouvelle migration.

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
purge automatique : en Phase 1, les scans et les tâches sont conservés
localement sans rétention automatique (les listes API sont bornées : 200
éléments maximum, `MAX_JOB_HISTORY = 200`). Les migrations existantes sont
conservées; une évolution du schéma doit ajouter une nouvelle version au lieu
de modifier silencieusement une migration déjà publiée.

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

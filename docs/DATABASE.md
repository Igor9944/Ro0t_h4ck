# Base de données SQLite

## Emplacement

La base porte le nom `roothacker.db`. Par défaut:

- Windows: `%LOCALAPPDATA%\Ro0t_CLI\roothacker.db`;
- macOS: `~/Library/Application Support/Ro0t_CLI/roothacker.db`;
- Linux: `$XDG_DATA_HOME/Ro0t_CLI/roothacker.db`, ou
  `~/.local/share/Ro0t_CLI/roothacker.db`.

Définissez `RO0T_CLI_DB_PATH` pour utiliser un chemin spécifique. Le fichier
n'est pas ajouté au dépôt Git.

## Schéma v1

`r4-storage` applique les migrations au premier accès, dans une transaction
SQLite, et enregistre la version avec `PRAGMA user_version`. Les clés étrangères
sont activées sur chaque connexion et les écritures utilisent une transaction.

Tables réellement utilisées:

- `scan_sessions`: cible loopback, profil, limites, horodatages, durée et état
  terminal;
- `selected_ports`: ports prévus dans le plan, y compris ceux non atteints après
  annulation;
- `ports`: uniquement les réponses réellement reçues du moteur.

Un enregistrement ne peut contenir que des cibles loopback et des observations
correspondant à cette cible. Les états des ports sans preuve suffisante ne sont
pas convertis en `Open` ou `Closed`.

Les autres tables mentionnées dans la feuille de route (hôtes découverts,
services, constats, événements détaillés, rapports, paramètres et plugins) ne
sont pas créées comme des placeholders; elles seront ajoutées avec leurs
fonctionnalités effectives et une nouvelle migration.

## Cycle d'écriture

Après la confirmation et l'exécution, le noyau passe par `PROCESSING_RESULTS`
puis `PERSISTING`. La session et ses observations sont ajoutées atomiquement.
En cas d'erreur SQLite, la commande signale l'échec; elle ne présente pas le
scan comme entièrement sauvegardé. Les scans annulés enregistrent seulement les
ports effectivement observés ainsi que la liste des ports sélectionnés.

Le schéma v1 ne comporte pas encore de commande de sauvegarde/restauration ni
de nettoyage d'historique. Les migrations existantes sont conservées; une
évolution du schéma doit ajouter une nouvelle version au lieu de modifier
silencieusement une migration déjà publiée.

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

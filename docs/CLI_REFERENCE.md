# Référence CLI

Cette référence décrit les commandes réellement disponibles.

| Commande | Fonction |
|---|---|
| `ro0t --help`, `ro0t --version` | Aide et version |
| `ro0t doctor` | Capacités et limites détectées |
| `ro0t discover` | Inventaire local des interfaces et sous-réseaux |
| `ro0t discover --target 127.0.0.1 --ports 22,80,443` | TCP loopback après confirmation |
| `ro0t scan --target 127.0.0.1 --kind ports` | Profil Quick TCP loopback |
| `ro0t scan --target ::1 --kind ports --profile standard --yes` | Profil Standard loopback confirmé par option |
| `ro0t scan --target 127.0.0.1 --kind ports --ports 22,80,8000-8010` | Ports personnalisés |
| `ro0t history` | Affiche les 10 derniers scans persistés |
| `ro0t history --last 25` | Affiche au plus 25 scans (maximum 1000) |
| `ro0t history --compare UUID_1 UUID_2` | Compare les résultats du même hôte loopback |
| `ro0t results --scan UUID` | Affiche le détail d'un scan stocké |
| `ro0t reports --scan UUID --format json --output scan.json` | Exporte JSON |
| `ro0t reports --scan UUID --format html --output scan.html` | Exporte HTML |
| `ro0t reports --scan UUID --format text --output scan.txt` | Exporte TXT |
| `ro0t update` | Vérifie la dernière version npm et indique la commande de mise à jour; n'installe rien |

Remplacez `UUID` par le Scan ID affiché à la fin de chaque scan. Le rapport est
créé uniquement si le chemin de sortie n'existe pas déjà.

`ro0t` sans sous-commande affiche l'aide publique et renvoie le code 0. Sur
Windows PowerShell, mettez les listes de ports entre guillemets
(`--ports "22,80,443"`) : PowerShell peut transmettre une liste non quotnée
comme une chaîne avec espaces ou comme plusieurs arguments. Le CLI accepte
également les séparateurs espaces/virgules.

## Codes de sortie

| Code | Signification |
|---|---|
| 0 | Succès, aide ou version |
| 1 | Erreur d'exécution (cible hors loopback, commande non implémentée, scan en échec, fichier de sortie existant, etc.) |
| 2 | Erreur d'arguments Clap (option manquante/invalide, sous-commande inconnue) |

## Base de données

La base `roothacker.db` est créée dans le répertoire de données utilisateur.
La variable d'environnement `RO0T_CLI_DB_PATH` peut définir un chemin explicite.
La base conserve uniquement les plans et résultats TCP réellement observés sur
loopback. Voir [DATABASE.md](./DATABASE.md).

## Limites du plan de scan

- Cible: adresse IP littérale loopback seulement (`127.0.0.0/8` ou `::1`).
- Plage de ports: `1-65535`, liste séparée par virgules ou plages `début-fin`.
- Maximum 1 024 ports distincts.
- Timeout: 1 à 30 000 millisecondes.
- Concurrence: 1 à 64.
- `--yes` contourne seulement la question interactive; il ne contourne jamais
  les contrôles de portée du moteur.
- Les types `services`, `os`, `vulnerabilities` et `complete` restent
  indisponibles.
- Les commandes `settings` et `tui` ne sont pas encore implémentées.
- `update` requiert `curl` accessible dans `PATH` pour consulter le registre npm.

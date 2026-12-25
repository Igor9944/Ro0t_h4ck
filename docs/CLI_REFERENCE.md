# Référence CLI

Cette référence décrit les commandes réellement disponibles.

| Commande | Fonction |
|---|---|
| `ro0t`, `ro0t --help`, `ro0t --version` | Aide et version |
| `ro0t doctor` | Capacités et limites détectées |
| `ro0t discover` | Inventaire local des interfaces et sous-réseaux (passif) |
| `ro0t discover --kind hosts --target 127.0.0.1` | Vérification TCP Connect loopback (`22, 80, 443`) ; non-loopback signalé `Uncertain` sans sonde |
| `ro0t discover --kind udp --target 127.0.0.1 --ports "53,123" --yes` | Sondes UDP loopback (confirmation requise ou `--yes`) |
| `ro0t scan --target 127.0.0.1 --kind ports` | Profil TCP loopback (défaut issu de `config.toml`) |
| `ro0t scan --target ::1 --kind ports --profile standard --yes` | Profil Standard loopback confirmé par option |
| `ro0t scan --target 127.0.0.1 --kind ports --ports "22,80,8000-8010"` | Ports TCP personnalisés |
| `ro0t scan --target 127.0.0.1 --kind udp --ports "53,123" --yes` | Ports UDP loopback (max 64 ports) |
| `ro0t scan --target 127.0.0.1 --kind services --ports "22,80" --yes` | Détection de bannières assainies sur ports ouverts loopback |
| `ro0t scan --target 127.0.0.1 --kind os --yes` | Heuristique OS locale (plateforme de compilation) |
| `ro0t scan --target 127.0.0.1 --kind vulnerabilities --yes` | Constats défensifs heuristiques sur ports ouverts loopback |
| `ro0t scan --target 127.0.0.1 --kind complete --yes` | Audit complet loopback (interfaces, TCP persisté, bannières, OS local, heuristiques) |
| `ro0t scan --target 127.0.0.1 --kind hosts` | Disponibilité d'hôte (loopback sondé ; hors loopback = `Uncertain`) |
| `ro0t assess --target 127.0.0.1 --yes` | Évaluation défensive heuristique loopback (`--yes` requis) |
| `ro0t history` | Affiche les 10 derniers scans persistés |
| `ro0t history --last 25` | Affiche au plus 25 scans (maximum 1000) |
| `ro0t history --compare UUID_1 UUID_2` | Compare les résultats du même hôte loopback |
| `ro0t analyze --scan UUID` | Résume un scan persisté (répartition par statut et ports ouverts) |
| `ro0t results --scan UUID` | Affiche le détail d'un scan stocké |
| `ro0t reports --scan UUID --format json\|html\|text --output fichier` | Exporte sans écraser |
| `ro0t settings` | Affiche `config.toml` et l'état de `NVIDIA_API_KEY` (masquée) |
| `ro0t config` | Liste toutes les clés de configuration valides |
| `ro0t config --key CLE [--value VALEUR]` | Lit ou met à jour une clé de configuration (sauvegarde atomique) |
| `ro0t ai --action status` | Statut de l'intégration NVIDIA (sans exposer la clé) |
| `ro0t ai --action config` | Instructions de configuration sécurisée (`NVIDIA_API_KEY`) |
| `ro0t ai --action explain --target 22` | Explication locale d'un port courant (hors ligne) |
| `ro0t ai --action explain\|briefing --target UUID [--yes]` | Demande une synthèse/explication à l'API NVIDIA après confirmation |
| `ro0t tui` | Ouvre le menu interactif dans un terminal |
| `ro0t update` | Vérifie la dernière version npm disponible (informatif ; le lanceur npm installe automatiquement une version plus récente au démarrage) |

Remplacez `UUID` par le Scan ID affiché à la fin de chaque scan. Le rapport est
créé uniquement si le chemin de sortie n'existe pas déjà.

`ro0t` sans sous-commande affiche l'aide publique et renvoie le code 0. Sur
Windows PowerShell, mettez les listes de ports entre guillemets
(`--ports "22,80,443"`).

## Clés de configuration (`config.toml`)

Stockées à côté de `roothacker.db` (surcharge possible via
`RO0T_CLI_CONFIG_PATH`). Aucune clé API n'est stockée dans ce fichier.

- `default_profile` : `quick` ou `standard`
- `default_timeout_ms` : `1` à `30000`
- `default_concurrency` : `1` à `64`
- `ai_enabled` : `true` ou `false`
- `ai_endpoint` : URL `https://` (ou `http://localhost` / `http://127.0.0.1` / `http://[::1]`)
- `ai_model` : nom du modèle (ex. `meta/llama-3.1-8b-instruct`)
- `auto_update` : `true` (défaut) ou `false` — autorise le lanceur npm à installer automatiquement une release plus récente au démarrage (`RO0T_NO_AUTO_UPDATE=1` équivaut à `false`)

## Limites du plan de scan

- Cible active : adresse IP littérale loopback seulement (`127.0.0.0/8` ou `::1`).
- Ports TCP : `1-65535`, maximum 1 024 ports distincts.
- Ports UDP : `1-65535`, maximum 64 ports distincts par lot.
- Timeout : `1` à `30 000` millisecondes.
- Concurrence : `1` à `64`.
- `--yes` contourne uniquement la question interactive ; il ne contourne jamais
  les contrôles de portée du moteur.
- `ro0t update` et les appels réseau NVIDIA requièrent `curl` accessible dans `PATH`. La mise à jour automatique du lanceur npm utilise `fetch` (Node.js) et `tar`, sans `curl`.
- La découverte active LAN, les paquets bruts (SYN/ACK/FIN/NULL/Xmas), la
  capture de paquets et les bases CVE ne sont pas implémentés.

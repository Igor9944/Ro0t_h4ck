# Référence CLI

Cette référence décrit les commandes réellement disponibles.

| Commande | Fonction |
|---|---|
| `ro0t_cli --help` | Aide Clap |
| `ro0t_cli doctor` | Capacités et limites détectées |
| `ro0t_cli discover` | Inventaire local des interfaces et sous-réseaux |
| `ro0t_cli discover --target 127.0.0.1 --ports 22,80,443` | TCP loopback après confirmation |
| `ro0t_cli scan --target 127.0.0.1 --kind ports` | Profil Quick TCP loopback |
| `ro0t_cli scan --target ::1 --kind ports --profile standard --yes` | Profil Standard loopback confirmé par option |
| `ro0t_cli scan --target 127.0.0.1 --kind ports --ports 22,80,8000-8010` | Ports personnalisés |

## Limites du plan

- Cible: adresse IP littérale loopback seulement (`127.0.0.0/8` ou `::1`).
- Plage de ports: `1-65535`, liste séparée par virgules ou plages `début-fin`.
- Maximum 1 024 ports distincts.
- Timeout: 1 à 30 000 millisecondes.
- Concurrence: 1 à 64.
- `--yes` contourne seulement la question interactive; il ne contourne jamais
  les contrôles de portée du moteur.

Les types `services`, `os`, `vulnerabilities` et `complete`, ainsi que les
commandes `history`, `reports`, `settings` et `tui`, indiquent explicitement
qu'ils ne sont pas implémentés.

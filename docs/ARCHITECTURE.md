# Architecture

Ro0t_CLI utilise un workspace Cargo modulaire.

- `apps/ro0t`: bootstrap exécutable et journalisation.
- `r4-cli`: interface Clap.
- `r4-tui`: interface Ratatui prévue autour du noyau partagé.
- `r4-domain`: modèles normalisés et validation de portée.
- `r4-core`: orchestration et cycle de vie.
- `r4-platform`: détection de plateforme et capacités.
- `r4-network`: moteurs réseau indépendants.
- `r4-common`: utilitaires transverses.

Les interfaces ne doivent pas contenir les règles de scan. Elles utilisent les
contrats du noyau afin que CLI, TUI et futures interfaces produisent les mêmes
résultats.


# Architecture

Ro0t_CLI utilise un workspace Cargo modulaire. Ce document décrit l'architecture
actuelle; les futures crates ne sont pas déclarées tant qu'elles n'ont pas de
fonctionnalité réelle.

- `apps/ro0t`: bootstrap exécutable, confirmation, rendu des événements,
  commandes d'historique et d'export.
- `r4-cli`: arguments Clap typés.
- `r4-tui`: réservé à la future TUI; aucun écran n'est encore fourni.
- `r4-domain`: modèles, sélection de ports et validation des cibles.
- `r4-core`: validation, préparation, cycle de vie et persistance du scan.
- `r4-platform`: détection OS, capacités constatées et inventaire des interfaces.
- `r4-network`: moteur TCP Connect loopback-only et résultats typés.
- `r4-storage`: migrations SQLite versionnées, historique et résultats TCP.
- `r4-report`: exports JSON, HTML et TXT des observations persistées.
- `r4-common`: aucun utilitaire partagé n'est requis à ce stade.

Le noyau ne délègue pas à Nmap ou à un autre scanner. `r4-network` refuse les
cibles hors loopback, même si une autre interface l'appelle directement. Les
connexions utilisent Tokio; les événements sont envoyés via des canaux bornés.
Les limites actuelles sont 1 024 ports sélectionnés, 64 connexions simultanées
et 30 secondes par timeout maximal.

L'énumération des interfaces est informative : elle affiche ce que le système
expose mais n'envoie aucune sonde vers les autres machines du sous-réseau. Les
résultats du moteur TCP sont persistés après exécution ou annulation. Le schéma
v1 conserve les sessions, les ports sélectionnés et les observations reçues;
il ne persiste pas encore tous les événements, les rapports, les services ou
les constats de sécurité.


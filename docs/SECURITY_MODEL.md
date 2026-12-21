# Modèle de sécurité actuel

- Les sondes TCP actives ne ciblent que les IP loopback `127.0.0.0/8` et `::1`.
- Le moteur lui-même applique cette restriction; elle ne dépend pas uniquement
  de la validation des arguments CLI.
- Les noms DNS et plages CIDR ne sont pas acceptés comme cibles de scan.
- La CLI affiche cible, ports, délai et concurrence avant d'agir et demande une
  confirmation par défaut.
- `--yes` permet un lancement non interactif, mais ne peut pas élargir la portée.
- Ports, concurrence et timeout sont bornés.
- Les connexions établies sont fermées immédiatement; aucun contenu applicatif
  n'est envoyé.
- L'énumération des interfaces est locale et passive.
- Aucun paquet brut, exploitation, brute force, évasion, correction automatique
  ou commande shell n'est utilisé pour les opérations réseau.

La découverte d'hôtes distants n'est pas fournie. N'utiliser les futures
fonctionnalités d'analyse qu'avec une autorisation explicite.

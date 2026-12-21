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

## Distribution npm

- Le package npm ne contient que le lanceur, les scripts d'installeur et le
  manifeste de release épinglé ; aucun moteur n'est réimplémenté en JS.
- L'installeur ne télécharge que l'asset sélectionné par la cible OS/arch,
  vérifie son SHA-256 contre le manifeste avant extraction, n'accepte une
  archive qu'à un seul fichier régulier, puis vérifie `ro0t --version`.
- Aucun binaire non vérifié n'est exécuté ou installé ; sans manifeste,
  l'installation échoue au lieu de télécharger.
- Le lanceur ne modifie pas les arguments, n'ajoute pas d'options et ne
  contourne aucun contrôle de sécurité du moteur ; il transmet stdin/stdout/
  stderr, le code de sortie et les signaux.
- Aucune commande shell arbitraire, aucun privilège administrateur automatique,
  aucune désactivation de contrôle Windows, aucune télémétrie ou collecte de
  données utilisateur n'est introduite.
- Les sondes actives Rust restent limitées au loopback ; les confirmations et
  les bornes de port/concurrence/timeout sont conservées.

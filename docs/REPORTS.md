# Rapports

Les rapports utilisent exclusivement les plans et observations réellement
persistés par le moteur TCP Connect loopback. Ils n'inventent pas de services,
versions, systèmes d'exploitation ou vulnérabilités.

Après un scan, copiez le `Scan ID` affiché:

```text
ro0t reports --scan <UUID> --format json --output resultat.json
ro0t reports --scan <UUID> --format html --output resultat.html
ro0t reports --scan <UUID> --format text --output resultat.txt
```

Les formats contiennent l'identifiant, la cible, le profil, l'état, les
horodatages Unix, la durée, la liste des ports sélectionnés et les résultats
observés. Une session annulée ne présente pas les ports non atteints comme des
ports fermés.

Le fichier est créé sans écrasement (`create_new`). Si le chemin existe déjà,
la commande retourne une erreur; choisissez un autre nom. Les répertoires
parents sont créés si nécessaire.

Les rapports professionnels enrichis (hôtes, services, estimations OS,
vulnérabilités, topologie, briefings NVIDIA) dépendront des moteurs qui ne sont
pas encore implémentés. Le rapport HTML échappe les champs textuels avant rendu.

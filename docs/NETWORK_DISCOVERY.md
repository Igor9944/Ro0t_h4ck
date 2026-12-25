# Découverte réseau — état actuel

## Inventaire passif des interfaces (`ro0t discover`)

`ro0t discover` (ou `--kind interfaces`) énumère localement les interfaces rapportées par le système avec `network-interface` :

- nom et index système ;
- caractère interne/loopback tel que signalé par la bibliothèque ;
- adresse MAC si exposée par le système ;
- adresses IPv4 et IPv6 avec préfixe ;
- sous-réseau calculé et capacité d'adresses (sans énumérer la plage).

Cette commande **n'envoie aucun paquet** et ne découvre pas les autres appareils du LAN. Les états opérationnels UP/DOWN ne sont pas affirmés, car la bibliothèque utilisée ne les fournit pas.

## Adresses locales (`ro0t discover --kind hosts`)

Sans `--target`, `--kind hosts` parcourt les interfaces locales et affiche les adresses IP qui ne sont ni internes ni loopback, marquées `— disponibilité : Available`. C'est également **passif** : `Available` signifie ici « adresse locale configurée sur une interface », et non « hôte vérifié par une sonde ». S'il n'y en a aucune : `Aucun hôte observé.`.

## Vérification d'hôte loopback

```powershell
ro0t discover --kind hosts --target 127.0.0.1
ro0t scan --target 127.0.0.1 --kind hosts
```

- Cible **loopback** (`127.0.0.0/8` ou `::1`) : sonde TCP Connect sur les ports fixes `22`, `80` et `443`. `discover` utilise un timeout fixe de 800 ms ; `scan --kind hosts` utilise le timeout configuré ou `--timeout-ms`. Le résultat est `Available` si au moins un des trois ports répond `Open` ou `Closed`, sinon `NotObserved`. `--ports` n'est pas utilisé ici.
- Cible **hors loopback** : aucune sonde n'est envoyée. Le résultat est `Uncertain` avec la mention `cible hors loopback, aucune sonde envoyée`. Une absence de réponse ne permettrait de toute façon pas de déclarer un hôte distant hors ligne.

## Sonde UDP loopback

```powershell
ro0t discover --kind udp --target 127.0.0.1 --ports "53,123" --yes
ro0t scan --target 127.0.0.1 --kind udp --ports "53,123" --yes
```

`discover --kind udp` exige `--target` ; les ports par défaut sont `22,80,443,8080` ; timeout fixe 800 ms, concurrence 16, 64 ports maximum. `scan --kind udp` exige `--ports`. Un unique datagramme d'un octet `0x00` est envoyé par port ; une confirmation est demandée (ou `--yes`). Aucun résultat n'est persisté.

## Ce qui n'est pas implémenté

- découverte active du LAN ou multi-hôtes ;
- résolution DNS ou plage CIDR comme cible active ;
- sondes hors loopback ;
- capture de paquets et paquets bruts.

Les interfaces et sous-réseaux listés par `discover` sont fournis à titre informatif et ne servent pas de cible aux sondes. Voir [GUIDE_UTILISATION.md](GUIDE_UTILISATION.md) pour les sorties détaillées.

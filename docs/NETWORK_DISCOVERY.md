# Découverte réseau — état actuel

## Disponible

`ro0t_cli discover` énumère localement les interfaces rapportées par le système
avec `network-interface` :

- nom et index système ;
- caractère interne/loopback tel que signalé par la bibliothèque ;
- adresse MAC si exposée par le système ;
- adresses IPv4 et IPv6 ;
- masque, préfixe et sous-réseau lorsque calculables ;
- capacité d'adresses calculée sans énumérer la plage.

Cette commande n'envoie aucun paquet et ne découvre pas les autres appareils
du LAN. Les états opérationnels UP/DOWN ne sont pas affirmés, car la bibliothèque
utilisée ne les fournit pas.

## Sonde locale

`discover --target 127.0.0.1 --ports 22,80` effectue une vérification TCP
Connect vers une adresse loopback et des ports explicitement sélectionnés.
`::1` est également accepté. Toute autre IP, même privée, est refusée.

Une absence de réponse ne permet pas de déclarer un hôte distant hors ligne.
La découverte de réseau multi-hôtes n'est pas implémentée.

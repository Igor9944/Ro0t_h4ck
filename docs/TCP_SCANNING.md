# TCP Connect — état actuel

Le moteur effectue des connexions TCP ordinaires vers des ports explicitement sélectionnés sur `127.0.0.0/8` ou `::1`. La restriction loopback est vérifiée dans `r4-network` et `r4-core`, quelle que soit l'interface appelante.

## Exécution

```powershell
cargo run -p ro0t_cli --bin ro0t -- scan --target 127.0.0.1 --kind ports --profile quick
cargo run -p ro0t_cli --bin ro0t -- scan --target 127.0.0.1 --kind ports --ports "80,443,8000-8010"
```

Le plan (cible, ports, timeout, concurrence) est affiché avant le lancement. L'utilisateur doit répondre `o`/`oui`/`y`/`yes` ou passer `--yes`. La cible et les ports restent visibles dans les deux cas. Ctrl+C demande une annulation : les observations déjà reçues sont conservées et les ports non terminés ne sont pas déclarés `Closed`.

Le moteur TCP est utilisé par :

- `scan --kind ports` : scan TCP persisté dans SQLite ;
- `scan --kind complete` : partie TCP persistée, suivie de services/OS/constats non persistés ;
- `scan --kind services`, `--kind vulnerabilities`, `scan --kind hosts` et `assess` : sondes TCP d'appui, sans persistance SQLite.

## Profils et limites

| Profil | Ports |
|---|---|
| `quick` | `22, 80, 443, 3000, 5000, 8000, 8080, 8443` |
| `standard` | `21, 22, 23, 25, 53, 80, 110, 139, 143, 443, 445, 3306, 3389, 5432, 5900, 6379, 8000, 8080, 8443, 9000` |
| `custom` | via `--ports` uniquement (`--profile custom` sans `--ports` est refusé) |

- `--ports` prioritaire sur `--profile` ; les ports sont triés et dédupliqués.
- `1 024` ports distincts maximum, timeout `1..30000` ms, concurrence `1..64`.
- Une cible hors loopback, un port `0`, une sélection vide ou une plage invalide sont rejetés avant toute sonde.

## Interprétation

- `Open` : la connexion TCP a abouti.
- `Closed` : le système a explicitement refusé la connexion.
- `TimedOut` : délai dépassé ; cela ne prouve ni ouverture ni fermeture.
- `Unknown` : erreur réseau autre qu'un refus explicite ou un timeout.

## UDP loopback

UDP **est implémenté** dans la version `0.2.0`, uniquement pour loopback :

```powershell
ro0t scan --target 127.0.0.1 --kind udp --ports "53,123" --yes
ro0t discover --kind udp --target 127.0.0.1 --ports "53,123" --yes
```

Un unique datagramme d'un octet `0x00` est envoyé par port ; 64 ports maximum par lot ; états `Open` (réponse reçue), `Closed` (refus ICMP), `TimedOut` (aucune réponse), `OpenOrFiltered` (autre erreur). Non persisté. Les paquets bruts (`SYN`/`ACK`/`FIN`/`NULL`/`Xmas`) et la capture de paquets ne sont pas implémentés.

## Détection de services et OS local

- `scan --kind services` (et `assess`/`complete`) : sur chaque port TCP ouvert, lecture de bannière (800 ms connexion, 400 ms lecture, sonde HTTP HEAD ou `\r\n`, relecture 400 ms), assainissement (ANSI/contrôle retirés, 128 caractères max) et signatures SSH, HTTP, FTP, SMTP, POP3, IMAP, Redis.
- `scan --kind os` : heuristique locale de plateforme de compilation (`Windows`/`Linux`/`macOS`, confiance 90 %), sans sonde réseau.

Voir [GUIDE_UTILISATION.md](GUIDE_UTILISATION.md) pour les sorties et exemples.

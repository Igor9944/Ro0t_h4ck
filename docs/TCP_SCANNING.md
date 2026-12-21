# TCP Connect — état actuel

Le moteur effectue des connexions TCP ordinaires à des ports explicitement
sélectionnés sur `127.0.0.0/8` ou `::1`. La restriction loopback est vérifiée
dans `r4-network`, quelle que soit l'interface appelante.

## Exécution

```powershell
cargo run -p ro0t_cli --bin ro0t -- scan --target 127.0.0.1 --kind ports --profile quick
cargo run -p ro0t_cli --bin ro0t -- scan --target 127.0.0.1 --kind ports --ports 80,443,8000-8010
```

Le plan est montré avant le lancement. L'utilisateur doit répondre `o`/`oui`
ou passer `--yes`. La cible et les ports restent visibles dans les deux cas.
Ctrl+C demande une annulation, et les ports non terminés ne sont pas déclarés
comme scannés.

## Interprétation

- `Open`: la connexion TCP a abouti.
- `Closed`: le système a explicitement refusé la connexion.
- `TimedOut`: délai dépassé; cela ne prouve pas que le port est fermé ou ouvert.
- `Unknown`: erreur réseau autre qu'un refus explicite.

Limites : 1 024 ports au maximum, 64 workers, délai maximal de 30 secondes.
SYN/ACK/FIN/NULL/Xmas et UDP ne sont pas implémentés.

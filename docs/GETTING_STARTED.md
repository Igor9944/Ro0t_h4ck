# Démarrage rapide

## Prérequis

- Git.
- Rust stable et Cargo installés depuis <https://rustup.rs/>.

## Compiler

```powershell
git clone https://github.com/Igor9944/Ro0t_h4ck.git
Set-Location .\Ro0t_h4ck
cargo build --release -p ro0t_cli
```

Le binaire Windows est `target\release\ro0t.exe`.

## Diagnostic et interfaces locales

```powershell
.\target\release\ro0t.exe doctor
.\target\release\ro0t.exe discover
```

`discover` sans cible n'envoie aucune sonde. Il affiche les interfaces réseau,
adresses et sous-réseaux visibles sur l'ordinateur.

## Tester les ports de localhost

```powershell
.\target\release\ro0t.exe scan --target 127.0.0.1 --kind ports --profile quick
```

Le programme affiche la cible, les ports, le timeout et la concurrence, puis
demande confirmation. Les cibles hors loopback sont refusées par le moteur.
`--yes` confirme le plan local pour une exécution sans interaction :

```powershell
.\target\release\ro0t.exe scan --target ::1 --kind ports --profile quick --yes
```

Les scans réseau multi-hôtes, la TUI et les analyses avancées ne sont pas
disponibles dans cette version. Les résultats TCP loopback sont conservés
localement dans SQLite:

```powershell
.\target\release\ro0t.exe history
.\target\release\ro0t.exe results --scan SCAN_UUID
.\target\release\ro0t.exe reports --scan SCAN_UUID --format html --output rapport.html
```

Remplacez `SCAN_UUID` par l'identifiant affiché à la fin du scan. Les exports
sont décrits dans [REPORTS.md](./REPORTS.md).

La base est placée dans le répertoire de données utilisateur et s'appelle
`roothacker.db`. Définissez `RO0T_CLI_DB_PATH` pour choisir un autre chemin.

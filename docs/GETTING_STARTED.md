# Démarrage rapide

Ce document permet de prendre en main Ro0t_CLI `0.1.6` en quelques minutes. Le guide complet (toutes les commandes, options, sorties, erreurs, TUI, IA, configuration) est dans [GUIDE_UTILISATION.md](GUIDE_UTILISATION.md).

## Prérequis

**Pour utiliser le paquet npm (recommandé) :**

- Node.js 18 ou plus récent, npm ;
- aucun Rust, Cargo ou Docker.

**Pour compiler depuis les sources :**

- Git ;
- Rust stable et Cargo installés depuis <https://rustup.rs/> ;
- pour embarquer une **Ro0t Security Console** à jour : Node.js 24 et npm
  (compilation de `web/console` avant le binaire). Sans ce build, le binaire
  embarque un HTML de repli indiquant la commande à exécuter.

macOS n'est pas distribué (Windows et Linux, x64 et arm64, uniquement via npm).

## Option A — installer depuis npm

```powershell
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t discover
```

Sous Linux : `command -v ro0t` au lieu de `where.exe ro0t`. Ouvrez un nouveau terminal si `ro0t` n'est pas reconnu. La version `0.1.3` est inutilisable ; utilisez `0.1.6` ou plus récent. À partir de `0.1.6`, le lanceur installe automatiquement au démarrage le binaire vérifié d'une version npm plus récente ; une installation `0.1.5` ou antérieure doit d'abord exécuter une fois `npm update -g ro0t-cli`.

## Option B — compiler depuis les sources

```powershell
git clone https://github.com/Igor9944/Ro0t_h4ck.git
Set-Location .\Ro0t_h4ck
Set-Location .\web\console
npm ci
npm run build
Set-Location ..\..
$env:RO0T_REQUIRE_CONSOLE = "1"
cargo build --release -p ro0t_cli --bin ro0t
```

Le binaire Windows est `target\release\ro0t.exe` ; sous Linux, `target/release/ro0t`. Les exemples ci-dessous utilisent `.\target\release\ro0t.exe` avec PowerShell ; avec le paquet npm, remplacez-le simplement par `ro0t`. La variable `RO0T_REQUIRE_CONSOLE=1` fait échouer la compilation si `web/console/dist` est absent ; sans elle, un HTML de repli est embarqué (la console locale affiche alors « interface non compilée »). Le paquet npm publié `0.1.6` ne contient pas encore la console v1.0 (Lots 1 à 7), intégrée à la branche `main` mais pas encore publiée.

## Diagnostic et interfaces locales

```powershell
.\target\release\ro0t.exe doctor
.\target\release\ro0t.exe discover
```

`discover` sans cible est **passif** : il affiche les interfaces, adresses et sous-réseaux visibles localement, sans envoyer aucune sonde. Ces informations ne sont pas des cibles de scan dans cette version.

## Tester les ports de localhost

```powershell
.\target\release\ro0t.exe scan --target 127.0.0.1 --kind ports --profile quick
```

Le programme affiche la cible, les ports, le timeout et la concurrence, puis demande :

```text
Confirmer ce plan local? [o/N]
```

Répondez `o` (ou `oui`/`y`/`yes`). Les cibles hors loopback sont refusées par le moteur. Pour une exécution sans interaction :

```powershell
.\target\release\ro0t.exe scan --target "::1" --kind ports --profile quick --yes
```

Sous PowerShell, mettez les listes de ports entre guillemets : `--ports "22,80,8000-8010"`.

## Vérifier les services, l'OS et les constats défensifs

Toutes ces commandes restent limitées au loopback :

```powershell
.\target\release\ro0t.exe scan --target 127.0.0.1 --kind services --ports "22,80,8080" --yes
.\target\release\ro0t.exe scan --target 127.0.0.1 --kind os --yes
.\target\release\ro0t.exe scan --target 127.0.0.1 --kind vulnerabilities --yes
.\target\release\ro0t.exe scan --target 127.0.0.1 --kind complete --profile quick --yes
.\target\release\ro0t.exe assess --target 127.0.0.1 --yes
```

- `services` : bannières assainies et signatures de base ;
- `os` : heuristique locale de plateforme, sans sonde réseau ;
- `vulnerabilities` / `assess` : constats heuristiques sur ports observés ouverts, sans base CVE ni exploitation ; `assess` exige `--yes` en CLI ;
- `complete` : enchaîne TCP persistant, services, OS local et constats.

Seuls les scans TCP (`--kind ports` et la partie TCP de `complete`) sont conservés dans SQLite.

## Historique, analyse et rapports

```powershell
.\target\release\ro0t.exe history
.\target\release\ro0t.exe results --scan SCAN_UUID
.\target\release\ro0t.exe analyze --scan SCAN_UUID
.\target\release\ro0t.exe reports --scan SCAN_UUID --format html --output rapport.html
```

Remplacez `SCAN_UUID` par l'identifiant affiché à la fin du scan. Un rapport n'écrase jamais un fichier existant. `history --compare UUID1 UUID2` compare deux scans du même hôte loopback.

## Console locale Ro0t Security Console

```powershell
.\target\release\ro0t.exe dashboard
```

La console s'ouvre dans le navigateur sur `http://127.0.0.1:3000` avec un jeton de session dans le fragment d'URL. Le service démarre en arrière-plan (icône tray sous Windows) : vous pouvez fermer le terminal et le navigateur, le service et les scans actifs continuent ; relancer `ro0t dashboard` rouvre le tableau de bord sur l'instance existante. Options : `--port 5000` pour un autre port (`0` = port éphémère) et `--no-open` pour ne pas ouvrir le navigateur. Si un port est occupé, Ro0t bascule sur le suivant.

Pour arrêter proprement le service depuis un terminal :

```powershell
.\target\release\ro0t.exe stop
.\target\release\ro0t.exe stop --force
```

`stop` sans `--force` est refusé tant que des tâches sont actives ; `--force` les annule. Le menu tray → « Quitter Ro0t » et le bouton « Quitter Ro0t » de l'interface demandent confirmation en listant les scans actifs. La console écoute uniquement `127.0.0.1` ; les cibles sont loopback par défaut et le LAN privé n'est accepté qu'avec un opt-in explicite (`allow_lan=true` + `confirm_authorized=true`) ; les cibles publiques sont refusées. Les 14 modules (dont découverte réseau, hôtes, services, NSE, constructeur de scans, Ro0t AI Hub, fournisseurs IA) sont fonctionnels ; la clé IA est stockée chiffrée côté backend. L'autostart optionnel se gère avec `ro0t autostart` ou dans **Paramètres**. Guide dédié : [CONSOLE.md](CONSOLE.md).

## Interface interactive, configuration et IA

```powershell
.\target\release\ro0t.exe tui
.\target\release\ro0t.exe settings
.\target\release\ro0t.exe config --key default_profile --value standard
.\target\release\ro0t.exe ai --action status
.\target\release\ro0t.exe ai --action explain --target 22
```

- `tui` : menu texte interactif (terminal requis).
- `config`/`settings` : configuration TOML locale sans secrets.
- `ai` : optionnel ; nécessite `NVIDIA_API_KEY` dans l'environnement, `ai_enabled = true` et `curl` pour les appels réseau. `explain --target <PORT>` fonctionne hors ligne.

## Fichiers locaux

La configuration (`config.toml`) et la base (`roothacker.db`) sont dans le répertoire de données utilisateur `Ro0t_CLI` (Windows `%LOCALAPPDATA%`, Linux `$XDG_DATA_HOME` ou `~/.local/share`). Surcharges : `RO0T_CLI_CONFIG_PATH`, `RO0T_CLI_DB_PATH` et `RO0T_CONSOLE_RUNTIME_PATH` (fichier `console-runtime.json` de la console). La console fait passer SQLite en schéma v3 (`scan_results`, `scan_profiles`, `target_groups`, `conversations`, `messages`, `ai_providers`, en plus des tables v1/v2) et ajoute `audit.jsonl`, le coffre IA chiffré et les scripts NSE personnalisés.

Les exports de rapports sont décrits dans [REPORTS.md](./REPORTS.md), la base dans [DATABASE.md](./DATABASE.md), la console dans [CONSOLE.md](./CONSOLE.md), et l'ensemble des commandes dans [GUIDE_UTILISATION.md](GUIDE_UTILISATION.md) et [CLI_REFERENCE.md](CLI_REFERENCE.md).

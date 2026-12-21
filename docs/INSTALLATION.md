# Installation de Ro0t_CLI

## Installation npm (après publication)

Le package `ro0t-cli` n'est pas encore publié sur npm. Une fois la première
release publiée, Node.js 18 ou une version plus récente et npm suffiront; Rust,
Cargo et Docker ne sont pas nécessaires.

Le package npm contient le manifeste SHA-256 de la release. L'installateur le
vérifie avant d'extraire ou d'exécuter le binaire téléchargé.

### Windows — PowerShell, CMD ou Windows Terminal

```powershell
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
ro0t discover
where.exe ro0t
```

Ouvrez un nouveau terminal après l'installation si la session courante ne
reconnaît pas encore la commande. Si `where.exe ro0t` ne trouve rien, vérifiez
le préfixe global avec `npm config get prefix`; sur une installation npm
standard, les exécutables globaux Windows sont généralement dans `%APPDATA%\npm`.
Ne modifiez le PATH utilisateur que si ce dossier est absent du PATH et que la
commande ne fonctionne toujours pas dans un nouveau terminal.

Désinstaller :

```powershell
npm uninstall -g ro0t-cli
```

### Linux

```sh
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
ro0t discover
command -v ro0t
```

Avec un gestionnaire Node par utilisateur (par exemple nvm), les exécutables
globaux npm sont généralement déjà dans le PATH du terminal configuré par ce
gestionnaire.

```sh
npm uninstall -g ro0t-cli
```

### macOS

```sh
npm install -g ro0t-cli
ro0t --version
ro0t doctor
ro0t --help
ro0t discover
command -v ro0t
```

```sh
npm uninstall -g ro0t-cli
```

## Version et mise à jour

`ro0t update` vérifie la version publiée sur npm et affiche la commande
recommandée sans modifier l'installation :

```sh
npm update -g ro0t-cli
```

## Plateformes prévues et statut de validation

La release automatise des builds/tests natifs pour Windows x64/ARM64, Linux
x64/ARM64 et macOS Intel x64/Apple Silicon ARM64. Aucune cible ne doit être
considérée supportée avant réussite de son build et de ses tests sur le runner
correspondant. La publication npm est déclenchée séparément et manuellement,
après revue et publication de la release GitHub.

Les sondes TCP actives restent limitées aux adresses loopback (`127.0.0.0/8`
et `::1`) sur toutes les plateformes.

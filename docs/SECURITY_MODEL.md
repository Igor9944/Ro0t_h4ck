# Modèle de sécurité actuel

- Les sondes actives (TCP, UDP, détection de bannières, vérification d'hôte,
  évaluation heuristique) ne ciblent que les IP loopback `127.0.0.0/8` et `::1`.
- Le moteur lui-même applique cette restriction ; elle ne dépend pas uniquement
  de la validation des arguments CLI.
- Les noms DNS et plages CIDR ne sont pas acceptés comme cibles de scan.
- La CLI affiche cible, ports, délai et concurrence avant d'agir et demande une
  confirmation par défaut (`assess` exige `--yes`).
- `--yes` permet un lancement non interactif, mais ne peut pas élargir la portée.
- Ports (max 1 024 TCP, 64 UDP), concurrence (1-64) et timeout (1-30 000 ms) sont bornés.
- Les bannières lues par `detect_service` sont assainies (séquences ANSI et
  caractères de contrôle supprimés, longueur plafonnée à 128 caractères).
- Les constats de `assess` / `--kind vulnerabilities` reposent uniquement sur les
  ports observés ouverts ; aucun constat n'est fabriqué pour un port fermé.
- L'énumération des interfaces est locale et passive.
- Aucun paquet brut, exploitation, brute force, évasion ou correction automatique
  n'est utilisé.

## Configuration locale et intégration IA

- Les paramètres TOML (`config.toml`) ne contiennent jamais de secret.
- La clé `NVIDIA_API_KEY` est lue uniquement depuis l'environnement et transmise
  à `curl` via stdin (`--config -`) afin de ne pas apparaître dans les arguments
  de processus.
- Le corps JSON envoyé à l'API NVIDIA est affiché et exige une confirmation
  explicite (ou `--yes`) avant toute transmission ; le fichier JSON temporaire
  est supprimé immédiatement après l'appel.
- `ai_endpoint` est restreint à `https://` (ou `http://` sur loopback strict :
  hôte exactement `127.0.0.1`, `localhost` ou `[::1]`, sans userinfo) ; les
  variantes du type `http://127.0.0.1.evil.example` sont rejetées.
- `ro0t update` consulte le registre npm via `curl` sans installer ni modifier
  aucun fichier.

## Distribution npm

- Le package npm ne contient que le lanceur, les scripts d'installeur et le
  manifeste de release épinglé ; aucun moteur n'est réimplémenté en JS.
- `npm/ro0t-cli/bin/ro0t.js` utilise des fins de ligne LF (`.gitattributes`)
  pour rester exécutable via shebang sur Linux et macOS.
- L'installeur ne télécharge que l'asset sélectionné par la cible OS/arch,
  vérifie son SHA-256 contre le manifeste avant extraction, n'accepte une
  archive qu'à un seul fichier régulier, puis vérifie `ro0t --version`.
- Aucun binaire non vérifié n'est exécuté ou installé ; sans manifeste,
  l'installation échoue au lieu de télécharger.
- Le lanceur ne modifie pas les arguments, n'ajoute pas d'options et ne
  contourne aucun contrôle de sécurité du moteur ; il transmet stdin/stdout/
  stderr, le code de sortie et les signaux.
- Mise à jour automatique au lancement (`scripts/auto-update.js`) :
  - activée par défaut, désactivable via `auto_update = false` dans
    `config.toml` ou `RO0T_NO_AUTO_UPDATE=1` ; `ro0t --version` et
    `ro0t --help` ne déclenchent aucune requête réseau ;
  - la vérification (métadonnées npm, timeout 2,5 s) échoue silencieusement
    hors ligne et le binaire existant est conservé ;
  - un binaire n'est remplacé que si la version npm publiée est strictement
    plus récente, que le tarball npm correspond à l'intégrité `sha512` du
    registre, que son `release-manifest.json` épingle la cible avec un SHA-256
    valide, que l'archive de release correspond à ce SHA-256 et que le binaire
    extrait répond exactement `ro0t <version>` ;
  - l'archive doit contenir un seul fichier régulier ; le tarball npm n'est
    lu que pour en extraire `package/release-manifest.json` ;
  - le remplacement se fait via un fichier temporaire (avec sauvegarde de
    l'ancien binaire sous Windows) et un marqueur `.ro0t-version` est écrit
    dans `vendor/<cible>/` ; aucun privilège administrateur n'est demandé et
    aucune télémétrie n'est envoyée.

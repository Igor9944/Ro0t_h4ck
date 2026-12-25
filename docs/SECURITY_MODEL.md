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

## Console locale (Phase 1)

- **Écoute loopback uniquement** : le serveur Axum écoute sur `127.0.0.1`
  (jamais `0.0.0.0` ni une interface externe). Le port demandé est utilisé ou
  basculé sur les ports suivants si occupé (`--port 0` = port éphémère).
- **Jeton de session par lancement** : 64 caractères hexadécimaux (deux UUID
  v4), généré à chaque démarrage, transmis via le fragment d'URL
  `#ro0t_token=...` (jamais envoyé au serveur), retiré de l'URL par
  l'interface puis conservé en `sessionStorage`. Toutes les routes `/api/*`
  sauf `/api/v1/health` exigent l'en-tête `X-Ro0t-Token` (comparaison en temps
  constant, 401 sinon) ; `/ws` exige `?token=` (503 `shutting_down` pendant
  l'arrêt).
- **`/api/v1/health` public mais minimal** : renvoie uniquement `status`,
  `service` (`ro0t-console`), `version` et `instance_id`, sans état interne ni
  jeton.
- **Contrôles `Host` et `Origin`** : `Host` doit être exactement
  `127.0.0.1:<port>` ou `localhost:<port>` (403 `invalid_host`) ; si `Origin`
  est présent, il doit être `http://127.0.0.1:<port>` ou
  `http://localhost:<port>` (403 `invalid_origin`). Aucun en-tête CORS n'est
  émis.
- **En-têtes de sécurité** sur toutes les réponses : `X-Content-Type-Options:
  nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`,
  `Permissions-Policy: camera=(), microphone=(), geolocation=()`,
  `Cache-Control: no-store` et CSP `default-src 'self'; script-src 'self';
  style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'
  data:; connect-src 'self' ws://127.0.0.1:* ws://localhost:*; object-src
  'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'`.
- **Corps de requête limité** à 64 KiB.
- **Confirmation en deux temps** : `POST /api/v1/scan-plans` valide la cible,
  le profil et les ports, puis renvoie un `confirmation_token` à usage unique
  valable 10 minutes (64 plans en attente maximum, 200 scans API maximum).
  `POST /api/v1/jobs` exige ce jeton (400 `confirmation_required`, 409
  `confirmation_invalid` ou `confirmation_expired`). Toute cible non loopback
  est refusée en 422 `target_not_allowed`, et le moteur revérifie la cible au
  lancement de la tâche.
- **Arrêt protégé** : `POST /api/v1/system/shutdown` exige le jeton ; sans
  `force`, renvoie 409 `active_jobs` tant que des tâches sont actives ; avec
  `force`, annule les tâches et attend une grâce de 10 secondes. Le serveur
  refuse les nouvelles tâches pendant l'arrêt (503 `shutting_down`).
- **Fichier d'exécution** : `console-runtime.json` (mode `0600` sous Unix)
  contient `instance_id`, `pid`, `port`, `token`, `started_at_unix_ms`,
  `version`. Il doit être considéré comme un secret local (le jeton donne accès
  à l'API locale) ; il est supprimé à l'arrêt propre, remplacé s'il est périmé,
  et une seule instance console peut tourner à la fois.
- **Interface embarquée** : les assets de `web/console/dist` sont intégrés au
  binaire ; la CSP interdit les scripts et connexions externes. Toute route
  inconnue sous `/api/*` ou `/ws` renvoie un JSON 404 ; aucune liste de fichiers
  n'est exposée.
- **Phase 1 sans IA dans la console** : aucun fournisseur IA, aucune clé API,
  aucun secret n'est stocké ni demandé par l'interface ; les pages Assistant IA
  et Fournisseurs IA sont des présentations inactives. Aucune requête sortante
  n'est émise par la console.
- **Limites** : 2 tâches de scan actives simultanées maximum ; seule la tâche
  `tcp_scan` existe ; les cibles restent strictement loopback.

Détails et procédures dans [CONSOLE.md](CONSOLE.md).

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

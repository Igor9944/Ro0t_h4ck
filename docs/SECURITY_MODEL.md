# Modèle de sécurité actuel

- Les sondes actives (TCP, UDP, détection de bannières, vérification d'hôte,
  évaluation heuristique) ne ciblent par défaut que les IP loopback
  `127.0.0.0/8` et `::1`. Seule exception : la console locale accepte des
  cibles LAN privées lorsque l'utilisateur fournit explicitement
  `allow_lan=true` et `confirm_authorized=true` (voir « Opt-in LAN
  explicite » ci-dessous) ; les cibles publiques restent refusées.
- Le moteur lui-même applique la politique de cible ; elle ne dépend pas
  uniquement de la validation des arguments CLI.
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

## Console locale (v1.0, Lots 1 à 7)

### Écoute, authentification et en-têtes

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
- **Corps de requête limité** à 64 KiB (`DefaultBodyLimit`).
- **Interface embarquée** : les assets de `web/console/dist` sont intégrés au
  binaire ; la CSP interdit les scripts et connexions externes. Toute route
  inconnue sous `/api/*` ou `/ws` renvoie un JSON 404 ; aucune liste de fichiers
  n'est exposée.

### Validation des cibles et scans

- **Confirmation en deux temps** : `POST /api/v1/scan-plans` valide la cible,
  le profil et les ports, puis renvoie un `confirmation_token` à usage unique
  valable 10 minutes (64 plans en attente maximum). `POST /api/v1/jobs` exige
  ce jeton (400 `confirmation_required`, 409 `confirmation_invalid` ou
  `confirmation_expired`).
- **Politique loopback par défaut** (`loopback_only`) : toute cible non
  loopback est refusée en 422 `target_not_allowed`, et le moteur revérifie la
  cible au lancement de la tâche.
- **Opt-in LAN explicite** (`authorized_private_lab`) : une cible LAN n'est
  acceptée que si la requête fournit à la fois `allow_lan=true` et
  `confirm_authorized=true` ; la politique effective est alors
  `authorized_private_lab` et l'audit enregistre `authorized_lan_scan_queued`.
  Les cibles publiques restent refusées. L'utilisateur doit être autorisé à
  tester le réseau concerné.
- **Méthode de scan** : seule `connect` est supportée ; toute autre valeur
  (`syn`, etc.) est refusée en 422 `unsupported_method`. Les paquets bruts,
  la manipulation de paquets et l'évasion ne sont pas implémentés et restent
  réservés à des environnements de test autorisés.
- **Bornes** : `MAX_TARGETS = 1024` (`too_many_targets` en 422),
  `MAX_PORTS = 65535`, `MAX_SCRIPTS = 64`, timeout par défaut 1 000 ms,
  concurrence par défaut 16. Les profils personnalisés exigent des ports
  (`ports_required`).
- **Moteur de tâches** : 2 tâches actives simultanées maximum ; chaque tâche
  est persistée (`console_jobs`) et repassée en `interrupted` au redémarrage
  si elle n'était pas terminale.

### Scripts NSE

- **Scripts intégrés en lecture seule** : `ro0t-http-title`,
  `ro0t-http-headers`, `ro0t-service-banner` ; leur suppression renvoie 403
  `builtin_script` et leur source n'est pas modifiable.
- **Scripts personnalisés** : identifiants de 1 à 64 caractères sans caractère
  de chemin, source Lua non vide contenant `action` et `portrule`, taille
  maximale 128 Kio, stockés sous `<nse_dir>/<id>.lua`.
- **Bac à sable Lua 5.4** : exécution confinée, sortie plafonnée à 8 000
  caractères (`bounded: true`), timeout par script ; chaque exécution est
  auditée (`nse_script_executed`).
- **Compatibilité Nmap non revendiquée** : seul un sous-ensemble réduit de
  NSE est exécuté.

### Fournisseur IA et coffre de secrets

- **Clé backend uniquement** : la clé API NVIDIA est stockée chiffrée
  (XChaCha20-Poly1305) dans `ai-secret.bin`, la clé de chiffrement étant
  elle-même enveloppée dans `ai-vault.key` du répertoire de données. Elle
  n'est jamais renvoyée au navigateur (seulement un indice masqué
  `nvap…7890`), ni écrite dans les réponses, la configuration TOML ou l'audit.
  Les tests vérifient l'absence du secret en clair sur disque, configuration et
  audit.
- **Rédaction** : les corps d'erreur du fournisseur sont résumés et toute
  occurrence de la clé est remplacée par `[clé masquée]` avant stockage dans
  un message d'erreur ou renvoi à l'interface.
- **Endpoint** : `https://` accepté sur tout hôte ; `http://` accepté
  uniquement sur loopback strict (`127.0.0.1`, `localhost`, `[::1]`, sans
  userinfo) ; sinon 400 `invalid_endpoint`.
- **Catalogue dynamique et sélection automatique** : les modèles sont
  découverts via `GET {base}/models` lors du test de connexion (triés et
  dédupliqués). Aucun identifiant de modèle n'est codé en dur ; le mode
  `auto` choisit le meilleur candidat par score (Nemotron 3.5 Bolt favorisé),
  le mode `manual` exige un modèle présent dans le catalogue (sinon 422
  `model_unavailable`).
- **Activation explicite du contexte** : l'envoi de contexte de scan à NVIDIA
  exige que l'IA soit activée par l'utilisateur et que le contexte soit
  explicitement activé (`context_activation_required`), avec une ou plusieurs
  analyses sélectionnées (`scan_selection_required`, `too_many_scans`).
  Aucun scan n'est lancé et aucune action système n'est déclenchée par l'IA.
- **Fonctionnement hors ligne** : l'IA est optionnelle ; sans clé ou sans
  activation, la console reste pleinement fonctionnelle
  (`offline_available=true`). L'interface indique clairement le mode cloud
  (envoi à NVIDIA) ou local.
- **Conversations locales** : stockées en SQLite, supprimables une par une
  (`ai_conversation_deleted`) ou en totalité via `DELETE /api/v1/ai/data`
  (`ai_data_deleted`, clé conservée : `key_preserved: true`).
- **Événements d'audit IA** : `ai_provider_updated`, `ai_key_saved`,
  `ai_key_deleted`, `ai_connection_tested`, `ai_scan_context_shared`.

### Journal d'audit, cycle de vie et automatisation

- **Audit local** : `audit.jsonl` (JSON Lines) dans le répertoire de données
  enregistre les événements sensibles (scans LAN autorisés, scripts NSE
  exécutés, changements de fournisseur/clé, partages de contexte, suppressions
  IA). Aucun secret n'y figure.
- **Arrêt protégé** : `POST /api/v1/system/shutdown` exige le jeton ; sans
  `force`, renvoie 409 `active_jobs` tant que des tâches sont actives ; avec
  `force`, annule les tâches et attend une grâce de 10 secondes. Le serveur
  refuse les nouvelles tâches pendant l'arrêt (503 `shutting_down`).
- **Fichier d'exécution** : `console-runtime.json` (mode `0600` sous Unix)
  contient `instance_id`, `pid`, `port`, `token`, `started_at_unix_ms`,
  `version`. Il doit être considéré comme un secret local (le jeton donne accès
  à l'API locale) ; il est supprimé à l'arrêt propre, remplacé s'il est périmé,
  et une seule instance console peut tourner à la fois.
- **Service en arrière-plan et tray** : `ro0t dashboard` démarre le service
  détaché, attend le fichier d'exécution puis ouvre le navigateur ; fermer le
  navigateur n'arrête ni le service ni les scans. Le menu tray affiche l'état
  et les scans actifs ; « Quitter Ro0t » demande confirmation en listant les
  scans actifs et refuse l'arrêt non forcé s'il reste des tâches.
- **Autostart optionnel** : désactivé par défaut, activable via
  `ro0t autostart enable`. Windows : valeur `Ro0tSecurityConsole` dans
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (session utilisateur,
  sans élévation). Linux : fichier `~/.config/autostart/ro0t-console.desktop`.
  macOS : `~/Library/LaunchAgents/com.ro0t.console.plist`. Les autres
  plateformes ne sont pas supportées (`supported=false`).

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

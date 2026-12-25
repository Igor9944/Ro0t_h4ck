# Audit technique et matrice de parité Nmap — Ro0t Security Console

**Date :** 2026-12-25
**Commit audité :** `524af84` (branche `main`, arbre propre au début de l'audit)
**Référence :** Cahier des charges « RO0T SECURITY CONSOLE » v1.0
**Périmètre :** audit du dépôt `Igor9944/Ro0t_h4ck` uniquement. Aucun fichier du moteur, de l'API, du frontend, des dépendances, du paquet npm ou des workflows n'a été modifié lors de l'audit initial. Aucune release ni publication npm n'a été effectuée.
**Mise à jour :** les Lots 1 à 7 ont ensuite été implémentés sur la branche `main` (poussés, validés par la CI Ubuntu/Windows et publiés dans npm `0.2.0` / release GitHub `v0.2.0` le 2026-12-25) ; voir la section [11. Mise à jour post-implémentation](#11-mise-à-jour-post-implémentation--lots-1-à-7-2026-12-25). Les sections 1 à 10 restent la photo de l'audit initial au commit `524af84`.

## 1. Méthode

L'audit repose sur :

- la lecture du code Rust (12 crates, 10 142 lignes hors dépendances), des manifests Cargo, des fichiers `package.json` et des workflows ;
- l'inventaire des routes frontend et des pages réellement fonctionnelles ;
- l'exécution de `cargo metadata` pour inventorier les dépendances résolues et leurs licences ;
- la lecture des documents existants (`README.md`, `docs/IMPLEMENTATION_STATUS.md`, `docs/SECURITY_MODEL.md`, `docs/DISTRIBUTION.md`) ;
- le comptage des tests existants : 80 attributs `#[test]` / `#[tokio::test]` dans le workspace.

Aucun test dynamique sur un réseau de laboratoire n'a été exécuté dans cette étape. Aucune parité Nmap n'est déclarée.

### Convention de statut

| Statut | Signification dans cette matrice |
|---|---|
| **Implémenté** | Fonctionnalité réelle, testée, dans le périmètre documenté (souvent loopback uniquement). |
| **Partiellement implémenté** | Fonctionnalité réelle mais incomplète par rapport à Nmap, bornée ou limitée à une plateforme/un mode. |
| **Non implémenté** | Absente du code et des tests. |
| **Indisponible sur la plateforme** | Nécessiterait une capacité absente ou non garantie sur la plateforme cible ; à confirmer plateforme par plateforme avant de l'affirmer. |
| **Non applicable** | Sans objet pour Ro0t. |

La colonne « Preuve / limite » précise toujours la portée réelle. Un moteur « loopback uniquement » n'est jamais présenté comme une parité réseau complète.

## 2. Inventaire du dépôt

### 2.1 Workspace Rust

| Crate | Rôle constaté | Points clés |
|---|---|---|
| `apps/ro0t` (`ro0t_cli`, binaire `ro0t`) | Bootstrap CLI, TUI, dashboard, IA NVIDIA, configuration | 1 946 lignes ; 80 attributs de test dans le workspace |
| `r4-domain` | Modèles sérialisables, `ScanPlan`, `ScanLifecycle`, `TargetScope`, `parse_ports` | Parse IP/CIDR (sans expansion) et ports/plages bornés à 1 024 ports |
| `r4-network` | Moteurs réseau actifs | TCP Connect, UDP, découverte d'hôtes, bannières, OS local, heuristiques défensives ; **toutes les sondes actives vérifient `is_loopback()`** |
| `r4-core` | Orchestration du cycle de vie d'un scan TCP | Transitions validées, persistance après scan |
| `r4-jobs` | Gestionnaire de tâches console | Une seule sorte de tâche : `tcp_scan` ; 2 tâches actives maximum ; arrêt avec/sans `force` |
| `r4-storage` | Persistance SQLite | Schéma **v2** : `scan_sessions`, `selected_ports`, `ports`, `console_jobs`, `console_preferences` |
| `r4-report` | Rendu de rapports | Texte, JSON, HTML ; refus d'écrasement à l'écriture fichier |
| `r4-platform` | Détection plateforme et interfaces | Énumération passive des interfaces ; accès paquets bruts et capture déclarés `NotImplemented` |
| `r4-common` | Configuration TOML | 7 clés sans secrets : profil, délais, concurrence, auto-update, `ai_enabled`, `ai_endpoint`, `ai_model` |
| `r4-web` | Backend local Axum | 962 lignes + 678 lignes `api.rs` ; bind `127.0.0.1` uniquement, jeton par lancement, Host/Origin, WS, CSP |
| `r4-cli` | Définition des commandes clap | `doctor`, `discover`, `scan`, `analyze`, `assess`, `history`, `results`, `reports`, `config`, `ai`, `settings`, `tui`, `dashboard`, `stop`, `update` |
| `r4-tui` | Menu terminal | Aucun tableau de bord graphique |

### 2.2 Frontend `web/console`

Stack présente : React 19, TypeScript 5.9, Vite 8, Tailwind CSS 4, `lucide-react`. Assets compilés embarqués dans le binaire via `r4-web/build.rs`.

| Module du cahier des charges | État constaté dans l'interface |
|---|---|
| Accueil | Fonctionnel |
| Découverte réseau | Page de présentation (« Phase 2 ») |
| Scanner réseau | Page de présentation (« Phase 2 ») |
| Scanner de ports | Fonctionnel (TCP Connect loopback, plan en deux temps) |
| Exploration des hôtes | Page de présentation (« Phase 2 ») |
| Exploration des services | Page de présentation (« Phase 2 ») |
| Scripts NSE | **Absent de la navigation et des routes** |
| Constructeur de scans personnalisés | **Absent** (le formulaire du scanner de ports couvre quelques champs seulement) |
| Ro0t AI Hub | Page « Assistant IA » de présentation (« Phase 3 ») |
| Historique | Fonctionnel (liste, recherche côté client, détail) ; pas de comparaison ni d'archivage/suppression |
| Rapports | Fonctionnel (aperçu/export Texte, JSON, HTML) |
| Paramètres | Fonctionnel (profil, timeout, concurrence, auto-update) ; pas de gestion IA |
| Gestion des fournisseurs IA | Page de présentation (« Phase 3 ») |
| Stockage local | Fonctionnel (informations, pas de purge/archive) |
| Tâches (module transverse) | Fonctionnel (progression, annulation, résultat) |

La navigation actuelle comporte 13 entrées ; elle ne couvre pas encore les 14 modules cibles (manquent NSE, constructeur de scans personnalisés et le module AI Hub complet).

### 2.3 Distribution et plateformes

- Version publiée : `0.2.0` (npm + release GitHub), incluant la console (Lots 1 à 7).
- Cibles distribuées : Windows x64/arm64 et Linux x64/arm64. macOS n'est pas distribué mais les chemins source (`cfg(target_os = "macos")`) existent et doivent être conservés.
- `.github/workflows/ci.yml` construit le frontend et lance la qualité Rust ; `release.yml` et `publish-npm.yml` sont inchangés par cet audit.

## 3. État réel des capacités existantes

### 3.1 Moteur réseau (`crates/r4-network`)

- **TCP Connect** : `scan_tcp_connect` — cible `IpAddr`, ports uniques 1–1024, concurrence 1–64, timeout 1–30 000 ms, annulation par `watch`, événements de progression. Toute cible non loopback renvoie `NonLoopbackTarget`.
- **UDP** : `scan_udp_ports` — loopback uniquement, 64 ports maximum, 64 concurrences maximum ; réponse = `Open`, refus ICMP = `Closed`, sinon `OpenOrFiltered`/`TimedOut`. Non persisté, non exposé dans la console.
- **Découverte d'hôtes** : sans cible, énumération passive des interfaces ; avec cibles, sonde TCP 22/80/443 uniquement sur loopback (`Available` / `NotObserved`), toute cible non loopback est `Uncertain` sans aucun paquet émis. Maximum 256 hôtes.
- **Services** : bannière passive puis sonde minimale (HTTP HEAD sur quelques ports, `\r\n` sinon), assainissement ANSI, signatures SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis, confiance 0–100. Limité au loopback ; pas de base de signatures, pas de sonde par protocole.
- **OS** : `fingerprint_os` retourne uniquement la plateforme locale de compilation (`Windows`/`Linux`/`macOS`) avec confiance 90, ou `unknown` à 10. Aucune empreinte distante.
- **Évaluation défensive** : heuristiques sur 8 ports ouverts observés (`21, 22, 23, 80, 445, 3306, 5432, 6379`), sans exploitation ni base CVE.

### 3.2 API et console locale (`crates/r4-web`)

Routes existantes : `/api/v1/health`, `/status`, `/settings`, `/storage`, `/scan-plans`, `/jobs`, `/jobs/{id}`, `/jobs/{id}/cancel`, `/scans`, `/scans/{id}`, `/reports/{id}`, `/system/shutdown`, `/ws`, fallback SPA.

Protections déjà en place :

- bind strict `127.0.0.1` (aucune interface externe) ; port demandé occupé → essai des 10 ports suivants ;
- jeton de session 64 caractères hexadécimal par lancement, transmis par fragment d'URL puis `X-Ro0t-Token` ou `?token=` pour le WS, comparaison en temps constant ;
- validation des en-têtes `Host` et `Origin` (CSRF/origine), CSP restrictive, `X-Frame-Options: DENY`, `nosniff`, `no-referrer` ;
- plan en deux temps : `POST /api/v1/scan-plans` retourne un `confirmation_token` à usage unique (TTL 10 min, 64 plans en attente max), puis `POST /api/v1/jobs` crée la tâche (202) ;
- fichier d'exécution `console-runtime.json` (permissions 0600 sous Unix) contenant le jeton : à considérer comme un secret local ;
- une seule instance active à la fois (santé vérifiée sur le port enregistré) ;
- arrêt : `POST /system/shutdown` refuse (409) s'il reste des tâches actives sans `force`, sinon les annule dans une fenêtre de grâce de 10 s.

Limites constatées : aucune route de suppression/archivage/comparaison de scans, aucune route de profils, conversations, fournisseurs IA ou scripts NSE, aucune reprise automatique d'une tâche après redémarrage (les tâches inachevées sont marquées `interrupted` au démarrage).

### 3.3 Tâches et persistance

- `JobManager` ne sait soumettre que des `tcp_scan` ; chaque tâche est un `tokio::spawn` dans le processus du dashboard.
- Événements : diffusion `broadcast` vers les clients WS (`JobUpdated`, `ScanEvent`), progression persistée après chaque port analysé.
- Au démarrage, `mark_interrupted_jobs` marque les tâches `queued/running/cancelling` restantes comme `interrupted` ; **aucune reprise**.
- SQLite v2 conserve : scans TCP, ports sélectionnés, observations TCP, tâches, préférences. `console_preferences` existe mais aucune route API ne l'utilise (seulement comptée par `/storage`).
- Absents : profils de scan réutilisables, résultats multi-protocoles/services/OS/NSE, conversations, fournisseurs IA, historiques d'exécution détaillés, archivage/suppression, purge/rétention.

### 3.4 Cycle de vie actuel du dashboard

- `ro0t dashboard` démarre le serveur dans le processus courant, imprime l'URL, ouvre le navigateur par défaut, puis **reste au premier plan** jusqu'à Ctrl+C ou arrêt HTTP.
- Fermer l'onglet du navigateur n'arrête pas le serveur tant que le processus/terminal reste ouvert.
- Aucune icône de zone de notification, aucun superviseur détaché, aucune réouverture par clic sur icône, aucun démarrage automatique facultatif, aucune demande de confirmation dans un menu tray.
- Un arrêt inattendu laisse un fichier runtime obsolète, détecté au lancement suivant par vérification de santé ; les tâches actives sont alors marquées interrompues.
- Gestion des ports occupés : présente (10 tentatives). Multi-instances : seconde instance refusée. Démarrage automatique : absent.

### 3.5 IA NVIDIA actuelle

- Client CLI uniquement (`apps/ro0t/src/bootstrap.rs`) : actions `status`, `config`, `explain`, `briefing`.
- Clé lue exclusivement depuis la variable d'environnement `NVIDIA_API_KEY`, jamais persistée ; transmise à `curl` via stdin ; endpoint compatible OpenAI `https://integrate.api.nvidia.com/v1/chat/completions` ; modèle par défaut `meta/llama-3.1-8b-instruct` codé dans la configuration.
- Le prompt et le corps à envoyer sont affichés et une confirmation est demandée avant l'appel (ou `--yes` en CLI). Fonctionne hors ligne pour `explain` d'un port et `status`.
- Limites : dépend de `curl` pour les appels réseau ; **aucune récupération dynamique de modèles**, aucune sélection automatique, aucune détection de variantes Nemotron 3.5 Bolt, aucun stockage sécurisé de clé côté backend, aucun test de connexion, aucun chat, aucune conversation persistée, aucune transmission explicite de contexte de scan depuis la console.

## 4. Matrice de parité Nmap

### 4.1 Gestion des cibles (§3.1)

| Fonctionnalité | Statut | Preuve / limite |
|---|---|---|
| Adresse IPv4 | Implémenté | `ScanPlan.target: IpAddr` ; boucles `127.0.0.0/8` testées |
| Adresse IPv6 | Partiellement implémenté | Parsing et validation `::1` présents côté domaine/réseau ; console et API ciblent principalement IPv4 loopback |
| Nom d'hôte et résolution DNS | Non implémenté | Seul l'alias `localhost` → `127.0.0.1` est accepté dans l'API console ; aucune résolution DNS de cible |
| Adresse unique | Implémenté | CLI, API, console (dans la limite loopback) |
| Liste de cibles | Partiellement implémenté | `TargetScope::parse` accepte des entrées séparées par virgules, sans expansion ni exécution multi-cibles ; API/console : une seule cible |
| Plage d'adresses | Non implémenté | Aucune syntaxe `début-fin` |
| Notation CIDR | Partiellement implémenté | `IpNet` parsé dans `TargetScope` sans expansion ; aucun scan multi-adresses |
| Exclusion d'adresses et de plages | Non implémenté | — |
| Importation de fichiers de cibles | Non implémenté | — |
| Groupes de cibles | Non implémenté | — |

### 4.2 Découverte des hôtes (§3.2)

| Fonctionnalité | Statut | Preuve / limite |
|---|---|---|
| Host discovery | Partiellement implémenté | Énumération passive des interfaces ou sonde TCP 22/80/443 en loopback |
| Ping scan | Non implémenté | Pas d'écho ICMP |
| ARP discovery | Non implémenté | MAC disponible seulement via l'énumération d'interfaces |
| ICMP discovery | Non implémenté | — |
| TCP discovery | Partiellement implémenté | Connect sur 22/80/443, loopback uniquement |
| UDP discovery | Non implémenté | `discover --kind udp` sonde des ports, ce n'est pas de la découverte d'hôtes |
| Détection des machines actives | Partiellement implémenté | `Available` / `NotObserved` en loopback ; `Uncertain` hors loopback sans sonde |
| Résolution DNS | Non implémenté | Le champ `hostname` n'est jamais renseigné |
| Traceroute | Non implémenté | Documenté hors périmètre actuel |
| Détection des hôtes inaccessibles | Partiellement implémenté | Ports `TimedOut` / hôte `NotObserved` ; pas de distinction ICMP host/network unreachable |

### 4.3 Analyse des ports (§3.3)

| Fonctionnalité | Statut | Preuve / limite |
|---|---|---|
| TCP Connect | Implémenté | `scan_tcp_connect`, loopback uniquement, 1 024 ports / 64 concurrences max |
| SYN scan | Non implémenté | Aucun moteur raw socket ; capacités paquets bruts déclarées `NotImplemented` |
| UDP scan | Partiellement implémenté | Loopback uniquement, 64 ports max, sémantique non privilégiée `OpenOrFiltered`, non persisté |
| ACK scan | Non implémenté | — |
| Window scan | Non implémenté | — |
| FIN scan | Non implémenté | — |
| NULL scan | Non implémenté | — |
| Xmas scan | Non implémenté | — |
| Maimon scan | Non implémenté | — |
| SCTP INIT | Non implémenté | Aucun moteur SCTP |
| SCTP COOKIE-ECHO | Non implémenté | — |
| IP protocol scan | Non implémenté | — |
| Port unique | Implémenté | `parse_ports`, API et CLI |
| Liste de ports | Implémenté | Jusqu'à 1 024 ports distincts |
| Plage personnalisée | Implémenté | Bornée par `MAX_SELECTED_PORTS = 1024` |
| Tous les ports (1–65535) | Non implémenté | `1-65535` est refusé (`TooMany`) |
| Ports les plus fréquents | Partiellement implémenté | Presets fixes Quick (8 ports) et Standard (20 ports), pas un classement top-N Nmap |
| Exclusion de ports | Non implémenté | — |
| Sélection de protocoles | Non implémenté | Commandes TCP/UDP séparées, pas de syntaxe de sélection de protocoles |

### 4.4 Services et versions (§3.4)

| Fonctionnalité | Statut | Preuve / limite |
|---|---|---|
| Identification des services | Partiellement implémenté | Bannières + signatures SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis ; pas de sonde par protocole ni de base de services |
| Détection des versions | Partiellement implémenté | Version SSH et en-tête `Server` HTTP extraits ; pas de correspondance de versions |
| Identification des protocoles | Partiellement implémenté | TCP uniquement ; UDP non couvert |
| Analyse des bannières | Partiellement implémenté | Lecture passive + sonde minimale, 128 caractères, ANSI assaini ; loopback uniquement |
| Détection des services inconnus | Partiellement implémenté | Première ligne brute avec confiance 40, ou « non identifié » |
| Informations complémentaires | Non implémenté | Pas de CPE, certificats, champs structurés |
| Niveau de confiance | Implémenté | Score heuristique 0–100 par service |

### 4.5 Systèmes d'exploitation (§3.5)

| Fonctionnalité | Statut | Preuve / limite |
|---|---|---|
| OS detection | Partiellement implémenté | Heuristique locale uniquement : renvoie l'OS de compilation pour une cible loopback ; aucune empreinte distante |
| Détection des familles | Partiellement implémenté | `Windows`, `Linux`, `macOS` locaux |
| Estimation des versions | Non implémenté | `os_generation` toujours `None` |
| Catégories d'appareils | Non implémenté | — |
| Niveau de confiance | Partiellement implémenté | Valeur fixe 90 (ou 10 si plateforme inconnue) |
| Explication des limites | Partiellement implémenté | Limite décrite dans la documentation et les libellés CLI ; rien dans la console |

### 4.6 Scripts NSE (§3.6)

Aucun moteur Lua, aucun dépôt de scripts, aucune interface d'exécution : toutes les lignes ci-dessous sont **Non implémenté**.

| Fonctionnalité | Statut | Preuve / limite |
|---|---|---|
| Sélection des scripts | Non implémenté | — |
| Catégories de scripts | Non implémenté | — |
| Scripts par défaut | Non implémenté | — |
| Arguments personnalisés | Non implémenté | — |
| Exécution contrôlée | Non implémenté | Aucun bac à sable ni limites d'exécution |
| Affichage des sorties | Non implémenté | — |
| Gestion des erreurs | Non implémenté | — |
| Gestion et mise à jour des scripts | Non implémenté | — |
| Compatibilité avec les scripts Nmap | Non implémenté | Dépend d'un interpréteur Lua et d'une vérification de licence ; les scripts Nmap sont soumis à la licence Nmap (NPSL), à ne pas embarquer sans revue juridique |

### 4.7 Paramètres avancés (§3.7)

| Fonctionnalité | Statut | Preuve / limite |
|---|---|---|
| Temporisation | Partiellement implémenté | Timeout par port configurable 1–30 000 ms ; pas de temporisation adaptative |
| Parallélisme | Partiellement implémenté | Concurrence 1–64 (TCP), 16 (découverte), 2 tâches simultanées ; pas de contrôle de débit ou de groupes d'hôtes |
| Retransmissions | Non implémenté | Une seule tentative par port |
| Délais d'attente | Partiellement implémenté | Délais par port configurables ; délais fixes 800/400 ms pour services et découverte |
| Intensité de détection | Non implémenté | — |
| Résolution DNS | Non implémenté | — |
| Contrôle des interfaces réseau | Partiellement implémenté | Énumération passive uniquement ; pas de choix d'interface ni de liaison socket |
| Options IPv4 et IPv6 | Non implémenté | — |
| Journalisation | Partiellement implémenté | `tracing` + événements de tâche ; pas de fichier journal de scan ni niveau de détail par scan |
| Options avancées de découverte et de scan | Non implémenté | — |
| Manipulation de paquets / dissimulation / contournement | Non implémenté | Absent ; devra rester explicitement identifié, désactivé par défaut et réservé aux environnements de test autorisés |

### 4.8 Résultats et rapports (§3.8)

| Fonctionnalité | Statut | Preuve / limite |
|---|---|---|
| Hôtes actifs et inactifs | Partiellement implémenté | `HostAvailability` existe, non persisté ni exporté |
| Adresses IP et noms d'hôtes | Partiellement implémenté | IP oui ; nom d'hôte jamais résolu |
| Ports ouverts, fermés et filtrés | Partiellement implémenté | `Open`, `Closed`, `TimedOut`, `Unknown` ; pas d'état `Filtered` |
| Protocoles | Partiellement implémenté | TCP persisté ; UDP éphémère et non rapporté |
| Services et versions | Partiellement implémenté | Affichage CLI uniquement ; non persisté dans SQLite |
| Informations sur les systèmes détectés | Partiellement implémenté | CLI uniquement, non persisté/rapporté |
| Résultats NSE | Non implémenté | — |
| Temps d'exécution | Implémenté | `elapsed_ms` par port, par scan et par tâche |
| Messages d'erreur | Partiellement implémenté | Champ `error` des tâches ; erreurs de scan non structurées dans `scan_sessions` |
| Export XML | Non implémenté | — |
| Export normal | Non implémenté | Un rapport texte existe mais n'est pas le format normal Nmap |
| Export grepable | Non implémenté | — |
| Export JSON | Implémenté | `ReportFormat::Json` (schéma propre à Ro0t, pas le JSON Nmap) |
| Export CSV | Non implémenté | — |
| Export TXT | Implémenté | `ReportFormat::Text` |
| Rapports détaillés par machine et par scan | Partiellement implémenté | Par scan TCP uniquement ; HTML disponible en plus ; pas de rapport multi-machines |

### 4.9 Historique et comparaison (§3.9)

| Fonctionnalité | Statut | Preuve / limite |
|---|---|---|
| Historique persistant | Implémenté | SQLite v2 ; requêtes bornées à 1 000 scans / 200 tâches |
| Détails des configurations utilisées | Implémenté | Cible, profil, timeout, concurrence, ports sélectionnés, configuration JSON de tâche ; limité au TCP |
| Comparaison de deux analyses | Partiellement implémenté | CLI `history --compare` ; absent de la console |
| Détection des nouveaux ports | Partiellement implémenté | Différences d'états affichées en CLI ; pas de vue/rapport dédié |
| Détection des ports disparus | Partiellement implémenté | Même limite |
| Évolution des services | Non implémenté | Les services ne sont pas persistés |
| Recherche et filtrage | Partiellement implémenté | Filtre côté client dans la page Historique ; pas de filtres API serveur |
| Archivage et suppression | Non implémenté | Aucune route ni colonne d'archivage |

### 4.10 Synthèse chiffrée de la matrice

- **Implémenté** : 13 lignes (IPv4, cible unique, TCP Connect, port unique/liste/plage, confiance de service, temps d'exécution, JSON/TXT, historique et détails de configuration TCP).
- **Partiellement implémenté** : 36 lignes.
- **Non implémenté** : le reste, dont l'essentiel des scans raw, la découverte active, NSE, les exports Nmap et la comparaison avancée.
- **Parité Nmap : non atteinte** et non revendiquée à ce stade.

## 5. Écarts d'architecture et de cycle de vie

| Exigence du cahier des charges | État actuel | Écart |
|---|---|---|
| Moteur Rust réutilisé | Oui, moteurs isolés dans `r4-network`, orchestration dans `r4-core`/`r4-jobs` | À étendre sans réécriture complète |
| Backend local Axum, API, WS, SQLite, gestionnaire central | Oui (Phase 1) | API centrée sur un seul type de tâche TCP ; tâches non supervisées hors processus |
| Trois couches séparées | Oui (Rust / Axum local / React) | Le service et le dashboard sont aujourd'hui le même processus au premier plan |
| System Tray persistant | Absent | Aucune icône, aucun superviseur, aucune confirmation de sortie depuis un menu |
| Fermer le navigateur sans arrêter les scans | Partiel | Vrai tant que le processus `ro0t dashboard` et son terminal restent ouverts ; faux si le terminal/processus se ferme |
| Confirmation avant de quitter si scans actifs | Partiel | API `shutdown` refuse sans `force` et dialogue « Quitter Ro0t » dans la console ; pas de tray |
| Gestion des ports occupés / instances multiples | Port occupé : oui (bascule) ; seconde instance : refusée | Démarrage automatique facultatif absent ; reprise des scans absente |
| Persistance complète (profils, conversations, fournisseurs, résultats, exécutions) | Partielle | Schéma v2 limité aux scans TCP, tâches et préférences |
| IA facultative, clé côté backend, contexte explicite | Partiel (CLI) | Pas d'API ni d'UI console ; pas de sélection dynamique de modèle ; pas de stockage sécurisé |

## 6. Audit des dépendances et licences

### 6.1 Rust

`cargo metadata` résout 153 paquets (dont 12 crates du workspace). Répartition des licences déclarées :

- 83 `MIT OR Apache-2.0`, 32 `MIT`, 8 `MIT/Apache-2.0`, 4 `Apache-2.0 OR MIT` ;
- 3 `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`, 2 `Unlicense OR MIT`, 2 `BSD-2-Clause OR Apache-2.0 OR MIT` ;
- 2 `MIT OR Apache-2.0 OR LGPL-2.1-or-later` (`r-efi` 5.3.0 et 7.2.0 : option permissive disponible) ;
- 1 chacun : `Zlib`, `MIT AND BSD-3-Clause`, `Apache-2.0 OR BSL-1.0`, `Apache-2.0`, `(MIT OR Apache-2.0) AND Unicode-3.0` ;
- **12 crates du workspace sans champ `license`** : `ro0t_cli`, `r4-cli`, `r4-common`, `r4-core`, `r4-domain`, `r4-jobs`, `r4-network`, `r4-platform`, `r4-report`, `r4-storage`, `r4-tui`, `r4-web` (toutes en 0.1.x / 0.1.6).

Aucune licence GPL/AGPL exclusive n'a été détectée dans les dépendances Rust résolues. Le dépôt contient un `LICENSE` MIT à la racine et le paquet npm déclare `"license": "MIT"`. Les manifests Cargo n'exposent pas ce champ à `cargo metadata` ; `web/console/package.json` n'a pas non plus de champ `license`. À corriger lors de la prochaine modification de manifests (sans effet fonctionnel).

### 6.2 Frontend

43 paquets inspectés dans `web/console/node_modules` : 35 MIT, 2 Apache-2.0, 2 MPL-2.0 (`lightningcss` et `lightningcss-win32-x64-msvc`, outil de build), 2 ISC, 1 BlueOak-1.0.0, 1 BSD-3-Clause. Aucun GPL. Les paquets MPL-2.0 sont des dépendances de compilation ; aucune modification de leur code n'est effectuée.

### 6.3 Dépendances futures à évaluer avant toute intégration

Aucune nouvelle dépendance n'est ajoutée par cet audit. Les briques à venir imposent une revue licence + maintenance + dépendances natives :

- **System Tray** : bibliothèque tray et boucle d'événements portable ; support Linux (environnement de bureau et bibliothèques d'AppIndicator/GTK selon la solution) à vérifier ; repli obligatoire si aucune session graphique.
- **Accès paquets bruts / scans privilégiés** : bibliothèque raw socket, exigences d'élévation (administrateur Windows, `CAP_NET_RAW`/root Linux), et disponibilité réelle par plateforme à démontrer avant de déclarer une méthode « indisponible » ou « implémentée ».
- **Stockage sécurisé de la clé IA** : trousseau système (Windows Credential Manager/DPAPI, Secret Service Linux) ou chiffrement local ; ne jamais écrire la clé en clair dans SQLite, `config.toml`, les journaux ou le fichier runtime.
- **Client HTTP IA** : client HTTP Rust avec TLS (vérifier licence, poids, gestion des certificats) pour supprimer la dépendance à `curl`.
- **NSE** : interpréteur Lua embarqué éventuel + bac à sable ; compatibilité de licence des scripts (NPSL) à auditer script par script avant toute redistribution.

## 7. Invariants de sécurité à préserver pendant l'implémentation

1. **Loopback par défaut** : toute sonde active reste limitée à `127.0.0.0/8` et `::1` tant qu'un modèle d'autorisation explicite pour le réseau local (RFC1918, opt-in, cible autorisée, limites, confirmation) n'est pas conçu et validé.
2. **API locale** : bind `127.0.0.1` uniquement, jeton de session, contrôle `Host`/`Origin`, CSP, taille de corps limitée, aucun secret renvoyé au navigateur.
3. **Secrets** : aucune clé NVIDIA dans le frontend, les logs, SQLite en clair, `config.toml`, les rapports ou les arguments de processus. La transmission du contexte de scan à NVIDIA exige une activation explicite.
4. **Actions sensibles** : toute méthode de manipulation de paquets ou de contournement devra être identifiée dans l'UI, désactivée par défaut, limitée aux systèmes/réseaux autorisés et précéder d'une confirmation explicite.
5. **Honnêteté des résultats** : aucun résultat simulé présenté comme réel ; les états « non observé », « incertain », « timeout », « open|filtered » restent distincts.
6. **macOS** : conserver les chemins source existants ; ne pas introduire de code qui casse la compilation macOS (même si macOS reste non distribué).
7. **Distribution** : aucune publication npm, aucun tag, aucune release sans autorisation.

## 8. Plan d'intégration progressif proposé

Ce plan respecte les phases du cahier des charges et l'ordre « audit avant modification ». Chaque lot doit être validé par ses tests avant le suivant. Les statuts de la matrice ci-dessus devront être mis à jour avec les preuves réelles après chaque lot.

### Lot 0 — Phase 1 : audit et matrice (ce document)

- Livrable : présent document.
- Aucune modification de code, de dépendance ou de workflow.

### Lot 1 — Phase 2 : fondations backend, tâches et persistance

- Généraliser `JobManager` : types de tâches (`tcp_scan`, `udp_scan`, `discovery`, `service_scan`, `os_scan`, `complete_scan`), configuration typée, résultat structuré, progression en unités adaptées, annulation, limite de concurrence.
- Migration SQLite **v3** rétrocompatible (tests de migration v2 → v3) : profils de scan réutilisables, cibles multi-hôtes, observations `hosts`, `ports` (protocoles/états étendus), `services`, `os_fingerprints`, `nse_results`, `execution_history`, `conversations`, `messages`, `ai_providers`, préférences ; archivage/suppression ; rétention.
- Cycle de vie : abstraire le serveur en service supervisé (démarrage, arrêt propre, verrou d'instance, découverte via runtime file, reprise) sans encore imposer le tray ; politique de reprise explicite (une tâche interrompue n'est pas rejouée silencieusement).
- Règles de validation centralisées : cibles (IP, plages, CIDR, listes, exclusions, fichiers, groupes), ports, limites de ressources, autorisation explicite pour toute cible non loopback.
- Tests : CRUD, migrations, reprise/arrêt, limites, refus des cibles non autorisées.

### Lot 2 — Phase 3 : shell et modules console (moteur existant)

- Ajouter les entrées manquantes : Scripts NSE (état « non disponible » explicite tant que le moteur n'existe pas), Constructeur de scans personnalisés, Ro0t AI Hub.
- Brancher les modules sur l'API étendue : Découverte réseau (interfaces + sondes bornées), Scanner réseau, Explorateur d'hôtes, Explorateur de services, exploration détaillée d'un scan (ports, services, OS, chronologie), comparaison de deux scans, archivage/suppression.
- Navigation persistante, états chargement/erreur/vide, accès aux résultats sans interrompre les tâches.
- Tests : build TypeScript/Vite, parcours navigateur (lancement, navigation pendant un scan, fermeture/réouverture de l'onglet, comparaison, suppression), captures.

### Lot 3 — Phase 4A : intégration du moteur existant et extensions non privilégiées

- Exposer via jobs persistés : UDP loopback, découverte d'hôtes loopback, services (bannières), OS local, audit complet.
- Étendre : multi-cibles (liste, plage, CIDR borné, exclusion, import fichier, groupes), résolution DNS, détection de services structurée et persistée (bannières, confiance, service inconnu), états `Filtered` lorsque déductibles, options de temporisation/parallélisme/retransmission/logging.
- Export XML (schéma Nmap-compatible ou documenté), normal, grepable, JSON, CSV, TXT ; rapports par scan et par machine.
- Option **réseau local privé** uniquement derrière un opt-in explicite : interface dédiée, cibles RFC1918 autorisées, limites de débit et d'hôtes, confirmation manuelle, journalisation ; tests sur laboratoire autorisé.
- Tests comparatifs sur réseau de laboratoire pour chaque capacité annoncée, avec preuves et limites.

### Lot 4 — Phase 4B : méthodes raw/privilégiées et NSE (spikes séparés)

- **Spike 1 — privilèges et raw sockets** : démontrer sur Windows et Linux la faisabilité et les exigences d'élévation (SYN, ACK, Window, FIN, NULL, Xmas, Maimon, SCTP INIT/COOKIE-ECHO, IP protocol). Pour chaque méthode et plateforme : statut réel (`Implémenté` ou `Indisponible sur la plateforme`), garde-fous, confirmation explicite, aucun contournement par défaut.
- **Spike 2 — détection OS distante** : empreinte active si privilèges disponibles, sinon empreinte passive documentée ; jamais de fausse confiance.
- **Spike 3 — NSE** : évaluer un interpréteur Lua embarqué et son bac à sable, un dépôt de scripts compatible en licence, la sélection/catégories/arguments, la capture des sorties et erreurs, la mise à jour contrôlée. Si la compatibilité Nmap n'est pas démontrable, conserver le statut `Non implémenté` / `Partiellement implémenté` dans la matrice sans promesse de parité.
- Chaque spike est isolé, documenté et validé avant fusion.

### Lot 5 — Phase 5 : Ro0t AI Hub

- Backend : fournisseur NVIDIA, stockage sécurisé de la clé (trousseau système ou coffre chiffré backend), masquage strict dans toutes les réponses API, test de connexion, récupération dynamique des modèles auprès de l'API/catalogue NVIDIA au moment de la connexion (aucun identifiant codé en dur), règles de sélection automatique (privilégier les variantes Nemotron 3.5 Bolt réellement listées, sinon modèle de chat disponible), choix manuel dans Paramètres → Intelligence artificielle.
- Conversations locales persistées, création/suppression, streaming, contexte de scan transmis uniquement après activation explicite et affichage des données concernées ; suppression de la clé ; mode sans IA toujours complet.
- Tests : connexion mockée, sélection automatique sur catalogue simulé, absence de clé dans les logs/API/DB en clair, suppression, scan sans clé IA.

### Lot 6 — Phase 6 : System Tray et stabilisation

- Service persistant + icône tray : `ro0t dashboard` démarre le service, ouvre le dashboard, affiche l'icône ; fermer le navigateur n'arrête rien ; clic sur l'icône rouvre le dashboard ; menu avec état (tâches actives, port, version) ; « Quitter Ro0t » affiche les scans actifs et demande confirmation ; arrêt propre sans processus orphelin.
- Gestion des ports occupés, instance unique, démarrage automatique facultatif, arrêt inattendu et fichiers runtime obsolètes ; repli propre si aucune session de bureau (Linux headless).
- Compatibilité réelle avec Windows et Linux distribués ; conserver la compilation macOS.
- Tests : cycle de vie, fermeture navigateur, clic tray, sortie avec tâches actives, redémarrage, absence de processus orphelin, charge/performance.

### Lot 7 — Phase 7 : documentation et validation finale

- Guide utilisateur, documentation technique, installation, configuration, dépannage, référence des fonctionnalités.
- Mettre à jour `README.md`, `docs/IMPLEMENTATION_STATUS.md`, cette matrice (avec preuves) et `docs/SECURITY_MODEL.md`.
- Dérouler les 15 critères d'acceptation du §10 du cahier des charges sur un laboratoire autorisé, et publier les preuves (logs, captures, résultats de tests) sans données simulées.
- Aucune release/npm sans autorisation explicite.

## 9. Critères d'acceptation — couverture actuelle

| # | Critère (§10) | État actuel |
|---|---|---|
| 1 | Découverte des machines actives sur un réseau de laboratoire | Non couvert (loopback uniquement) |
| 2 | Scan de plusieurs machines | Non couvert |
| 3 | Sélection de ports personnalisés | Partiel (loopback) |
| 4 | Détection de services et versions | Partiel (CLI loopback, non persisté) |
| 5 | Identification des systèmes lorsque possible | Partiel (OS local seulement) |
| 6 | Exécution et affichage de résultats NSE | Non couvert |
| 7 | Consultation des résultats détaillés | Partiel (ports TCP) |
| 8 | Export des rapports | Partiel (TXT/JSON/HTML) |
| 9 | Comparaison de deux scans | Partiel (CLI) |
| 10 | Poursuite d'un scan pendant la navigation | Oui en Phase 1 (tâche serveur, navigation UI) |
| 11 | Conservation des tâches après fermeture du navigateur | Partiel (tant que le processus dashboard reste ouvert) |
| 12 | Fonctionnement du System Tray | Non couvert |
| 13 | Arrêt propre de l'application | Partiel (API/CLI/Ctrl+C ; pas de tray) |
| 14 | Connexion NVIDIA et sélection automatique d'un modèle | Non couvert (client CLI sans découverte de modèles) |
| 15 | Fonctionnement complet du scanner sans IA | Oui |

## 10. Risques et décisions à prendre avant les lots 3 à 6

1. **Modèle d'autorisation réseau local** : périmètre RFC1918 autorisé, confirmation par scan, limites, journalisation ; condition préalable à tout test LAN.
2. **Privilèges raw** : accepter que certaines méthodes soient indisponibles sans élévation et documenter le statut par plateforme.
3. **NSE** : périmètre réaliste et licence des scripts ; ne pas embarquer de scripts Nmap sans vérification juridique.
4. **Tray Linux** : dépendances de bureau et comportement headless à valider avant de choisir la bibliothèque.
5. **Stockage de la clé NVIDIA** : trousseau système vs coffre applicatif ; politique de suppression et de sauvegarde.
6. **IDs de modèles NVIDIA** : à récupérer dynamiquement au moment de l'implémentation ; aucun identifiant « Nemotron 3.5 Bolt » ne doit être codé en dur avant vérification.
7. **Reprise des scans** : décider si une tâche interrompue est simplement marquée `interrupted` ou reprise explicitement par l'utilisateur.

---

## 11. Mise à jour post-implémentation — Lots 1 à 7 (2026-12-25)

Cette section complète l'audit initial (qui reste la photo du commit `524af84`)
avec l'état **réel après implémentation des Lots 1 à 7** sur la branche `main`.
Les lots sont poussés (`55082ef`, correctif de test `ff947ba`) et la CI GitHub
Actions est verte sur Ubuntu et Windows (run `51843657171`). Ils sont publiés
dans la release GitHub `v0.2.0` (workflow release run `51847021297`, 4 archives
+ `release-manifest.json`) et le paquet npm `ro0t-cli@0.2.0` (run
`51848390709`, provenance SLSA) ; installation réelle vérifiée sous Windows x64
(`ro0t --version` → `ro0t 0.2.0`).

### 11.1 Preuves de validation

- CI GitHub Actions (`ci.yml`, run `51843657171`) : 9 jobs verts (Quality
  Ubuntu/Windows, npm package, quatre archives de distribution, validation des
  archives).
- `cargo fmt --all` : OK.
- `cargo clippy --workspace --all-targets -- -D warnings` : 0 avertissement.
- `cargo test --workspace` : **130 tests réussis sous Linux, 131 sous Windows**
  (le test tray Windows-only ne s'exécute pas sous Linux), dont :
  - `crates/r4-web/tests/console_api.rs` (6 tests d'intégration sur serveur
    loopback réel + fournisseur IA mock local) : capacités/interfaces/audit/
    autostart, profils et groupes de cibles, historique/comparaison/rapports
    7 formats, NSE (catalogue, CRUD, bac à sable, audit), coffre de clé et
    rédaction, chat IA (activation explicite, isolement des secrets, purge) ;
  - 11 tests unitaires `r4-web`, tests `r4-ai`, `r4-network`, `r4-storage`,
    `r4-jobs` et CLI `apps/ro0t/tests/cli.rs`.
- `npm run build` dans `web/console` : TypeScript + Vite OK en CI Ubuntu/Windows
  et localement.
- Parcours manuel dans Chrome headless le 2026-12-25 (non automatisé) : 15 routes
  sans erreur console, scan TCP loopback en 2 étapes, tâche, historique,
  rapports texte/CSV/HTML, NSE intégré, AI Hub hors ligne.
- **Non réalisé** : tests navigateur E2E automatisés, tests live NVIDIA, tests
  sur matériel/réseau de laboratoire.

### 11.2 État mis à jour par domaine (§4)

| Domaine §4 | Statut avant | Statut après Lots 1–7 | Preuve / limite réelle |
|---|---|---|---|
| 4.1 Gestion des cibles | Partiel | **Partiellement implémenté** | Listes, CIDR bornés (`/22` max), plages IPv4, exclusions, groupes de cibles, option DNS ; total ≤ 1 024 cibles. Loopback par défaut ; LAN privé uniquement avec `allow_lan=true` + `confirm_authorized=true` et audit `authorized_lan_scan_queued` ; cibles publiques refusées. Pas d'import fichier. |
| 4.2 Découverte des hôtes | Partiel | **Partiellement implémenté** | Tâche `host_discovery` / découverte réseau dans la console, interfaces exposées ; sondes actives limitées (pas de découverte LAN par défaut, pas d'ARP/ICMP raw). |
| 4.3 Analyse des ports | Partiel | **Partiellement implémenté** | 7 types de tâches (`tcp_scan`, `udp_scan`, `host_discovery`, `service_scan`, `os_scan`, `complete_scan`, `nse_scan`), protocole `tcp`/`udp`/`both`, profils intégrés + personnalisés + enregistrés, retries, délai, ports exclus, limites. **`connect` uniquement** : SYN/ACK/FIN/NULL/Xmas/etc. restent **non implémentés** (`unsupported_method`). |
| 4.4 Services et versions | Partiel | **Partiellement implémenté** | Détection de services par bannières/signatures de base, persistée et exposée (`/services`, exploration) ; pas de base de signatures complète ni de sonde par protocole. |
| 4.5 Systèmes d'exploitation | Partiel | **Partiellement implémenté** | Empreinte OS locale (`cfg!(target_os)`) et option `os_detection` ; pas d'empreinte distante. |
| 4.6 Scripts NSE | Non implémenté | **Partiellement implémenté** | 3 scripts intégrés en lecture seule (`ro0t-http-title`, `ro0t-http-headers`, `ro0t-service-banner`) + scripts Lua personnalisés en bac à sable Lua 5.4 (128 Kio max, sortie 8 000 caractères max, audit `nse_script_executed`). **Compatibilité Nmap non revendiquée** ; pas de dépôt de scripts Nmap. |
| 4.7 Paramètres avancés | Non implémenté | **Partiellement implémenté** | Timeout, concurrence, retries, délai, résolution DNS, intensité, IP source, scripts/catégories/arguments, exclusions. **Manipulation de paquets, évasion, usurpation, leurres, fragmentation : non implémentés** (réservés à des environnements de test autorisés). |
| 4.8 Résultats et rapports | Partiel | **Implémenté (périmètre Ro0t)** | 7 formats (`json`, `txt`, `html`, `xml`, `nmap`-style, `gnmap`, `csv`), filtre hôte, téléchargement, en-têtes `nosniff`. Le format « nmap » est un rendu texte de style Nmap, **pas une garantie de conformité de schéma Nmap**. |
| 4.9 Historique et comparaison | Partiel | **Implémenté (périmètre Ro0t)** | Filtres (type, état, recherche, archivés, période), comparaison (`hosts_added/removed`, ports `added/removed/changed`, services changés), archivage/étiquette, suppression. Étiquettes et archivage couverts par l'API ; pas de corbeille avec restauration. |

Synthèse : les fonctions de **console, gestion, persistance, rapports, historique,
IA et cycle de vie** sont implémentées ; les fonctions de **parité Nmap bas
niveau** (raw/SYN, évasion, OS distant, NSE complet, découverte LAN par défaut)
restent non implémentées ou partielles. **Aucune parité Nmap n'est déclarée.**

### 11.3 Lots réalisés

- **Lot 1** : 14 modules React actifs ; backend Axum complet (routes §7 de
  `CONSOLE.md`) ; SQLite **v3** (`scan_results`, `scan_profiles`,
  `target_groups`, `conversations`, `messages`, `ai_providers`).
- **Lot 2** : moteur de tâches unifié (7 types), validation centralisée
  (`validate_scan_request`), profils/groupes de cibles, constructeur de scans,
  exploration hôtes/services, scripts NSE.
- **Lot 3** : historique filtré, comparaison, archivage/suppression, rapports
  7 formats ; LAN privé derrière opt-in explicite + audit.
- **Lot 4** : NSE Lua en bac à sable + 3 scripts intégrés (les méthodes
  raw/privilégiées et l'évasion ne sont **pas** implémentées).
- **Lot 5** : Ro0t AI Hub — coffre chiffré XChaCha20-Poly1305, clé backend
  masquée/rédactionnée, catalogue dynamique sans identifiant codé en dur,
  sélection auto (score Nemotron 3.5 Bolt) + choix manuel, test de connexion,
  conversations locales, activation explicite du contexte, mode hors ligne,
  purge. Validé avec un **fournisseur mock local**, pas avec l'API NVIDIA live.
- **Lot 6** : service détaché `__serve`, `ro0t dashboard`, tray natif Windows
  (Linux/macOS : repli sans icône, code source macOS conservé), `ro0t stop`,
  autostart HKCU/XDG/LaunchAgent, instance unique, port occupé, reprise
  `interrupted`. **Non automatisé** : clic réel sur l'icône tray, mutation
  réelle de l'autostart dans les tests.
- **Lot 7** : mise à jour de `README.md`, `docs/CONSOLE.md`,
  `docs/IMPLEMENTATION_STATUS.md`, `docs/SECURITY_MODEL.md`,
  `docs/DATABASE.md` et de la présente matrice.

### 11.4 Critères d'acceptation (§10 du cahier des charges)

| # | Critère | État après Lots 1–7 | Preuve / limite |
|---|---|---|---|
| 1 | Découverte des machines actives sur un réseau de laboratoire | **Partiel** | Découverte loopback testée ; LAN privé possible uniquement sur opt-in explicite, non testé sur laboratoire réel |
| 2 | Scan de plusieurs machines | **Partiel** | Multi-cibles validé côté serveur (≤ 1 024) ; test d'exécution multi-hôtes sur laboratoire non réalisé |
| 3 | Sélection de ports personnalisés | **Oui** | Profils, ports personnalisés, exclusions ; testés via API (loopback) |
| 4 | Détection de services et versions | **Partiel** | Bannières de base persistées ; pas de base de signatures complète |
| 5 | Identification des systèmes lorsque possible | **Partiel** | OS local uniquement |
| 6 | Exécution et affichage de résultats NSE | **Partiel** | 3 scripts intégrés + Lua personnalisé en bac à sable ; compatibilité Nmap non revendiquée |
| 7 | Consultation des résultats détaillés | **Oui** | Historique, hôtes, services, détail de scan testés |
| 8 | Export des rapports | **Oui** | 7 formats testés |
| 9 | Comparaison de deux scans | **Oui** | Testée via API |
| 10 | Poursuite d'un scan pendant la navigation | **Oui** | Tâches côté serveur ; parcours manuel Chrome headless (scan loopback en 2 étapes, navigation entre modules) ; pas de test E2E automatisé |
| 11 | Conservation des tâches après fermeture du navigateur | **Oui** | Service détaché persistant ; fermer le navigateur/terminal n'arrête rien |
| 12 | Fonctionnement du System Tray | **Partiel** | Tray natif Windows + menu/état/confirmation testés unitairement ; clic réel non automatisé ; pas de tray natif Linux/macOS |
| 13 | Arrêt propre de l'application | **Oui (partiel tray)** | `ro0t stop`, arrêt protégé, confirmation tray, fichiers runtime nettoyés ; validé par tests CLI/API |
| 14 | Connexion NVIDIA et sélection automatique d'un modèle | **Oui (mock)** | Testé avec fournisseur mock local (catalogue dynamique, sélection auto, mode manuel) ; appel NVIDIA live non automatisé |
| 15 | Fonctionnement complet du scanner sans IA | **Oui** | Mode hors ligne par défaut ; toute la console fonctionne sans clé |

### 11.5 Reste à faire avant de revendiquer davantage

1. Ajouter des tests navigateur E2E automatisés (le parcours manuel dans Chrome
   headless a été rejoué le 2026-12-25 ; les Lots 1 à 7 sont validés par la CI
   Ubuntu/Windows).
2. Tester sur un laboratoire autorisé : multi-hôtes, découverte LAN opt-in,
   services, rapports.
3. Ajouter une icône tray native Linux/macOS si souhaité, en conservant le
   repli headless.
4. N'envisager raw/SYN/évasion/OS distant/NSE étendu que sur décision
   explicite, dans des environnements de test autorisés et sans revendiquer la
   parité Nmap avant preuves.

**Prochaine étape recommandée :** Lot 1 (Phase 2 — fondations backend, migration SQLite v3 et généralisation du gestionnaire de tâches), puis Lot 2 (Phase 3 — modules console branchés sur l'API étendue), avant les extensions moteur et l'IA.

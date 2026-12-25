use crate::{
    api::append_audit,
    error::ApiError,
    state::{AppState, now_unix_ms},
    tray::{autostart_status as tray_autostart_status, set_autostart_enabled},
};
use axum::{
    Json,
    body::Body,
    extract::{Path as AxumPath, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use r4_ai::{
    AiError, ChatMessage, MAX_HISTORY_TURNS, build_scan_context, mask_key, redact_secret,
    resolve_model, select_auto_model,
};
use r4_common::{AppConfig, validate_ai_endpoint};
use r4_domain::console::{ScanComparison, ScanOutcome};
use r4_network::{
    NSE_CATEGORIES, NseRunInput, delete_custom_nse_script, list_nse_scripts as list_nse_available,
    nse_script_source, run_nse_script as execute_nse_script, save_custom_nse_script,
};
use r4_report::{ReportFormat, render_outcome};
use r4_storage::{
    AiProviderRecord, MAX_HISTORY_LIMIT, ScanHistoryFilter, ScanProfileRecord, ScanResultRow,
    TargetGroupRecord,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, net::IpAddr, sync::Arc, time::Instant};
use uuid::Uuid;

const NVIDIA_PROVIDER_ID: &str = "nvidia";

fn platform_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unsupported"
    }
}

fn map_storage(error: r4_storage::StorageError) -> ApiError {
    match error {
        r4_storage::StorageError::InvalidRecord(message) => {
            ApiError::bad_request("invalid_record", message)
        }
        r4_storage::StorageError::InvalidHistoryLimit => ApiError::bad_request(
            "invalid_limit",
            format!("limite d'historique invalide (1 à {MAX_HISTORY_LIMIT})"),
        ),
        r4_storage::StorageError::InvalidJobHistoryLimit => {
            ApiError::bad_request("invalid_limit", "limite d'historique des tâches invalide")
        }
        other => ApiError::internal("storage_error", other),
    }
}

fn map_vault(error: r4_ai::VaultError) -> ApiError {
    tracing::error!(%error, "secret vault failure");
    ApiError::internal("vault_error", "coffre de secrets local indisponible")
}

fn truncate_chars(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max).collect();
    out.push('…');
    out
}

// ---------------------------------------------------------------------------
// Capabilities, network interfaces, explorers, audit, autostart
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct CapabilityRow {
    pub id: &'static str,
    pub label: &'static str,
    pub status: &'static str,
    pub detail: &'static str,
}

#[derive(Debug, Serialize)]
pub struct CapabilitiesResponse {
    pub platform: &'static str,
    pub tray_supported: bool,
    pub tray_status: &'static str,
    pub version: String,
    pub nmap_parity: Vec<CapabilityRow>,
    pub modules: Vec<CapabilityRow>,
    pub raw_methods: Vec<CapabilityRow>,
    pub security: Vec<CapabilityRow>,
    pub notes: Vec<&'static str>,
}

pub async fn capabilities(State(state): State<Arc<AppState>>) -> Json<CapabilitiesResponse> {
    let tray_supported = cfg!(target_os = "windows");
    Json(CapabilitiesResponse {
        platform: platform_name(),
        tray_supported,
        tray_status: if tray_supported {
            "Icône de zone de notification native Windows (Shell_NotifyIconW)"
        } else {
            "Repli sans icône : service supervisé au premier plan (aucune icône tray sur cette plateforme)"
        },
        version: state.version.clone(),
        nmap_parity: vec![
            CapabilityRow {
                id: "targets",
                label: "Gestion des cibles (§3.1)",
                status: "partiellement implémenté",
                detail: "IPv4/IPv6, listes, plages, CIDR bornés, exclusions et groupes de cibles ; découverte réelle limitée au loopback par défaut ou au laboratoire privé explicitement autorisé (RFC1918), pas de résolution DNS de cibles multi-hôtes.",
            },
            CapabilityRow {
                id: "discovery",
                label: "Découverte des hôtes (§3.2)",
                status: "partiellement implémenté",
                detail: "Énumération passive des interfaces et sondes TCP (22/443/80/445/3389) en mode autorisé ; pas d'ICMP, ARP actif ni traceroute.",
            },
            CapabilityRow {
                id: "ports",
                label: "Analyse des ports (§3.3)",
                status: "partiellement implémenté",
                detail: "TCP Connect, UDP borné, découverte, services, OS local et NSE contrôlé ; méthodes brutes (SYN/ACK/FIN/NULL/Xmas/Maimon/SCTP/IP) refusées explicitement.",
            },
            CapabilityRow {
                id: "services",
                label: "Services et versions (§3.4)",
                status: "partiellement implémenté",
                detail: "Bannières passives et sondes minimales avec signatures SSH/HTTP/FTP/SMTP/POP3/IMAP/Redis et score de confiance ; pas de base CPE ni de sonde par protocole.",
            },
            CapabilityRow {
                id: "os",
                label: "Systèmes d'exploitation (§3.5)",
                status: "partiellement implémenté",
                detail: "Heuristique locale uniquement (plateforme du moteur) ; aucune empreinte distante.",
            },
            CapabilityRow {
                id: "nse",
                label: "Scripts NSE (§3.6)",
                status: "partiellement implémenté",
                detail: "Interpréteur Lua 5.4 sandboxé, scripts intégrés et personnalisés, catégories, arguments, sorties et erreurs bornées ; sous-ensemble contrôlé, pas une compatibilité Nmap complète.",
            },
            CapabilityRow {
                id: "advanced",
                label: "Paramètres avancés (§3.7)",
                status: "partiellement implémenté",
                detail: "Timeout, concurrence, retries, délai inter-sondes, résolution DNS inverse, intensité, source IP et métadonnées ; pas de manipulation de paquets ni de contournement.",
            },
            CapabilityRow {
                id: "reports",
                label: "Résultats et rapports (§3.8)",
                status: "partiellement implémenté",
                detail: "Exports JSON, texte, HTML, XML documenté (sous-ensemble), normal, grepable et CSV ; le XML/normal/grepable ne prétend pas reproduire l'intégralité du format Nmap.",
            },
            CapabilityRow {
                id: "history",
                label: "Historique et comparaison (§3.9)",
                status: "implémenté",
                detail: "Historique SQLite filtrable, archivage, étiquetage, suppression, comparaison hôte/port/service de deux scans ; les tâches interrompues ne sont jamais rejouées silencieusement.",
            },
        ],
        modules: vec![
            CapabilityRow {
                id: "home",
                label: "Accueil",
                status: "implémenté",
                detail: "Vue d'ensemble de l'état du service, des tâches et du stockage local.",
            },
            CapabilityRow {
                id: "network-discovery",
                label: "Découverte réseau",
                status: "implémenté",
                detail: "Interfaces locales, groupes de cibles et lancement de découverte bornée.",
            },
            CapabilityRow {
                id: "network-scanner",
                label: "Scanner réseau",
                status: "implémenté",
                detail: "Scans multi-cibles TCP/UDP/services/OS/complet via le gestionnaire de tâches central.",
            },
            CapabilityRow {
                id: "port-scanner",
                label: "Scanner de ports",
                status: "implémenté",
                detail: "Plan en deux temps, confirmation explicite, progression et annulation.",
            },
            CapabilityRow {
                id: "host-explorer",
                label: "Exploration des hôtes",
                status: "implémenté",
                detail: "Hôtes observés, disponibilité et ports issus des résultats persistés.",
            },
            CapabilityRow {
                id: "service-explorer",
                label: "Exploration des services",
                status: "implémenté",
                detail: "Services, bannières, versions et confiance issus des résultats persistés.",
            },
            CapabilityRow {
                id: "nse",
                label: "Scripts NSE",
                status: "implémenté",
                detail: "Catalogue, création/édition/suppression de scripts personnalisés, exécution loopback contrôlée.",
            },
            CapabilityRow {
                id: "custom-builder",
                label: "Constructeur de scans personnalisés",
                status: "implémenté",
                detail: "Types de scans, cibles, exclusions, ports, options avancées et opt-in réseau local autorisé.",
            },
            CapabilityRow {
                id: "ai-hub",
                label: "Ro0t AI Hub",
                status: "implémenté",
                detail: "Chat local, conversations supprimables et partage de contexte de scan uniquement après activation explicite.",
            },
            CapabilityRow {
                id: "history",
                label: "Historique",
                status: "implémenté",
                detail: "Filtres serveur, archivage, étiquetage, suppression et comparaison.",
            },
            CapabilityRow {
                id: "reports",
                label: "Rapports",
                status: "implémenté",
                detail: "Aperçu, téléchargement et filtre par hôte pour tous les formats disponibles.",
            },
            CapabilityRow {
                id: "settings",
                label: "Paramètres",
                status: "implémenté",
                detail: "Configuration du moteur et de l'IA, sélection automatique ou manuelle du modèle.",
            },
            CapabilityRow {
                id: "ai-providers",
                label: "Gestion des fournisseurs IA",
                status: "implémenté",
                detail: "Fournisseur NVIDIA, clé chiffrée backend masquée/testable/supprimable, catalogue dynamique.",
            },
            CapabilityRow {
                id: "storage",
                label: "Stockage local",
                status: "implémenté",
                detail: "Compteurs, chemins et informations de rétention sans purge automatique.",
            },
        ],
        raw_methods: vec![
            CapabilityRow {
                id: "connect",
                label: "TCP Connect",
                status: "implémenté",
                detail: "Sonde complète non privilégiée, cible loopback ou laboratoire privé explicitement autorisé.",
            },
            CapabilityRow {
                id: "syn",
                label: "SYN scan",
                status: "non implémenté",
                detail: "Méthode reconnue puis refusée (unsupported_method) : aucun socket brut embarqué.",
            },
            CapabilityRow {
                id: "ack-window-fin-null-xmas-maimon",
                label: "ACK/Window/FIN/NULL/Xmas/Maimon",
                status: "non implémenté",
                detail: "Reconnues puis refusées explicitement ; réservées à un environnement de test autorisé avec élévation.",
            },
            CapabilityRow {
                id: "sctp",
                label: "SCTP INIT / COOKIE-ECHO",
                status: "non implémenté",
                detail: "Aucun moteur SCTP.",
            },
            CapabilityRow {
                id: "ip-protocol",
                label: "IP protocol scan",
                status: "non implémenté",
                detail: "Aucun accès paquets bruts.",
            },
            CapabilityRow {
                id: "evasion",
                label: "Manipulation de paquets / dissimulation",
                status: "non implémenté",
                detail: "Absente, désactivée par défaut et jamais contournée.",
            },
        ],
        security: vec![
            CapabilityRow {
                id: "loopback",
                label: "Écoute loopback",
                status: "implémenté",
                detail: "Bind strict 127.0.0.1, jamais d'interface externe.",
            },
            CapabilityRow {
                id: "auth",
                label: "Jeton de session et contrôle Host/Origin",
                status: "implémenté",
                detail: "Jeton 64 hexadécimal par lancement, comparaison en temps constant, validation Host/Origin.",
            },
            CapabilityRow {
                id: "headers",
                label: "CSP et en-têtes défensifs",
                status: "implémenté",
                detail: "CSP restrictive, X-Frame-Options DENY, nosniff, no-referrer, Permissions-Policy.",
            },
            CapabilityRow {
                id: "vault",
                label: "Coffre de clé IA",
                status: "implémenté",
                detail: "XChaCha20-Poly1305 côté backend (DPAPI Windows / clé 0600 Unix), clé jamais renvoyée par l'API.",
            },
            CapabilityRow {
                id: "audit",
                label: "Journal d'audit local",
                status: "implémenté",
                detail: "Événements JSONL sans secret pour les scans LAN autorisés et les envois de contexte IA.",
            },
            CapabilityRow {
                id: "raw-guard",
                label: "Garde-fous actions sensibles",
                status: "implémenté",
                detail: "Méthodes brutes refusées, confirmation explicite en deux temps, cibles publiques refusées.",
            },
        ],
        notes: vec![
            "Parité Nmap complète non atteinte et non revendiquée : les statuts ci-dessus décrivent uniquement le code et les tests présents.",
            "Le mode réseau local privé exige allow_lan + confirm_authorized, refuse les adresses publiques et journalise chaque mise en file.",
            "Aucune donnée simulée n'est présentée comme un résultat réel ; les états non observés restent distincts.",
        ],
    })
}

#[derive(Debug, Serialize)]
pub struct NetworkInterfacesResponse {
    pub platform: &'static str,
    pub interfaces: Vec<r4_platform::NetworkInterfaceInfo>,
    pub note: &'static str,
}

pub async fn network_interfaces() -> Result<Json<NetworkInterfacesResponse>, ApiError> {
    let interfaces = r4_platform::list_interfaces()
        .map_err(|error| ApiError::internal("interface_enumeration_failed", error))?;
    Ok(Json(NetworkInterfacesResponse {
        platform: platform_name(),
        interfaces,
        note: "Énumération passive des interfaces locales ; aucune sonde réseau n'est émise par cette route.",
    }))
}

#[derive(Debug, Serialize)]
pub struct HostExplorerRow {
    pub scan_id: Uuid,
    pub scan_kind: String,
    pub scan_started_at_unix_ms: u64,
    pub ip: IpAddr,
    pub hostname: Option<String>,
    pub mac: Option<String>,
    pub availability: String,
    pub open_ports: Vec<u16>,
    pub ports: Vec<Value>,
    pub services_count: usize,
    pub scripts_count: usize,
    pub has_os: bool,
}

#[derive(Debug, Serialize)]
pub struct HostsResponse {
    pub hosts: Vec<HostExplorerRow>,
    pub scans_examined: usize,
    pub note: &'static str,
}

pub async fn list_hosts(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ExplorerQuery>,
) -> Result<Json<HostsResponse>, ApiError> {
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let rows = {
        let database = state.db();
        database
            .list_scan_results(&ScanHistoryFilter {
                limit,
                ..ScanHistoryFilter::default()
            })
            .map_err(map_storage)?
    };
    let mut hosts = Vec::new();
    let mut scans_examined = 0usize;
    for row in rows.iter().take(80) {
        if let Some((outcome, _, _)) = {
            let database = state.db();
            database.get_scan_outcome(row.id).map_err(map_storage)?
        } {
            scans_examined += 1;
            for host in &outcome.hosts {
                let open_ports = host
                    .tcp_ports
                    .iter()
                    .chain(host.udp_ports.iter())
                    .filter(|port| {
                        matches!(
                            port.state,
                            r4_domain::console::ObservedPortState::Open
                                | r4_domain::console::ObservedPortState::OpenOrFiltered
                        )
                    })
                    .map(|port| port.port)
                    .collect();
                let ports = host
                    .tcp_ports
                    .iter()
                    .chain(host.udp_ports.iter())
                    .map(|port| {
                        json!({
                            "port": port.port,
                            "protocol": port.protocol,
                            "state": port.state.as_str(),
                            "reason": port.reason,
                            "elapsed_ms": port.elapsed_ms,
                        })
                    })
                    .collect();
                hosts.push(HostExplorerRow {
                    scan_id: outcome.scan_id,
                    scan_kind: outcome.kind.as_str().to_owned(),
                    scan_started_at_unix_ms: outcome.started_at_unix_ms,
                    ip: host.ip,
                    hostname: host.hostname.clone(),
                    mac: host.mac.clone(),
                    availability: serde_json::to_value(host.availability)
                        .ok()
                        .and_then(|value| value.as_str().map(str::to_owned))
                        .unwrap_or_else(|| "NotObserved".to_owned()),
                    open_ports,
                    ports,
                    services_count: host.services.len(),
                    scripts_count: host.scripts.len(),
                    has_os: host.os.is_some(),
                });
            }
        }
    }
    if let Some(filter) = query
        .query
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase)
    {
        hosts.retain(|host| {
            host.ip.to_string().contains(&filter)
                || host
                    .hostname
                    .as_deref()
                    .is_some_and(|name| name.to_ascii_lowercase().contains(&filter))
                || host.scan_id.to_string().contains(&filter)
        });
    }
    hosts.truncate(limit);
    Ok(Json(HostsResponse {
        hosts,
        scans_examined,
        note: "Vue agrégée des observations réellement persistées ; les hôtes non observés restent marqués NotObserved.",
    }))
}

#[derive(Debug, Serialize)]
pub struct ServiceExplorerRow {
    pub scan_id: Uuid,
    pub scan_kind: String,
    pub scan_started_at_unix_ms: u64,
    pub host: IpAddr,
    pub port: u16,
    pub protocol: String,
    pub name: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
    pub extra_info: Option<String>,
    pub confidence: u8,
    pub method: String,
    pub banner: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ServicesResponse {
    pub services: Vec<ServiceExplorerRow>,
    pub scans_examined: usize,
    pub note: &'static str,
}

pub async fn list_services(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ExplorerQuery>,
) -> Result<Json<ServicesResponse>, ApiError> {
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let rows = {
        let database = state.db();
        database
            .list_scan_results(&ScanHistoryFilter {
                limit,
                ..ScanHistoryFilter::default()
            })
            .map_err(map_storage)?
    };
    let mut services = Vec::new();
    let mut scans_examined = 0usize;
    for row in rows.iter().take(80) {
        if let Some((outcome, _, _)) = {
            let database = state.db();
            database.get_scan_outcome(row.id).map_err(map_storage)?
        } {
            scans_examined += 1;
            for host in &outcome.hosts {
                for service in &host.services {
                    services.push(ServiceExplorerRow {
                        scan_id: outcome.scan_id,
                        scan_kind: outcome.kind.as_str().to_owned(),
                        scan_started_at_unix_ms: outcome.started_at_unix_ms,
                        host: host.ip,
                        port: service.port,
                        protocol: service.protocol.clone(),
                        name: service.name.clone(),
                        product: service.product.clone(),
                        version: service.version.clone(),
                        extra_info: service.extra_info.clone(),
                        confidence: service.confidence,
                        method: service.method.clone(),
                        banner: service
                            .banner
                            .as_deref()
                            .map(|banner| truncate_chars(banner, 240)),
                    });
                }
            }
        }
    }
    if let Some(filter) = query
        .query
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase)
    {
        services.retain(|service| {
            service
                .name
                .as_deref()
                .unwrap_or_default()
                .to_ascii_lowercase()
                .contains(&filter)
                || service
                    .product
                    .as_deref()
                    .unwrap_or_default()
                    .to_ascii_lowercase()
                    .contains(&filter)
                || service.port.to_string().contains(&filter)
                || service.host.to_string().contains(&filter)
                || service.scan_id.to_string().contains(&filter)
        });
    }
    services.truncate(limit);
    Ok(Json(ServicesResponse {
        services,
        scans_examined,
        note: "Services issus des observations persistées ; la confiance reflète l'heuristique du moteur, sans base CVE.",
    }))
}

#[derive(Debug, Serialize)]
pub struct AuditResponse {
    pub path: String,
    pub present: bool,
    pub events: Vec<Value>,
    pub limit: usize,
    pub note: &'static str,
}

pub async fn list_audit(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ExplorerQuery>,
) -> Json<AuditResponse> {
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let mut events = Vec::new();
    let present = state.audit_path.exists();
    if let Ok(content) = fs::read_to_string(&state.audit_path) {
        for line in content.lines().rev().take(limit) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            match serde_json::from_str::<Value>(trimmed) {
                Ok(value) => events.push(value),
                Err(_) => events
                    .push(json!({"event": "unparsed", "details": truncate_chars(trimmed, 200)})),
            }
        }
    }
    Json(AuditResponse {
        path: state.audit_path.display().to_string(),
        present,
        events,
        limit,
        note: "Journal local des actions sensibles (scans LAN autorisés, partage explicite de contexte IA) ; aucun secret ni clé API n'y est écrit.",
    })
}

#[derive(Debug, Serialize)]
pub struct AutostartView {
    pub supported: bool,
    pub enabled: bool,
    pub mechanism: &'static str,
    pub location: String,
    pub note: String,
}

pub async fn autostart_status(State(_state): State<Arc<AppState>>) -> Json<AutostartView> {
    let status = tray_autostart_status();
    Json(AutostartView {
        supported: status.supported,
        enabled: status.enabled,
        mechanism: status.mechanism,
        location: status.location,
        note: status.note,
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutostartRequest {
    pub enabled: bool,
}

pub async fn set_autostart(
    State(_state): State<Arc<AppState>>,
    Json(request): Json<AutostartRequest>,
) -> Result<Json<AutostartView>, ApiError> {
    let status = set_autostart_enabled(request.enabled)
        .map_err(|error| ApiError::bad_request("autostart_failed", error))?;
    Ok(Json(AutostartView {
        supported: status.supported,
        enabled: status.enabled,
        mechanism: status.mechanism,
        location: status.location,
        note: status.note,
    }))
}

#[derive(Debug, Deserialize)]
pub struct ExplorerQuery {
    pub limit: Option<usize>,
    pub query: Option<String>,
}

// ---------------------------------------------------------------------------
// Scans, reports, profiles, target groups
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct ScansQuery {
    pub limit: Option<usize>,
    pub kind: Option<String>,
    pub state: Option<String>,
    pub query: Option<String>,
    pub archived: Option<bool>,
    pub from_unix_ms: Option<i64>,
    pub to_unix_ms: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ScansResponse {
    pub scans: Vec<ScanResultRow>,
    pub count: usize,
    pub limit: usize,
}

pub async fn list_scans(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ScansQuery>,
) -> Result<Json<ScansResponse>, ApiError> {
    let limit = query.limit.unwrap_or(100);
    if !(1..=MAX_HISTORY_LIMIT).contains(&limit) {
        return Err(ApiError::bad_request(
            "invalid_limit",
            format!("limite invalide (1 à {MAX_HISTORY_LIMIT})"),
        ));
    }
    let scans = {
        let database = state.db();
        database
            .list_scan_results(&ScanHistoryFilter {
                limit,
                kind: query.kind.clone(),
                state: query.state.clone(),
                query: query.query.clone(),
                archived: query.archived,
                from_unix_ms: query.from_unix_ms,
                to_unix_ms: query.to_unix_ms,
            })
            .map_err(map_storage)?
    };
    let count = scans.len();
    Ok(Json(ScansResponse {
        scans,
        count,
        limit,
    }))
}

#[derive(Debug, Deserialize)]
pub struct CompareQuery {
    pub left: Option<Uuid>,
    pub right: Option<Uuid>,
    pub ids: Option<String>,
}

pub async fn compare_scans(
    State(state): State<Arc<AppState>>,
    Query(query): Query<CompareQuery>,
) -> Result<Json<ScanComparison>, ApiError> {
    let (left_id, right_id) = if let (Some(left), Some(right)) = (query.left, query.right) {
        (left, right)
    } else if let Some(ids) = query.ids.as_deref() {
        let mut parts = ids
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let left = parts
            .next()
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| {
                ApiError::bad_request("invalid_compare", "identifiant gauche invalide")
            })?;
        let right = parts
            .next()
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| {
                ApiError::bad_request("invalid_compare", "identifiant droit invalide")
            })?;
        (left, right)
    } else {
        return Err(ApiError::bad_request(
            "invalid_compare",
            "fournissez left et right (UUID de scans)",
        ));
    };
    let (left, right) = {
        let database = state.db();
        let left = database
            .get_scan_outcome(left_id)
            .map_err(map_storage)?
            .map(|(outcome, _, _)| outcome)
            .ok_or_else(|| ApiError::not_found(format!("scan introuvable: {left_id}")))?;
        let right = database
            .get_scan_outcome(right_id)
            .map_err(map_storage)?
            .map(|(outcome, _, _)| outcome)
            .ok_or_else(|| ApiError::not_found(format!("scan introuvable: {right_id}")))?;
        (left, right)
    };
    Ok(Json(ScanComparison::between(&left, &right)))
}

fn legacy_ports_from_outcome(outcome: &ScanOutcome) -> Vec<Value> {
    let mut ports = Vec::new();
    for host in &outcome.hosts {
        for port in host.tcp_ports.iter().chain(host.udp_ports.iter()) {
            ports.push(json!({
                "target": host.ip,
                "port": port.port,
                "protocol": port.protocol,
                "status": port.state.to_legacy(),
                "state": port.state.as_str(),
                "reason": port.reason,
                "elapsed_ms": port.elapsed_ms,
            }));
        }
    }
    ports
}

pub async fn get_scan(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (outcome_opt, legacy) = {
        let database = state.db();
        (
            database.get_scan_outcome(id).map_err(map_storage)?,
            database.get_scan(id).map_err(map_storage)?,
        )
    };
    let Some((outcome, archived, label)) = outcome_opt else {
        return Err(ApiError::not_found(format!("scan introuvable: {id}")));
    };
    let is_legacy = legacy.is_some();
    let mut value = serde_json::to_value(&outcome)
        .map_err(|error| ApiError::internal("serialization_error", error))?;
    if let Some(object) = value.as_object_mut() {
        object.insert("id".to_owned(), json!(id));
        object.insert("archived".to_owned(), json!(archived));
        object.insert("label".to_owned(), json!(label));
        object.insert("legacy".to_owned(), json!(is_legacy));
        object.insert("scan_id".to_owned(), json!(id));
        let ports = if let Some(legacy) = legacy.as_ref() {
            serde_json::to_value(&legacy.ports)
                .map_err(|error| ApiError::internal("serialization_error", error))?
        } else {
            Value::Array(legacy_ports_from_outcome(&outcome))
        };
        object.insert("ports".to_owned(), ports);
        if let Some(legacy) = legacy.as_ref() {
            object.insert("selected_ports".to_owned(), json!(legacy.selected_ports));
        } else {
            object.insert("selected_ports".to_owned(), json!(outcome.config.ports));
        }
        object.insert(
            "config".to_owned(),
            serde_json::to_value(&outcome.config)
                .map_err(|error| ApiError::internal("serialization_error", error))?,
        );
    }
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchScanRequest {
    pub archived: Option<bool>,
    pub label: Option<String>,
}

pub async fn patch_scan(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
    Json(request): Json<PatchScanRequest>,
) -> Result<Json<ScanResultRow>, ApiError> {
    if request.archived.is_none() && request.label.is_none() {
        return Err(ApiError::bad_request(
            "empty_patch",
            "fournissez archived ou label",
        ));
    }
    let row = {
        let mut database = state.db();
        database
            .update_scan_meta(id, request.archived, request.label, now_unix_ms())
            .map_err(map_storage)?
    }
    .ok_or_else(|| ApiError::not_found(format!("scan introuvable: {id}")))?;
    Ok(Json(row))
}

pub async fn delete_scan(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let deleted = {
        let mut database = state.db();
        database.delete_scan(id).map_err(map_storage)?
    };
    if !deleted {
        return Err(ApiError::not_found(format!("scan introuvable: {id}")));
    }
    Ok(Json(json!({"deleted": true, "id": id})))
}

#[derive(Debug, Deserialize)]
pub struct ReportQuery {
    pub format: Option<String>,
    pub download: Option<bool>,
    pub host: Option<String>,
}

pub async fn get_report(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
    Query(query): Query<ReportQuery>,
) -> Result<Response, ApiError> {
    let format = match query.format.as_deref() {
        Some(raw) => ReportFormat::parse(raw).ok_or_else(|| {
            ApiError::bad_request(
                "invalid_format",
                "format de rapport invalide (json, text, html, xml, normal, grepable, csv)",
            )
        })?,
        None => ReportFormat::Text,
    };
    let outcome = {
        let database = state.db();
        database
            .get_scan_outcome(id)
            .map_err(map_storage)?
            .map(|(outcome, _, _)| outcome)
            .ok_or_else(|| ApiError::not_found(format!("scan introuvable: {id}")))?
    };
    let body = render_outcome(&outcome, format, query.host.as_deref())
        .map_err(|error| ApiError::internal("report_error", error))?;
    let disposition = if query.download.unwrap_or(false) {
        "attachment"
    } else {
        "inline"
    };
    let filename = format!("ro0t-scan-{id}.{}", format.extension());
    let mut response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, format.content_type())
        .header(
            header::CONTENT_DISPOSITION,
            format!("{disposition}; filename=\"{filename}\""),
        )
        .body(Body::from(body))
        .map_err(|error| ApiError::internal("response_error", error))?;
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}

#[derive(Debug, Serialize)]
pub struct ProfilesResponse {
    pub profiles: Vec<ScanProfileRecord>,
    pub note: &'static str,
}

pub async fn list_profiles(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ProfilesResponse>, ApiError> {
    let profiles = {
        let database = state.db();
        database.list_profiles().map_err(map_storage)?
    };
    Ok(Json(ProfilesResponse {
        profiles,
        note: "Profils intégrés en lecture seule et profils personnalisés persistés localement.",
    }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileRequest {
    pub name: String,
    pub description: Option<String>,
    pub ports: String,
    pub protocol: Option<String>,
}

pub async fn get_profile(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<ScanProfileRecord>, ApiError> {
    let profile = {
        let database = state.db();
        database.get_profile(&id).map_err(map_storage)?
    };
    profile
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("profil introuvable: {id}")))
}

pub async fn create_profile(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ProfileRequest>,
) -> Result<(StatusCode, Json<ScanProfileRecord>), ApiError> {
    let record = {
        let mut database = state.db();
        database
            .create_profile(
                &request.name,
                request.description.as_deref().unwrap_or(""),
                &request.ports,
                request.protocol.as_deref().unwrap_or("tcp"),
                now_unix_ms(),
            )
            .map_err(map_storage)?
    };
    Ok((StatusCode::CREATED, Json(record)))
}

pub async fn update_profile(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Json(request): Json<ProfileRequest>,
) -> Result<Json<ScanProfileRecord>, ApiError> {
    let record = {
        let mut database = state.db();
        database
            .update_profile(
                &id,
                &request.name,
                request.description.as_deref().unwrap_or(""),
                &request.ports,
                request.protocol.as_deref().unwrap_or("tcp"),
                now_unix_ms(),
            )
            .map_err(map_storage)?
    };
    record
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("profil introuvable: {id}")))
}

pub async fn delete_profile(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, ApiError> {
    let deleted = {
        let mut database = state.db();
        database.delete_profile(&id).map_err(map_storage)?
    };
    if !deleted {
        return Err(ApiError::not_found(format!("profil introuvable: {id}")));
    }
    Ok(Json(json!({"deleted": true, "id": id})))
}

#[derive(Debug, Serialize)]
pub struct TargetGroupsResponse {
    pub groups: Vec<TargetGroupRecord>,
}

pub async fn list_target_groups(
    State(state): State<Arc<AppState>>,
) -> Result<Json<TargetGroupsResponse>, ApiError> {
    let groups = {
        let database = state.db();
        database.list_target_groups().map_err(map_storage)?
    };
    Ok(Json(TargetGroupsResponse { groups }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetGroupRequest {
    pub name: String,
    pub targets: String,
    pub exclude_targets: Option<String>,
}

pub async fn create_target_group(
    State(state): State<Arc<AppState>>,
    Json(request): Json<TargetGroupRequest>,
) -> Result<(StatusCode, Json<TargetGroupRecord>), ApiError> {
    let record = {
        let mut database = state.db();
        database
            .create_target_group(
                &request.name,
                &request.targets,
                request.exclude_targets.as_deref().unwrap_or(""),
                now_unix_ms(),
            )
            .map_err(map_storage)?
    };
    Ok((StatusCode::CREATED, Json(record)))
}

pub async fn update_target_group(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
    Json(request): Json<TargetGroupRequest>,
) -> Result<Json<TargetGroupRecord>, ApiError> {
    let record = {
        let mut database = state.db();
        database
            .update_target_group(
                id,
                &request.name,
                &request.targets,
                request.exclude_targets.as_deref().unwrap_or(""),
                now_unix_ms(),
            )
            .map_err(map_storage)?
    };
    record
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("groupe de cibles introuvable: {id}")))
}

pub async fn delete_target_group(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let deleted = {
        let mut database = state.db();
        database.delete_target_group(id).map_err(map_storage)?
    };
    if !deleted {
        return Err(ApiError::not_found(format!(
            "groupe de cibles introuvable: {id}"
        )));
    }
    Ok(Json(json!({"deleted": true, "id": id})))
}

// ---------------------------------------------------------------------------
// NSE scripts
// ---------------------------------------------------------------------------

fn nse_dir(state: &AppState) -> std::path::PathBuf {
    state
        .nse_scripts_dir
        .clone()
        .unwrap_or_else(|| std::env::temp_dir().join("ro0t-nse-scripts"))
}

#[derive(Debug, Serialize)]
pub struct NseListResponse {
    pub scripts: Vec<r4_network::NseScriptInfo>,
    pub scripts_dir: String,
    pub categories: Vec<&'static str>,
    pub notice: &'static str,
    pub limits: NseLimits,
}

#[derive(Debug, Serialize)]
pub struct NseLimits {
    pub max_script_bytes: usize,
    pub max_output_chars: usize,
    pub compatibility: &'static str,
}

fn nse_limits() -> NseLimits {
    NseLimits {
        max_script_bytes: r4_network::MAX_NSE_SCRIPT_BYTES,
        max_output_chars: r4_network::MAX_NSE_OUTPUT_CHARS,
        compatibility: "Sous-ensemble Lua 5.4 sandboxé (portrule/action, http.get limité à la cible) ; pas de compatibilité Nmap complète ni de scripts Nmap embarqués.",
    }
}

pub async fn list_nse_scripts(State(state): State<Arc<AppState>>) -> Json<NseListResponse> {
    let dir = nse_dir(&state);
    let scripts = list_nse_available(Some(&dir));
    Json(NseListResponse {
        scripts,
        scripts_dir: dir.display().to_string(),
        categories: NSE_CATEGORIES.to_vec(),
        notice: "Scripts intégrés en lecture seule et scripts personnalisés locaux. Exécution limitée aux cibles loopback.",
        limits: nse_limits(),
    })
}

#[derive(Debug, Serialize)]
pub struct NseScriptDetail {
    pub info: r4_network::NseScriptInfo,
    pub source: String,
    pub editable: bool,
}

pub async fn get_nse_script(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<NseScriptDetail>, ApiError> {
    let dir = nse_dir(&state);
    let scripts = list_nse_available(Some(&dir));
    let info = scripts
        .into_iter()
        .find(|script| script.id == id)
        .ok_or_else(|| ApiError::not_found(format!("script introuvable: {id}")))?;
    let source = nse_script_source(&id, Some(&dir))
        .map_err(|error| ApiError::bad_request("nse_script_error", error))?;
    Ok(Json(NseScriptDetail {
        editable: !info.builtin,
        info,
        source,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveNseScriptRequest {
    pub id: String,
    pub source: String,
}

pub async fn save_nse_script(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SaveNseScriptRequest>,
) -> Result<(StatusCode, Json<r4_network::NseScriptInfo>), ApiError> {
    let dir = nse_dir(&state);
    let info = save_custom_nse_script(&dir, &request.id, &request.source)
        .map_err(|error| ApiError::bad_request("invalid_nse_script", error))?;
    Ok((StatusCode::CREATED, Json(info)))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateNseScriptRequest {
    pub source: String,
}

pub async fn update_nse_script(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
    Json(request): Json<UpdateNseScriptRequest>,
) -> Result<Json<r4_network::NseScriptInfo>, ApiError> {
    let dir = nse_dir(&state);
    let info = save_custom_nse_script(&dir, &id, &request.source)
        .map_err(|error| ApiError::bad_request("invalid_nse_script", error))?;
    Ok(Json(info))
}

pub async fn delete_nse_script(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, ApiError> {
    let dir = nse_dir(&state);
    if list_nse_available(Some(&dir))
        .into_iter()
        .find(|script| script.id == id)
        .is_some_and(|script| script.builtin)
    {
        return Err(ApiError::forbidden(
            "builtin_script",
            "un script intégré ne peut pas être supprimé",
        ));
    }
    delete_custom_nse_script(&dir, &id)
        .map_err(|error| ApiError::bad_request("nse_script_error", error))?;
    Ok(Json(json!({"deleted": true, "id": id})))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunNseRequest {
    pub script_id: String,
    pub target: Option<String>,
    pub port: u16,
    pub service: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
    pub banner: Option<String>,
    pub script_args: Option<String>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct RunNseResponse {
    pub script_id: String,
    pub ip: IpAddr,
    pub port: u16,
    pub output: String,
    pub elapsed_ms: u64,
    pub bounded: bool,
    pub notice: &'static str,
}

pub async fn run_nse_script(
    State(state): State<Arc<AppState>>,
    Json(request): Json<RunNseRequest>,
) -> Result<Json<RunNseResponse>, ApiError> {
    let target_raw = request
        .target
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("127.0.0.1");
    let ip: IpAddr = if target_raw.eq_ignore_ascii_case("localhost") {
        IpAddr::from([127, 0, 0, 1])
    } else {
        target_raw
            .parse()
            .map_err(|_| ApiError::bad_request("invalid_target", "adresse IP invalide"))?
    };
    if !ip.is_loopback() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "target_not_allowed",
            "l'exécution NSE directe est limitée au loopback; utilisez un scan NSE avec autorisation explicite pour le laboratoire privé",
        ));
    }
    if request.port == 0 {
        return Err(ApiError::bad_request(
            "invalid_port",
            "port invalide (1 à 65535)",
        ));
    }
    let dir = nse_dir(&state);
    let source = nse_script_source(&request.script_id, Some(&dir))
        .map_err(|error| ApiError::bad_request("nse_script_not_found", error))?;
    let input = NseRunInput {
        script_id: request.script_id.clone(),
        ip,
        hostname: None,
        port: request.port,
        service: request.service.clone(),
        product: request.product.clone(),
        version: request.version.clone(),
        banner: request.banner.clone(),
        script_args: request.script_args.clone().unwrap_or_default(),
        timeout_ms: request.timeout_ms.unwrap_or(3_000).clamp(50, 10_000),
    };
    let started = Instant::now();
    let script_id = request.script_id.clone();
    let output = tokio::task::spawn_blocking(move || execute_nse_script(&input, &source))
        .await
        .map_err(|error| ApiError::internal("nse_join_error", error))?
        .map_err(|error| ApiError::bad_request("nse_script_error", error))?;
    if output.chars().count() > r4_network::MAX_NSE_OUTPUT_CHARS {
        return Err(ApiError::internal(
            "nse_output_too_large",
            "sortie NSE au-delà de la borne autorisée",
        ));
    }
    append_audit(
        &state,
        "nse_script_executed",
        json!({"script_id": script_id, "target": ip, "port": request.port}),
    );
    Ok(Json(RunNseResponse {
        script_id,
        ip,
        port: request.port,
        output,
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        bounded: true,
        notice: "Exécution locale sandboxée sur cible loopback ; la sortie provient uniquement du script exécuté.",
    }))
}

// ---------------------------------------------------------------------------
// AI provider, models, key vault and conversations
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct AiProviderView {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub endpoint: String,
    pub model_mode: String,
    pub model_selected: Option<String>,
    pub model_resolved: Option<String>,
    pub model_reason: Option<String>,
    pub key_configured: bool,
    pub key_hint: Option<String>,
    pub last_test_status: Option<String>,
    pub last_test_at_unix_ms: Option<i64>,
    pub last_test_message: Option<String>,
    pub models: Vec<String>,
    pub models_fetched_at_unix_ms: Option<i64>,
    pub updated_at_unix_ms: i64,
}

#[derive(Debug, Serialize)]
pub struct AiStatusResponse {
    pub provider: AiProviderView,
    pub ai_enabled: bool,
    pub offline_available: bool,
    pub chat_ready: bool,
    pub auto_candidate: Option<String>,
    pub auto_candidate_reason: Option<String>,
    pub context_policy: &'static str,
    pub cloud_disclosure: &'static str,
    pub key_storage: &'static str,
    pub active_conversations: usize,
    pub stored_messages: usize,
}

#[derive(Debug, Serialize)]
pub struct AiModelsResponse {
    pub models: Vec<String>,
    pub model_mode: String,
    pub model_selected: Option<String>,
    pub model_resolved: Option<String>,
    pub model_reason: Option<String>,
    pub auto_candidate: Option<String>,
    pub auto_candidate_reason: Option<String>,
    pub fetched_at_unix_ms: Option<i64>,
    pub needs_test: bool,
    pub note: &'static str,
}

fn load_config(state: &AppState) -> Result<AppConfig, ApiError> {
    let _guard = state.config_guard();
    AppConfig::load(&state.config_path).map_err(|error| ApiError::internal("config_error", error))
}

fn save_config(state: &AppState, config: &AppConfig) -> Result<(), ApiError> {
    let _guard = state.config_guard();
    config
        .save(&state.config_path)
        .map_err(|error| ApiError::internal("config_save_error", error))
}

fn default_provider(endpoint: String) -> AiProviderRecord {
    AiProviderRecord {
        id: NVIDIA_PROVIDER_ID.to_owned(),
        name: "NVIDIA".to_owned(),
        kind: "nvidia_nim".to_owned(),
        endpoint,
        model_mode: "auto".to_owned(),
        model_selected: None,
        model_resolved: None,
        model_reason: None,
        key_hint: None,
        last_test_status: None,
        last_test_at_unix_ms: None,
        last_test_message: None,
        models: Vec::new(),
        models_fetched_at_unix_ms: None,
        updated_at_unix_ms: now_unix_ms(),
    }
}

fn load_provider(state: &AppState, config: &AppConfig) -> Result<AiProviderRecord, ApiError> {
    let stored = {
        let database = state.db();
        database
            .get_ai_provider(NVIDIA_PROVIDER_ID)
            .map_err(map_storage)?
    };
    Ok(stored.unwrap_or_else(|| default_provider(config.ai_endpoint.clone())))
}

fn provider_view(provider: &AiProviderRecord, key_configured: bool) -> AiProviderView {
    AiProviderView {
        id: provider.id.clone(),
        name: provider.name.clone(),
        kind: provider.kind.clone(),
        endpoint: provider.endpoint.clone(),
        model_mode: provider.model_mode.clone(),
        model_selected: provider.model_selected.clone(),
        model_resolved: provider.model_resolved.clone(),
        model_reason: provider.model_reason.clone(),
        key_configured,
        key_hint: provider.key_hint.clone(),
        last_test_status: provider.last_test_status.clone(),
        last_test_at_unix_ms: provider.last_test_at_unix_ms,
        last_test_message: provider.last_test_message.clone(),
        models: provider.models.clone(),
        models_fetched_at_unix_ms: provider.models_fetched_at_unix_ms,
        updated_at_unix_ms: provider.updated_at_unix_ms,
    }
}

fn ai_status_response(
    state: &AppState,
    config: &AppConfig,
    provider: &AiProviderRecord,
) -> Result<AiStatusResponse, ApiError> {
    let key_configured = state.vault.has_secret();
    let (active_conversations, stored_messages) = {
        let database = state.db();
        (
            database.count_conversations().map_err(map_storage)?,
            database.count_messages().map_err(map_storage)?,
        )
    };
    let auto = select_auto_model(&provider.models);
    let chat_ready = config.ai_enabled && key_configured && provider.model_resolved.is_some();
    Ok(AiStatusResponse {
        provider: provider_view(provider, key_configured),
        ai_enabled: config.ai_enabled,
        offline_available: true,
        chat_ready,
        auto_candidate: auto.as_ref().map(|(model, _)| model.clone()),
        auto_candidate_reason: auto.map(|(_, reason)| reason),
        context_policy: "Aucun scan n'est transmis sans activation explicite (include_scan_context=true et scan_ids sélectionnés) pour chaque message.",
        cloud_disclosure: "Lors d'un message Ro0t AI Hub, le texte du message, l'historique borné de la conversation et, uniquement si activé, le résumé des scans sélectionnés sont envoyés au fournisseur cloud NVIDIA via son endpoint configuré. Le mode local sans IA reste entièrement fonctionnel.",
        key_storage: "Clé stockée uniquement côté backend dans un coffre chiffré local (XChaCha20-Poly1305, clé protégée par DPAPI sous Windows ou permissions 0600 sous Unix) ; jamais renvoyée par l'API.",
        active_conversations,
        stored_messages,
    })
}

pub async fn ai_status(
    State(state): State<Arc<AppState>>,
) -> Result<Json<AiStatusResponse>, ApiError> {
    let config = load_config(&state)?;
    let provider = load_provider(&state, &config)?;
    Ok(Json(ai_status_response(&state, &config, &provider)?))
}

pub async fn ai_provider(
    State(state): State<Arc<AppState>>,
) -> Result<Json<AiStatusResponse>, ApiError> {
    ai_status(State(state)).await
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateAiProviderRequest {
    pub endpoint: Option<String>,
    pub model_mode: Option<String>,
    pub model_selected: Option<String>,
    pub ai_enabled: Option<bool>,
}

pub async fn update_ai_provider(
    State(state): State<Arc<AppState>>,
    Json(request): Json<UpdateAiProviderRequest>,
) -> Result<Json<AiStatusResponse>, ApiError> {
    let mut config = load_config(&state)?;
    let mut provider = load_provider(&state, &config)?;
    if let Some(endpoint) = request.endpoint.as_deref() {
        let trimmed = endpoint.trim();
        validate_ai_endpoint(trimmed)
            .map_err(|error| ApiError::bad_request("invalid_endpoint", error))?;
        if provider.endpoint != trimmed {
            provider.endpoint = trimmed.to_owned();
            provider.last_test_status = None;
            provider.last_test_at_unix_ms = None;
            provider.last_test_message = Some(
                "Endpoint modifié : testez à nouveau la connexion pour récupérer le catalogue."
                    .to_owned(),
            );
            provider.models.clear();
            provider.models_fetched_at_unix_ms = None;
            provider.model_resolved = None;
            provider.model_reason = None;
        }
        config.ai_endpoint = trimmed.to_owned();
    }
    if let Some(enabled) = request.ai_enabled {
        config.ai_enabled = enabled;
    }
    if let Some(mode) = request.model_mode.as_deref() {
        let mode = mode.trim().to_ascii_lowercase();
        if !matches!(mode.as_str(), "auto" | "manual") {
            return Err(ApiError::bad_request(
                "invalid_model_mode",
                "mode de modèle invalide (auto ou manual)",
            ));
        }
        provider.model_mode = mode;
    }
    if let Some(selected) = request.model_selected.as_deref() {
        let selected = selected.trim();
        provider.model_selected = if selected.is_empty() {
            None
        } else {
            Some(selected.to_owned())
        };
    }
    if provider.model_mode == "auto" {
        match resolve_model("auto", None, &provider.models) {
            Ok((model, reason)) => {
                provider.model_resolved = Some(model);
                provider.model_reason = Some(reason);
            }
            Err(_) if provider.models.is_empty() => {
                provider.model_resolved = None;
                provider.model_reason = Some(
                    "Catalogue non récupéré : testez la connexion pour découvrir les modèles disponibles."
                        .to_owned(),
                );
            }
            Err(error) => return Err(map_ai_error(error)),
        }
    } else if !provider.models.is_empty() {
        let (model, reason) = resolve_model(
            "manual",
            provider.model_selected.as_deref(),
            &provider.models,
        )
        .map_err(map_ai_error)?;
        provider.model_resolved = Some(model);
        provider.model_reason = Some(reason);
    } else {
        return Err(ApiError::bad_request(
            "catalog_required",
            "le catalogue de modèles n'est pas encore découvert : testez d'abord la connexion au fournisseur",
        ));
    }
    provider.updated_at_unix_ms = now_unix_ms();
    {
        let mut database = state.db();
        database
            .upsert_ai_provider(&provider)
            .map_err(map_storage)?;
    }
    save_config(&state, &config)?;
    append_audit(
        &state,
        "ai_provider_updated",
        json!({
            "model_mode": provider.model_mode,
            "model_selected": provider.model_selected,
            "ai_enabled": config.ai_enabled,
            "endpoint_changed": request.endpoint.is_some(),
        }),
    );
    Ok(Json(ai_status_response(&state, &config, &provider)?))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveAiKeyRequest {
    pub api_key: String,
}

fn validate_api_key(secret: &str) -> Result<String, ApiError> {
    let trimmed = secret.trim();
    if trimmed.len() < 8 || trimmed.len() > 512 {
        return Err(ApiError::bad_request(
            "invalid_api_key",
            "clé API invalide (8 à 512 caractères)",
        ));
    }
    if trimmed
        .chars()
        .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(ApiError::bad_request(
            "invalid_api_key",
            "la clé API ne doit contenir ni espace ni caractère de contrôle",
        ));
    }
    Ok(trimmed.to_owned())
}

#[derive(Debug, Serialize)]
pub struct AiKeyResponse {
    pub key_configured: bool,
    pub key_hint: Option<String>,
    pub message: &'static str,
}

pub async fn save_ai_key(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SaveAiKeyRequest>,
) -> Result<Json<AiKeyResponse>, ApiError> {
    let secret = validate_api_key(&request.api_key)?;
    state.vault.save_secret(&secret).map_err(map_vault)?;
    let config = load_config(&state)?;
    let mut provider = load_provider(&state, &config)?;
    provider.key_hint = Some(mask_key(&secret));
    provider.last_test_status = Some("untested".to_owned());
    provider.last_test_at_unix_ms = None;
    provider.last_test_message = Some(
        "Clé enregistrée dans le coffre backend ; testez la connexion pour découvrir les modèles."
            .to_owned(),
    );
    provider.updated_at_unix_ms = now_unix_ms();
    {
        let mut database = state.db();
        database
            .upsert_ai_provider(&provider)
            .map_err(map_storage)?;
    }
    append_audit(
        &state,
        "ai_key_saved",
        json!({"provider": NVIDIA_PROVIDER_ID, "key_hint": mask_key(&secret)}),
    );
    Ok(Json(AiKeyResponse {
        key_configured: true,
        key_hint: provider.key_hint,
        message: "Clé enregistrée dans le coffre chiffré backend ; elle ne sera plus jamais renvoyée en clair.",
    }))
}

pub async fn delete_ai_key(
    State(state): State<Arc<AppState>>,
) -> Result<Json<AiKeyResponse>, ApiError> {
    let deleted = state.vault.delete_secret().map_err(map_vault)?;
    let config = load_config(&state)?;
    let mut provider = load_provider(&state, &config)?;
    provider.key_hint = None;
    provider.last_test_status = None;
    provider.last_test_at_unix_ms = None;
    provider.last_test_message = Some("Clé supprimée du coffre backend.".to_owned());
    provider.models.clear();
    provider.models_fetched_at_unix_ms = None;
    provider.model_resolved = None;
    provider.model_reason = None;
    provider.updated_at_unix_ms = now_unix_ms();
    {
        let mut database = state.db();
        database
            .upsert_ai_provider(&provider)
            .map_err(map_storage)?;
    }
    append_audit(
        &state,
        "ai_key_deleted",
        json!({"provider": NVIDIA_PROVIDER_ID, "had_key": deleted}),
    );
    Ok(Json(AiKeyResponse {
        key_configured: false,
        key_hint: None,
        message: "Clé API supprimée du backend et catalogue de modèles effacé.",
    }))
}

fn map_ai_error(error: AiError) -> ApiError {
    match error {
        AiError::InvalidRequest(message) | AiError::InvalidEndpoint(message) => {
            ApiError::bad_request("invalid_ai_request", message)
        }
        AiError::MissingKey => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ai_key_missing",
            "aucune clé API NVIDIA n'est configurée côté backend",
        ),
        AiError::NoModel(message) => ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "model_unavailable",
            message,
        ),
        AiError::Vault(message) => ApiError::internal("vault_error", message),
        other => ApiError::new(
            StatusCode::BAD_GATEWAY,
            "ai_provider_error",
            other.to_string(),
        ),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestAiRequest {
    pub api_key: Option<String>,
}

pub async fn test_ai_provider(
    State(state): State<Arc<AppState>>,
    Json(request): Json<TestAiRequest>,
) -> Result<Json<AiStatusResponse>, ApiError> {
    let config = load_config(&state)?;
    let mut provider = load_provider(&state, &config)?;
    let supplied_key = match request
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(validate_api_key(raw)?),
        None => None,
    };
    let (secret, from_request) = match supplied_key {
        Some(secret) => (secret, true),
        None => (
            state
                .vault
                .load_secret()
                .map_err(map_vault)?
                .ok_or_else(|| {
                    ApiError::new(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "ai_key_missing",
                        "aucune clé API NVIDIA n'est configurée côté backend",
                    )
                })?,
            false,
        ),
    };
    let started_at = now_unix_ms();
    match state
        .ai_client
        .list_models(&provider.endpoint, &secret, started_at)
        .await
    {
        Ok(catalog) => {
            if from_request {
                state.vault.save_secret(&secret).map_err(map_vault)?;
                provider.key_hint = Some(mask_key(&secret));
            }
            provider.models = catalog.models;
            provider.models_fetched_at_unix_ms = Some(catalog.fetched_at_unix_ms);
            provider.last_test_at_unix_ms = Some(started_at);
            let resolution = resolve_model(
                &provider.model_mode,
                provider.model_selected.as_deref(),
                &provider.models,
            );
            match resolution {
                Ok((model, reason)) => {
                    provider.model_resolved = Some(model);
                    provider.model_reason = Some(reason);
                }
                Err(error) => {
                    provider.model_resolved = None;
                    provider.model_reason = Some(error.to_string());
                    provider.last_test_status = Some("error".to_owned());
                    provider.last_test_message = Some(format!(
                        "Catalogue récupéré ({} modèles) mais aucun modèle utilisable : {error}",
                        provider.models.len()
                    ));
                    provider.updated_at_unix_ms = now_unix_ms();
                    {
                        let mut database = state.db();
                        database
                            .upsert_ai_provider(&provider)
                            .map_err(map_storage)?;
                    }
                    return Err(map_ai_error(error));
                }
            }
            provider.last_test_status = Some("ok".to_owned());
            provider.last_test_message = Some(format!(
                "Connexion réussie : {} modèle(s) découvert(s) depuis le catalogue fournisseur.",
                provider.models.len()
            ));
            provider.updated_at_unix_ms = now_unix_ms();
            {
                let mut database = state.db();
                database
                    .upsert_ai_provider(&provider)
                    .map_err(map_storage)?;
            }
            append_audit(
                &state,
                "ai_connection_tested",
                json!({
                    "provider": NVIDIA_PROVIDER_ID,
                    "status": "ok",
                    "models_count": provider.models.len(),
                    "model_resolved": provider.model_resolved,
                    "key_saved_from_request": from_request,
                }),
            );
            Ok(Json(ai_status_response(&state, &config, &provider)?))
        }
        Err(error) => {
            let message = redact_secret(&error.to_string(), &secret);
            provider.last_test_status = Some("error".to_owned());
            provider.last_test_at_unix_ms = Some(started_at);
            provider.last_test_message = Some(truncate_chars(&message, 300));
            provider.updated_at_unix_ms = now_unix_ms();
            {
                let mut database = state.db();
                database
                    .upsert_ai_provider(&provider)
                    .map_err(map_storage)?;
            }
            append_audit(
                &state,
                "ai_connection_tested",
                json!({"provider": NVIDIA_PROVIDER_ID, "status": "error"}),
            );
            Err(ApiError::new(
                StatusCode::BAD_GATEWAY,
                "provider_test_failed",
                message,
            ))
        }
    }
}

pub async fn ai_models(
    State(state): State<Arc<AppState>>,
) -> Result<Json<AiModelsResponse>, ApiError> {
    let config = load_config(&state)?;
    let provider = load_provider(&state, &config)?;
    let auto = select_auto_model(&provider.models);
    Ok(Json(AiModelsResponse {
        needs_test: provider.models.is_empty(),
        models: provider.models.clone(),
        model_mode: provider.model_mode.clone(),
        model_selected: provider.model_selected.clone(),
        model_resolved: provider.model_resolved.clone(),
        model_reason: provider.model_reason.clone(),
        auto_candidate: auto.as_ref().map(|(model, _)| model.clone()),
        auto_candidate_reason: auto.map(|(_, reason)| reason),
        fetched_at_unix_ms: provider.models_fetched_at_unix_ms,
        note: "Catalogue obtenu dynamiquement auprès du fournisseur ; aucun identifiant de modèle n'est codé en dur dans le sélecteur.",
    }))
}

#[derive(Debug, Serialize)]
pub struct ConversationsResponse {
    pub conversations: Vec<r4_storage::ConversationRecord>,
}

pub async fn list_conversations(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ConversationsResponse>, ApiError> {
    let conversations = {
        let database = state.db();
        database.list_conversations().map_err(map_storage)?
    };
    Ok(Json(ConversationsResponse { conversations }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateConversationRequest {
    pub title: Option<String>,
}

pub async fn create_conversation(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateConversationRequest>,
) -> Result<(StatusCode, Json<r4_storage::ConversationRecord>), ApiError> {
    let record = {
        let mut database = state.db();
        database
            .create_conversation(
                request.title.as_deref().unwrap_or("Nouvelle conversation"),
                now_unix_ms(),
            )
            .map_err(map_storage)?
    };
    Ok((StatusCode::CREATED, Json(record)))
}

#[derive(Debug, Serialize)]
pub struct ConversationDetail {
    pub conversation: r4_storage::ConversationRecord,
    pub messages: Vec<r4_storage::MessageRecord>,
}

pub async fn get_conversation(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Json<ConversationDetail>, ApiError> {
    let (conversation, messages) = {
        let database = state.db();
        let conversation = database
            .get_conversation(id)
            .map_err(map_storage)?
            .ok_or_else(|| ApiError::not_found(format!("conversation introuvable: {id}")))?;
        let messages = database.list_messages(id).map_err(map_storage)?;
        (conversation, messages)
    };
    Ok(Json(ConversationDetail {
        conversation,
        messages,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameConversationRequest {
    pub title: String,
}

pub async fn rename_conversation(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
    Json(request): Json<RenameConversationRequest>,
) -> Result<Json<r4_storage::ConversationRecord>, ApiError> {
    let record = {
        let mut database = state.db();
        database
            .update_conversation_title(id, &request.title, now_unix_ms())
            .map_err(map_storage)?
    };
    record
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("conversation introuvable: {id}")))
}

pub async fn delete_conversation(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let deleted = {
        let mut database = state.db();
        database.delete_conversation(id).map_err(map_storage)?
    };
    if !deleted {
        return Err(ApiError::not_found(format!(
            "conversation introuvable: {id}"
        )));
    }
    append_audit(
        &state,
        "ai_conversation_deleted",
        json!({"conversation_id": id}),
    );
    Ok(Json(json!({"deleted": true, "id": id})))
}

#[derive(Debug, Serialize)]
pub struct MessagesResponse {
    pub messages: Vec<r4_storage::MessageRecord>,
}

pub async fn list_messages(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Json<MessagesResponse>, ApiError> {
    let messages = {
        let database = state.db();
        database
            .get_conversation(id)
            .map_err(map_storage)?
            .ok_or_else(|| ApiError::not_found(format!("conversation introuvable: {id}")))?;
        database.list_messages(id).map_err(map_storage)?
    };
    Ok(Json(MessagesResponse { messages }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SendMessageRequest {
    pub content: String,
    pub include_scan_context: Option<bool>,
    pub scan_ids: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct ContextSharedView {
    pub activated: bool,
    pub scan_ids: Vec<String>,
    pub characters: usize,
    pub preview: Option<String>,
    pub note: &'static str,
}

#[derive(Debug, Serialize)]
pub struct SendMessageResponse {
    pub user_message: r4_storage::MessageRecord,
    pub assistant_message: Option<r4_storage::MessageRecord>,
    pub error_message: Option<r4_storage::MessageRecord>,
    pub model: Option<String>,
    pub provider: &'static str,
    pub context_shared: ContextSharedView,
    pub usage: Option<Value>,
}

pub async fn send_message(
    State(state): State<Arc<AppState>>,
    AxumPath(conversation_id): AxumPath<Uuid>,
    Json(request): Json<SendMessageRequest>,
) -> Result<Json<SendMessageResponse>, ApiError> {
    let content = request.content.trim();
    if content.is_empty() {
        return Err(ApiError::bad_request(
            "empty_message",
            "le message ne peut pas être vide",
        ));
    }
    if content.chars().count() > 12_000 {
        return Err(ApiError::bad_request(
            "message_too_long",
            "message trop long (12000 caractères maximum)",
        ));
    }
    {
        let database = state.db();
        database
            .get_conversation(conversation_id)
            .map_err(map_storage)?
            .ok_or_else(|| {
                ApiError::not_found(format!("conversation introuvable: {conversation_id}"))
            })?;
    }
    let activation_requested = request.include_scan_context.unwrap_or(false);
    let requested_scan_ids: Vec<String> = request
        .scan_ids
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .collect();
    if !activation_requested && !requested_scan_ids.is_empty() {
        return Err(ApiError::bad_request(
            "context_activation_required",
            "activez explicitement le partage de contexte de scan avant d'inclure des scans",
        ));
    }
    let context_shared = if activation_requested {
        if requested_scan_ids.is_empty() {
            return Err(ApiError::bad_request(
                "scan_selection_required",
                "sélectionnez au moins un scan pour activer le partage de contexte",
            ));
        }
        if requested_scan_ids.len() > 5 {
            return Err(ApiError::bad_request(
                "too_many_scans",
                "au plus 5 scans peuvent être joints au contexte",
            ));
        }
        let mut outcomes: Vec<ScanOutcome> = Vec::new();
        let mut unique_ids: Vec<String> = Vec::new();
        for raw in &requested_scan_ids {
            let id: Uuid = raw.parse().map_err(|_| {
                ApiError::bad_request("invalid_scan_id", "identifiant de scan invalide")
            })?;
            let outcome = {
                let database = state.db();
                database
                    .get_scan_outcome(id)
                    .map_err(map_storage)?
                    .map(|(outcome, _, _)| outcome)
                    .ok_or_else(|| ApiError::not_found(format!("scan introuvable: {id}")))?
            };
            if !unique_ids.iter().any(|existing| existing == raw) {
                unique_ids.push(raw.clone());
                outcomes.push(outcome);
            }
        }
        let (text, scan_ids) = build_scan_context(&outcomes, true)
            .map_err(map_ai_error)?
            .ok_or_else(|| {
                ApiError::bad_request(
                    "context_activation_required",
                    "activation explicite requise pour partager le contexte",
                )
            })?;
        let characters = text.chars().count();
        let preview = Some(truncate_chars(&text, 600));
        (
            Some(text),
            ContextSharedView {
                activated: true,
                scan_ids,
                characters,
                preview,
                note: "Contexte de scan partagé avec le fournisseur NVIDIA uniquement pour ce message, après activation explicite.",
            },
        )
    } else {
        (
            None,
            ContextSharedView {
                activated: false,
                scan_ids: Vec::new(),
                characters: 0,
                preview: None,
                note: "Aucun scan n'est joint ni transmis pour ce message.",
            },
        )
    };
    let config = load_config(&state)?;
    if !config.ai_enabled {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "ai_disabled",
            "le mode IA est désactivé dans Paramètres → Intelligence artificielle ; le scanner reste entièrement fonctionnel hors IA",
        ));
    }
    let secret = state
        .vault
        .load_secret()
        .map_err(map_vault)?
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "ai_key_missing",
                "aucune clé API NVIDIA n'est configurée côté backend",
            )
        })?;
    let provider = load_provider(&state, &config)?;
    let model = provider.model_resolved.clone().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ai_model_not_ready",
            "aucun modèle résolu : testez la connexion et choisissez un modèle dans Paramètres → Intelligence artificielle",
        )
    })?;
    let (context_text, context_view) = context_shared;
    let _guard = state.ai_chat_lock.lock().await;
    let history = {
        let database = state.db();
        database
            .list_messages(conversation_id)
            .map_err(map_storage)?
    };
    let max_messages = MAX_HISTORY_TURNS.saturating_mul(2);
    let history_tail = if history.len() > max_messages {
        &history[history.len() - max_messages..]
    } else {
        &history[..]
    };
    let mut chat_messages = vec![ChatMessage {
        role: "system".to_owned(),
        content: "Tu es l'assistant de Ro0t Security Console. Réponds en français, de manière concise et factuelle. Appuie-toi uniquement sur le contexte fourni et les connaissances générales de sécurité défensive ; ne prétends jamais qu'une observation incertaine est certaine.".to_owned(),
    }];
    if let Some(context_text) = context_text.as_deref() {
        chat_messages.push(ChatMessage {
            role: "system".to_owned(),
            content: format!(
                "Contexte de scans explicitement partagé par l'utilisateur pour ce message :\n{context_text}"
            ),
        });
    }
    for message in history_tail {
        if matches!(message.role.as_str(), "user" | "assistant") {
            chat_messages.push(ChatMessage {
                role: message.role.clone(),
                content: message.content.clone(),
            });
        }
    }
    chat_messages.push(ChatMessage {
        role: "user".to_owned(),
        content: content.to_owned(),
    });
    let context_metadata = if context_view.activated {
        Some(json!({
            "activated": true,
            "scan_ids": context_view.scan_ids,
            "characters": context_view.characters,
            "preview": context_view.preview,
        }))
    } else {
        Some(json!({"activated": false}))
    };
    let user_message = {
        let mut database = state.db();
        database
            .add_message(
                conversation_id,
                "user",
                content,
                None,
                context_metadata.as_ref(),
                now_unix_ms(),
            )
            .map_err(map_storage)?
    };
    if context_view.activated {
        append_audit(
            &state,
            "ai_scan_context_shared",
            json!({
                "conversation_id": conversation_id,
                "scan_ids": context_view.scan_ids,
                "characters": context_view.characters,
                "model": model,
            }),
        );
    }
    match state
        .ai_client
        .chat(&provider.endpoint, &secret, &model, &chat_messages)
        .await
    {
        Ok(completion) => {
            let assistant_message = {
                let mut database = state.db();
                database
                    .add_message(
                        conversation_id,
                        "assistant",
                        &completion.content,
                        Some(&completion.model),
                        None,
                        now_unix_ms(),
                    )
                    .map_err(map_storage)?
            };
            let usage =
                if completion.prompt_tokens.is_some() || completion.completion_tokens.is_some() {
                    Some(json!({
                        "prompt_tokens": completion.prompt_tokens,
                        "completion_tokens": completion.completion_tokens,
                    }))
                } else {
                    None
                };
            Ok(Json(SendMessageResponse {
                user_message,
                assistant_message: Some(assistant_message),
                error_message: None,
                model: Some(completion.model),
                provider: NVIDIA_PROVIDER_ID,
                context_shared: context_view,
                usage,
            }))
        }
        Err(error) => {
            let message = redact_secret(&error.to_string(), &secret);
            let error_message = {
                let mut database = state.db();
                database
                    .add_message(
                        conversation_id,
                        "error",
                        &message,
                        Some(&model),
                        None,
                        now_unix_ms(),
                    )
                    .map_err(map_storage)?
            };
            let mut api_error = map_ai_error(error);
            api_error.message = message;
            api_error.active_jobs = None;
            let _ = error_message;
            Err(api_error)
        }
    }
}

pub async fn delete_ai_data(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let (conversation_ids, messages_deleted) = {
        let database = state.db();
        (
            database
                .list_conversations()
                .map_err(map_storage)?
                .into_iter()
                .map(|conversation| conversation.id)
                .collect::<Vec<_>>(),
            database.count_messages().map_err(map_storage)?,
        )
    };
    let deleted_conversations = conversation_ids.len();
    {
        let mut database = state.db();
        for id in conversation_ids {
            database.delete_conversation(id).map_err(map_storage)?;
        }
    }
    append_audit(
        &state,
        "ai_data_deleted",
        json!({
            "deleted_conversations": deleted_conversations,
            "deleted_messages": messages_deleted,
        }),
    );
    Ok(Json(json!({
        "deleted_conversations": deleted_conversations,
        "deleted_messages": messages_deleted,
        "key_preserved": true,
    })))
}

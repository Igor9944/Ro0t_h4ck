use crate::{
    CONSOLE_SERVICE_NAME,
    assets::CONSOLE_EMBEDDED,
    error::ApiError,
    state::{AppState, PendingPlan, PendingScanConfig, generate_token, now_unix_ms},
};
use axum::{
    Json,
    extract::{Path as AxumPath, Query, State},
    http::StatusCode,
};
use r4_common::AppConfig;
use r4_core::prepare_tcp_scan;
use r4_domain::{
    PortStatus, ScanLifecycle, ScanPlan, ScanProfile,
    console::{ScanJobConfig, ScanJobRequest, validate_scan_request},
    parse_ports,
};
use r4_jobs::TcpScanConfig;
use r4_storage::{JobRecord, MAX_JOB_HISTORY, ScanRecord};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    net::IpAddr,
    path::{Path as FsPath, PathBuf},
    sync::Arc,
};
use uuid::Uuid;

const PLAN_TTL_MS: i64 = 10 * 60 * 1_000;
const MAX_PENDING_PLANS: usize = 64;

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: String,
    pub instance_id: Uuid,
}

pub async fn health(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: CONSOLE_SERVICE_NAME,
        version: state.version.clone(),
        instance_id: state.instance_id,
    })
}

#[derive(Debug, Serialize)]
pub struct StatusResponse {
    pub service: &'static str,
    pub version: String,
    pub instance_id: Uuid,
    pub pid: u32,
    pub port: u16,
    pub started_at_unix_ms: i64,
    pub uptime_seconds: u64,
    pub schema_version: i64,
    pub scan_policy: &'static str,
    pub database_path: String,
    pub config_path: String,
    pub scan_count: usize,
    pub job_count: usize,
    pub active_jobs: Vec<JobRecord>,
    pub latest_scan: Option<ScanSummary>,
    pub shutting_down: bool,
    pub console_embedded: bool,
    pub platform: &'static str,
    pub tray_supported: bool,
    pub ai_key_configured: bool,
    pub ai_model_mode: String,
    pub ai_model_resolved: Option<String>,
    pub ai_model_reason: Option<String>,
    pub private_lan_opt_in_available: bool,
}

pub async fn status(State(state): State<Arc<AppState>>) -> Result<Json<StatusResponse>, ApiError> {
    let (schema_version, scan_count, job_count, latest_scan, jobs, provider) = {
        let database = state.db();
        (
            database.schema_version()?,
            database.count_scans()?,
            database.count_jobs()?,
            database.list_scans(1)?.into_iter().next(),
            database.list_jobs(MAX_JOB_HISTORY)?,
            database.get_ai_provider("nvidia")?,
        )
    };
    let active_jobs: Vec<JobRecord> = jobs
        .into_iter()
        .filter(|job| job.status.is_active())
        .collect();
    let elapsed_ms = (now_unix_ms() - state.started_at_unix_ms).max(0);
    let ai_key_configured = state.vault.has_secret();
    Ok(Json(StatusResponse {
        service: CONSOLE_SERVICE_NAME,
        version: state.version.clone(),
        instance_id: state.instance_id,
        pid: std::process::id(),
        port: state.port,
        started_at_unix_ms: state.started_at_unix_ms,
        uptime_seconds: u64::try_from(elapsed_ms / 1_000).unwrap_or(0),
        schema_version,
        scan_policy: "loopback_only",
        database_path: state.db_path.display().to_string(),
        config_path: state.config_path.display().to_string(),
        scan_count,
        job_count,
        active_jobs,
        latest_scan: latest_scan.as_ref().map(ScanSummary::from),
        shutting_down: state.is_shutting_down(),
        console_embedded: CONSOLE_EMBEDDED,
        platform: platform_name(),
        tray_supported: cfg!(target_os = "windows"),
        ai_key_configured,
        ai_model_mode: provider
            .as_ref()
            .map(|record| record.model_mode.clone())
            .unwrap_or_else(|| "auto".to_owned()),
        ai_model_resolved: provider
            .as_ref()
            .and_then(|record| record.model_resolved.clone()),
        ai_model_reason: provider
            .as_ref()
            .and_then(|record| record.model_reason.clone()),
        private_lan_opt_in_available: true,
    }))
}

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

#[derive(Debug, Clone, Serialize)]
pub struct ScanSummary {
    pub id: Uuid,
    pub target: IpAddr,
    pub profile: ScanProfile,
    pub state: ScanLifecycle,
    pub timeout_ms: u64,
    pub max_concurrency: usize,
    pub started_at_unix_ms: i64,
    pub finished_at_unix_ms: i64,
    pub elapsed_ms: u64,
    pub cancelled: bool,
    pub selected_ports_count: usize,
    pub observed_ports_count: usize,
    pub open_ports: Vec<u16>,
    pub open_count: usize,
}

impl From<&ScanRecord> for ScanSummary {
    fn from(scan: &ScanRecord) -> Self {
        let open_ports: Vec<u16> = scan
            .ports
            .iter()
            .filter(|result| result.status == PortStatus::Open)
            .map(|result| result.port)
            .collect();
        Self {
            id: scan.id,
            target: scan.target,
            profile: scan.profile,
            state: scan.state,
            timeout_ms: scan.timeout_ms,
            max_concurrency: scan.max_concurrency,
            started_at_unix_ms: scan.started_at_unix_ms,
            finished_at_unix_ms: scan.finished_at_unix_ms,
            elapsed_ms: scan.elapsed_ms,
            cancelled: scan.cancelled,
            selected_ports_count: scan.selected_ports.len(),
            observed_ports_count: scan.ports.len(),
            open_count: open_ports.len(),
            open_ports,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct LimitQuery {
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct SettingsView {
    pub default_profile: String,
    pub default_timeout_ms: u64,
    pub default_concurrency: usize,
    pub auto_update: bool,
    pub ai_enabled: bool,
    pub ai_endpoint: String,
    pub ai_model: String,
}

#[derive(Debug, Serialize)]
pub struct SettingsResponse {
    pub config_path: String,
    pub settings: SettingsView,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateSettingsRequest {
    pub default_profile: Option<String>,
    pub default_timeout_ms: Option<u64>,
    pub default_concurrency: Option<usize>,
    pub auto_update: Option<bool>,
    pub ai_enabled: Option<bool>,
}

fn settings_response(state: &AppState, config: &AppConfig) -> SettingsResponse {
    SettingsResponse {
        config_path: state.config_path.display().to_string(),
        settings: SettingsView {
            default_profile: config.default_profile.clone(),
            default_timeout_ms: config.default_timeout_ms,
            default_concurrency: config.default_concurrency,
            auto_update: config.auto_update,
            ai_enabled: config.ai_enabled,
            ai_endpoint: config.ai_endpoint.clone(),
            ai_model: config.ai_model.clone(),
        },
    }
}

fn apply_setting(config: &mut AppConfig, key: &str, value: &str) -> Result<(), ApiError> {
    config
        .set_value(key, value)
        .map_err(|error| ApiError::bad_request("invalid_setting", format!("{key}: {error}")))
}

pub async fn get_settings(
    State(state): State<Arc<AppState>>,
) -> Result<Json<SettingsResponse>, ApiError> {
    let config = {
        let _guard = state.config_guard();
        AppConfig::load(&state.config_path)
            .map_err(|error| ApiError::internal("config_error", error))?
    };
    Ok(Json(settings_response(&state, &config)))
}

pub async fn update_settings(
    State(state): State<Arc<AppState>>,
    Json(request): Json<UpdateSettingsRequest>,
) -> Result<Json<SettingsResponse>, ApiError> {
    let response = {
        let _guard = state.config_guard();
        let mut config = AppConfig::load(&state.config_path)
            .map_err(|error| ApiError::internal("config_error", error))?;
        if let Some(value) = &request.default_profile {
            apply_setting(&mut config, "default_profile", value)?;
        }
        if let Some(value) = request.default_timeout_ms {
            apply_setting(&mut config, "default_timeout_ms", &value.to_string())?;
        }
        if let Some(value) = request.default_concurrency {
            apply_setting(&mut config, "default_concurrency", &value.to_string())?;
        }
        if let Some(value) = request.auto_update {
            apply_setting(
                &mut config,
                "auto_update",
                if value { "true" } else { "false" },
            )?;
        }
        if let Some(value) = request.ai_enabled {
            apply_setting(
                &mut config,
                "ai_enabled",
                if value { "true" } else { "false" },
            )?;
        }
        config
            .save(&state.config_path)
            .map_err(|error| ApiError::internal("config_save_error", error))?;
        settings_response(&state, &config)
    };
    Ok(Json(response))
}

#[derive(Debug, Serialize)]
pub struct StorageInfoResponse {
    pub database_path: String,
    pub database_size_bytes: u64,
    pub schema_version: i64,
    pub scan_count: usize,
    pub job_count: usize,
    pub preference_count: usize,
    pub config_path: String,
    pub config_exists: bool,
    pub runtime_path: String,
    pub runtime_file_present: bool,
    pub console_embedded: bool,
    pub retention_note: &'static str,
    pub structured_scan_count: usize,
    pub archived_scan_count: usize,
    pub profile_count: usize,
    pub target_group_count: usize,
    pub conversation_count: usize,
    pub message_count: usize,
    pub ai_key_configured: bool,
    pub nse_scripts_dir: Option<String>,
    pub audit_log_present: bool,
}

pub async fn storage_info(
    State(state): State<Arc<AppState>>,
) -> Result<Json<StorageInfoResponse>, ApiError> {
    let (
        schema_version,
        scan_count,
        job_count,
        preference_count,
        structured_scan_count,
        archived_scan_count,
        profile_count,
        target_group_count,
        conversation_count,
        message_count,
    ) = {
        let database = state.db();
        (
            database.schema_version()?,
            database.count_scans()?,
            database.count_jobs()?,
            database.list_preferences()?.len(),
            database.count_scan_results()?,
            database.count_archived_results()?,
            database.list_profiles()?.len(),
            database.list_target_groups()?.len(),
            database.count_conversations()?,
            database.count_messages()?,
        )
    };
    Ok(Json(StorageInfoResponse {
        database_path: state.db_path.display().to_string(),
        database_size_bytes: total_database_size(&state.db_path),
        schema_version,
        scan_count,
        job_count,
        preference_count,
        config_path: state.config_path.display().to_string(),
        config_exists: state.config_path.exists(),
        runtime_path: state.runtime_path.display().to_string(),
        runtime_file_present: state.runtime_path.exists(),
        console_embedded: CONSOLE_EMBEDDED,
        retention_note: "Données conservées localement dans SQLite sans purge automatique; supprimez les scans ou conversations depuis l'interface.",
        structured_scan_count,
        archived_scan_count,
        profile_count,
        target_group_count,
        conversation_count,
        message_count,
        ai_key_configured: state.vault.has_secret(),
        nse_scripts_dir: state
            .nse_scripts_dir
            .as_ref()
            .map(|path| path.display().to_string()),
        audit_log_present: state.audit_path.exists(),
    }))
}

fn total_database_size(path: &FsPath) -> u64 {
    let mut total = fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    for suffix in ["-wal", "-shm"] {
        let mut candidate = path.as_os_str().to_os_string();
        candidate.push(suffix);
        total = total.saturating_add(
            fs::metadata(PathBuf::from(candidate))
                .map(|meta| meta.len())
                .unwrap_or(0),
        );
    }
    total
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScanPlanRequest {
    pub target: Option<String>,
    pub targets: Option<String>,
    pub exclude_targets: Option<String>,
    pub allow_lan: Option<bool>,
    pub confirm_authorized: Option<bool>,
    pub kind: Option<String>,
    pub profile: Option<String>,
    pub ports: Option<String>,
    pub exclude_ports: Option<String>,
    pub protocol: Option<String>,
    pub timeout_ms: Option<u64>,
    pub max_concurrency: Option<usize>,
    pub retries: Option<u8>,
    pub delay_ms: Option<u64>,
    pub resolve_dns: Option<bool>,
    pub service_detection: Option<bool>,
    pub os_detection: Option<bool>,
    pub scan_method: Option<String>,
    pub scripts: Option<Vec<String>>,
    pub script_categories: Option<Vec<String>>,
    pub script_args: Option<String>,
    pub intensity: Option<u8>,
    pub source_ip: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PlanView {
    pub target: IpAddr,
    pub targets: Vec<IpAddr>,
    pub kind: String,
    pub kind_label: String,
    pub profile: String,
    pub protocol: String,
    pub ports: Vec<u16>,
    pub port_count: usize,
    pub timeout_ms: u64,
    pub max_concurrency: usize,
    pub retries: u8,
    pub delay_ms: u64,
    pub resolve_dns: bool,
    pub service_detection: bool,
    pub os_detection: bool,
    pub scan_method: String,
    pub scripts: Vec<String>,
    pub script_categories: Vec<String>,
    pub script_args: String,
    pub intensity: u8,
    pub exclude_targets: String,
    pub exclude_ports: String,
    pub policy: &'static str,
    pub targets_count: usize,
    pub touches_lan: bool,
    pub notice: &'static str,
}

#[derive(Debug, Serialize)]
pub struct ScanPlanPreview {
    pub confirmation_token: String,
    pub expires_in_seconds: u64,
    pub plan: PlanView,
}

fn parse_profile(value: &str) -> Result<ScanProfile, ApiError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "quick" => Ok(ScanProfile::Quick),
        "standard" => Ok(ScanProfile::Standard),
        "custom" => Ok(ScanProfile::Custom),
        other => Err(ApiError::bad_request(
            "invalid_profile",
            format!("profil inconnu: {other} (attendu: quick, standard ou custom)"),
        )),
    }
}

fn profile_name(profile: ScanProfile) -> &'static str {
    match profile {
        ScanProfile::Quick => "quick",
        ScanProfile::Standard => "standard",
        ScanProfile::Custom => "custom",
    }
}

fn resolve_scan_config(
    _state: &AppState,
    request: &ScanPlanRequest,
    app_config: &AppConfig,
) -> Result<TcpScanConfig, ApiError> {
    let target_raw = request
        .target
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("127.0.0.1");
    let target: IpAddr = if target_raw.eq_ignore_ascii_case("localhost") {
        IpAddr::from([127, 0, 0, 1])
    } else {
        target_raw.parse().map_err(|_| {
            ApiError::bad_request("invalid_target", "adresse IP invalide (exemple: 127.0.0.1)")
        })?
    };
    if !target.is_loopback() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "target_not_allowed",
            "seules les cibles loopback (127.0.0.0/8, ::1) sont autorisées sans activation explicite du mode réseau local autorisé",
        ));
    }

    let profile = match request
        .profile
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => parse_profile(raw)?,
        None => parse_profile(&app_config.default_profile)?,
    };
    let ports = if profile == ScanProfile::Custom {
        let raw = request
            .ports
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                ApiError::bad_request(
                    "ports_required",
                    "des ports sont requis pour le profil custom",
                )
            })?;
        parse_ports(raw)
            .map_err(|error| ApiError::bad_request("invalid_ports", error.to_string()))?
    } else {
        profile.ports()
    };

    let config = TcpScanConfig {
        target,
        ports,
        profile,
        timeout_ms: request.timeout_ms.unwrap_or(app_config.default_timeout_ms),
        max_concurrency: request
            .max_concurrency
            .unwrap_or(app_config.default_concurrency),
    };
    let validation_plan = ScanPlan {
        scan_id: Uuid::new_v4(),
        target: config.target,
        ports: config.ports.clone(),
        timeout_ms: config.timeout_ms,
        max_concurrency: config.max_concurrency,
        profile: config.profile,
    };
    prepare_tcp_scan(&validation_plan).map_err(|error| {
        ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_plan",
            error.to_string(),
        )
    })?;
    Ok(config)
}

fn is_legacy_plan_request(request: &ScanPlanRequest) -> bool {
    request.kind.is_none()
        && request.targets.is_none()
        && request.exclude_targets.is_none()
        && request.allow_lan.is_none()
        && request.confirm_authorized.is_none()
        && request.exclude_ports.is_none()
        && request.protocol.is_none()
        && request.retries.is_none()
        && request.delay_ms.is_none()
        && request.resolve_dns.is_none()
        && request.service_detection.is_none()
        && request.os_detection.is_none()
        && request.scan_method.is_none()
        && request.scripts.is_none()
        && request.script_categories.is_none()
        && request.script_args.is_none()
        && request.intensity.is_none()
        && request.source_ip.is_none()
}

const BUILTIN_UNIFIED_PROFILES: &[&str] = &[
    "quick",
    "standard",
    "top100",
    "full",
    "service",
    "discovery",
];

fn validation_error(error: r4_domain::console::ScanValidationError) -> ApiError {
    use r4_domain::console::ScanValidationError;
    let code = match &error {
        ScanValidationError::AuthorizationRequired(_) | ScanValidationError::PublicTarget(_) => {
            "target_not_allowed"
        }
        ScanValidationError::UnsupportedMethod(_) => "unsupported_method",
        ScanValidationError::TooManyTargets { .. } => "too_many_targets",
        _ => "invalid_plan",
    };
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, code, error.to_string())
}

fn resolve_unified_config(
    state: &AppState,
    request: &ScanPlanRequest,
    app_config: &AppConfig,
) -> Result<ScanJobConfig, ApiError> {
    let raw_profile = request
        .profile
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&app_config.default_profile)
        .to_ascii_lowercase();
    let mut stored_profile: Option<String> = None;
    let mut ports = request.ports.clone();
    let mut validation_profile = raw_profile.clone();
    if raw_profile == "custom" {
        if ports
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .is_none()
        {
            return Err(ApiError::bad_request(
                "ports_required",
                "des ports sont requis pour le profil custom",
            ));
        }
        validation_profile = "quick".to_owned();
        stored_profile = Some("custom".to_owned());
    } else if !BUILTIN_UNIFIED_PROFILES.contains(&raw_profile.as_str()) {
        let record = {
            let db = state.db();
            db.get_profile(&raw_profile)
                .map_err(|error| ApiError::internal("profile_error", error))?
        }
        .ok_or_else(|| {
            ApiError::bad_request(
                "invalid_profile",
                format!(
                    "profil inconnu: {raw_profile} (profils: quick, standard, top100, full, service, discovery, custom ou profil enregistré)"
                ),
            )
        })?;
        if ports
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .is_none()
            && !record.ports.trim().is_empty()
        {
            ports = Some(record.ports.clone());
        }
        validation_profile = "quick".to_owned();
        stored_profile = Some(record.id);
    }
    let targets_spec = request
        .targets
        .clone()
        .or_else(|| request.target.clone())
        .unwrap_or_else(|| "127.0.0.1".to_owned());
    let unified = ScanJobRequest {
        kind: request.kind.clone(),
        targets: Some(targets_spec),
        exclude_targets: request.exclude_targets.clone(),
        allow_lan: request.allow_lan.unwrap_or(false),
        confirm_authorized: request.confirm_authorized.unwrap_or(false),
        profile: Some(validation_profile),
        ports,
        exclude_ports: request.exclude_ports.clone(),
        protocol: request.protocol.clone(),
        timeout_ms: Some(request.timeout_ms.unwrap_or(app_config.default_timeout_ms)),
        max_concurrency: Some(
            request
                .max_concurrency
                .unwrap_or(app_config.default_concurrency),
        ),
        retries: request.retries,
        delay_ms: request.delay_ms,
        resolve_dns: request.resolve_dns,
        service_detection: request.service_detection,
        os_detection: request.os_detection,
        scan_method: request.scan_method.clone(),
        scripts: request.scripts.clone(),
        script_categories: request.script_categories.clone(),
        script_args: request.script_args.clone(),
        intensity: request.intensity,
        source_ip: request.source_ip.clone(),
    };
    let mut config = validate_scan_request(unified).map_err(validation_error)?;
    if let Some(profile) = stored_profile {
        config.profile = profile;
    }
    Ok(config)
}

pub(crate) fn append_audit(state: &AppState, event: &str, details: serde_json::Value) {
    let line = serde_json::json!({
        "timestamp_unix_ms": now_unix_ms(),
        "event": event,
        "details": details,
    });
    if let Some(parent) = state.audit_path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&state.audit_path)
    {
        use std::io::Write;
        let _ = writeln!(file, "{}", line);
    }
}

fn plan_view_from_legacy(config: &TcpScanConfig) -> PlanView {
    PlanView {
        target: config.target,
        targets: vec![config.target],
        kind: "tcp_scan".to_owned(),
        kind_label: "Scanner TCP".to_owned(),
        profile: profile_name(config.profile).to_owned(),
        protocol: "tcp".to_owned(),
        ports: config.ports.clone(),
        port_count: config.ports.len(),
        timeout_ms: config.timeout_ms,
        max_concurrency: config.max_concurrency,
        retries: 0,
        delay_ms: 0,
        resolve_dns: false,
        service_detection: false,
        os_detection: false,
        scan_method: "connect".to_owned(),
        scripts: Vec::new(),
        script_categories: Vec::new(),
        script_args: String::new(),
        intensity: 3,
        exclude_targets: String::new(),
        exclude_ports: String::new(),
        policy: "loopback_only",
        targets_count: 1,
        touches_lan: false,
        notice: "Sondage loopback uniquement. Confirmez ce plan pour lancer la tâche en arrière-plan.",
    }
}

fn plan_view_from_unified(config: &ScanJobConfig) -> PlanView {
    PlanView {
        target: config
            .targets
            .first()
            .copied()
            .unwrap_or_else(|| IpAddr::from([127, 0, 0, 1])),
        targets: config.targets.clone(),
        kind: config.kind.as_str().to_owned(),
        kind_label: config.kind.label().to_owned(),
        profile: config.profile.clone(),
        protocol: config.protocol.as_str().to_owned(),
        ports: config.ports.clone(),
        port_count: config.ports.len(),
        timeout_ms: config.timeout_ms,
        max_concurrency: config.max_concurrency,
        retries: config.retries,
        delay_ms: config.delay_ms,
        resolve_dns: config.resolve_dns,
        service_detection: config.service_detection,
        os_detection: config.os_detection,
        scan_method: config.scan_method.clone(),
        scripts: config.scripts.clone(),
        script_categories: config.script_categories.clone(),
        script_args: config.script_args.clone(),
        intensity: config.intensity,
        exclude_targets: config.exclude_targets.clone(),
        exclude_ports: config.exclude_ports.clone(),
        policy: config.policy.as_str(),
        targets_count: config.targets.len(),
        touches_lan: config.touches_lan(),
        notice: if config.touches_lan() {
            "Cible(s) du réseau local privé explicitement autorisée(s) : sondes actives bornées et journalisées dans audit.jsonl. Confirmez ce plan pour lancer la tâche."
        } else {
            "Cible(s) loopback. Confirmez ce plan pour lancer la tâche en arrière-plan."
        },
    }
}

pub async fn create_scan_plan(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ScanPlanRequest>,
) -> Result<Json<ScanPlanPreview>, ApiError> {
    if state.is_shutting_down() {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "shutting_down",
            "le serveur est en cours d'arrêt",
        ));
    }
    let app_config = {
        let _guard = state.config_guard();
        AppConfig::load(&state.config_path)
            .map_err(|error| ApiError::internal("config_error", error))?
    };
    let (resolved, plan_view) = if is_legacy_plan_request(&request) {
        let config = resolve_scan_config(&state, &request, &app_config)?;
        let view = plan_view_from_legacy(&config);
        (PendingScanConfig::Legacy(config), view)
    } else {
        let config = resolve_unified_config(&state, &request, &app_config)?;
        let view = plan_view_from_unified(&config);
        (PendingScanConfig::Unified(Box::new(config)), view)
    };
    let token = generate_token();
    let now = now_unix_ms();
    let expires_at = now.saturating_add(PLAN_TTL_MS);
    {
        let mut plans = state.plans();
        plans.retain(|_, plan| plan.expires_at_unix_ms > now);
        if plans.len() >= MAX_PENDING_PLANS
            && let Some(oldest) = plans
                .iter()
                .min_by_key(|(_, plan)| plan.created_at_unix_ms)
                .map(|(key, _)| key.clone())
        {
            plans.remove(&oldest);
        }
        plans.insert(
            token.clone(),
            PendingPlan {
                config: resolved,
                created_at_unix_ms: now,
                expires_at_unix_ms: expires_at,
            },
        );
    }
    Ok(Json(ScanPlanPreview {
        confirmation_token: token,
        expires_in_seconds: u64::try_from(PLAN_TTL_MS / 1_000).unwrap_or(0),
        plan: plan_view,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateJobRequest {
    pub confirmation_token: String,
}

pub async fn create_job(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateJobRequest>,
) -> Result<(StatusCode, Json<JobRecord>), ApiError> {
    if state.is_shutting_down() {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "shutting_down",
            "le serveur est en cours d'arrêt",
        ));
    }
    let token = request.confirmation_token.trim();
    if token.is_empty() {
        return Err(ApiError::bad_request(
            "confirmation_required",
            "jeton de confirmation requis",
        ));
    }
    let now = now_unix_ms();
    let plan = {
        let mut plans = state.plans();
        let Some(plan) = plans.remove(token) else {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "confirmation_invalid",
                "plan expiré ou déjà utilisé; relancez l'aperçu du plan",
            ));
        };
        if plan.expires_at_unix_ms <= now {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "confirmation_expired",
                "le plan a expiré; relancez l'aperçu du plan",
            ));
        }
        plan
    };
    match plan.config {
        PendingScanConfig::Legacy(config) => {
            let job = state.jobs.submit_tcp_scan(config)?;
            Ok((StatusCode::ACCEPTED, Json(job)))
        }
        PendingScanConfig::Unified(config) => {
            let config = *config;
            let touches_lan = config.touches_lan();
            let audit_details = serde_json::json!({
                "kind": config.kind.as_str(),
                "target_spec": config.target_spec,
                "targets": config.targets.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "policy": config.policy.as_str(),
                "ports_count": config.ports.len(),
                "scripts": config.scripts,
                "explicit_authorization_confirmed": true,
            });
            let job = state.jobs.submit_scan(config)?;
            if touches_lan {
                append_audit(&state, "authorized_lan_scan_queued", audit_details);
            }
            Ok((StatusCode::ACCEPTED, Json(job)))
        }
    }
}

#[derive(Debug, Serialize)]
pub struct JobsResponse {
    pub jobs: Vec<JobRecord>,
}

pub async fn list_jobs(
    State(state): State<Arc<AppState>>,
    Query(query): Query<LimitQuery>,
) -> Result<Json<JobsResponse>, ApiError> {
    let limit = query.limit.unwrap_or(50).clamp(1, MAX_JOB_HISTORY);
    let jobs = state.jobs.list_jobs(limit)?;
    Ok(Json(JobsResponse { jobs }))
}

pub async fn get_job(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Json<JobRecord>, ApiError> {
    state
        .jobs
        .get_job(id)?
        .map(Json)
        .ok_or_else(|| ApiError::not_found("tâche introuvable"))
}

pub async fn cancel_job(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Json<JobRecord>, ApiError> {
    let job = state.jobs.cancel_job(id)?;
    Ok(Json(job))
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct ShutdownRequest {
    #[serde(default)]
    pub force: bool,
}

#[derive(Debug, Serialize)]
pub struct ShutdownResponse {
    pub stopping: bool,
    pub cancelled_jobs: usize,
}

pub async fn shutdown(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ShutdownRequest>,
) -> Result<Json<ShutdownResponse>, ApiError> {
    let cancelled_jobs = state.shutdown_system(request.force).await?;
    Ok(Json(ShutdownResponse {
        stopping: true,
        cancelled_jobs,
    }))
}

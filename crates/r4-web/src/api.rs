use crate::{
    CONSOLE_SERVICE_NAME,
    assets::CONSOLE_EMBEDDED,
    error::ApiError,
    state::{AppState, PendingPlan, generate_token, now_unix_ms},
};
use axum::{
    Json,
    extract::{Path as AxumPath, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use r4_common::AppConfig;
use r4_core::prepare_tcp_scan;
use r4_domain::{PortStatus, ScanLifecycle, ScanPlan, ScanProfile, parse_ports};
use r4_jobs::TcpScanConfig;
use r4_report::{ReportFormat, render};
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
const MAX_API_SCANS: usize = 200;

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
}

pub async fn status(State(state): State<Arc<AppState>>) -> Result<Json<StatusResponse>, ApiError> {
    let (schema_version, scan_count, job_count, latest_scan, jobs) = {
        let database = state.db();
        (
            database.schema_version()?,
            database.count_scans()?,
            database.count_jobs()?,
            database.list_scans(1)?.into_iter().next(),
            database.list_jobs(MAX_JOB_HISTORY)?,
        )
    };
    let active_jobs: Vec<JobRecord> = jobs
        .into_iter()
        .filter(|job| job.status.is_active())
        .collect();
    let elapsed_ms = (now_unix_ms() - state.started_at_unix_ms).max(0);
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
    }))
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
pub struct ScansResponse {
    pub scans: Vec<ScanSummary>,
}

pub async fn list_scans(
    State(state): State<Arc<AppState>>,
    Query(query): Query<LimitQuery>,
) -> Result<Json<ScansResponse>, ApiError> {
    let limit = query.limit.unwrap_or(20).clamp(1, MAX_API_SCANS);
    let scans = {
        let database = state.db();
        database.list_scans(limit)?
    };
    Ok(Json(ScansResponse {
        scans: scans.iter().map(ScanSummary::from).collect(),
    }))
}

pub async fn get_scan(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Json<ScanRecord>, ApiError> {
    let scan = {
        let database = state.db();
        database.get_scan(id)?
    };
    scan.map(Json)
        .ok_or_else(|| ApiError::not_found("scan introuvable"))
}

#[derive(Debug, Deserialize)]
pub struct ReportQuery {
    pub format: Option<String>,
    pub download: Option<bool>,
}

pub async fn get_report(
    State(state): State<Arc<AppState>>,
    AxumPath(id): AxumPath<Uuid>,
    Query(query): Query<ReportQuery>,
) -> Result<Response, ApiError> {
    let normalized = query
        .format
        .as_deref()
        .unwrap_or("text")
        .trim()
        .to_ascii_lowercase();
    let (format, content_type, extension) = match normalized.as_str() {
        "text" | "txt" => (ReportFormat::Text, "text/plain; charset=utf-8", "txt"),
        "json" => (
            ReportFormat::Json,
            "application/json; charset=utf-8",
            "json",
        ),
        "html" => (ReportFormat::Html, "text/html; charset=utf-8", "html"),
        other => {
            return Err(ApiError::bad_request(
                "invalid_format",
                format!("format de rapport non pris en charge: {other}"),
            ));
        }
    };
    let scan = {
        let database = state.db();
        database.get_scan(id)?
    }
    .ok_or_else(|| ApiError::not_found("scan introuvable"))?;
    let content = render(&scan, format)?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    let disposition = if query.download.unwrap_or(false) {
        "attachment"
    } else {
        "inline"
    };
    let disposition_value = format!(
        "{disposition}; filename=\"ro0t-report-{}.{extension}\"",
        scan.id
    );
    let disposition_header = HeaderValue::from_str(&disposition_value)
        .map_err(|error| ApiError::internal("report_error", error))?;
    headers.insert(header::CONTENT_DISPOSITION, disposition_header);
    Ok((headers, content).into_response())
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
}

pub async fn storage_info(
    State(state): State<Arc<AppState>>,
) -> Result<Json<StorageInfoResponse>, ApiError> {
    let (schema_version, scan_count, job_count, preference_count) = {
        let database = state.db();
        (
            database.schema_version()?,
            database.count_scans()?,
            database.count_jobs()?,
            database.list_preferences()?.len(),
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
        retention_note: "Conservation locale SQLite sans purge automatique en Phase 1.",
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
    pub profile: Option<String>,
    pub ports: Option<String>,
    pub timeout_ms: Option<u64>,
    pub max_concurrency: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct PlanView {
    pub target: IpAddr,
    pub profile: String,
    pub ports: Vec<u16>,
    pub port_count: usize,
    pub timeout_ms: u64,
    pub max_concurrency: usize,
    pub policy: &'static str,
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
    state: &AppState,
    request: &ScanPlanRequest,
) -> Result<TcpScanConfig, ApiError> {
    let app_config = {
        let _guard = state.config_guard();
        AppConfig::load(&state.config_path)
            .map_err(|error| ApiError::internal("config_error", error))?
    };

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
            "Phase 1 : seules les cibles loopback (127.0.0.0/8, ::1) sont autorisées",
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
    let config = resolve_scan_config(&state, &request)?;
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
                config: config.clone(),
                created_at_unix_ms: now,
                expires_at_unix_ms: expires_at,
            },
        );
    }
    Ok(Json(ScanPlanPreview {
        confirmation_token: token,
        expires_in_seconds: u64::try_from(PLAN_TTL_MS / 1_000).unwrap_or(0),
        plan: PlanView {
            target: config.target,
            profile: profile_name(config.profile).to_owned(),
            ports: config.ports.clone(),
            port_count: config.ports.len(),
            timeout_ms: config.timeout_ms,
            max_concurrency: config.max_concurrency,
            policy: "loopback_only",
            notice: "Phase 1 : sondage loopback uniquement. Confirmez ce plan pour lancer la tâche en arrière-plan.",
        },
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
    let job = state.jobs.submit_tcp_scan(plan.config)?;
    Ok((StatusCode::ACCEPTED, Json(job)))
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

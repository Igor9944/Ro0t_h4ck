//! Persistent background job manager for the Ro0t Security Console.

use r4_core::{
    ConsoleScanContext, HOST_DISCOVERY_PORTS, ScanExecutionError, default_nse_scripts_dir,
    execute_console_scan, prepare_tcp_scan,
};
use r4_domain::{
    PortResult, ScanEvent, ScanEventKind, ScanJobConfig, ScanJobRequest, ScanLifecycle, ScanPlan,
    ScanProfile, ScanSession, ScanValidationError,
    console::{
        COMMON_UDP_PORTS, ConsoleJobKind, ScanOutcome, ScanOutcomeState, TargetPolicy,
        legacy_scan_request, validate_scan_request,
    },
};
use r4_storage::{Database, JobRecord, JobStatus, ScanRecord, StorageError};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::IpAddr,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use thiserror::Error;
use tokio::sync::{Semaphore, broadcast, mpsc, watch};
use uuid::Uuid;

/// Kind identifier for TCP port scan jobs.
pub const JOB_KIND_TCP_SCAN: &str = "tcp_scan";
/// Maximum number of jobs executing network probes simultaneously.
pub const MAX_CONCURRENT_JOBS: usize = 2;
/// Maximum jobs returned by a single listing request.
pub const MAX_JOB_LIST: usize = 200;
const EVENT_CHANNEL_CAPACITY: usize = 1_024;
const BROADCAST_CAPACITY: usize = 512;
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

/// Validated TCP scan configuration persisted with a job (legacy console API).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TcpScanConfig {
    pub target: IpAddr,
    pub ports: Vec<u16>,
    pub profile: ScanProfile,
    pub timeout_ms: u64,
    pub max_concurrency: usize,
}

/// Events streamed to connected console clients.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JobEvent {
    JobUpdated { job: JobRecord },
    ScanEvent { job_id: Uuid, event: ScanEvent },
}

/// Errors raised while creating or controlling jobs.
#[derive(Debug, Error)]
pub enum JobError {
    /// Persistent storage failed.
    #[error(transparent)]
    Storage(#[from] StorageError),
    /// The confirmed plan was rejected by the core validator.
    #[error(transparent)]
    Plan(#[from] ScanExecutionError),
    /// The submitted scan request failed validation.
    #[error(transparent)]
    Validation(#[from] ScanValidationError),
    /// A serialization or internal validation step failed.
    #[error("invalid job configuration: {0}")]
    InvalidConfig(String),
    /// The requested job does not exist.
    #[error("job not found: {0}")]
    NotFound(Uuid),
    /// The job is already finished and cannot be cancelled.
    #[error("job is not active: {0}")]
    NotActive(Uuid),
    /// Shutdown was requested without forcing active jobs to stop.
    #[error("active jobs remain: {0}")]
    ActiveJobs(usize),
}

struct ActiveJob {
    cancel: watch::Sender<bool>,
}

struct Inner {
    db: Arc<Mutex<Database>>,
    events: broadcast::Sender<JobEvent>,
    semaphore: Arc<Semaphore>,
    active: Mutex<HashMap<Uuid, ActiveJob>>,
    scripts_dir: Option<PathBuf>,
}

/// Central job manager shared by HTTP handlers and the WebSocket stream.
#[derive(Clone)]
pub struct JobManager {
    inner: Arc<Inner>,
}

impl JobManager {
    /// Create a manager and mark unfinished jobs from a previous process as interrupted.
    pub fn new(db: Arc<Mutex<Database>>) -> Result<Self, JobError> {
        Self::new_with_scripts_dir(db, default_nse_scripts_dir())
    }

    /// Create a manager using an explicit custom NSE scripts directory.
    pub fn new_with_scripts_dir(
        db: Arc<Mutex<Database>>,
        scripts_dir: Option<PathBuf>,
    ) -> Result<Self, JobError> {
        {
            let mut database = lock_db(&db);
            database.mark_interrupted_jobs(now_unix_ms())?;
        }
        let (events, _) = broadcast::channel(BROADCAST_CAPACITY);
        Ok(Self {
            inner: Arc::new(Inner {
                db,
                events,
                semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_JOBS)),
                active: Mutex::new(HashMap::new()),
                scripts_dir,
            }),
        })
    }

    /// Subscribe to live job updates.
    pub fn subscribe(&self) -> broadcast::Receiver<JobEvent> {
        self.inner.events.subscribe()
    }

    /// List persisted jobs, newest first.
    pub fn list_jobs(&self, limit: usize) -> Result<Vec<JobRecord>, JobError> {
        let database = lock_db(&self.inner.db);
        Ok(database.list_jobs(limit)?)
    }

    /// Load one persisted job.
    pub fn get_job(&self, id: Uuid) -> Result<Option<JobRecord>, JobError> {
        let database = lock_db(&self.inner.db);
        Ok(database.get_job(id)?)
    }

    /// Active (queued/running/cancelling) jobs, used for tray state and quit warnings.
    pub fn active_jobs(&self) -> Result<Vec<JobRecord>, JobError> {
        let database = lock_db(&self.inner.db);
        Ok(database
            .list_jobs(MAX_JOB_LIST)?
            .into_iter()
            .filter(|job| job.status.is_active())
            .collect())
    }

    /// Validate and enqueue any console scan type.
    pub fn submit_scan_request(&self, request: ScanJobRequest) -> Result<JobRecord, JobError> {
        let config = validate_scan_request(request)?;
        self.submit_scan_config(config, None)
    }

    /// Enqueue an already validated scan configuration.
    pub fn submit_scan(&self, config: ScanJobConfig) -> Result<JobRecord, JobError> {
        self.submit_scan_config(config, None)
    }

    /// Validate and enqueue one legacy loopback TCP scan.
    pub fn submit_tcp_scan(&self, config: TcpScanConfig) -> Result<JobRecord, JobError> {
        let id = Uuid::new_v4();
        let plan = ScanPlan {
            scan_id: id,
            target: config.target,
            ports: config.ports.clone(),
            timeout_ms: config.timeout_ms,
            max_concurrency: config.max_concurrency,
            profile: config.profile,
        };
        // Preserve the legacy Plan/Network error classification for invalid plans.
        let _session: ScanSession = prepare_tcp_scan(&plan)?;

        let legacy_profile = config.profile;
        let profile_id = match legacy_profile {
            ScanProfile::Quick => "quick",
            ScanProfile::Standard => "standard",
            ScanProfile::Custom => "custom",
        };
        let scan_config = ScanJobConfig {
            kind: ConsoleJobKind::TcpScan,
            target_spec: config.target.to_string(),
            targets: vec![config.target],
            exclude_targets: String::new(),
            policy: TargetPolicy::LoopbackOnly,
            profile: profile_id.to_owned(),
            ports: config.ports.clone(),
            port_spec: config
                .ports
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(","),
            exclude_ports: String::new(),
            protocol: r4_domain::console::ScanProtocol::Tcp,
            timeout_ms: config.timeout_ms,
            max_concurrency: config.max_concurrency,
            retries: 0,
            delay_ms: 0,
            resolve_dns: true,
            service_detection: false,
            os_detection: false,
            scan_method: "connect".to_owned(),
            scripts: Vec::new(),
            script_categories: Vec::new(),
            script_args: String::new(),
            intensity: 3,
            source_ip: None,
        };
        // Validate bounds via the unified validator while keeping legacy defaults.
        let request = legacy_scan_request(
            Some(config.target.to_string()),
            Some(profile_id.to_owned()),
            Some(scan_config.port_spec.clone()),
            Some(config.timeout_ms),
            Some(config.max_concurrency),
        );
        let _ = validate_scan_request(request);
        self.enqueue_with_id(id, scan_config, Some(legacy_profile))
    }

    fn submit_scan_config(
        &self,
        config: ScanJobConfig,
        legacy_profile: Option<ScanProfile>,
    ) -> Result<JobRecord, JobError> {
        self.enqueue_with_id(Uuid::new_v4(), config, legacy_profile)
    }

    fn enqueue_with_id(
        &self,
        id: Uuid,
        config: ScanJobConfig,
        legacy_profile: Option<ScanProfile>,
    ) -> Result<JobRecord, JobError> {
        let now = now_unix_ms();
        let progress_total = estimated_progress_total(&config);
        let config_value = serde_json::to_value(&config).map_err(|error| {
            JobError::InvalidConfig(format!("could not serialize configuration: {error}"))
        })?;
        let job = JobRecord {
            id,
            kind: config.kind.as_str().to_owned(),
            status: JobStatus::Queued,
            progress_completed: 0,
            progress_total,
            config: config_value,
            result: None,
            error: None,
            scan_id: None,
            created_at_unix_ms: now,
            started_at_unix_ms: None,
            finished_at_unix_ms: None,
            updated_at_unix_ms: now,
        };

        {
            let mut database = lock_db(&self.inner.db);
            database.insert_job(&job)?;
        }

        let (cancel_tx, cancel_rx) = watch::channel(false);
        lock_active(&self.inner.active).insert(id, ActiveJob { cancel: cancel_tx });
        let _ = self
            .inner
            .events
            .send(JobEvent::JobUpdated { job: job.clone() });

        let manager = self.clone();
        let task_job = job.clone();
        tokio::spawn(async move {
            manager
                .run_console_job(task_job, config, legacy_profile, cancel_rx)
                .await;
        });
        Ok(job)
    }

    /// Request cancellation of a queued or running job.
    pub fn cancel_job(&self, id: Uuid) -> Result<JobRecord, JobError> {
        let current = {
            let database = lock_db(&self.inner.db);
            database.get_job(id)?.ok_or(JobError::NotFound(id))?
        };
        if !current.status.is_active() {
            return Err(JobError::NotActive(id));
        }

        let sender = {
            let active = lock_active(&self.inner.active);
            active.get(&id).map(|job| job.cancel.clone())
        };
        let Some(sender) = sender else {
            return Err(JobError::NotActive(id));
        };
        let _ = sender.send(true);

        if current.status == JobStatus::Cancelling {
            return Ok(current);
        }
        self.update_job(id, |job| {
            job.status = JobStatus::Cancelling;
            job.updated_at_unix_ms = now_unix_ms();
        })
    }

    /// Cancel active jobs if forced and wait for them to finish.
    ///
    /// Returns the number of active jobs found. Without `force`, active jobs
    /// produce [`JobError::ActiveJobs`] so the caller can warn the user first.
    pub async fn shutdown(&self, force: bool) -> Result<usize, JobError> {
        let active_ids: Vec<Uuid> = {
            let active = lock_active(&self.inner.active);
            active.keys().copied().collect()
        };
        if active_ids.is_empty() {
            return Ok(0);
        }
        if !force {
            return Err(JobError::ActiveJobs(active_ids.len()));
        }

        {
            let active = lock_active(&self.inner.active);
            for job in active.values() {
                let _ = job.cancel.send(true);
            }
        }
        for id in &active_ids {
            let _ = self.update_job(*id, |job| {
                if job.status.is_active() {
                    job.status = JobStatus::Cancelling;
                    job.updated_at_unix_ms = now_unix_ms();
                }
            });
        }

        let deadline = tokio::time::Instant::now() + SHUTDOWN_GRACE;
        while tokio::time::Instant::now() < deadline {
            if lock_active(&self.inner.active).is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        let remaining: Vec<Uuid> = lock_active(&self.inner.active).keys().copied().collect();
        for id in &remaining {
            let _ = self.update_job(*id, |job| {
                if job.status.is_active() {
                    job.status = JobStatus::Interrupted;
                    job.error = Some("arrêt du serveur demandé".to_owned());
                    job.finished_at_unix_ms = Some(now_unix_ms());
                    job.updated_at_unix_ms = now_unix_ms();
                }
            });
            lock_active(&self.inner.active).remove(id);
        }

        Ok(active_ids.len())
    }

    async fn run_console_job(
        &self,
        job: JobRecord,
        config: ScanJobConfig,
        legacy_profile: Option<ScanProfile>,
        mut cancel_rx: watch::Receiver<bool>,
    ) {
        let _guard = ActiveGuard {
            inner: self.inner.clone(),
            id: job.id,
        };
        let job_id = job.id;

        let permit = tokio::select! {
            biased;
            _ = wait_for_cancel(&mut cancel_rx) => {
                let _ = self.finish_job(
                    job_id,
                    JobStatus::Cancelled,
                    None,
                    Some("annulé avant le démarrage".to_owned()),
                    None,
                    Some(0),
                );
                return;
            }
            permit = self.inner.semaphore.clone().acquire_owned() => {
                match permit {
                    Ok(permit) => permit,
                    Err(error) => {
                        let _ = self.finish_job(
                            job_id,
                            JobStatus::Failed,
                            None,
                            Some(format!("file de tâches indisponible: {error}")),
                            None,
                            None,
                        );
                        return;
                    }
                }
            }
        };

        if *cancel_rx.borrow() {
            let _ = self.finish_job(
                job_id,
                JobStatus::Cancelled,
                None,
                Some("annulé avant le démarrage".to_owned()),
                None,
                Some(0),
            );
            return;
        }

        let started_at = now_unix_ms();
        if let Err(error) = self.update_job(job_id, |job| {
            job.status = JobStatus::Running;
            job.started_at_unix_ms = Some(started_at);
            job.updated_at_unix_ms = started_at;
        }) {
            tracing::warn!(%error, "could not mark job as running");
        }

        let (events_tx, mut events_rx) = mpsc::channel::<ScanEvent>(EVENT_CHANNEL_CAPACITY);
        let db_for_events = self.inner.db.clone();
        let broadcast_for_events = self.inner.events.clone();
        let events_task = tokio::spawn(async move {
            while let Some(event) = events_rx.recv().await {
                let progress = match &event.kind {
                    ScanEventKind::Progress {
                        completed, total, ..
                    }
                    | ScanEventKind::PortAnalyzed {
                        completed, total, ..
                    } => Some((*completed, *total)),
                    _ => None,
                };
                if let Some((completed, total)) = progress {
                    let now = now_unix_ms();
                    let updated = {
                        let mut database = lock_db(&db_for_events);
                        match database.get_job(job_id) {
                            Ok(Some(mut job)) if job.status.is_active() => {
                                job.progress_total = total.max(1);
                                job.progress_completed = completed.min(job.progress_total);
                                job.updated_at_unix_ms = now;
                                match database.update_job(&job) {
                                    Ok(()) => Some(job),
                                    Err(error) => {
                                        tracing::warn!(%error, "could not persist job progress");
                                        None
                                    }
                                }
                            }
                            Ok(_) => None,
                            Err(error) => {
                                tracing::warn!(%error, "could not read job progress");
                                None
                            }
                        }
                    };
                    if let Some(job) = updated {
                        let _ = broadcast_for_events.send(JobEvent::JobUpdated { job });
                    }
                }
                let _ = broadcast_for_events.send(JobEvent::ScanEvent { job_id, event });
            }
        });

        let context = ConsoleScanContext {
            scan_id: job_id,
            job_id: Some(job_id),
            scripts_dir: self.inner.scripts_dir.clone(),
        };
        let outcome =
            execute_console_scan(config, context, Some(events_tx), cancel_rx.clone()).await;
        let _ = events_task.await;
        drop(permit);

        let persisted = {
            let mut database = lock_db(&self.inner.db);
            (|| -> Result<(), StorageError> {
                if let Some(profile) = legacy_profile
                    && outcome.kind == ConsoleJobKind::TcpScan
                    && outcome.targets.len() == 1
                    && outcome.targets[0].is_loopback()
                {
                    let record = legacy_record_from_outcome(&outcome, profile);
                    database.save_scan(&record)?;
                }
                database.save_scan_result(&outcome, Some(job_id), now_unix_ms())
            })()
        };
        if let Err(error) = persisted {
            let _ = self.finish_job(
                job_id,
                JobStatus::Failed,
                None,
                Some(format!("persistance du résultat impossible: {error}")),
                Some(outcome.scan_id),
                None,
            );
            return;
        }

        let target = if outcome.hosts.len() == 1 {
            outcome.hosts[0].ip.to_string()
        } else if outcome.targets.len() == 1 {
            outcome.targets[0].to_string()
        } else {
            outcome.target_spec.clone()
        };
        let summary = serde_json::json!({
            "scan_id": outcome.scan_id,
            "job_id": job_id,
            "kind": outcome.kind.as_str(),
            "target": target,
            "target_spec": outcome.target_spec,
            "state": outcome.state,
            "cancelled": outcome.cancelled,
            "elapsed_ms": outcome.elapsed_ms,
            "observed_ports": outcome.observed_port_count(),
            "selected_ports": outcome.config.ports.len(),
            "open_ports": outcome.open_ports_summary(),
            "hosts": outcome.host_count(),
            "active_hosts": outcome.active_host_count(),
            "open_count": outcome.open_port_count(),
            "services": outcome.service_count(),
            "warnings": outcome.warnings,
            "errors": outcome.errors,
        });

        let (status, error) = if outcome.cancelled || outcome.state == ScanOutcomeState::Cancelled {
            (JobStatus::Cancelled, None)
        } else if outcome.state == ScanOutcomeState::Failed {
            let message = if outcome.errors.is_empty() {
                "le scan a échoué".to_owned()
            } else {
                outcome.errors.join("; ")
            };
            (JobStatus::Failed, Some(message))
        } else {
            (JobStatus::Completed, None)
        };
        if let Err(update_error) = self.finish_job(
            job_id,
            status,
            Some(summary),
            error,
            Some(outcome.scan_id),
            None,
        ) {
            tracing::warn!(%update_error, "could not persist final job state");
        }
    }

    fn update_job(
        &self,
        id: Uuid,
        update: impl FnOnce(&mut JobRecord),
    ) -> Result<JobRecord, JobError> {
        let updated = {
            let mut database = lock_db(&self.inner.db);
            let mut job = database.get_job(id)?.ok_or(JobError::NotFound(id))?;
            update(&mut job);
            database.update_job(&job)?;
            job
        };
        let _ = self.inner.events.send(JobEvent::JobUpdated {
            job: updated.clone(),
        });
        Ok(updated)
    }

    fn finish_job(
        &self,
        id: Uuid,
        status: JobStatus,
        result: Option<serde_json::Value>,
        error: Option<String>,
        scan_id: Option<Uuid>,
        progress_completed: Option<usize>,
    ) -> Result<JobRecord, JobError> {
        self.update_job(id, |job| {
            let now = now_unix_ms();
            job.status = status;
            job.result = result;
            job.error = error;
            job.scan_id = scan_id.or(job.scan_id);
            if let Some(completed) = progress_completed {
                job.progress_completed = completed.min(job.progress_total);
            }
            job.finished_at_unix_ms = Some(now);
            job.updated_at_unix_ms = now;
        })
    }
}

fn estimated_progress_total(config: &ScanJobConfig) -> usize {
    let per_target = match config.kind {
        ConsoleJobKind::HostDiscovery => HOST_DISCOVERY_PORTS.len(),
        ConsoleJobKind::UdpScan => config.ports.len(),
        ConsoleJobKind::CompleteScan => config.ports.len() + COMMON_UDP_PORTS.len().min(64),
        _ => config.ports.len(),
    };
    (config.targets.len() * per_target).max(1)
}

fn legacy_record_from_outcome(outcome: &ScanOutcome, profile: ScanProfile) -> ScanRecord {
    let host = outcome.hosts.first();
    let ports = host
        .map(|host| {
            let mut results: Vec<PortResult> = host
                .tcp_ports
                .iter()
                .map(|port| PortResult {
                    target: host.ip,
                    port: port.port,
                    status: port.state.to_legacy(),
                    elapsed_ms: port.elapsed_ms,
                })
                .collect();
            results.sort_by_key(|result| result.port);
            results
        })
        .unwrap_or_default();
    let state = match outcome.state {
        ScanOutcomeState::Cancelled => ScanLifecycle::Cancelled,
        ScanOutcomeState::Partial => ScanLifecycle::Partial,
        ScanOutcomeState::Failed => ScanLifecycle::Failed,
        ScanOutcomeState::Completed => ScanLifecycle::Completed,
    };
    ScanRecord {
        id: outcome.scan_id,
        target: outcome.targets.first().copied().unwrap_or_else(|| {
            "127.0.0.1"
                .parse()
                .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
        }),
        profile,
        timeout_ms: outcome.config.timeout_ms,
        max_concurrency: outcome.config.max_concurrency,
        selected_ports: outcome.config.ports.clone(),
        started_at_unix_ms: i64::try_from(outcome.started_at_unix_ms).unwrap_or(i64::MAX),
        finished_at_unix_ms: i64::try_from(outcome.finished_at_unix_ms).unwrap_or(i64::MAX),
        elapsed_ms: outcome.elapsed_ms,
        state,
        cancelled: outcome.cancelled,
        ports,
    }
}

struct ActiveGuard {
    inner: Arc<Inner>,
    id: Uuid,
}

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        lock_active(&self.inner.active).remove(&self.id);
    }
}

async fn wait_for_cancel(cancel: &mut watch::Receiver<bool>) {
    loop {
        if *cancel.borrow() {
            return;
        }
        if cancel.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

fn lock_db(db: &Mutex<Database>) -> MutexGuard<'_, Database> {
    db.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_active(
    active: &Mutex<HashMap<Uuid, ActiveJob>>,
) -> MutexGuard<'_, HashMap<Uuid, ActiveJob>> {
    active
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use r4_domain::console::ScanJobRequest;
    use r4_storage::Database;
    use std::net::IpAddr;
    use tokio::net::TcpListener;

    fn loopback_config(ports: Vec<u16>) -> TcpScanConfig {
        TcpScanConfig {
            target: IpAddr::from([127, 0, 0, 1]),
            ports,
            profile: ScanProfile::Custom,
            timeout_ms: 250,
            max_concurrency: 4,
        }
    }

    async fn wait_for_status(manager: &JobManager, id: Uuid, expected: &[JobStatus]) -> JobRecord {
        for _ in 0..200 {
            if let Some(job) = manager.get_job(id).unwrap()
                && expected.contains(&job.status)
            {
                return job;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("job {id} did not reach {expected:?}");
    }

    #[tokio::test]
    async fn tcp_scan_job_completes_and_persists_scan() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let closed_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_port = closed_listener.local_addr().unwrap().port();
        drop(closed_listener);
        let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        let manager = JobManager::new(db.clone()).unwrap();

        let job = manager
            .submit_tcp_scan(loopback_config(vec![port, closed_port]))
            .unwrap();
        assert_eq!(job.status, JobStatus::Queued);

        let finished =
            wait_for_status(&manager, job.id, &[JobStatus::Completed, JobStatus::Failed]).await;
        assert_eq!(finished.status, JobStatus::Completed, "{finished:?}");
        assert_eq!(finished.scan_id, Some(job.id));
        assert_eq!(finished.progress_completed, 2);
        assert!(
            finished.result.as_ref().unwrap()["open_ports"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value.as_u64() == Some(u64::from(port)))
        );

        let database = lock_db(&db);
        let scan = database.get_scan(job.id).unwrap().unwrap();
        assert_eq!(scan.state, r4_domain::ScanLifecycle::Completed);
        let stored = database.get_scan_result(job.id).unwrap().unwrap();
        assert_eq!(stored.outcome.open_ports_summary(), vec![port]);
        drop(listener);
    }

    #[tokio::test]
    async fn unified_scan_job_persists_structured_outcome() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        let manager = JobManager::new(db.clone()).unwrap();
        let job = manager
            .submit_scan_request(ScanJobRequest {
                kind: Some("service_scan".to_owned()),
                targets: Some("127.0.0.1".to_owned()),
                ports: Some(port.to_string()),
                timeout_ms: Some(400),
                max_concurrency: Some(4),
                ..ScanJobRequest::default()
            })
            .unwrap();
        let finished = wait_for_status(&manager, job.id, &[JobStatus::Completed]).await;
        assert_eq!(finished.result.as_ref().unwrap()["kind"], "service_scan");
        let stored = lock_db(&db).get_scan_result(job.id).unwrap().unwrap();
        assert_eq!(stored.outcome.open_ports_summary(), vec![port]);
        assert!(lock_db(&db).get_scan(job.id).unwrap().is_none());
        drop(listener);
    }

    #[tokio::test]
    async fn queued_job_can_be_cancelled() {
        let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        let manager = JobManager::new(db).unwrap();
        let job = manager.submit_tcp_scan(loopback_config(vec![80])).unwrap();
        let cancelled = manager.cancel_job(job.id).unwrap();
        assert!(matches!(
            cancelled.status,
            JobStatus::Cancelling | JobStatus::Cancelled
        ));
        let finished = wait_for_status(&manager, job.id, &[JobStatus::Cancelled]).await;
        assert_eq!(finished.status, JobStatus::Cancelled);
    }

    #[tokio::test]
    async fn shutdown_requires_force_when_jobs_are_active() {
        let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        let manager = JobManager::new(db).unwrap();
        let job = manager.submit_tcp_scan(loopback_config(vec![80])).unwrap();

        assert!(matches!(
            manager.shutdown(false).await,
            Err(JobError::ActiveJobs(1))
        ));
        assert_eq!(manager.shutdown(true).await.unwrap(), 1);
        let finished = wait_for_status(
            &manager,
            job.id,
            &[JobStatus::Cancelled, JobStatus::Interrupted],
        )
        .await;
        assert!(matches!(
            finished.status,
            JobStatus::Cancelled | JobStatus::Interrupted
        ));
    }

    #[tokio::test]
    async fn unfinished_jobs_become_interrupted_on_restart() {
        let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        let now = now_unix_ms();
        let job = JobRecord {
            id: Uuid::new_v4(),
            kind: JOB_KIND_TCP_SCAN.to_owned(),
            status: JobStatus::Running,
            progress_completed: 1,
            progress_total: 4,
            config: serde_json::json!({"target": "127.0.0.1"}),
            result: None,
            error: None,
            scan_id: None,
            created_at_unix_ms: now,
            started_at_unix_ms: Some(now),
            finished_at_unix_ms: None,
            updated_at_unix_ms: now,
        };
        lock_db(&db).insert_job(&job).unwrap();

        let manager = JobManager::new(db).unwrap();
        let recovered = manager.get_job(job.id).unwrap().unwrap();
        assert_eq!(recovered.status, JobStatus::Interrupted);
        assert!(recovered.error.is_some());
    }

    #[test]
    fn rejects_non_loopback_scan_before_queueing() {
        let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        let manager = JobManager::new(db).unwrap();
        let mut config = loopback_config(vec![80]);
        config.target = "192.168.1.10".parse().unwrap();
        assert!(matches!(
            manager.submit_tcp_scan(config),
            Err(JobError::Plan(_))
        ));
    }

    #[test]
    fn rejects_lan_request_without_confirmation() {
        let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        let manager = JobManager::new(db).unwrap();
        let result = manager.submit_scan_request(ScanJobRequest {
            targets: Some("192.168.1.10".to_owned()),
            ports: Some("80".to_owned()),
            ..ScanJobRequest::default()
        });
        assert!(matches!(result, Err(JobError::Validation(_))));
    }
}

//! Persistent background job manager for the Ro0t Security Console.

use r4_core::{ScanExecutionError, execute_tcp_scan_with, prepare_tcp_scan};
use r4_domain::{PortStatus, ScanEvent, ScanEventKind, ScanPlan, ScanProfile, ScanSession};
use r4_storage::{Database, JobRecord, JobStatus, StorageError};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::IpAddr,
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

/// Validated TCP scan configuration persisted with a job.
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
}

/// Central job manager shared by HTTP handlers and the WebSocket stream.
#[derive(Clone)]
pub struct JobManager {
    inner: Arc<Inner>,
}

impl JobManager {
    /// Create a manager and mark unfinished jobs from a previous process as interrupted.
    pub fn new(db: Arc<Mutex<Database>>) -> Result<Self, JobError> {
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

    /// Validate and enqueue one loopback TCP scan.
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
        let session = prepare_tcp_scan(&plan)?;
        let now = now_unix_ms();
        let config_value = serde_json::to_value(&config).map_err(|error| {
            JobError::InvalidConfig(format!("could not serialize configuration: {error}"))
        })?;
        let job = JobRecord {
            id,
            kind: JOB_KIND_TCP_SCAN.to_owned(),
            status: JobStatus::Queued,
            progress_completed: 0,
            progress_total: plan.ports.len(),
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
                .run_tcp_job(task_job, plan, session, cancel_rx)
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

    async fn run_tcp_job(
        &self,
        job: JobRecord,
        plan: ScanPlan,
        session: ScanSession,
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
                if let ScanEventKind::PortAnalyzed {
                    completed, total, ..
                } = &event.kind
                {
                    let now = now_unix_ms();
                    let updated = {
                        let mut database = lock_db(&db_for_events);
                        match database.get_job(job_id) {
                            Ok(Some(mut job)) if job.status.is_active() => {
                                job.progress_completed = *completed;
                                job.progress_total = *total;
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

        let db_for_persist = self.inner.db.clone();
        let persist = move |record: &r4_storage::ScanRecord| {
            let mut database = lock_db(&db_for_persist);
            database.save_scan(record)
        };
        let outcome =
            execute_tcp_scan_with(session, plan.clone(), events_tx, cancel_rx.clone(), persist)
                .await;
        let _ = events_task.await;
        drop(permit);

        match outcome {
            Ok((final_session, report)) => {
                let open_ports: Vec<u16> = report
                    .results
                    .iter()
                    .filter(|result| result.status == PortStatus::Open)
                    .map(|result| result.port)
                    .collect();
                let summary = serde_json::json!({
                    "scan_id": report.scan_id,
                    "target": report.target,
                    "state": final_session.state,
                    "cancelled": report.cancelled,
                    "elapsed_ms": report.elapsed_ms,
                    "observed_ports": report.results.len(),
                    "selected_ports": plan.ports.len(),
                    "open_ports": open_ports,
                });
                let (status, error) = if report.cancelled {
                    (JobStatus::Cancelled, None)
                } else {
                    (JobStatus::Completed, None)
                };
                if let Err(update_error) = self.finish_job(
                    job_id,
                    status,
                    Some(summary),
                    error,
                    Some(report.scan_id),
                    Some(report.results.len()),
                ) {
                    tracing::warn!(%update_error, "could not persist final job state");
                }
            }
            Err(error) => {
                let message = error.to_string();
                if let Err(update_error) =
                    self.finish_job(job_id, JobStatus::Failed, None, Some(message), None, None)
                {
                    tracing::warn!(%update_error, "could not persist failed job state");
                }
            }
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
        let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        let manager = JobManager::new(db.clone()).unwrap();

        let job = manager
            .submit_tcp_scan(loopback_config(vec![port, 9]))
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

        let scan = lock_db(&db).get_scan(job.id).unwrap().unwrap();
        assert_eq!(scan.state, r4_domain::ScanLifecycle::Completed);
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
}

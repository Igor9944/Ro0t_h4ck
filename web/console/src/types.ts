export type JobStatus =
  | 'queued'
  | 'running'
  | 'cancelling'
  | 'completed'
  | 'failed'
  | 'cancelled'
  | 'interrupted';

export type ScanProfile = 'Quick' | 'Standard' | 'Custom';

export type ScanLifecycle =
  | 'Created'
  | 'Validating'
  | 'AwaitingConfirmation'
  | 'Queued'
  | 'Running'
  | 'ProcessingResults'
  | 'Persisting'
  | 'Completed'
  | 'Partial'
  | 'Failed'
  | 'Cancelled';

export type PortStatus = 'Open' | 'Closed' | 'TimedOut' | 'Unknown';

export interface PortResult {
  target: string;
  port: number;
  status: PortStatus;
  elapsed_ms: number;
}

export interface ScanRecord {
  id: string;
  target: string;
  profile: ScanProfile;
  timeout_ms: number;
  max_concurrency: number;
  selected_ports: number[];
  started_at_unix_ms: number;
  finished_at_unix_ms: number;
  elapsed_ms: number;
  state: ScanLifecycle;
  cancelled: boolean;
  ports: PortResult[];
}

export interface ScanSummary {
  id: string;
  target: string;
  profile: ScanProfile;
  state: ScanLifecycle;
  timeout_ms: number;
  max_concurrency: number;
  started_at_unix_ms: number;
  finished_at_unix_ms: number;
  elapsed_ms: number;
  cancelled: boolean;
  selected_ports_count: number;
  observed_ports_count: number;
  open_ports: number[];
  open_count: number;
}

export interface JobConfig {
  target?: string;
  ports?: number[];
  profile?: ScanProfile;
  timeout_ms?: number;
  max_concurrency?: number;
}

export interface JobResult {
  scan_id: string;
  target: string;
  state: ScanLifecycle;
  cancelled: boolean;
  elapsed_ms: number;
  observed_ports: number;
  selected_ports: number;
  open_ports: number[];
}

export interface JobRecord {
  id: string;
  kind: string;
  status: JobStatus;
  progress_completed: number;
  progress_total: number;
  config: JobConfig & Record<string, unknown>;
  result: JobResult | null;
  error: string | null;
  scan_id: string | null;
  created_at_unix_ms: number;
  started_at_unix_ms: number | null;
  finished_at_unix_ms: number | null;
  updated_at_unix_ms: number;
}

export interface StatusResponse {
  service: string;
  version: string;
  instance_id: string;
  pid: number;
  port: number;
  started_at_unix_ms: number;
  uptime_seconds: number;
  schema_version: number;
  scan_policy: string;
  database_path: string;
  config_path: string;
  scan_count: number;
  job_count: number;
  active_jobs: JobRecord[];
  latest_scan: ScanSummary | null;
  shutting_down: boolean;
  console_embedded: boolean;
}

export interface SettingsView {
  default_profile: string;
  default_timeout_ms: number;
  default_concurrency: number;
  auto_update: boolean;
  ai_enabled: boolean;
  ai_endpoint: string;
  ai_model: string;
}

export interface SettingsResponse {
  config_path: string;
  settings: SettingsView;
}

export interface UpdateSettingsPayload {
  default_profile?: string;
  default_timeout_ms?: number;
  default_concurrency?: number;
  auto_update?: boolean;
}

export interface StorageInfo {
  database_path: string;
  database_size_bytes: number;
  schema_version: number;
  scan_count: number;
  job_count: number;
  preference_count: number;
  config_path: string;
  config_exists: boolean;
  runtime_path: string;
  runtime_file_present: boolean;
  console_embedded: boolean;
  retention_note: string;
}

export interface ScanPlanPayload {
  target?: string;
  profile?: string;
  ports?: string;
  timeout_ms?: number;
  max_concurrency?: number;
}

export interface ScanPlanPreview {
  confirmation_token: string;
  expires_in_seconds: number;
  plan: {
    target: string;
    profile: string;
    ports: number[];
    port_count: number;
    timeout_ms: number;
    max_concurrency: number;
    policy: string;
    notice: string;
  };
}

export interface ShutdownResponse {
  stopping: boolean;
  cancelled_jobs: number;
}

export interface HealthResponse {
  status: string;
  service: string;
  version: string;
  instance_id: string;
}

export interface ScanEventKind {
  LifecycleChanged?: { state: ScanLifecycle };
  ScanStarted?: { total_ports: number };
  PortAnalyzed?: { result: PortResult; completed: number; total: number };
  ScanCompleted?: { completed_ports: number };
  ScanCancelled?: { completed_ports: number };
}

export interface ScanEvent {
  scan_id: string;
  occurred_at_unix_ms: number;
  kind: ScanEventKind;
}

export type WsMessage =
  | { type: 'snapshot'; jobs: JobRecord[]; server_time_unix_ms: number }
  | { type: 'job_updated'; job: JobRecord }
  | { type: 'scan_event'; job_id: string; event: ScanEvent }
  | { type: 'resync' };

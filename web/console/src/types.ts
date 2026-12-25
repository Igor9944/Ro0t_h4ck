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
  kind?: string;
  target?: string;
  target_spec?: string;
  targets?: string[];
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
  targets?: string;
  exclude_targets?: string;
  allow_lan?: boolean;
  confirm_authorized?: boolean;
  kind?: string;
  profile?: string;
  ports?: string;
  exclude_ports?: string;
  protocol?: string;
  timeout_ms?: number;
  max_concurrency?: number;
  retries?: number;
  delay_ms?: number;
  resolve_dns?: boolean;
  service_detection?: boolean;
  os_detection?: boolean;
  scan_method?: string;
  scripts?: string[];
  script_categories?: string[];
  script_args?: string;
  intensity?: number;
  source_ip?: string;
}

export interface ScanPlanPreview {
  confirmation_token: string;
  expires_in_seconds: number;
  plan: {
    target: string;
    targets: string[];
    kind: string;
    kind_label: string;
    profile: string;
    protocol: string;
    ports: number[];
    port_count: number;
    timeout_ms: number;
    max_concurrency: number;
    retries: number;
    delay_ms: number;
    resolve_dns: boolean;
    service_detection: boolean;
    os_detection: boolean;
    scan_method: string;
    scripts: string[];
    script_categories: string[];
    script_args: string;
    intensity: number;
    exclude_targets: string;
    exclude_ports: string;
    policy: string;
    targets_count: number;
    touches_lan: boolean;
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

// ---------------------------------------------------------------------------
// Ro0t Security Console v1.0 modular API types
// ---------------------------------------------------------------------------

export type ReportFormat = 'text' | 'json' | 'html' | 'xml' | 'normal' | 'grepable' | 'csv';

export type ObservedPortState =
  | 'open'
  | 'closed'
  | 'filtered'
  | 'timed_out'
  | 'open_or_filtered'
  | 'unknown';

export interface CapabilityRow {
  id: string;
  label: string;
  status: string;
  detail: string;
}

export interface CapabilitiesResponse {
  platform: string;
  tray_supported: boolean;
  tray_status: string;
  version: string;
  nmap_parity: CapabilityRow[];
  modules: CapabilityRow[];
  raw_methods: CapabilityRow[];
  security: CapabilityRow[];
  notes: string[];
}

export interface InterfaceAddress {
  address: string;
  netmask: string | null;
  prefix_len: number | null;
  subnet: string | null;
}

export interface NetworkInterfaceInfo {
  name: string;
  index: number;
  internal: boolean;
  mac_address: string | null;
  addresses: InterfaceAddress[];
}

export interface NetworkInterfacesResponse {
  platform: string;
  interfaces: NetworkInterfaceInfo[];
  note: string;
}

export interface ScanResultRow {
  id: string;
  job_id: string | null;
  kind: string;
  state: string;
  cancelled: boolean;
  target: string;
  target_spec: string;
  profile: string;
  protocol: string;
  timeout_ms: number;
  max_concurrency: number;
  selected_ports_count: number;
  observed_ports_count: number;
  open_ports: number[];
  open_count: number;
  host_count: number;
  active_host_count: number;
  service_count: number;
  policy: string;
  archived: boolean;
  label: string | null;
  legacy: boolean;
  started_at_unix_ms: number;
  finished_at_unix_ms: number;
  elapsed_ms: number;
  created_at_unix_ms: number;
  updated_at_unix_ms: number;
}

export interface PortObservation {
  port: number;
  protocol?: string;
  state?: ObservedPortState | string;
  status?: PortStatus;
  target?: string;
  reason?: string | null;
  elapsed_ms?: number;
}

export interface ServiceObservation {
  port: number;
  protocol: string;
  name: string | null;
  product: string | null;
  version: string | null;
  extra_info: string | null;
  confidence: number;
  method: string;
  banner: string | null;
}

export interface OsObservation {
  family: string | null;
  generation: string | null;
  device_type: string | null;
  accuracy: number;
  method: string;
  notes: string | null;
}

export interface ScriptObservation {
  id: string;
  port: number | null;
  categories: string[];
  output: string;
  error: string | null;
  elapsed_ms: number;
}

export interface HostScan {
  ip: string;
  hostname: string | null;
  mac: string | null;
  availability: string;
  tcp_ports: PortObservation[];
  udp_ports: PortObservation[];
  services: ServiceObservation[];
  os: OsObservation | null;
  scripts: ScriptObservation[];
  errors: string[];
}

export interface ScanDetail {
  id: string;
  scan_id: string;
  job_id: string | null;
  kind: string;
  state: string;
  cancelled: boolean;
  target_spec: string;
  targets: string[];
  policy: string;
  config: Record<string, unknown>;
  started_at_unix_ms: number;
  finished_at_unix_ms: number;
  elapsed_ms: number;
  hosts: HostScan[];
  warnings: string[];
  errors: string[];
  archived: boolean;
  label: string | null;
  legacy: boolean;
  ports: PortObservation[];
  selected_ports: number[];
}

export interface HostExplorerRow {
  scan_id: string;
  scan_kind: string;
  scan_started_at_unix_ms: number;
  ip: string;
  hostname: string | null;
  mac: string | null;
  availability: string;
  open_ports: number[];
  ports: PortObservation[];
  services_count: number;
  scripts_count: number;
  has_os: boolean;
}

export interface HostsResponse {
  hosts: HostExplorerRow[];
  scans_examined: number;
  note: string;
}

export interface ServiceExplorerRow {
  scan_id: string;
  scan_kind: string;
  scan_started_at_unix_ms: number;
  host: string;
  port: number;
  protocol: string;
  name: string | null;
  product: string | null;
  version: string | null;
  extra_info: string | null;
  confidence: number;
  method: string;
  banner: string | null;
}

export interface ServicesResponse {
  services: ServiceExplorerRow[];
  scans_examined: number;
  note: string;
}

export interface AuditResponse {
  path: string;
  present: boolean;
  events: Array<Record<string, unknown>>;
  limit: number;
  note: string;
}

export interface AutostartView {
  supported: boolean;
  enabled: boolean;
  mechanism: string;
  location: string;
  note: string;
}

export interface ScanComparison {
  left_id: string;
  right_id: string;
  left_kind: string;
  right_kind: string;
  left_finished_at_unix_ms: number;
  right_finished_at_unix_ms: number;
  hosts_added: string[];
  hosts_removed: string[];
  hosts: Array<{
    host: string;
    ports_added: PortObservation[];
    ports_removed: PortObservation[];
    ports_changed: Array<Record<string, unknown>>;
    services_changed: Array<Record<string, unknown>>;
  }>;
  summary: {
    hosts_added: number;
    hosts_removed: number;
    hosts_changed: number;
    ports_added: number;
    ports_removed: number;
    ports_changed: number;
    services_changed: number;
  };
}

export interface ScanProfileRecord {
  id: string;
  name: string;
  description: string;
  ports: string;
  protocol: string;
  builtin: boolean;
  created_at_unix_ms: number;
  updated_at_unix_ms: number;
}

export interface TargetGroupRecord {
  id: string;
  name: string;
  targets: string;
  exclude_targets: string;
  created_at_unix_ms: number;
  updated_at_unix_ms: number;
}

export interface NseLimits {
  max_script_bytes: number;
  max_output_chars: number;
  compatibility: string;
}

export interface NseScriptInfo {
  id: string;
  description: string;
  categories: string[];
  author: string | null;
  builtin: boolean;
  filename: string;
  size_bytes: number;
}

export interface NseListResponse {
  scripts: NseScriptInfo[];
  scripts_dir: string;
  categories: string[];
  notice: string;
  limits: NseLimits;
}

export interface NseScriptDetail {
  info: NseScriptInfo;
  source: string;
  editable: boolean;
}

export interface RunNseRequest {
  script_id: string;
  target?: string;
  port: number;
  service?: string;
  product?: string;
  version?: string;
  banner?: string;
  script_args?: string;
  timeout_ms?: number;
}

export interface RunNseResponse {
  script_id: string;
  ip: string;
  port: number;
  output: string;
  elapsed_ms: number;
  bounded: boolean;
  notice: string;
}

export interface AiProviderView {
  id: string;
  name: string;
  kind: string;
  endpoint: string;
  model_mode: 'auto' | 'manual' | string;
  model_selected: string | null;
  model_resolved: string | null;
  model_reason: string | null;
  key_configured: boolean;
  key_hint: string | null;
  last_test_status: string | null;
  last_test_at_unix_ms: number | null;
  last_test_message: string | null;
  models: string[];
  models_fetched_at_unix_ms: number | null;
  updated_at_unix_ms: number;
}

export interface AiStatusResponse {
  provider: AiProviderView;
  ai_enabled: boolean;
  offline_available: boolean;
  chat_ready: boolean;
  auto_candidate: string | null;
  auto_candidate_reason: string | null;
  context_policy: string;
  cloud_disclosure: string;
  key_storage: string;
  active_conversations: number;
  stored_messages: number;
}

export interface AiModelsResponse {
  models: string[];
  model_mode: string;
  model_selected: string | null;
  model_resolved: string | null;
  model_reason: string | null;
  auto_candidate: string | null;
  auto_candidate_reason: string | null;
  fetched_at_unix_ms: number | null;
  needs_test: boolean;
  note: string;
}

export interface UpdateAiProviderPayload {
  endpoint?: string;
  model_mode?: 'auto' | 'manual';
  model_selected?: string | null;
  ai_enabled?: boolean;
}

export interface AiKeyResponse {
  key_configured: boolean;
  key_hint: string | null;
  message: string;
}

export interface ConversationRecord {
  id: string;
  title: string;
  created_at_unix_ms: number;
  updated_at_unix_ms: number;
  message_count: number;
}

export interface MessageRecord {
  id: string;
  conversation_id: string;
  role: 'user' | 'assistant' | 'error' | 'system' | string;
  content: string;
  model: string | null;
  context: Record<string, unknown> | null;
  created_at_unix_ms: number;
}

export interface ConversationDetail {
  conversation: ConversationRecord;
  messages: MessageRecord[];
}

export interface ContextSharedView {
  activated: boolean;
  scan_ids: string[];
  characters: number;
  preview: string | null;
  note: string;
}

export interface SendMessageResponse {
  user_message: MessageRecord;
  assistant_message: MessageRecord | null;
  error_message: MessageRecord | null;
  model: string | null;
  provider: string;
  context_shared: ContextSharedView;
  usage: Record<string, unknown> | null;
}

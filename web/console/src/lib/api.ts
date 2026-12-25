import type {
  AiKeyResponse,
  AiModelsResponse,
  AiStatusResponse,
  AuditResponse,
  AutostartView,
  CapabilitiesResponse,
  ConversationDetail,
  ConversationRecord,
  HostsResponse,
  HealthResponse,
  JobRecord,
  MessageRecord,
  NetworkInterfacesResponse,
  NseListResponse,
  NseScriptDetail,
  NseScriptInfo,
  ReportFormat,
  RunNseRequest,
  RunNseResponse,
  ScanComparison,
  ScanDetail,
  ScanPlanPayload,
  ScanPlanPreview,
  ScanProfileRecord,
  ScanResultRow,
  ScanSummary,
  SendMessageResponse,
  ServicesResponse,
  SettingsResponse,
  ShutdownResponse,
  StatusResponse,
  StorageInfo,
  TargetGroupRecord,
  UpdateAiProviderPayload,
  UpdateSettingsPayload,
} from '../types';

let apiToken: string | null = null;
let unauthorizedHandler: (() => void) | null = null;

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly activeJobs?: number;

  constructor(status: number, code: string, message: string, activeJobs?: number) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
    this.activeJobs = activeJobs;
  }
}

export class NetworkError extends Error {
  constructor(message = 'Console locale injoignable. Vérifiez que `ro0t dashboard` est toujours en cours d’exécution.') {
    super(message);
    this.name = 'NetworkError';
  }
}

export function setApiToken(token: string | null): void {
  apiToken = token;
}

export function setUnauthorizedHandler(handler: (() => void) | null): void {
  unauthorizedHandler = handler;
}

export function errorMessage(error: unknown): string {
  if (error instanceof ApiError || error instanceof NetworkError) {
    return error.message;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return 'Erreur inattendue.';
}

async function toApiError(response: Response): Promise<ApiError> {
  let code = 'http_error';
  let message = `Erreur HTTP ${response.status}`;
  let activeJobs: number | undefined;
  try {
    const data = (await response.json()) as {
      error?: { code?: string; message?: string; active_jobs?: number };
    };
    if (data?.error) {
      code = data.error.code ?? code;
      message = data.error.message ?? message;
      activeJobs = data.error.active_jobs;
    }
  } catch {
    if (response.statusText) {
      message = response.statusText;
    }
  }
  return new ApiError(response.status, code, message, activeJobs);
}

interface RequestOptions {
  auth?: boolean;
}

async function request<T>(path: string, init: RequestInit = {}, options: RequestOptions = {}): Promise<T> {
  const headers = new Headers(init.headers);
  if (init.body !== undefined && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }
  if (apiToken) {
    headers.set('X-Ro0t-Token', apiToken);
  }
  let response: Response;
  try {
    response = await fetch(path, { ...init, headers, cache: 'no-store' });
  } catch {
    throw new NetworkError();
  }
  if (response.status === 401) {
    const error = await toApiError(response);
    if (options.auth !== false) {
      unauthorizedHandler?.();
    }
    throw error;
  }
  if (!response.ok) {
    throw await toApiError(response);
  }
  return (await response.json()) as T;
}

function queryString(params: Record<string, string | number | boolean | null | undefined>): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value === undefined || value === null || value === '') continue;
    search.set(key, String(value));
  }
  const text = search.toString();
  return text ? `?${text}` : '';
}

export function getHealth(): Promise<HealthResponse> {
  return request<HealthResponse>('/api/v1/health', {}, { auth: false });
}

export function getStatus(): Promise<StatusResponse> {
  return request<StatusResponse>('/api/v1/status');
}

export function getCapabilities(): Promise<CapabilitiesResponse> {
  return request<CapabilitiesResponse>('/api/v1/capabilities');
}

export function getNetworkInterfaces(): Promise<NetworkInterfacesResponse> {
  return request<NetworkInterfacesResponse>('/api/v1/network/interfaces');
}

export function listHosts(limit = 200, query = ''): Promise<HostsResponse> {
  return request<HostsResponse>(`/api/v1/hosts${queryString({ limit, query })}`);
}

export function listServices(limit = 200, query = ''): Promise<ServicesResponse> {
  return request<ServicesResponse>(`/api/v1/services${queryString({ limit, query })}`);
}

export function getAudit(limit = 100): Promise<AuditResponse> {
  return request<AuditResponse>(`/api/v1/audit${queryString({ limit })}`);
}

export function getAutostart(): Promise<AutostartView> {
  return request<AutostartView>('/api/v1/service/autostart');
}

export function setAutostart(enabled: boolean): Promise<AutostartView> {
  return request<AutostartView>('/api/v1/service/autostart', {
    method: 'PUT',
    body: JSON.stringify({ enabled }),
  });
}

export function listScans(limit = 100): Promise<ScanSummary[]> {
  return request<{ scans: ScanSummary[] }>(`/api/v1/scans?limit=${limit}`).then((data) => data.scans);
}

export interface ScanHistoryQuery {
  limit?: number;
  kind?: string;
  state?: string;
  query?: string;
  archived?: boolean;
  from_unix_ms?: number;
  to_unix_ms?: number;
}

export async function listScanResults(filters: ScanHistoryQuery = {}): Promise<ScanResultRow[]> {
  const data = await request<{ scans: ScanResultRow[]; count: number; limit: number }>(
    `/api/v1/scans${queryString({ ...filters })}`,
  );
  return data.scans;
}

export function getScan(id: string): Promise<ScanDetail> {
  return request<ScanDetail>(`/api/v1/scans/${encodeURIComponent(id)}`);
}

export function patchScan(
  id: string,
  payload: { archived?: boolean; label?: string },
): Promise<ScanResultRow> {
  return request<ScanResultRow>(`/api/v1/scans/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    body: JSON.stringify(payload),
  });
}

export function deleteScan(id: string): Promise<{ deleted: boolean; id: string }> {
  return request<{ deleted: boolean; id: string }>(`/api/v1/scans/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

export function compareScans(left: string, right: string): Promise<ScanComparison> {
  return request<ScanComparison>(`/api/v1/scans/compare${queryString({ left, right })}`);
}

export interface ReportFile {
  blob: Blob;
  text: string;
  filename: string;
  contentType: string;
}

export async function fetchReport(
  scanId: string,
  format: ReportFormat | 'text' | 'json' | 'html',
  download: boolean,
  host?: string,
): Promise<ReportFile> {
  const headers = new Headers();
  if (apiToken) {
    headers.set('X-Ro0t-Token', apiToken);
  }
  let response: Response;
  try {
    response = await fetch(
      `/api/v1/reports/${encodeURIComponent(scanId)}${queryString({ format, download, host })}`,
      { headers, cache: 'no-store' },
    );
  } catch {
    throw new NetworkError();
  }
  if (response.status === 401) {
    const error = await toApiError(response);
    unauthorizedHandler?.();
    throw error;
  }
  if (!response.ok) {
    throw await toApiError(response);
  }
  const blob = await response.blob();
  const text = await blob.text();
  const disposition = response.headers.get('content-disposition') ?? '';
  const match = /filename="([^"]+)"/.exec(disposition);
  return {
    blob,
    text,
    filename: match?.[1] ?? `ro0t-scan-${scanId}.${format}`,
    contentType: response.headers.get('content-type') ?? 'application/octet-stream',
  };
}

export function getSettings(): Promise<SettingsResponse> {
  return request<SettingsResponse>('/api/v1/settings');
}

export function updateSettings(payload: UpdateSettingsPayload): Promise<SettingsResponse> {
  return request<SettingsResponse>('/api/v1/settings', {
    method: 'PUT',
    body: JSON.stringify(payload),
  });
}

export function getStorage(): Promise<StorageInfo> {
  return request<StorageInfo>('/api/v1/storage');
}

export function createScanPlan(payload: ScanPlanPayload): Promise<ScanPlanPreview> {
  return request<ScanPlanPreview>('/api/v1/scan-plans', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function createJob(confirmationToken: string): Promise<JobRecord> {
  return request<JobRecord>('/api/v1/jobs', {
    method: 'POST',
    body: JSON.stringify({ confirmation_token: confirmationToken }),
  });
}

export async function listJobs(limit = 100): Promise<JobRecord[]> {
  const data = await request<{ jobs: JobRecord[] }>(`/api/v1/jobs?limit=${limit}`);
  return data.jobs;
}

export function getJob(id: string): Promise<JobRecord> {
  return request<JobRecord>(`/api/v1/jobs/${encodeURIComponent(id)}`);
}

export function cancelJob(id: string): Promise<JobRecord> {
  return request<JobRecord>(`/api/v1/jobs/${encodeURIComponent(id)}/cancel`, {
    method: 'POST',
  });
}

export function shutdownConsole(force: boolean): Promise<ShutdownResponse> {
  return request<ShutdownResponse>('/api/v1/system/shutdown', {
    method: 'POST',
    body: JSON.stringify({ force }),
  });
}

// ---------------------------------------------------------------------------
// Profiles
// ---------------------------------------------------------------------------

export interface ProfilePayload {
  name: string;
  description?: string;
  ports: string;
  protocol?: string;
}

export async function listProfiles(): Promise<ScanProfileRecord[]> {
  const data = await request<{ profiles: ScanProfileRecord[]; note: string }>('/api/v1/profiles');
  return data.profiles;
}

export function getProfile(id: string): Promise<ScanProfileRecord> {
  return request<ScanProfileRecord>(`/api/v1/profiles/${encodeURIComponent(id)}`);
}

export function createProfile(payload: ProfilePayload): Promise<ScanProfileRecord> {
  return request<ScanProfileRecord>('/api/v1/profiles', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateProfile(id: string, payload: ProfilePayload): Promise<ScanProfileRecord> {
  return request<ScanProfileRecord>(`/api/v1/profiles/${encodeURIComponent(id)}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  });
}

export function deleteProfile(id: string): Promise<{ deleted: boolean; id: string }> {
  return request<{ deleted: boolean; id: string }>(`/api/v1/profiles/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

// ---------------------------------------------------------------------------
// Target groups
// ---------------------------------------------------------------------------

export interface TargetGroupPayload {
  name: string;
  targets: string;
  exclude_targets?: string;
}

export async function listTargetGroups(): Promise<TargetGroupRecord[]> {
  const data = await request<{ groups: TargetGroupRecord[] }>('/api/v1/target-groups');
  return data.groups;
}

export function createTargetGroup(payload: TargetGroupPayload): Promise<TargetGroupRecord> {
  return request<TargetGroupRecord>('/api/v1/target-groups', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function updateTargetGroup(id: string, payload: TargetGroupPayload): Promise<TargetGroupRecord> {
  return request<TargetGroupRecord>(`/api/v1/target-groups/${encodeURIComponent(id)}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  });
}

export function deleteTargetGroup(id: string): Promise<{ deleted: boolean; id: string }> {
  return request<{ deleted: boolean; id: string }>(`/api/v1/target-groups/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

// ---------------------------------------------------------------------------
// NSE scripts
// ---------------------------------------------------------------------------

export function listNseScripts(): Promise<NseListResponse> {
  return request<NseListResponse>('/api/v1/nse/scripts');
}

export function getNseScript(id: string): Promise<NseScriptDetail> {
  return request<NseScriptDetail>(`/api/v1/nse/scripts/${encodeURIComponent(id)}`);
}

export function createNseScript(id: string, source: string): Promise<NseScriptInfo> {
  return request<NseScriptInfo>('/api/v1/nse/scripts', {
    method: 'POST',
    body: JSON.stringify({ id, source }),
  });
}

export function updateNseScript(id: string, source: string): Promise<NseScriptInfo> {
  return request<NseScriptInfo>(`/api/v1/nse/scripts/${encodeURIComponent(id)}`, {
    method: 'PUT',
    body: JSON.stringify({ source }),
  });
}

export function deleteNseScript(id: string): Promise<{ deleted: boolean; id: string }> {
  return request<{ deleted: boolean; id: string }>(`/api/v1/nse/scripts/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
}

export function runNseScript(payload: RunNseRequest): Promise<RunNseResponse> {
  return request<RunNseResponse>('/api/v1/nse/run', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

// ---------------------------------------------------------------------------
// AI Hub
// ---------------------------------------------------------------------------

export function getAiStatus(): Promise<AiStatusResponse> {
  return request<AiStatusResponse>('/api/v1/ai/status');
}

export function getAiModels(): Promise<AiModelsResponse> {
  return request<AiModelsResponse>('/api/v1/ai/models');
}

export function updateAiProvider(payload: UpdateAiProviderPayload): Promise<AiStatusResponse> {
  return request<AiStatusResponse>('/api/v1/ai/provider', {
    method: 'PUT',
    body: JSON.stringify(payload),
  });
}

export function saveAiKey(apiKey: string): Promise<AiKeyResponse> {
  return request<AiKeyResponse>('/api/v1/ai/key', {
    method: 'POST',
    body: JSON.stringify({ api_key: apiKey }),
  });
}

export function deleteAiKey(): Promise<AiKeyResponse> {
  return request<AiKeyResponse>('/api/v1/ai/key', { method: 'DELETE' });
}

export function testAiProvider(apiKey?: string): Promise<AiStatusResponse> {
  const body = apiKey && apiKey.trim() ? JSON.stringify({ api_key: apiKey.trim() }) : JSON.stringify({});
  return request<AiStatusResponse>('/api/v1/ai/test', {
    method: 'POST',
    body,
  });
}

export async function listConversations(): Promise<ConversationRecord[]> {
  const data = await request<{ conversations: ConversationRecord[] }>('/api/v1/ai/conversations');
  return data.conversations;
}

export function createConversation(title?: string): Promise<ConversationRecord> {
  const payload = title && title.trim() ? { title: title.trim() } : {};
  return request<ConversationRecord>('/api/v1/ai/conversations', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function getConversation(id: string): Promise<ConversationDetail> {
  return request<ConversationDetail>(`/api/v1/ai/conversations/${encodeURIComponent(id)}`);
}

export function renameConversation(id: string, title: string): Promise<ConversationRecord> {
  return request<ConversationRecord>(`/api/v1/ai/conversations/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    body: JSON.stringify({ title }),
  });
}

export function deleteConversation(id: string): Promise<{ deleted: boolean; id: string }> {
  return request<{ deleted: boolean; id: string }>(
    `/api/v1/ai/conversations/${encodeURIComponent(id)}`,
    { method: 'DELETE' },
  );
}

export async function listMessages(id: string): Promise<MessageRecord[]> {
  const data = await request<{ messages: MessageRecord[] }>(
    `/api/v1/ai/conversations/${encodeURIComponent(id)}/messages`,
  );
  return data.messages;
}

export function sendMessage(
  conversationId: string,
  payload: { content: string; include_scan_context?: boolean; scan_ids?: string[] },
): Promise<SendMessageResponse> {
  return request<SendMessageResponse>(
    `/api/v1/ai/conversations/${encodeURIComponent(conversationId)}/messages`,
    {
      method: 'POST',
      body: JSON.stringify(payload),
    },
  );
}

export function deleteAllAiData(): Promise<{
  deleted_conversations: number;
  deleted_messages: number;
  key_preserved: boolean;
}> {
  return request('/api/v1/ai/data', { method: 'DELETE' });
}

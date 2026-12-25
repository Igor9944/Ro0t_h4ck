import type {
  HealthResponse,
  JobRecord,
  ScanPlanPayload,
  ScanPlanPreview,
  ScanRecord,
  ScanSummary,
  SettingsResponse,
  ShutdownResponse,
  StatusResponse,
  StorageInfo,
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

export function getHealth(): Promise<HealthResponse> {
  return request<HealthResponse>('/api/v1/health', {}, { auth: false });
}

export function getStatus(): Promise<StatusResponse> {
  return request<StatusResponse>('/api/v1/status');
}

export async function listScans(limit = 100): Promise<ScanSummary[]> {
  const data = await request<{ scans: ScanSummary[] }>(`/api/v1/scans?limit=${limit}`);
  return data.scans;
}

export function getScan(id: string): Promise<ScanRecord> {
  return request<ScanRecord>(`/api/v1/scans/${encodeURIComponent(id)}`);
}

export interface ReportFile {
  blob: Blob;
  text: string;
  filename: string;
  contentType: string;
}

export async function fetchReport(
  scanId: string,
  format: 'text' | 'json' | 'html',
  download: boolean,
): Promise<ReportFile> {
  const headers = new Headers();
  if (apiToken) {
    headers.set('X-Ro0t-Token', apiToken);
  }
  let response: Response;
  try {
    response = await fetch(
      `/api/v1/reports/${encodeURIComponent(scanId)}?format=${format}&download=${download}`,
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
  const extension = format === 'text' ? 'txt' : format;
  return {
    blob,
    text,
    filename: match?.[1] ?? `ro0t-report-${scanId}.${extension}`,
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

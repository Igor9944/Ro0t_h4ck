import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import * as api from '../lib/api';
import { ApiError, NetworkError, errorMessage } from '../lib/api';
import { isJobActive, shortId } from '../lib/format';
import {
  clearStoredToken,
  parseTokenInput,
  readStoredToken,
  storeToken,
  takeTokenFromLocation,
} from '../lib/token';
import type { JobRecord, ScanSummary, StatusResponse, WsMessage } from '../types';

export type ConnectionState = 'connecting' | 'online' | 'reconnecting' | 'offline' | 'shutdown';

export interface Toast {
  id: number;
  kind: 'success' | 'error' | 'info';
  message: string;
}

interface ShutdownInfo {
  cancelledJobs: number;
}

interface ConsoleContextValue {
  token: string | null;
  lockMessage: string | null;
  connection: ConnectionState;
  status: StatusResponse | null;
  statusLoading: boolean;
  jobs: JobRecord[];
  scans: ScanSummary[];
  scansLoading: boolean;
  toasts: Toast[];
  shutdownInfo: ShutdownInfo | null;
  notify: (kind: Toast['kind'], message: string) => void;
  dismissToast: (id: number) => void;
  unlock: (raw: string) => Promise<{ ok: boolean; error?: string }>;
  refreshStatus: () => Promise<void>;
  refreshJobs: () => Promise<void>;
  refreshScans: () => Promise<void>;
  refreshAll: () => Promise<void>;
  cancelJob: (id: string) => Promise<boolean>;
  performShutdown: (force: boolean) => Promise<{ cancelled_jobs: number }>;
  retryConnection: () => void;
}

const ConsoleContext = createContext<ConsoleContextValue | null>(null);

function upsertJob(jobs: JobRecord[], job: JobRecord): JobRecord[] {
  const index = jobs.findIndex((item) => item.id === job.id);
  const next = index === -1 ? [job, ...jobs] : jobs.map((item) => (item.id === job.id ? job : item));
  return next.sort((left, right) => right.created_at_unix_ms - left.created_at_unix_ms);
}

export function ConsoleProvider({ children }: { children: ReactNode }) {
  const [initialToken] = useState<string | null>(() => {
    const fromLocation = takeTokenFromLocation();
    if (fromLocation) {
      storeToken(fromLocation);
      return fromLocation;
    }
    return readStoredToken();
  });
  const [token, setToken] = useState<string | null>(initialToken);
  const tokenRef = useRef<string | null>(initialToken);

  useEffect(() => {
    api.setApiToken(token);
  }, [token]);

  const [lockMessage, setLockMessage] = useState<string | null>(null);
  const [connection, setConnection] = useState<ConnectionState>(
    initialToken ? 'connecting' : 'connecting',
  );
  const [status, setStatus] = useState<StatusResponse | null>(null);
  const [statusLoading, setStatusLoading] = useState(Boolean(initialToken));
  const [jobs, setJobs] = useState<JobRecord[]>([]);
  const jobsRef = useRef<JobRecord[]>([]);
  const [scans, setScans] = useState<ScanSummary[]>([]);
  const [scansLoading, setScansLoading] = useState(false);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const toastCounter = useRef(0);
  const [shutdownInfo, setShutdownInfo] = useState<ShutdownInfo | null>(null);
  const shutdownRef = useRef(false);
  const wsRef = useRef<WebSocket | null>(null);
  const retryRef = useRef<() => void>(() => {});

  const dismissToast = useCallback((id: number) => {
    setToasts((previous) => previous.filter((toast) => toast.id !== id));
  }, []);

  const notify = useCallback(
    (kind: Toast['kind'], message: string) => {
      toastCounter.current += 1;
      const id = toastCounter.current;
      setToasts((previous) => [...previous.slice(-3), { id, kind, message }]);
      window.setTimeout(() => dismissToast(id), kind === 'error' ? 6500 : 4200);
    },
    [dismissToast],
  );

  const lock = useCallback((message: string | null) => {
    clearStoredToken();
    tokenRef.current = null;
    setToken(null);
    api.setApiToken(null);
    jobsRef.current = [];
    setJobs([]);
    setScans([]);
    setStatus(null);
    setLockMessage(message);
    setConnection('connecting');
  }, []);

  useEffect(() => {
    api.setUnauthorizedHandler(() => {
      if (!tokenRef.current) {
        return;
      }
      lock(
        'Session expirée : la console locale a redémarré ou le jeton n’est plus valide. Rouvrez l’URL affichée dans le terminal.',
      );
    });
    return () => api.setUnauthorizedHandler(null);
  }, [lock]);

  const refreshStatus = useCallback(async () => {
    if (!tokenRef.current) {
      return;
    }
    setStatusLoading(true);
    try {
      const next = await api.getStatus();
      if (tokenRef.current) {
        setStatus(next);
      }
    } catch {
      // Les erreurs réseau et 401 sont gérées par le flux WebSocket et le handler global.
    } finally {
      setStatusLoading(false);
    }
  }, []);

  const refreshJobs = useCallback(async () => {
    if (!tokenRef.current) {
      return;
    }
    try {
      const next = await api.listJobs(100);
      if (tokenRef.current) {
        jobsRef.current = next;
        setJobs(next);
      }
    } catch {
      // Silencieux : la connexion ou le handler 401 prend le relais.
    }
  }, []);

  const refreshScans = useCallback(async () => {
    if (!tokenRef.current) {
      return;
    }
    setScansLoading(true);
    try {
      const next = await api.listScans(200);
      if (tokenRef.current) {
        setScans(next);
      }
    } catch {
      // Silencieux : la connexion ou le handler 401 prend le relais.
    } finally {
      setScansLoading(false);
    }
  }, []);

  const refreshAll = useCallback(async () => {
    await Promise.allSettled([refreshStatus(), refreshJobs(), refreshScans()]);
  }, [refreshJobs, refreshScans, refreshStatus]);

  const handleJobUpdate = useCallback(
    (job: JobRecord) => {
      const previous = jobsRef.current.find((item) => item.id === job.id);
      const next = upsertJob(jobsRef.current, job);
      jobsRef.current = next;
      setJobs(next);

      const becameInactive = previous && isJobActive(previous.status) && !isJobActive(job.status);
      const statusChanged = !previous || previous.status !== job.status;
      if (becameInactive) {
        void refreshScans();
        void refreshStatus();
        if (job.status === 'completed') {
          notify('success', `Tâche ${shortId(job.id)} terminée.`);
        } else if (job.status === 'failed') {
          notify(
            'error',
            `Tâche ${shortId(job.id)} échouée${job.error ? ` : ${job.error}` : '.'}`,
          );
        } else if (job.status === 'cancelled') {
          notify('info', `Tâche ${shortId(job.id)} annulée.`);
        } else if (job.status === 'interrupted') {
          notify('info', `Tâche ${shortId(job.id)} interrompue.`);
        }
      } else if (statusChanged) {
        void refreshStatus();
      }
    },
    [notify, refreshScans, refreshStatus],
  );

  const cancelJob = useCallback(
    async (id: string): Promise<boolean> => {
      try {
        const job = await api.cancelJob(id);
        handleJobUpdate(job);
        return true;
      } catch (error) {
        if (error instanceof ApiError && error.status === 409) {
          notify('info', 'Cette tâche est déjà terminée.');
        } else {
          notify('error', `Annulation impossible : ${errorMessage(error)}`);
        }
        void refreshJobs();
        return false;
      }
    },
    [handleJobUpdate, notify, refreshJobs],
  );

  const performShutdown = useCallback(async (force: boolean) => {
    const result = await api.shutdownConsole(force);
    shutdownRef.current = true;
    setShutdownInfo({ cancelledJobs: result.cancelled_jobs });
    setConnection('shutdown');
    clearStoredToken();
    tokenRef.current = null;
    setToken(null);
    api.setApiToken(null);
    const socket = wsRef.current;
    wsRef.current = null;
    if (socket) {
      socket.onclose = null;
      socket.onmessage = null;
      socket.close();
    }
    return result;
  }, []);

  const unlock = useCallback(async (raw: string): Promise<{ ok: boolean; error?: string }> => {
    const candidate = parseTokenInput(raw);
    if (!candidate) {
      return {
        ok: false,
        error:
          'Jeton invalide. Collez l’URL complète affichée par `ro0t dashboard` ou son jeton de 64 caractères hexadécimaux.',
      };
    }
    const previous = tokenRef.current;
    api.setApiToken(candidate);
    try {
      const nextStatus = await api.getStatus();
      tokenRef.current = candidate;
      storeToken(candidate);
      shutdownRef.current = false;
      setShutdownInfo(null);
      setStatus(nextStatus);
      setLockMessage(null);
      setToken(candidate);
      setConnection('connecting');
      return { ok: true };
    } catch (error) {
      api.setApiToken(previous);
      if (error instanceof ApiError && error.status === 401) {
        return {
          ok: false,
          error:
            'Jeton refusé. Chaque lancement de `ro0t dashboard` génère un nouveau jeton : rouvrez l’URL affichée dans le terminal.',
        };
      }
      return { ok: false, error: errorMessage(error) };
    }
  }, []);

  useEffect(() => {
    if (!token) {
      return;
    }
    let disposed = false;
    let reconnectTimer: number | null = null;
    let attempt = 0;
    let socket: WebSocket | null = null;

    const clearTimer = () => {
      if (reconnectTimer !== null) {
        window.clearTimeout(reconnectTimer);
        reconnectTimer = null;
      }
    };

    const handleMessage = (message: WsMessage) => {
      if (message.type === 'snapshot') {
        const sorted = [...message.jobs].sort(
          (left, right) => right.created_at_unix_ms - left.created_at_unix_ms,
        );
        jobsRef.current = sorted;
        setJobs(sorted);
        return;
      }
      if (message.type === 'job_updated') {
        handleJobUpdate(message.job);
        return;
      }
      if (message.type === 'resync') {
        void refreshJobs();
        void refreshStatus();
        void refreshScans();
      }
    };

    const handleDisconnect = async (immediate: boolean) => {
      if (disposed || shutdownRef.current) {
        return;
      }
      if (!immediate) {
        setConnection('reconnecting');
      }
      try {
        await api.getHealth();
        await api.getStatus();
      } catch (error) {
        if (disposed || shutdownRef.current) {
          return;
        }
        if (error instanceof NetworkError) {
          setConnection('offline');
          return;
        }
        if (error instanceof ApiError && error.status === 401) {
          return;
        }
      }
      if (disposed || shutdownRef.current) {
        return;
      }
      if (immediate) {
        attempt = 0;
        setConnection('reconnecting');
        connect();
        return;
      }
      attempt += 1;
      if (attempt > 6) {
        setConnection('offline');
        return;
      }
      const delay = Math.min(8000, 600 * 2 ** Math.max(0, attempt - 1));
      clearTimer();
      reconnectTimer = window.setTimeout(() => {
        reconnectTimer = null;
        connect();
      }, delay);
    };

    const connect = () => {
      if (disposed || shutdownRef.current) {
        return;
      }
      const protocol = window.location.protocol === 'https:' ? 'wss' : 'ws';
      const url = `${protocol}://${window.location.host}/ws?token=${encodeURIComponent(token)}`;
      try {
        socket = new WebSocket(url);
      } catch {
        void handleDisconnect(false);
        return;
      }
      wsRef.current = socket;
      socket.onopen = () => {
        if (disposed || shutdownRef.current) {
          socket?.close();
          return;
        }
        attempt = 0;
        setConnection('online');
        void refreshStatus();
        void refreshJobs();
        void refreshScans();
      };
      socket.onmessage = (event) => {
        if (disposed) {
          return;
        }
        try {
          handleMessage(JSON.parse(String(event.data)) as WsMessage);
        } catch {
          // Trame invalide ignorée.
        }
      };
      socket.onerror = () => {
        // onclose suit systématiquement.
      };
      socket.onclose = () => {
        if (wsRef.current === socket) {
          wsRef.current = null;
        }
        if (disposed || shutdownRef.current) {
          return;
        }
        void handleDisconnect(false);
      };
    };

    retryRef.current = () => {
      if (disposed || shutdownRef.current) {
        return;
      }
      void handleDisconnect(true);
    };

    void refreshStatus();
    void refreshJobs();
    void refreshScans();
    connect();

    return () => {
      disposed = true;
      clearTimer();
      if (socket) {
        socket.onopen = null;
        socket.onmessage = null;
        socket.onerror = null;
        socket.onclose = null;
        socket.close();
      }
      if (wsRef.current === socket) {
        wsRef.current = null;
      }
    };
  }, [token, handleJobUpdate, refreshJobs, refreshScans, refreshStatus]);

  const retryConnection = useCallback(() => {
    retryRef.current();
  }, []);

  const value = useMemo<ConsoleContextValue>(
    () => ({
      token,
      lockMessage,
      connection,
      status,
      statusLoading,
      jobs,
      scans,
      scansLoading,
      toasts,
      shutdownInfo,
      notify,
      dismissToast,
      unlock,
      refreshStatus,
      refreshJobs,
      refreshScans,
      refreshAll,
      cancelJob,
      performShutdown,
      retryConnection,
    }),
    [
      token,
      lockMessage,
      connection,
      status,
      statusLoading,
      jobs,
      scans,
      scansLoading,
      toasts,
      shutdownInfo,
      notify,
      dismissToast,
      unlock,
      refreshStatus,
      refreshJobs,
      refreshScans,
      refreshAll,
      cancelJob,
      performShutdown,
      retryConnection,
    ],
  );

  return <ConsoleContext.Provider value={value}>{children}</ConsoleContext.Provider>;
}

export function useConsole(): ConsoleContextValue {
  const value = useContext(ConsoleContext);
  if (!value) {
    throw new Error('useConsole doit être utilisé dans ConsoleProvider');
  }
  return value;
}

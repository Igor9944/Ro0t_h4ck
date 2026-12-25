import type { JobRecord, JobStatus, PortStatus, ScanLifecycle } from '../types';

export type Tone = 'mint' | 'info' | 'warning' | 'danger' | 'muted';

export function formatDateTime(ms: number | null | undefined): string {
  if (!ms) {
    return '—';
  }
  try {
    return new Intl.DateTimeFormat('fr-FR', {
      day: '2-digit',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
    }).format(new Date(ms));
  } catch {
    return '—';
  }
}

export function formatFullDateTime(ms: number | null | undefined): string {
  if (!ms) {
    return '—';
  }
  try {
    return new Intl.DateTimeFormat('fr-FR', {
      dateStyle: 'full',
      timeStyle: 'medium',
    }).format(new Date(ms));
  } catch {
    return '—';
  }
}

export function formatDuration(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) {
    return '—';
  }
  if (ms < 1000) {
    return `${Math.round(ms)} ms`;
  }
  const seconds = ms / 1000;
  if (seconds < 60) {
    return `${seconds.toFixed(seconds < 10 ? 2 : 1)} s`;
  }
  const minutes = Math.floor(seconds / 60);
  const remaining = Math.floor(seconds % 60);
  return `${minutes} min ${remaining.toString().padStart(2, '0')} s`;
}

export function formatUptime(seconds: number): string {
  const total = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  if (hours > 0) {
    return `${hours} h ${minutes.toString().padStart(2, '0')} min`;
  }
  if (minutes > 0) {
    return `${minutes} min ${secs.toString().padStart(2, '0')} s`;
  }
  return `${secs} s`;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return '0 o';
  }
  const units = ['o', 'Ko', 'Mo', 'Go'];
  let value = bytes;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }
  return `${value.toFixed(unitIndex === 0 ? 0 : 1)} ${units[unitIndex]}`;
}

export function shortId(id: string): string {
  return id.slice(0, 8);
}

export function isJobActive(status: JobStatus): boolean {
  return status === 'queued' || status === 'running' || status === 'cancelling';
}

export function jobStatusLabel(status: JobStatus): string {
  const labels: Record<JobStatus, string> = {
    queued: 'En file',
    running: 'En cours',
    cancelling: 'Annulation…',
    completed: 'Terminée',
    failed: 'Échouée',
    cancelled: 'Annulée',
    interrupted: 'Interrompue',
  };
  return labels[status];
}

export function jobStatusTone(status: JobStatus): Tone {
  const tones: Record<JobStatus, Tone> = {
    queued: 'info',
    running: 'mint',
    cancelling: 'warning',
    completed: 'mint',
    failed: 'danger',
    cancelled: 'muted',
    interrupted: 'warning',
  };
  return tones[status];
}

export function scanStateLabel(state: ScanLifecycle): string {
  const labels: Record<ScanLifecycle, string> = {
    Created: 'Créé',
    Validating: 'Validation',
    AwaitingConfirmation: 'À confirmer',
    Queued: 'En file',
    Running: 'En cours',
    ProcessingResults: 'Traitement',
    Persisting: 'Sauvegarde',
    Completed: 'Terminé',
    Partial: 'Partiel',
    Failed: 'Échoué',
    Cancelled: 'Annulé',
  };
  return labels[state];
}

export function scanStateTone(state: ScanLifecycle): Tone {
  switch (state) {
    case 'Completed':
      return 'mint';
    case 'Partial':
    case 'Cancelled':
      return 'warning';
    case 'Failed':
      return 'danger';
    default:
      return 'info';
  }
}

export function portStatusLabel(status: PortStatus): string {
  const labels: Record<PortStatus, string> = {
    Open: 'Ouvert',
    Closed: 'Fermé',
    TimedOut: 'Délai dépassé',
    Unknown: 'Inconnu',
  };
  return labels[status];
}

export function portStatusTone(status: PortStatus): Tone {
  switch (status) {
    case 'Open':
      return 'mint';
    case 'Closed':
      return 'muted';
    case 'TimedOut':
      return 'warning';
    default:
      return 'info';
  }
}

export function profileLabel(profile: string): string {
  switch (profile.toLowerCase()) {
    case 'quick':
      return 'Rapide';
    case 'standard':
      return 'Standard';
    case 'custom':
      return 'Personnalisé';
    default:
      return profile;
  }
}

export function profileDescription(profile: string): string {
  switch (profile.toLowerCase()) {
    case 'quick':
      return '8 ports locaux courants (22, 80, 443, 3000, 5000, 8000, 8080, 8443).';
    case 'standard':
      return 'Jeu étendu de ports courants pour un audit local plus large.';
    case 'custom':
      return 'Liste ou plages explicites, par exemple 22,80,8000-8010.';
    default:
      return '';
  }
}

export function progressPercent(job: JobRecord): number {
  if (job.progress_total <= 0) {
    return isJobActive(job.status) ? 0 : 100;
  }
  const ratio = (job.progress_completed / job.progress_total) * 100;
  return Math.max(0, Math.min(100, Math.round(ratio)));
}

export function targetLabel(job: JobRecord): string {
  return typeof job.config.target === 'string' ? job.config.target : '—';
}

export function jobProfileName(job: JobRecord): string {
  return typeof job.config.profile === 'string' ? profileLabel(job.config.profile) : '—';
}

export function jobPortsCount(job: JobRecord): number {
  return Array.isArray(job.config.ports) ? job.config.ports.length : job.progress_total;
}

export function truncatePorts(ports: number[], max = 12): string {
  if (ports.length <= max) {
    return ports.join(', ');
  }
  return `${ports.slice(0, max).join(', ')} … (+${ports.length - max})`;
}

import { useEffect, useState } from 'react';
import {
  Activity,
  Clock,
  FileText,
  History,
  Play,
  RefreshCw,
  Search,
  Square,
  TriangleAlert,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import { errorMessage, getJob } from '../lib/api';
import { cx } from '../lib/cx';
import {
  formatDateTime,
  formatDuration,
  isJobActive,
  jobPortsCount,
  jobProfileName,
  progressPercent,
  shortId,
  targetLabel,
  truncatePorts,
} from '../lib/format';
import { Link, useRouter } from '../lib/router';
import {
  CopyButton,
  EmptyState,
  ErrorBanner,
  JobStatusBadge,
  Modal,
  ProgressBar,
  Spinner,
} from '../components/ui';
import type { JobRecord } from '../types';

type FilterValue = 'all' | 'active' | 'finished';

function jobDurationMs(job: JobRecord): number | null {
  if (job.result) {
    return job.result.elapsed_ms;
  }
  if (job.started_at_unix_ms !== null && job.finished_at_unix_ms !== null) {
    return Math.max(0, job.finished_at_unix_ms - job.started_at_unix_ms);
  }
  return null;
}

export function JobsPage() {
  const { jobs, cancelJob, refreshJobs } = useConsole();
  const { search, navigate } = useRouter();
  const selectedId = new URLSearchParams(search).get('job');

  const [filter, setFilter] = useState<FilterValue>('all');
  const [query, setQuery] = useState('');
  const [busyCancel, setBusyCancel] = useState<string | null>(null);
  const [detailJob, setDetailJob] = useState<JobRecord | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [detailReload, setDetailReload] = useState(0);

  const selectedFromList = selectedId ? (jobs.find((job) => job.id === selectedId) ?? null) : null;

  useEffect(() => {
    if (!selectedId) {
      setDetailJob(null);
      setDetailError(null);
      setDetailLoading(false);
      return;
    }
    if (selectedFromList) {
      setDetailJob(selectedFromList);
      setDetailError(null);
      setDetailLoading(false);
      return;
    }
    let active = true;
    setDetailJob(null);
    setDetailLoading(true);
    setDetailError(null);
    getJob(selectedId)
      .then((job) => {
        if (active) {
          setDetailJob(job);
          setDetailLoading(false);
        }
      })
      .catch((error: unknown) => {
        if (active) {
          setDetailError(errorMessage(error));
          setDetailLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [selectedId, selectedFromList, detailReload]);

  const activeCount = jobs.filter((job) => isJobActive(job.status)).length;
  const finishedCount = jobs.length - activeCount;

  const filtered = jobs.filter((job) => {
    if (filter === 'active' && !isJobActive(job.status)) {
      return false;
    }
    if (filter === 'finished' && isJobActive(job.status)) {
      return false;
    }
    const needle = query.trim().toLowerCase();
    if (!needle) {
      return true;
    }
    return (
      job.id.toLowerCase().includes(needle) ||
      targetLabel(job).toLowerCase().includes(needle) ||
      job.status.toLowerCase().includes(needle) ||
      jobProfileName(job).toLowerCase().includes(needle)
    );
  });

  const handleCancel = async (id: string) => {
    setBusyCancel(id);
    await cancelJob(id);
    setBusyCancel(null);
  };

  const openDetail = (id: string) => {
    navigate(`/jobs?job=${encodeURIComponent(id)}`);
  };

  const closeDetail = () => {
    navigate('/jobs');
  };

  const tabs: { value: FilterValue; label: string; count: number }[] = [
    { value: 'all', label: 'Toutes', count: jobs.length },
    { value: 'active', label: 'Actives', count: activeCount },
    { value: 'finished', label: 'Terminées', count: finishedCount },
  ];

  return (
    <div className="space-y-5">
      <div className="rounded-xl border border-line bg-panel/60 px-4 py-3 text-xs leading-relaxed text-muted">
        <span className="font-medium text-ink">Gestionnaire central des tâches.</span> Chaque tâche
        possède un UUID, une configuration, une progression et un résultat persistés en SQLite. Les
        tâches actives continuent même si vous changez de page ou fermez l’onglet ; au redémarrage
        de la console, celles qui étaient en cours sont marquées{' '}
        <span className="text-warning">Interrompue</span>.
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Filtrer les tâches">
          {tabs.map((tab) => (
            <button
              key={tab.value}
              type="button"
              aria-pressed={filter === tab.value}
              onClick={() => setFilter(tab.value)}
              className={cx(
                'inline-flex items-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-medium transition',
                filter === tab.value
                  ? 'border-mint/35 bg-mint/10 text-mint'
                  : 'border-line bg-panel/60 text-muted hover:border-line-strong hover:text-ink',
              )}
            >
              {tab.label}
              <span className="mono text-[10px] opacity-80">{tab.count}</span>
            </button>
          ))}
        </div>

        <div className="flex flex-1 flex-wrap items-center justify-end gap-2">
          <div className="relative min-w-[12rem] flex-1 sm:max-w-xs">
            <Search
              className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-faint"
              aria-hidden="true"
            />
            <input
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="UUID, cible, statut…"
              aria-label="Rechercher une tâche"
              className="input py-2 pl-9 text-xs"
            />
          </div>
          <button
            type="button"
            className="icon-btn"
            onClick={() => void refreshJobs()}
            title="Actualiser les tâches"
            aria-label="Actualiser les tâches"
          >
            <RefreshCw className="size-4" aria-hidden="true" />
          </button>
        </div>
      </div>

      {jobs.length === 0 ? (
        <EmptyState
          icon={<Activity className="size-5" aria-hidden="true" />}
          title="Aucune tâche pour le moment"
          description="Les tâches créées depuis le scanner de ports apparaissent ici instantanément, avec leur progression en temps réel."
          action={
            <Link to="/port-scanner" className="btn btn-primary">
              <Play className="size-4" aria-hidden="true" />
              Lancer un scan loopback
            </Link>
          }
        />
      ) : filtered.length === 0 ? (
        <EmptyState
          icon={<Search className="size-5" aria-hidden="true" />}
          title="Aucune tâche correspondante"
          description="Modifiez le filtre ou la recherche pour retrouver vos tâches."
          action={
            <button
              type="button"
              className="btn-sm btn-secondary"
              onClick={() => {
                setFilter('all');
                setQuery('');
              }}
            >
              Réinitialiser les filtres
            </button>
          }
        />
      ) : (
        <ul className="space-y-3">
          {filtered.map((job) => (
            <li key={job.id}>
              <JobCard
                job={job}
                busy={busyCancel === job.id}
                onCancel={(id) => void handleCancel(id)}
                onOpen={() => openDetail(job.id)}
              />
            </li>
          ))}
        </ul>
      )}

      <Modal
        open={selectedId !== null}
        onClose={closeDetail}
        title={detailJob ? `Tâche ${shortId(detailJob.id)}` : 'Détail de la tâche'}
        description={selectedId ?? undefined}
        maxWidth="max-w-3xl"
        footer={
          <>
            {detailJob && isJobActive(detailJob.status) && (
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => void handleCancel(detailJob.id)}
                disabled={busyCancel === detailJob.id || detailJob.status === 'cancelling'}
              >
                {busyCancel === detailJob.id ? (
                  <Spinner className="size-4" />
                ) : (
                  <Square className="size-4" aria-hidden="true" />
                )}
                Annuler la tâche
              </button>
            )}
            {detailJob?.result && (
              <Link
                to={`/reports?scan=${detailJob.result.scan_id}`}
                className="btn btn-primary"
              >
                <FileText className="size-4" aria-hidden="true" />
                Ouvrir le rapport
              </Link>
            )}
            <button type="button" className="btn btn-secondary" onClick={closeDetail}>
              Fermer
            </button>
          </>
        }
      >
        {detailError ? (
          <ErrorBanner
            message={`Impossible de charger cette tâche : ${detailError}`}
            onRetry={() => setDetailReload((value) => value + 1)}
          />
        ) : detailLoading && !detailJob ? (
          <div className="flex items-center justify-center gap-2 py-10 text-sm text-muted">
            <Spinner className="size-4 text-mint" />
            Chargement de la tâche…
          </div>
        ) : detailJob ? (
          <JobDetail job={detailJob} />
        ) : null}
      </Modal>
    </div>
  );
}

function JobCard({
  job,
  busy,
  onCancel,
  onOpen,
}: {
  job: JobRecord;
  busy: boolean;
  onCancel: (id: string) => void;
  onOpen: () => void;
}) {
  const active = isJobActive(job.status);
  const percent = progressPercent(job);
  const duration = jobDurationMs(job);
  const result = job.result;

  return (
    <article className="card p-4 transition hover:border-line-strong sm:p-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <span className="mono text-sm font-semibold text-mint">{shortId(job.id)}</span>
            <CopyButton value={job.id} label="Copier l’UUID complet" />
            <JobStatusBadge status={job.status} />
            <span className="pill border-line-strong bg-panel-strong/80 text-muted">
              {job.kind === 'tcp_scan' ? 'Scan TCP' : job.kind}
            </span>
          </div>
          <p className="mt-1.5 truncate text-sm text-ink">
            {targetLabel(job)} · {jobProfileName(job)} · {jobPortsCount(job)} ports · délai{' '}
            {typeof job.config.timeout_ms === 'number' ? `${job.config.timeout_ms} ms` : '—'} ·
            concurrence{' '}
            {typeof job.config.max_concurrency === 'number' ? job.config.max_concurrency : '—'}
          </p>
          <p className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11px] text-faint">
            <span className="inline-flex items-center gap-1">
              <Clock className="size-3" aria-hidden="true" />
              Créée {formatDateTime(job.created_at_unix_ms)}
            </span>
            {job.started_at_unix_ms !== null && (
              <span>Démarrée {formatDateTime(job.started_at_unix_ms)}</span>
            )}
            {job.finished_at_unix_ms !== null && (
              <span>Terminée {formatDateTime(job.finished_at_unix_ms)}</span>
            )}
            {duration !== null && <span>Durée {formatDuration(duration)}</span>}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button type="button" className="btn-sm btn-secondary" onClick={onOpen}>
            Détails
          </button>
          {result && (
            <Link to={`/reports?scan=${result.scan_id}`} className="btn-sm btn-primary">
              <FileText className="size-3.5" aria-hidden="true" />
              Rapport
            </Link>
          )}
          {active && (
            <button
              type="button"
              className="btn-sm btn-danger"
              onClick={() => onCancel(job.id)}
              disabled={busy || job.status === 'cancelling'}
            >
              {busy ? (
                <Spinner className="size-3.5" />
              ) : (
                <Square className="size-3.5" aria-hidden="true" />
              )}
              {job.status === 'cancelling' ? 'Annulation…' : 'Annuler'}
            </button>
          )}
        </div>
      </div>

      <div className="mt-4 space-y-1.5">
        <ProgressBar percent={percent} active={active} />
        <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted">
          <span>
            {job.progress_completed} / {job.progress_total} ports traités
            {result
              ? ` · ${result.observed_ports} observés / ${result.selected_ports} sélectionnés`
              : ''}
          </span>
          <span className="mono text-mint">{percent} %</span>
        </div>
      </div>

      {job.status === 'interrupted' && (
        <div className="mt-3 flex items-start gap-2 rounded-xl border border-warning/30 bg-warning/10 px-3.5 py-2.5 text-xs leading-relaxed text-warning">
          <TriangleAlert className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
          <span>
            Cette tâche était encore active lors d’un arrêt précédent de la console. Elle a été
            marquée interrompue au redémarrage ; relancez un scan si nécessaire.
          </span>
        </div>
      )}

      {job.error && (
        <div className="mt-3 rounded-xl border border-danger/30 bg-danger/10 px-3.5 py-2.5 text-xs leading-relaxed text-danger">
          <span className="font-medium">Erreur :</span> {job.error}
        </div>
      )}

      {result && (
        <div className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-line bg-canvas/45 px-3.5 py-3">
          <div className="min-w-0">
            <p className="text-[11px] text-faint">Résultat du scan</p>
            <p className="mt-0.5 text-xs text-ink">
              {result.open_ports.length > 0 ? (
                <>
                  <span className="font-medium text-mint">
                    {result.open_ports.length} port{result.open_ports.length > 1 ? 's' : ''} ouvert
                    {result.open_ports.length > 1 ? 's' : ''}
                  </span>{' '}
                  <span className="mono text-muted">
                    {truncatePorts(result.open_ports, 10)}
                  </span>
                </>
              ) : (
                'Aucun port ouvert détecté.'
              )}
            </p>
          </div>
          <Link
            to={`/history?scan=${result.scan_id}`}
            className="btn-sm btn-ghost shrink-0"
          >
            <History className="size-3.5" aria-hidden="true" />
            Détail du scan
          </Link>
        </div>
      )}
    </article>
  );
}

function JobDetail({ job }: { job: JobRecord }) {
  const percent = progressPercent(job);
  const duration = jobDurationMs(job);
  const result = job.result;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2">
        <JobStatusBadge status={job.status} />
        <span className="pill border-line-strong bg-panel-strong/80 text-muted">
          {job.kind === 'tcp_scan' ? 'Scan TCP' : job.kind}
        </span>
        {job.scan_id && <span className="pill border-line bg-panel text-muted">Scan lié</span>}
      </div>

      <div className="flex items-center justify-between gap-2 rounded-xl border border-line bg-canvas/60 px-3.5 py-2.5">
        <code className="mono min-w-0 truncate text-xs text-mint">{job.id}</code>
        <CopyButton value={job.id} label="Copier l’UUID" showText />
      </div>

      <dl className="grid grid-cols-2 gap-3 text-xs sm:grid-cols-4">
        <div>
          <dt className="text-faint">Cible</dt>
          <dd className="mono mt-0.5 text-sm text-ink">{targetLabel(job)}</dd>
        </div>
        <div>
          <dt className="text-faint">Profil</dt>
          <dd className="mt-0.5 text-sm text-ink">{jobProfileName(job)}</dd>
        </div>
        <div>
          <dt className="text-faint">Ports</dt>
          <dd className="mt-0.5 text-sm text-ink">{jobPortsCount(job)}</dd>
        </div>
        <div>
          <dt className="text-faint">Durée</dt>
          <dd className="mt-0.5 text-sm text-ink">
            {duration !== null ? formatDuration(duration) : '—'}
          </dd>
        </div>
        <div>
          <dt className="text-faint">Créée le</dt>
          <dd className="mt-0.5 text-sm text-ink">{formatDateTime(job.created_at_unix_ms)}</dd>
        </div>
        <div>
          <dt className="text-faint">Démarrée le</dt>
          <dd className="mt-0.5 text-sm text-ink">{formatDateTime(job.started_at_unix_ms)}</dd>
        </div>
        <div>
          <dt className="text-faint">Terminée le</dt>
          <dd className="mt-0.5 text-sm text-ink">{formatDateTime(job.finished_at_unix_ms)}</dd>
        </div>
        <div>
          <dt className="text-faint">Dernière mise à jour</dt>
          <dd className="mt-0.5 text-sm text-ink">{formatDateTime(job.updated_at_unix_ms)}</dd>
        </div>
      </dl>

      <div className="space-y-1.5">
        <ProgressBar percent={percent} active={isJobActive(job.status)} />
        <div className="flex items-center justify-between text-[11px] text-muted">
          <span>
            {job.progress_completed} / {job.progress_total} ports traités
          </span>
          <span className="mono text-mint">{percent} %</span>
        </div>
      </div>

      {job.status === 'interrupted' && (
        <div className="flex items-start gap-2 rounded-xl border border-warning/30 bg-warning/10 px-3.5 py-3 text-xs leading-relaxed text-warning">
          <TriangleAlert className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
          <span>
            Tâche interrompue par l’arrêt de la console. Les scans et résultats déjà persistés
            restent consultables dans l’historique.
          </span>
        </div>
      )}

      {job.error && (
        <div className="rounded-xl border border-danger/30 bg-danger/10 px-3.5 py-3 text-sm text-danger">
          <span className="font-medium">Erreur :</span> {job.error}
        </div>
      )}

      {result && (
        <div className="rounded-xl border border-mint/25 bg-mint/10 px-3.5 py-3">
          <p className="text-[11px] font-medium uppercase tracking-wider text-mint/80">
            Résultat
          </p>
          <div className="mt-2 grid grid-cols-2 gap-2 text-xs sm:grid-cols-4">
            <div>
              <span className="text-muted">État scan : </span>
              <span className="text-ink">{result.state}</span>
            </div>
            <div>
              <span className="text-muted">Observés : </span>
              <span className="text-ink">{result.observed_ports}</span>
            </div>
            <div>
              <span className="text-muted">Sélectionnés : </span>
              <span className="text-ink">{result.selected_ports}</span>
            </div>
            <div>
              <span className="text-muted">Ouverts : </span>
              <span className="text-mint">{result.open_ports.length}</span>
            </div>
          </div>
          {result.open_ports.length > 0 && (
            <div className="mt-2.5 flex flex-wrap gap-1.5">
              {result.open_ports.map((port) => (
                <span
                  key={port}
                  className="mono rounded-md border border-mint/30 bg-canvas/60 px-2 py-1 text-xs text-mint"
                >
                  {port}
                </span>
              ))}
            </div>
          )}
        </div>
      )}

      <div className="space-y-1.5">
        <p className="text-[11px] font-medium uppercase tracking-wider text-faint">
          Configuration enregistrée
        </p>
        <pre className="code-block whitespace-pre-wrap">{JSON.stringify(job.config, null, 2)}</pre>
      </div>

      {result && (
        <div className="space-y-1.5">
          <p className="text-[11px] font-medium uppercase tracking-wider text-faint">
            Résultat structuré
          </p>
          <pre className="code-block whitespace-pre-wrap">{JSON.stringify(result, null, 2)}</pre>
        </div>
      )}
    </div>
  );
}

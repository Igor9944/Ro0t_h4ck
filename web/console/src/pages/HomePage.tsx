import type { ReactNode } from 'react';
import {
  Activity,
  ArrowRight,
  Clock,
  Database,
  FileText,
  History,
  Play,
  ScanLine,
  Settings,
  ShieldCheck,
  Square,
  Timer,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import {
  formatDateTime,
  formatDuration,
  formatUptime,
  isJobActive,
  jobProfileName,
  profileLabel,
  progressPercent,
  scanStateLabel,
  shortId,
  targetLabel,
} from '../lib/format';
import { Link } from '../lib/router';
import { RadarMotif } from '../components/Brand';
import { JobStatusBadge, Pill, ProgressBar, ScanStateBadge } from '../components/ui';

export function HomePage() {
  const { status, jobs, scans, cancelJob } = useConsole();
  if (!status) {
    return null;
  }

  const activeJobs = jobs.filter((job) => isJobActive(job.status));
  const latest = status.latest_scan ?? scans[0] ?? null;
  const recentJobs = jobs.slice(0, 6);

  const quickAccess = [
    {
      to: '/port-scanner',
      label: 'Scanner de ports',
      description: 'Préparer et confirmer un scan TCP Connect strictement loopback.',
      icon: ScanLine,
    },
    {
      to: '/jobs',
      label: 'Tâches',
      description: 'Suivre la progression, annuler et consulter les résultats.',
      icon: Activity,
    },
    {
      to: '/history',
      label: 'Historique des scans',
      description: 'Retrouver les scans persistés et leurs observations.',
      icon: History,
    },
    {
      to: '/reports',
      label: 'Rapports',
      description: 'Prévisualiser et exporter en Texte, JSON ou HTML.',
      icon: FileText,
    },
    {
      to: '/settings',
      label: 'Paramètres',
      description: 'Profil, délai et concurrence par défaut de la console.',
      icon: Settings,
    },
    {
      to: '/storage',
      label: 'Stockage local',
      description: 'Base SQLite, configuration et fichier d’exécution.',
      icon: Database,
    },
  ];

  return (
    <div className="space-y-7">
      <section className="card-strong relative overflow-hidden p-6 sm:p-7">
        <div className="pointer-events-none absolute inset-x-0 top-0 h-px bg-gradient-to-r from-transparent via-mint/55 to-transparent" />
        <div className="pointer-events-none absolute -right-24 -top-28 size-72 rounded-full bg-mint/10 blur-3xl" />
        <RadarMotif className="-right-20 -top-40 hidden size-[460px] opacity-70 lg:block" />
        <div className="relative grid gap-6 lg:grid-cols-[1.15fr_0.85fr] lg:items-center">
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <Pill tone="mint" dot pulse>
                Console locale active
              </Pill>
              <Pill tone="muted">
                <ShieldCheck className="size-3.5" aria-hidden="true" />
                Loopback uniquement
              </Pill>
            </div>
            <p className="mt-4 font-mono text-[10px] uppercase tracking-[0.24em] text-mint/65">
              // Espace d’audit local
            </p>
            <h2 className="mt-1.5 text-2xl font-semibold tracking-tight text-ink sm:text-3xl">
              Centre de contrôle{' '}
              <span className="bg-gradient-to-r from-mint via-mint to-info bg-clip-text text-transparent">
                local
              </span>
            </h2>
            <p className="mt-2 max-w-xl text-sm leading-relaxed text-muted">
              Pilotez vos analyses loopback, suivez les tâches en arrière-plan et consultez les
              résultats persistés en SQLite — le tout depuis une interface servie exclusivement sur
              127.0.0.1.
            </p>
            <div className="mt-5 flex flex-wrap gap-2">
              <Link to="/port-scanner" className="btn btn-primary">
                <Play className="size-4" aria-hidden="true" />
                Nouveau scan loopback
              </Link>
              <Link to="/jobs" className="btn btn-secondary">
                <Activity className="size-4" aria-hidden="true" />
                Gérer les tâches
              </Link>
            </div>
          </div>

          <dl className="relative grid grid-cols-2 gap-3 rounded-2xl border border-line bg-canvas/70 p-4 backdrop-blur-sm">
            <div className="rounded-xl border border-line/70 bg-panel/60 px-3.5 py-3">
              <dt className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">
                Port local
              </dt>
              <dd className="mt-1 break-all font-mono text-[11px] leading-5 text-ink sm:text-sm">
                127.0.0.1:{status.port}
              </dd>
            </div>
            <div className="rounded-xl border border-line/70 bg-panel/60 px-3.5 py-3">
              <dt className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">
                Processus
              </dt>
              <dd className="mt-1 font-mono text-sm text-ink">PID {status.pid}</dd>
            </div>
            <div className="rounded-xl border border-line/70 bg-panel/60 px-3.5 py-3">
              <dt className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">
                En service depuis
              </dt>
              <dd className="mt-1 text-sm font-medium text-ink">
                {formatUptime(status.uptime_seconds)}
              </dd>
            </div>
            <div className="rounded-xl border border-line/70 bg-panel/60 px-3.5 py-3">
              <dt className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">
                Version
              </dt>
              <dd className="mt-1 font-mono text-sm text-ink">v{status.version}</dd>
            </div>
          </dl>
        </div>
      </section>

      <section className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard
          icon={<History className="size-4" aria-hidden="true" />}
          label="Scans enregistrés"
          value={String(status.scan_count)}
          hint="Historique SQLite local"
        />
        <StatCard
          icon={<Activity className="size-4" aria-hidden="true" />}
          label="Tâches gérées"
          value={String(status.job_count)}
          hint="Gestionnaire central UUID"
        />
        <StatCard
          icon={<Timer className="size-4" aria-hidden="true" />}
          label="Tâches actives"
          value={String(activeJobs.length)}
          hint={activeJobs.length > 0 ? 'Progression en direct' : 'Aucune en cours'}
          tone={activeJobs.length > 0 ? 'mint' : 'muted'}
        />
        <StatCard
          icon={<FileText className="size-4" aria-hidden="true" />}
          label="Dernier scan"
          value={latest ? `${latest.open_count} ouvert${latest.open_count > 1 ? 's' : ''}` : '—'}
          hint={latest ? `${latest.target} · ${scanStateLabel(latest.state)}` : 'Aucun scan pour le moment'}
          tone={latest && latest.open_count > 0 ? 'mint' : 'muted'}
        />
      </section>

      <section className="space-y-3">
        <div className="flex flex-wrap items-end justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold text-ink">Tâches actives</h2>
            <p className="mt-0.5 text-sm text-muted">
              Les tâches continuent en arrière-plan même si vous changez de page ou fermez l’onglet.
            </p>
          </div>
          <Link to="/jobs" className="btn-sm btn-secondary">
            Toutes les tâches
            <ArrowRight className="size-3.5" aria-hidden="true" />
          </Link>
        </div>

        {activeJobs.length === 0 ? (
          <div className="card flex flex-wrap items-center justify-between gap-4 p-5">
            <div className="flex items-center gap-3">
              <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-line bg-elevated text-mint">
                <ScanLine className="size-4.5" aria-hidden="true" />
              </div>
              <div>
                <p className="text-sm font-medium text-ink">Aucune tâche active</p>
                <p className="mt-0.5 text-xs text-muted">
                  Lancez un scan loopback planifié pour le voir apparaître ici en temps réel.
                </p>
              </div>
            </div>
            <Link to="/port-scanner" className="btn-sm btn-primary">
              <Play className="size-3.5" aria-hidden="true" />
              Lancer un scan
            </Link>
          </div>
        ) : (
          <div className="grid gap-3 xl:grid-cols-2">
            {activeJobs.map((job) => {
              const percent = progressPercent(job);
              return (
                <article key={job.id} className="card p-4">
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <Link
                          to={`/jobs?job=${job.id}`}
                          className="mono text-xs font-semibold text-mint hover:underline"
                        >
                          {shortId(job.id)}
                        </Link>
                        <JobStatusBadge status={job.status} />
                      </div>
                      <p className="mt-1 truncate text-sm text-ink">
                        {targetLabel(job)} · {jobProfileName(job)}
                      </p>
                    </div>
                    <button
                      type="button"
                      className="btn-sm btn-secondary shrink-0"
                      onClick={() => void cancelJob(job.id)}
                      disabled={job.status === 'cancelling'}
                    >
                      <Square className="size-3.5" aria-hidden="true" />
                      Annuler
                    </button>
                  </div>
                  <div className="mt-3.5 space-y-1.5">
                    <ProgressBar percent={percent} active />
                    <div className="flex items-center justify-between text-[11px] text-muted">
                      <span>
                        {job.progress_completed} / {job.progress_total} ports analysés
                      </span>
                      <span className="mono text-mint">{percent} %</span>
                    </div>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </section>

      <section className="grid gap-4 xl:grid-cols-2">
        <div className="card p-5">
          <div className="flex items-start justify-between gap-3">
            <div>
              <p className="section-title">Dernier résultat</p>
              <p className="mt-1 font-mono text-sm text-ink">
                {latest ? latest.target : 'Aucun scan'}
              </p>
            </div>
            {latest && <ScanStateBadge state={latest.state} />}
          </div>

          {latest ? (
            <>
              <dl className="mt-4 grid grid-cols-2 gap-3 text-xs sm:grid-cols-3">
                <div>
                  <dt className="text-faint">Profil</dt>
                  <dd className="mt-0.5 text-ink">{profileLabel(latest.profile)}</dd>
                </div>
                <div>
                  <dt className="text-faint">Date</dt>
                  <dd className="mt-0.5 text-ink">{formatDateTime(latest.started_at_unix_ms)}</dd>
                </div>
                <div>
                  <dt className="text-faint">Durée</dt>
                  <dd className="mt-0.5 text-ink">{formatDuration(latest.elapsed_ms)}</dd>
                </div>
                <div>
                  <dt className="text-faint">Ports observés</dt>
                  <dd className="mt-0.5 text-ink">
                    {latest.observed_ports_count} / {latest.selected_ports_count}
                  </dd>
                </div>
                <div>
                  <dt className="text-faint">Ports ouverts</dt>
                  <dd className="mt-0.5 font-medium text-mint">{latest.open_count}</dd>
                </div>
                <div>
                  <dt className="text-faint">Identifiant</dt>
                  <dd className="mt-0.5 font-mono text-ink">{shortId(latest.id)}</dd>
                </div>
              </dl>

              <div className="mt-4">
                <p className="text-[11px] font-medium uppercase tracking-wider text-faint">
                  Ports ouverts détectés
                </p>
                {latest.open_ports.length > 0 ? (
                  <div className="mt-2 flex flex-wrap gap-1.5">
                    {latest.open_ports.slice(0, 24).map((port) => (
                      <span
                        key={port}
                        className="mono rounded-md border border-mint/25 bg-mint/10 px-2 py-1 text-xs text-mint"
                      >
                        {port}
                      </span>
                    ))}
                    {latest.open_ports.length > 24 && (
                      <span className="pill border-line text-muted">
                        +{latest.open_ports.length - 24}
                      </span>
                    )}
                  </div>
                ) : (
                  <p className="mt-2 text-sm text-muted">
                    Aucun port ouvert détecté sur les ports sélectionnés.
                  </p>
                )}
              </div>

              <div className="mt-5 flex flex-wrap gap-2">
                <Link to={`/reports?scan=${latest.id}`} className="btn-sm btn-primary">
                  <FileText className="size-3.5" aria-hidden="true" />
                  Ouvrir le rapport
                </Link>
                <Link to={`/history?scan=${latest.id}`} className="btn-sm btn-secondary">
                  <History className="size-3.5" aria-hidden="true" />
                  Détail du scan
                </Link>
              </div>
            </>
          ) : (
            <div className="mt-4 rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-6 text-center">
              <p className="text-sm text-muted">
                Aucun scan enregistré pour l’instant. Le prochain résultat apparaîtra ici.
              </p>
              <Link to="/port-scanner" className="btn-sm btn-primary mt-4">
                <Play className="size-3.5" aria-hidden="true" />
                Lancer un scan loopback
              </Link>
            </div>
          )}
        </div>

        <div className="card p-5">
          <div className="flex items-center justify-between gap-3">
            <div>
              <p className="section-title">Activité récente</p>
              <p className="mt-1 text-sm text-muted">Dernières tâches créées dans la console.</p>
            </div>
            <Link to="/jobs" className="btn-sm btn-ghost">
              Voir tout
              <ArrowRight className="size-3.5" aria-hidden="true" />
            </Link>
          </div>

          {recentJobs.length === 0 ? (
            <div className="mt-4 rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-8 text-center text-sm text-muted">
              Aucune activité pour le moment.
            </div>
          ) : (
            <ul className="mt-4 divide-y divide-line/70">
              {recentJobs.map((job) => (
                <li key={job.id}>
                  <Link
                    to={`/jobs?job=${job.id}`}
                    className="flex items-center justify-between gap-3 rounded-lg px-2 py-2.5 transition hover:bg-elevated/70"
                  >
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="mono text-xs font-medium text-ink">{shortId(job.id)}</span>
                        <span className="truncate text-xs text-muted">
                          {targetLabel(job)} · {jobProfileName(job)}
                        </span>
                      </div>
                      <p className="mt-0.5 flex items-center gap-1.5 text-[11px] text-faint">
                        <Clock className="size-3" aria-hidden="true" />
                        {formatDateTime(job.created_at_unix_ms)}
                      </p>
                    </div>
                    <JobStatusBadge status={job.status} />
                  </Link>
                </li>
              ))}
            </ul>
          )}
        </div>
      </section>

      <section className="space-y-3">
        <div>
          <h2 className="text-base font-semibold text-ink">Accès rapide</h2>
          <p className="mt-0.5 text-sm text-muted">
            Navigation permanente : chaque module dispose de sa propre vue.
          </p>
        </div>
        <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
          {quickAccess.map((item) => {
            const Icon = item.icon;
            return (
              <Link
                key={item.to}
                to={item.to}
                className="card card-interactive group flex items-start gap-3 p-4 hover:bg-panel-strong/80"
              >
                <div className="flex size-9 shrink-0 items-center justify-center rounded-xl border border-line bg-elevated text-mint transition group-hover:border-mint/35">
                  <Icon className="size-4" aria-hidden="true" />
                </div>
                <div className="min-w-0">
                  <p className="flex items-center gap-1.5 text-sm font-medium text-ink">
                    {item.label}
                    <ArrowRight
                      className="size-3.5 text-faint transition group-hover:translate-x-0.5 group-hover:text-mint"
                      aria-hidden="true"
                    />
                  </p>
                  <p className="mt-0.5 text-xs leading-relaxed text-muted">{item.description}</p>
                </div>
              </Link>
            );
          })}
        </div>
      </section>

      <div className="rounded-xl border border-info/25 bg-info/10 px-4 py-3 text-xs leading-relaxed text-info/90">
        <span className="font-medium text-info">Feuille de route progressive.</span> Les modules
        Découverte réseau, Scanner réseau, Services et Hôtes (Phase 2) ainsi que l’Assistant IA et
        les Fournisseurs IA (Phase 3) sont déjà présents dans la navigation permanente. Ils seront
        activés étape par étape, sans réécrire le moteur Rust existant.
      </div>

      <p className="flex items-start gap-2 text-xs leading-relaxed text-faint">
        <ShieldCheck className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
        Toutes les sondes actives sont limitées au loopback (127.0.0.0/8, ::1). Le jeton de session
        reste en mémoire de cet onglet et n’est jamais affiché dans l’interface.
      </p>
    </div>
  );
}

function StatCard({
  icon,
  label,
  value,
  hint,
  tone = 'muted',
}: {
  icon: ReactNode;
  label: string;
  value: string;
  hint: string;
  tone?: 'mint' | 'muted';
}) {
  return (
    <div className="card card-interactive p-4">
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] font-semibold uppercase tracking-[0.14em] text-faint">
          {label}
        </span>
        <span
          className={
            tone === 'mint'
              ? 'flex size-8 items-center justify-center rounded-lg border border-mint/25 bg-mint/10 text-mint shadow-[0_0_18px_-8px_rgba(82,242,176,0.9)]'
              : 'flex size-8 items-center justify-center rounded-lg border border-line bg-elevated text-muted'
          }
        >
          {icon}
        </span>
      </div>
      <p className="mt-2.5 text-2xl font-semibold tracking-tight text-ink">{value}</p>
      <p className="mt-1 truncate text-xs text-muted">{hint}</p>
    </div>
  );
}

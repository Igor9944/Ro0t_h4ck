import { useEffect, useState, type FormEvent } from 'react';
import {
  ArrowRight,
  Check,
  CircleCheck,
  Clock,
  History,
  Play,
  ScanLine,
  ShieldCheck,
  SlidersHorizontal,
  TriangleAlert,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import { createJob, createScanPlan, errorMessage, getSettings } from '../lib/api';
import {
  formatDateTime,
  profileDescription,
  profileLabel,
  scanStateLabel,
  shortId,
  targetLabel,
  truncatePorts,
} from '../lib/format';
import { Link } from '../lib/router';
import { InfoBanner, ScanStateBadge, Spinner } from '../components/ui';
import type { JobRecord, ScanPlanPreview } from '../types';

type ProfileChoice = 'quick' | 'standard' | 'custom';

const CUSTOM_PORTS_DEFAULT = '22,80,443,3000,5000,8000,8080,8443';
const TARGET_PRESETS = ['127.0.0.1', '::1', 'localhost'];

const PROFILES: {
  value: ProfileChoice;
  label: string;
  portsHint: string;
}[] = [
  { value: 'quick', label: 'Rapide', portsHint: '22, 80, 443, 3000, 5000, 8000, 8080, 8443' },
  { value: 'standard', label: 'Standard', portsHint: 'Jeu étendu de ports courants' },
  { value: 'custom', label: 'Personnalisé', portsHint: 'Exemple : 22,80,8000-8010' },
];

function parseInteger(value: string): number | null {
  const trimmed = value.trim();
  if (!/^\d+$/.test(trimmed)) {
    return null;
  }
  const parsed = Number(trimmed);
  return Number.isSafeInteger(parsed) ? parsed : null;
}

export function PortScannerPage() {
  const { scans, notify, refreshJobs, refreshStatus } = useConsole();

  const [target, setTarget] = useState('127.0.0.1');
  const [profile, setProfile] = useState<ProfileChoice>('quick');
  const [ports, setPorts] = useState(CUSTOM_PORTS_DEFAULT);
  const [timeoutMs, setTimeoutMs] = useState('800');
  const [concurrency, setConcurrency] = useState('16');
  const [defaultsError, setDefaultsError] = useState<string | null>(null);

  const [formError, setFormError] = useState<string | null>(null);
  const [planning, setPlanning] = useState(false);
  const [preview, setPreview] = useState<ScanPlanPreview | null>(null);
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);
  const [createdJob, setCreatedJob] = useState<JobRecord | null>(null);

  useEffect(() => {
    let active = true;
    getSettings()
      .then((response) => {
        if (!active) {
          return;
        }
        const settings = response.settings;
        const defaultProfile = settings.default_profile.toLowerCase();
        if (defaultProfile === 'quick' || defaultProfile === 'standard' || defaultProfile === 'custom') {
          setProfile(defaultProfile);
        }
        setTimeoutMs(String(settings.default_timeout_ms));
        setConcurrency(String(settings.default_concurrency));
      })
      .catch((error: unknown) => {
        if (active) {
          setDefaultsError(errorMessage(error));
        }
      });
    return () => {
      active = false;
    };
  }, []);

  const clearPreview = () => {
    setPreview(null);
    setCreateError(null);
    setFormError(null);
  };

  const handleTargetChange = (value: string) => {
    setTarget(value);
    clearPreview();
  };

  const handleProfileChange = (value: ProfileChoice) => {
    setProfile(value);
    clearPreview();
  };

  const handlePortsChange = (value: string) => {
    setPorts(value);
    clearPreview();
  };

  const handleTimeoutChange = (value: string) => {
    setTimeoutMs(value);
    clearPreview();
  };

  const handleConcurrencyChange = (value: string) => {
    setConcurrency(value);
    clearPreview();
  };

  const handlePlan = async (event: FormEvent) => {
    event.preventDefault();
    if (planning || creating) {
      return;
    }
    setFormError(null);
    setCreateError(null);
    setCreatedJob(null);

    const trimmedTarget = target.trim();
    if (!trimmedTarget) {
      setFormError('Indiquez une cible loopback : 127.0.0.1, ::1 ou localhost.');
      return;
    }
    const parsedTimeout = parseInteger(timeoutMs);
    if (parsedTimeout === null || parsedTimeout < 1 || parsedTimeout > 30000) {
      setFormError('Le délai doit être un entier compris entre 1 et 30000 ms.');
      return;
    }
    const parsedConcurrency = parseInteger(concurrency);
    if (parsedConcurrency === null || parsedConcurrency < 1 || parsedConcurrency > 64) {
      setFormError('La concurrence doit être un entier compris entre 1 et 64.');
      return;
    }
    const trimmedPorts = ports.trim();
    if (profile === 'custom' && !trimmedPorts) {
      setFormError('Indiquez au moins un port ou une plage, par exemple 22,80,8000-8010.');
      return;
    }

    setPlanning(true);
    setPreview(null);
    try {
      const result = await createScanPlan({
        target: trimmedTarget,
        profile,
        timeout_ms: parsedTimeout,
        max_concurrency: parsedConcurrency,
        ...(profile === 'custom' ? { ports: trimmedPorts } : {}),
      });
      setPreview(result);
    } catch (error) {
      setFormError(errorMessage(error));
    } finally {
      setPlanning(false);
    }
  };

  const handleCreate = async () => {
    if (!preview || creating) {
      return;
    }
    setCreating(true);
    setCreateError(null);
    try {
      const job = await createJob(preview.confirmation_token);
      setCreatedJob(job);
      setPreview(null);
      notify('success', `Tâche ${shortId(job.id)} créée. Elle s’exécute en arrière-plan.`);
      void refreshJobs();
      void refreshStatus();
    } catch (error) {
      const message = errorMessage(error);
      setPreview(null);
      setCreateError(message);
      notify('error', `Création de la tâche impossible : ${message}`);
    } finally {
      setCreating(false);
    }
  };

  const recentScans = scans.slice(0, 5);

  return (
    <div className="space-y-6">
      <InfoBanner tone="mint">
        <span className="font-medium">Périmètre loopback par défaut.</span> Les cibles autorisées
        ici sont 127.0.0.0/8, ::1 et <code className="mono">localhost</code>. Toute autre adresse
        est refusée par le backend avant toute sonde réseau ; l’ouverture opt-in au réseau privé
        autorisé se fait dans le Scanner réseau ou le Constructeur de scans.
      </InfoBanner>

      {createdJob && (
        <section
          role="status"
          className="card-strong animate-slide-up border-mint/35 p-5 shadow-glow"
        >
          <div className="flex flex-wrap items-start justify-between gap-4">
            <div className="flex items-start gap-3">
              <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-mint/30 bg-mint/10 text-mint">
                <CircleCheck className="size-5" aria-hidden="true" />
              </div>
              <div>
                <p className="text-sm font-semibold text-ink">
                  Tâche <span className="mono text-mint">{shortId(createdJob.id)}</span> créée et
                  confiée au gestionnaire central
                </p>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                  Cible {targetLabel(createdJob)} ·{' '}
                  {profileLabel(String(createdJob.config.profile ?? ''))} ·{' '}
                  {createdJob.config.ports?.length ?? 0} ports. La progression continue en
                  arrière-plan, même si vous quittez cette page.
                </p>
              </div>
            </div>
            <div className="flex flex-wrap gap-2">
              <Link to={`/jobs?job=${createdJob.id}`} className="btn-sm btn-primary">
                Suivre la tâche
                <ArrowRight className="size-3.5" aria-hidden="true" />
              </Link>
              <Link to="/jobs" className="btn-sm btn-secondary">
                Toutes les tâches
              </Link>
              <button
                type="button"
                className="btn-sm btn-ghost"
                onClick={() => setCreatedJob(null)}
              >
                Masquer
              </button>
            </div>
          </div>
        </section>
      )}

      <div className="grid gap-5 xl:grid-cols-[1.05fr_0.95fr]">
        <form className="card space-y-5 p-5 sm:p-6" onSubmit={(event) => void handlePlan(event)}>
          <div className="flex items-start gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-line-strong bg-elevated text-mint">
              <ScanLine className="size-4.5" aria-hidden="true" />
            </div>
            <div>
              <h2 className="text-base font-semibold text-ink">Configurer le scan loopback</h2>
              <p className="mt-0.5 text-sm text-muted">
                Étape 1 : validez la cible, le profil et les limites, puis préparez le plan.
              </p>
            </div>
          </div>

          {defaultsError && (
            <InfoBanner tone="warning">
              Les valeurs par défaut n’ont pas pu être chargées depuis la configuration (
              {defaultsError}). Les valeurs affichées restent utilisables.
            </InfoBanner>
          )}

          <div>
            <label htmlFor="scan-target" className="label">
              Cible loopback
            </label>
            <input
              id="scan-target"
              type="text"
              value={target}
              onChange={(event) => handleTargetChange(event.target.value)}
              placeholder="127.0.0.1"
              spellCheck={false}
              autoComplete="off"
              className="input mono"
              aria-describedby="scan-target-hint"
            />
            <div className="mt-2 flex flex-wrap items-center gap-2">
              {TARGET_PRESETS.map((preset) => (
                <button
                  key={preset}
                  type="button"
                  onClick={() => handleTargetChange(preset)}
                  className={
                    target.trim().toLowerCase() === preset
                      ? 'mono rounded-lg border border-mint/35 bg-mint/10 px-2.5 py-1 text-xs text-mint'
                      : 'mono rounded-lg border border-line bg-canvas/60 px-2.5 py-1 text-xs text-muted transition hover:border-mint/35 hover:text-mint'
                  }
                >
                  {preset}
                </button>
              ))}
            </div>
            <p id="scan-target-hint" className="mt-2 text-xs leading-relaxed text-muted">
              Seules les adresses loopback (127.0.0.0/8 et ::1) sont autorisées dans ce formulaire rapide.
            </p>
          </div>

          <div>
            <span className="label">Profil de ports</span>
            <div className="grid gap-2 sm:grid-cols-3" role="group" aria-label="Profil de ports">
              {PROFILES.map((item) => {
                const active = profile === item.value;
                return (
                  <button
                    key={item.value}
                    type="button"
                    aria-pressed={active}
                    onClick={() => handleProfileChange(item.value)}
                    className={
                      active
                        ? 'rounded-xl border border-mint/40 bg-mint/10 p-3 text-left transition'
                        : 'rounded-xl border border-line bg-canvas/50 p-3 text-left transition hover:border-line-strong hover:bg-elevated/70'
                    }
                  >
                    <span className="flex items-center justify-between gap-2">
                      <span className={active ? 'text-sm font-medium text-mint' : 'text-sm font-medium text-ink'}>
                        {item.label}
                      </span>
                      {active && <Check className="size-3.5 text-mint" aria-hidden="true" />}
                    </span>
                    <span className="mt-1 block text-[11px] leading-relaxed text-muted">
                      {profileDescription(item.value)}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {profile === 'custom' && (
            <div>
              <label htmlFor="scan-ports" className="label">
                Ports personnalisés
              </label>
              <input
                id="scan-ports"
                type="text"
                value={ports}
                onChange={(event) => handlePortsChange(event.target.value)}
                placeholder="22,80,8000-8010"
                spellCheck={false}
                autoComplete="off"
                className="input mono"
                aria-describedby="scan-ports-hint"
              />
              <p id="scan-ports-hint" className="mt-2 text-xs leading-relaxed text-muted">
                Liste séparée par des virgules et/ou plages, par exemple 22,80,8000-8010. Les ports
                valides vont de 1 à 65535.
              </p>
            </div>
          )}

          <div className="grid gap-4 sm:grid-cols-2">
            <div>
              <label htmlFor="scan-timeout" className="label">
                Délai par port (ms)
              </label>
              <input
                id="scan-timeout"
                type="number"
                min={1}
                max={30000}
                step={1}
                value={timeoutMs}
                onChange={(event) => handleTimeoutChange(event.target.value)}
                className="input mono"
              />
              <p className="mt-1.5 text-xs text-muted">Entre 1 et 30000 ms.</p>
            </div>
            <div>
              <label htmlFor="scan-concurrency" className="label">
                Concurrence maximale
              </label>
              <input
                id="scan-concurrency"
                type="number"
                min={1}
                max={64}
                step={1}
                value={concurrency}
                onChange={(event) => handleConcurrencyChange(event.target.value)}
                className="input mono"
              />
              <p className="mt-1.5 text-xs text-muted">Entre 1 et 64 sondes parallèles.</p>
            </div>
          </div>

          {formError && (
            <div
              role="alert"
              className="flex items-start gap-2.5 rounded-xl border border-danger/30 bg-danger/10 px-4 py-3 text-sm text-danger"
            >
              <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
              <span>{formError}</span>
            </div>
          )}

          <button type="submit" className="btn btn-primary w-full" disabled={planning || creating}>
            {planning ? (
              <Spinner className="size-4" />
            ) : (
              <SlidersHorizontal className="size-4" aria-hidden="true" />
            )}
            {planning ? 'Validation du plan…' : 'Préparer le plan de scan'}
          </button>
          <p className="text-center text-[11px] leading-relaxed text-faint">
            Aucune sonde réseau n’est émise à cette étape : le plan doit être confirmé explicitement.
          </p>
        </form>

        <div className="space-y-5">
          {preview ? (
            <section className="card-strong animate-slide-up p-5 shadow-glow sm:p-6">
              <div className="flex items-start justify-between gap-3">
                <div>
                  <p className="section-title">Plan à confirmer</p>
                  <h2 className="mt-1 text-base font-semibold text-ink">
                    Vérifiez avant de lancer la tâche
                  </h2>
                </div>
                <span className="pill border-warning/30 bg-warning/10 text-warning">
                  <Clock className="size-3.5" aria-hidden="true" />
                  Valable {Math.max(1, Math.round(preview.expires_in_seconds / 60))} min
                </span>
              </div>

              <dl className="mt-4 grid grid-cols-2 gap-3 rounded-xl border border-line bg-canvas/50 p-4 text-xs">
                <div>
                  <dt className="text-faint">Cible</dt>
                  <dd className="mono mt-0.5 text-sm text-ink">{preview.plan.target}</dd>
                </div>
                <div>
                  <dt className="text-faint">Profil</dt>
                  <dd className="mt-0.5 text-sm text-ink">{profileLabel(preview.plan.profile)}</dd>
                </div>
                <div>
                  <dt className="text-faint">Ports sélectionnés</dt>
                  <dd className="mt-0.5 text-sm text-ink">{preview.plan.port_count}</dd>
                </div>
                <div>
                  <dt className="text-faint">Délai / port</dt>
                  <dd className="mt-0.5 text-sm text-ink">{preview.plan.timeout_ms} ms</dd>
                </div>
                <div>
                  <dt className="text-faint">Concurrence</dt>
                  <dd className="mt-0.5 text-sm text-ink">{preview.plan.max_concurrency}</dd>
                </div>
                <div>
                  <dt className="text-faint">Politique</dt>
                  <dd className="mono mt-0.5 text-sm text-mint">{preview.plan.policy}</dd>
                </div>
              </dl>

              <div className="mt-4">
                <p className="text-[11px] font-medium uppercase tracking-wider text-faint">
                  Ports du plan
                </p>
                <p className="mono mt-1.5 break-words rounded-xl border border-line bg-canvas/60 px-3.5 py-2.5 text-xs leading-relaxed text-mint/90">
                  {truncatePorts(preview.plan.ports, 48)}
                </p>
              </div>

              <p className="mt-3 flex items-start gap-2 rounded-xl border border-info/25 bg-info/10 px-3.5 py-2.5 text-xs leading-relaxed text-info/90">
                <ShieldCheck className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
                {preview.plan.notice}
              </p>

              <p className="mt-3 text-xs leading-relaxed text-muted">
                Le jeton de confirmation est à usage unique. Modifier le formulaire annule ce plan
                et impose de le préparer à nouveau.
              </p>

              {createError && (
                <div
                  role="alert"
                  className="mt-3 rounded-xl border border-danger/30 bg-danger/10 px-3.5 py-3 text-sm text-danger"
                >
                  {createError}
                </div>
              )}

              <div className="mt-5 flex flex-wrap gap-2">
                <button
                  type="button"
                  className="btn btn-primary flex-1"
                  onClick={() => void handleCreate()}
                  disabled={creating}
                >
                  {creating ? (
                    <Spinner className="size-4" />
                  ) : (
                    <Play className="size-4" aria-hidden="true" />
                  )}
                  {creating ? 'Création de la tâche…' : 'Confirmer et lancer la tâche'}
                </button>
                <button
                  type="button"
                  className="btn btn-secondary"
                  onClick={clearPreview}
                  disabled={creating}
                >
                  Modifier
                </button>
              </div>
            </section>
          ) : planning ? (
            <section className="card flex flex-col items-center justify-center p-10 text-center">
              <Spinner className="size-6 text-mint" />
              <p className="mt-3 text-sm font-medium text-ink">Préparation du plan…</p>
              <p className="mt-1 text-xs text-muted">
                Validation de la cible loopback, des ports et des limites d’exécution.
              </p>
            </section>
          ) : (
            <section className="card flex flex-col items-center justify-center border-dashed p-8 text-center">
              <div className="flex size-12 items-center justify-center rounded-2xl border border-line bg-elevated text-mint/80">
                <ScanLine className="size-5" aria-hidden="true" />
              </div>
              <h2 className="mt-4 text-base font-semibold text-ink">Aucun plan en attente</h2>
              <p className="mt-1.5 max-w-md text-sm leading-relaxed text-muted">
                Remplissez le formulaire puis cliquez sur « Préparer le plan de scan ». Vous verrez
                ici le récapitulatif exact (cible, ports, délai, concurrence) avant toute émission
                de sonde.
              </p>
            </section>
          )}

          <section className="card p-5">
            <p className="section-title">Fonctionnement</p>
            <ol className="mt-3 space-y-3 text-xs leading-relaxed text-muted">
              <li className="flex gap-2.5">
                <span className="mono flex size-5 shrink-0 items-center justify-center rounded-md border border-line-strong bg-elevated text-[10px] text-mint">
                  1
                </span>
                <span>
                  <span className="font-medium text-ink">Préparation.</span> Le backend valide la
                  cible loopback, les ports, le délai et la concurrence. Aucune sonde n’est émise.
                </span>
              </li>
              <li className="flex gap-2.5">
                <span className="mono flex size-5 shrink-0 items-center justify-center rounded-md border border-line-strong bg-elevated text-[10px] text-mint">
                  2
                </span>
                <span>
                  <span className="font-medium text-ink">Confirmation explicite.</span> Un jeton à
                  usage unique crée une tâche identifiée par un UUID dans le gestionnaire central.
                </span>
              </li>
              <li className="flex gap-2.5">
                <span className="mono flex size-5 shrink-0 items-center justify-center rounded-md border border-line-strong bg-elevated text-[10px] text-mint">
                  3
                </span>
                <span>
                  <span className="font-medium text-ink">Arrière-plan persistant.</span> La tâche
                  continue même si vous naviguez ou fermez l’onglet ; progression en direct,
                  annulation possible et résultat stocké en SQLite.
                </span>
              </li>
            </ol>
          </section>
        </div>
      </div>

      <section className="card p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold text-ink">Scans récents</h2>
            <p className="mt-0.5 text-sm text-muted">
              Les derniers scans persistés localement, accessibles depuis l’historique et les
              rapports.
            </p>
          </div>
          <Link to="/history" className="btn-sm btn-secondary">
            <History className="size-3.5" aria-hidden="true" />
            Historique complet
          </Link>
        </div>

        {recentScans.length === 0 ? (
          <p className="mt-4 rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-6 text-center text-sm text-muted">
            Aucun scan enregistré pour le moment.
          </p>
        ) : (
          <ul className="mt-4 divide-y divide-line/70">
            {recentScans.map((scan) => (
              <li
                key={scan.id}
                className="flex flex-wrap items-center justify-between gap-3 py-3 first:pt-0 last:pb-0"
              >
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="mono text-xs font-medium text-ink">{scan.target}</span>
                    <ScanStateBadge state={scan.state} />
                    <span className="text-xs text-muted">
                      {profileLabel(scan.profile)} · {scan.open_count} port
                      {scan.open_count > 1 ? 's' : ''} ouvert{scan.open_count > 1 ? 's' : ''}
                    </span>
                  </div>
                  <p className="mt-0.5 text-[11px] text-faint">
                    {formatDateTime(scan.started_at_unix_ms)} · {shortId(scan.id)} ·{' '}
                    {scanStateLabel(scan.state)}
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <Link
                    to={`/reports?scan=${scan.id}`}
                    className="btn-sm btn-secondary"
                    aria-label={`Ouvrir le rapport du scan ${shortId(scan.id)}`}
                  >
                    Rapport
                  </Link>
                </div>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

import { useEffect, useMemo, useState, type FormEvent } from 'react';
import {
  ArrowRight,
  Check,
  Clock,
  Play,
  ShieldCheck,
  SlidersHorizontal,
  TriangleAlert,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import {
  createJob,
  createScanPlan,
  errorMessage,
  getSettings,
  listNseScripts,
  listProfiles,
} from '../lib/api';
import {
  formatDuration,
  kindLabel,
  profileLabel,
  shortId,
  targetLabel,
} from '../lib/format';
import { Link } from '../lib/router';
import { InfoBanner, Modal, Spinner } from './ui';
import type {
  JobRecord,
  NseScriptInfo,
  ScanPlanPayload,
  ScanPlanPreview,
  ScanProfileRecord,
} from '../types';

const KINDS = [
  'tcp_scan',
  'udp_scan',
  'host_discovery',
  'service_scan',
  'os_scan',
  'complete_scan',
  'nse_scan',
] as const;

const RAW_METHODS = ['syn', 'ack', 'window', 'fin', 'null', 'xmas', 'maimon', 'sctp_init', 'sctp_cookie_echo', 'ip_protocol'];
const CATEGORIES = ['default', 'auth', 'broadcast', 'discovery', 'safe', 'version', 'vuln', 'info'];

interface ScanFormProps {
  defaultKind?: string;
  initialTargets?: string;
  initialExcludeTargets?: string;
  title?: string;
  description?: string;
  submitLabel?: string;
  showHeader?: boolean;
  onCreated?: (job: JobRecord) => void;
}

function parseInteger(value: string): number | null {
  const trimmed = value.trim();
  if (!/^\d+$/.test(trimmed)) {
    return null;
  }
  const parsed = Number(trimmed);
  return Number.isSafeInteger(parsed) ? parsed : null;
}

function protocolForKind(kind: string): 'tcp' | 'udp' | 'both' {
  if (kind === 'udp_scan') return 'udp';
  if (kind === 'complete_scan') return 'both';
  return 'tcp';
}

export function ScanForm({
  defaultKind = 'tcp_scan',
  initialTargets = '',
  initialExcludeTargets = '',
  title = 'Configurer un scan personnalisé',
  description = 'Étape 1 : validez cibles, type et paramètres. Étape 2 : confirmez le plan avant toute sonde.',
  submitLabel = 'Préparer le plan de scan',
  showHeader = true,
  onCreated,
}: ScanFormProps) {
  const { notify, refreshJobs, refreshStatus } = useConsole();

  const [kind, setKind] = useState(defaultKind);
  const [targets, setTargets] = useState(initialTargets || '127.0.0.1');
  const [excludeTargets, setExcludeTargets] = useState(initialExcludeTargets);
  const [allowLan, setAllowLan] = useState(false);
  const [confirmAuthorized, setConfirmAuthorized] = useState(false);

  const [profile, setProfile] = useState('quick');
  const [profiles, setProfiles] = useState<ScanProfileRecord[]>([]);
  const [ports, setPorts] = useState('');
  const [excludePorts, setExcludePorts] = useState('');
  const [timeoutMs, setTimeoutMs] = useState('800');
  const [concurrency, setConcurrency] = useState('16');
  const [retries, setRetries] = useState('0');
  const [delayMs, setDelayMs] = useState('0');
  const [resolveDns, setResolveDns] = useState(true);

  const [serviceDetection, setServiceDetection] = useState(false);
  const [osDetection, setOsDetection] = useState(false);
  const [scanMethod, setScanMethod] = useState('connect');
  const [intensity, setIntensity] = useState('3');
  const [sourceIp, setSourceIp] = useState('');

  const [scriptsAvailable, setScriptsAvailable] = useState<NseScriptInfo[]>([]);
  const [selectedScripts, setSelectedScripts] = useState<string[]>([]);
  const [selectedCategories, setSelectedCategories] = useState<string[]>([]);
  const [scriptArgs, setScriptArgs] = useState('');

  const [defaultsNote, setDefaultsNote] = useState<string | null>(null);
  const [formError, setFormError] = useState<string | null>(null);
  const [planning, setPlanning] = useState(false);
  const [preview, setPreview] = useState<ScanPlanPreview | null>(null);
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);
  const [createdJob, setCreatedJob] = useState<JobRecord | null>(null);

  useEffect(() => {
    setTargets(initialTargets || '127.0.0.1');
    setExcludeTargets(initialExcludeTargets);
  }, [initialTargets, initialExcludeTargets]);

  useEffect(() => {
    let active = true;
    Promise.all([getSettings(), listProfiles(), listNseScripts()])
      .then(([settingsResponse, profileList, nseList]) => {
        if (!active) return;
        const settings = settingsResponse.settings;
        setTimeoutMs(String(settings.default_timeout_ms));
        setConcurrency(String(settings.default_concurrency));
        setProfiles(profileList);
        setScriptsAvailable(nseList.scripts);
      })
      .catch((error: unknown) => {
        if (active) {
          setDefaultsNote(errorMessage(error));
        }
      });
    return () => {
      active = false;
    };
  }, []);

  const portRelevant = kind !== 'host_discovery';
  const isServiceKind = kind === 'service_scan' || kind === 'os_scan' || kind === 'complete_scan';
  const isNseKind = kind === 'nse_scan';

  useEffect(() => {
    if (kind === 'service_scan' || kind === 'complete_scan') {
      setServiceDetection(true);
    }
    if (kind === 'os_scan' || kind === 'complete_scan') {
      setOsDetection(true);
    }
  }, [kind]);

  const invalidate = () => {
    setPreview(null);
    setCreateError(null);
    setFormError(null);
  };

  const profileChoices = useMemo(() => {
    const base = [
      { id: 'quick', label: 'Rapide' },
      { id: 'standard', label: 'Standard' },
      { id: 'top100', label: 'Top 100' },
      { id: 'full', label: 'Tous les ports (1-65535)' },
      { id: 'service', label: 'Services' },
      { id: 'discovery', label: 'Découverte' },
      { id: 'custom', label: 'Personnalisé (ports explicites)' },
    ];
    const custom = profiles
      .filter((record) => !record.builtin)
      .map((record) => ({ id: record.id, label: `${record.name} (personnalisé)` }));
    return [...base, ...custom];
  }, [profiles]);

  const buildPayload = (): ScanPlanPayload | null => {
    const timeout = parseInteger(timeoutMs);
    if (timeout === null || timeout < 1 || timeout > 30000) {
      setFormError('Le délai doit être un entier compris entre 1 et 30000 ms.');
      return null;
    }
    const conc = parseInteger(concurrency);
    if (conc === null || conc < 1 || conc > 64) {
      setFormError('La concurrence doit être un entier compris entre 1 et 64.');
      return null;
    }
    const retryCount = parseInteger(retries);
    if (retryCount === null || retryCount > 3) {
      setFormError('Les tentatives doivent être comprises entre 0 et 3.');
      return null;
    }
    const delay = parseInteger(delayMs);
    if (delay === null || delay > 5000) {
      setFormError('Le délai entre sondes doit être compris entre 0 et 5000 ms.');
      return null;
    }
    const intensityValue = parseInteger(intensity);
    if (intensityValue === null || intensityValue > 5) {
      setFormError('L’intensité doit être comprise entre 0 et 5.');
      return null;
    }
    if (!targets.trim()) {
      setFormError('Indiquez au moins une cible (loopback par défaut).');
      return null;
    }
    if (allowLan && !confirmAuthorized) {
      setFormError('Confirmez explicitement votre autorisation pour cibler le réseau local privé.');
      return null;
    }
    if (confirmAuthorized && !allowLan) {
      setFormError('Activez l’option réseau local autorisé avant de confirmer l’autorisation.');
      return null;
    }
    if (profile === 'custom' && portRelevant && !ports.trim()) {
      setFormError('Indiquez des ports explicites pour le profil personnalisé.');
      return null;
    }
    if (isNseKind && selectedScripts.length === 0 && selectedCategories.length === 0) {
      setFormError('Sélectionnez au moins un script ou une catégorie pour le scan NSE.');
      return null;
    }
    if (scanMethod !== 'connect') {
      setFormError('Seule la méthode TCP Connect est disponible ; les méthodes brutes sont reconnues mais refusées.');
      return null;
    }
    return {
      kind,
      targets: targets.trim(),
      exclude_targets: excludeTargets.trim() || undefined,
      allow_lan: allowLan,
      confirm_authorized: confirmAuthorized,
      profile,
      ports: portRelevant && ports.trim() ? ports.trim() : undefined,
      exclude_ports: portRelevant && excludePorts.trim() ? excludePorts.trim() : undefined,
      protocol: protocolForKind(kind),
      timeout_ms: timeout,
      max_concurrency: conc,
      retries: retryCount,
      delay_ms: delay,
      resolve_dns: resolveDns,
      service_detection: isServiceKind ? serviceDetection : undefined,
      os_detection: isServiceKind || kind === 'os_scan' ? osDetection : undefined,
      scan_method: scanMethod,
      scripts: isNseKind && selectedScripts.length ? selectedScripts : undefined,
      script_categories: isNseKind && selectedCategories.length ? selectedCategories : undefined,
      script_args: isNseKind && scriptArgs.trim() ? scriptArgs.trim() : undefined,
      intensity: intensityValue,
      source_ip: sourceIp.trim() || undefined,
    };
  };

  const handlePlan = async (event: FormEvent) => {
    event.preventDefault();
    if (planning || creating) return;
    setFormError(null);
    setCreateError(null);
    const payload = buildPayload();
    if (!payload) return;
    setPlanning(true);
    setPreview(null);
    try {
      const result = await createScanPlan(payload);
      setPreview(result);
    } catch (error) {
      setFormError(errorMessage(error));
    } finally {
      setPlanning(false);
    }
  };

  const handleConfirm = async () => {
    if (!preview || creating) return;
    setCreating(true);
    setCreateError(null);
    try {
      const job = await createJob(preview.confirmation_token);
      setPreview(null);
      setCreatedJob(job);
      notify('success', `Tâche ${shortId(job.id)} créée. Elle s’exécute en arrière-plan.`);
      void refreshJobs();
      void refreshStatus();
      onCreated?.(job);
    } catch (error) {
      const message = errorMessage(error);
      setPreview(null);
      setCreateError(message);
      notify('error', `Création de la tâche impossible : ${message}`);
    } finally {
      setCreating(false);
    }
  };

  const toggle = (list: string[], value: string, setter: (next: string[]) => void) => {
    setter(list.includes(value) ? list.filter((item) => item !== value) : [...list, value]);
  };

  return (
    <div className="space-y-5">
      {createdJob && (
        <section role="status" className="card-strong animate-slide-up border-mint/35 p-5">
          <div className="flex flex-wrap items-start justify-between gap-4">
            <div className="flex items-start gap-3">
              <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-mint/30 bg-mint/10 text-mint">
                <Check className="size-5" aria-hidden="true" />
              </div>
              <div>
                <p className="text-sm font-semibold text-ink">
                  Tâche <span className="mono text-mint">{shortId(createdJob.id)}</span> créée
                </p>
                <p className="mt-1 text-xs text-muted">
                  {kindLabel(String(createdJob.config.kind ?? kind))} · {targetLabel(createdJob)} · la progression continue en arrière-plan.
                </p>
              </div>
            </div>
            <div className="flex flex-wrap gap-2">
              <Link to={`/jobs?job=${createdJob.id}`} className="btn-sm btn-primary">
                Suivre la tâche
                <ArrowRight className="size-3.5" aria-hidden="true" />
              </Link>
              <button type="button" className="btn-sm btn-ghost" onClick={() => setCreatedJob(null)}>
                Masquer
              </button>
            </div>
          </div>
        </section>
      )}

      <form className="card space-y-5 p-5 sm:p-6" onSubmit={(event) => void handlePlan(event)}>
        {showHeader && (
          <div className="flex items-start gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-line-strong bg-elevated text-mint">
              <SlidersHorizontal className="size-4.5" aria-hidden="true" />
            </div>
            <div>
              <h2 className="text-base font-semibold text-ink">{title}</h2>
              <p className="mt-0.5 text-sm text-muted">{description}</p>
            </div>
          </div>
        )}

        {defaultsNote && (
          <InfoBanner tone="warning">
            Certaines options n’ont pas pu être chargées ({defaultsNote}). Les valeurs par défaut restent utilisables.
          </InfoBanner>
        )}

        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <label htmlFor="sf-kind" className="label">
              Type de scan
            </label>
            <select
              id="sf-kind"
              value={kind}
              onChange={(event) => {
                setKind(event.target.value);
                invalidate();
              }}
              className="input"
            >
              {KINDS.map((value) => (
                <option key={value} value={value}>
                  {kindLabel(value)}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label htmlFor="sf-profile" className="label">
              Profil de ports
            </label>
            <select
              id="sf-profile"
              value={profile}
              onChange={(event) => {
                setProfile(event.target.value);
                if (event.target.value !== 'custom') setPorts('');
                invalidate();
              }}
              className="input"
              disabled={kind === 'host_discovery'}
            >
              {profileChoices.map((choice) => (
                <option key={choice.id} value={choice.id}>
                  {choice.label}
                </option>
              ))}
            </select>
          </div>
        </div>

        <div>
          <label htmlFor="sf-targets" className="label">
            Cibles
          </label>
          <textarea
            id="sf-targets"
            value={targets}
            onChange={(event) => {
              setTargets(event.target.value);
              invalidate();
            }}
            rows={2}
            spellCheck={false}
            placeholder="127.0.0.1, ::1, localhost ou 192.168.1.0/28"
            className="input mono"
          />
          <div className="mt-2 flex flex-wrap gap-2">
            {['127.0.0.1', '::1', 'localhost'].map((preset) => (
              <button
                key={preset}
                type="button"
                onClick={() => {
                  setTargets(preset);
                  invalidate();
                }}
                className="mono rounded-lg border border-line bg-canvas/60 px-2.5 py-1 text-xs text-muted transition hover:border-mint/35 hover:text-mint"
              >
                {preset}
              </button>
            ))}
          </div>
          <p className="mt-2 text-xs text-muted">
            Adresses IP, CIDR (/22 max IPv4, /120 max IPv6) ou plages IPv4. Loopback par défaut.
          </p>
        </div>

        <div className="rounded-xl border border-warning/30 bg-warning/[0.06] p-4">
          <p className="flex items-center gap-2 text-sm font-medium text-warning">
            <TriangleAlert className="size-4" aria-hidden="true" />
            Réseau local privé (opt-in explicite, environnements de test autorisés)
          </p>
          <label className="mt-3 flex items-start gap-2.5 text-xs leading-relaxed text-muted">
            <input
              type="checkbox"
              checked={allowLan}
              onChange={(event) => {
                const next = event.target.checked;
                setAllowLan(next);
                if (!next) setConfirmAuthorized(false);
                invalidate();
              }}
              className="mt-0.5 size-4 accent-[var(--color-warning)]"
            />
            <span>Autoriser les cibles privées de laboratoire (RFC1918 / ULA). Les adresses publiques restent refusées.</span>
          </label>
          <label className="mt-2 flex items-start gap-2.5 text-xs leading-relaxed text-muted">
            <input
              type="checkbox"
              checked={confirmAuthorized}
              disabled={!allowLan}
              onChange={(event) => {
                setConfirmAuthorized(event.target.checked);
                invalidate();
              }}
              className="mt-0.5 size-4 accent-[var(--color-warning)]"
            />
            <span>Je confirme être propriétaire ou disposer d’une autorisation écrite pour tester ces systèmes.</span>
          </label>
        </div>

        {portRelevant && (
          <div className="grid gap-4 sm:grid-cols-2">
            <div>
              <label htmlFor="sf-ports" className="label">
                Ports {profile === 'custom' ? '(obligatoire)' : '(optionnel)'}
              </label>
              <input
                id="sf-ports"
                type="text"
                value={ports}
                onChange={(event) => {
                  setPorts(event.target.value);
                  invalidate();
                }}
                placeholder={profile === 'custom' ? '22,80,8000-8010' : 'vide = ports du profil'}
                spellCheck={false}
                autoComplete="off"
                className="input mono"
              />
            </div>
            <div>
              <label htmlFor="sf-exclude-ports" className="label">
                Ports exclus
              </label>
              <input
                id="sf-exclude-ports"
                type="text"
                value={excludePorts}
                onChange={(event) => {
                  setExcludePorts(event.target.value);
                  invalidate();
                }}
                placeholder="ex. 445,3389"
                spellCheck={false}
                autoComplete="off"
                className="input mono"
              />
            </div>
          </div>
        )}

        {isNseKind && (
          <div className="space-y-4 rounded-xl border border-line bg-canvas/40 p-4">
            <p className="text-sm font-medium text-ink">Scripts NSE (sous-ensemble sandboxé)</p>
            <div>
              <span className="label">Scripts</span>
              {scriptsAvailable.length === 0 ? (
                <p className="text-xs text-muted">Aucun script découvert. Consultez le module Scripts NSE.</p>
              ) : (
                <div className="flex flex-wrap gap-2">
                  {scriptsAvailable.map((script) => {
                    const active = selectedScripts.includes(script.id);
                    return (
                      <button
                        key={script.id}
                        type="button"
                        aria-pressed={active}
                        onClick={() => {
                          toggle(selectedScripts, script.id, setSelectedScripts);
                          invalidate();
                        }}
                        className={
                          active
                            ? 'mono rounded-lg border border-mint/40 bg-mint/10 px-2.5 py-1 text-xs text-mint'
                            : 'mono rounded-lg border border-line bg-canvas/60 px-2.5 py-1 text-xs text-muted hover:border-mint/35'
                        }
                      >
                        {script.id}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
            <div>
              <span className="label">Catégories</span>
              <div className="flex flex-wrap gap-2">
                {CATEGORIES.map((category) => {
                  const active = selectedCategories.includes(category);
                  return (
                    <button
                      key={category}
                      type="button"
                      aria-pressed={active}
                      onClick={() => {
                        toggle(selectedCategories, category, setSelectedCategories);
                        invalidate();
                      }}
                      className={
                        active
                          ? 'rounded-lg border border-info/40 bg-info/10 px-2.5 py-1 text-xs text-info'
                          : 'rounded-lg border border-line bg-canvas/60 px-2.5 py-1 text-xs text-muted hover:border-info/35'
                      }
                    >
                      {category}
                    </button>
                  );
                })}
              </div>
            </div>
            <div>
              <label htmlFor="sf-script-args" className="label">
                Arguments de script
              </label>
              <input
                id="sf-script-args"
                type="text"
                value={scriptArgs}
                onChange={(event) => {
                  setScriptArgs(event.target.value);
                  invalidate();
                }}
                placeholder="ex. path=/health"
                className="input mono"
              />
            </div>
          </div>
        )}

        <div className="grid gap-4 sm:grid-cols-2">
          <div>
            <label htmlFor="sf-timeout" className="label">
              Délai par sonde (ms)
            </label>
            <input
              id="sf-timeout"
              type="number"
              min={1}
              max={30000}
              value={timeoutMs}
              onChange={(event) => {
                setTimeoutMs(event.target.value);
                invalidate();
              }}
              className="input mono"
            />
          </div>
          <div>
            <label htmlFor="sf-concurrency" className="label">
              Concurrence maximale
            </label>
            <input
              id="sf-concurrency"
              type="number"
              min={1}
              max={64}
              value={concurrency}
              onChange={(event) => {
                setConcurrency(event.target.value);
                invalidate();
              }}
              className="input mono"
            />
          </div>
        </div>

        <details className="rounded-xl border border-line bg-canvas/40 p-4">
          <summary className="cursor-pointer text-sm font-medium text-ink">
            Options avancées (méthode, intensité, fiabilité, résolution DNS)
          </summary>
          <div className="mt-4 space-y-4">
            <div className="grid gap-4 sm:grid-cols-3">
              <div>
                <label htmlFor="sf-retries" className="label">
                  Tentatives (0-3)
                </label>
                <input
                  id="sf-retries"
                  type="number"
                  min={0}
                  max={3}
                  value={retries}
                  onChange={(event) => {
                    setRetries(event.target.value);
                    invalidate();
                  }}
                  className="input mono"
                />
              </div>
              <div>
                <label htmlFor="sf-delay" className="label">
                  Délai entre sondes (ms)
                </label>
                <input
                  id="sf-delay"
                  type="number"
                  min={0}
                  max={5000}
                  value={delayMs}
                  onChange={(event) => {
                    setDelayMs(event.target.value);
                    invalidate();
                  }}
                  className="input mono"
                />
              </div>
              <div>
                <label htmlFor="sf-intensity" className="label">
                  Intensité (0-5)
                </label>
                <input
                  id="sf-intensity"
                  type="number"
                  min={0}
                  max={5}
                  value={intensity}
                  onChange={(event) => {
                    setIntensity(event.target.value);
                    invalidate();
                  }}
                  className="input mono"
                />
              </div>
            </div>
            <div className="grid gap-4 sm:grid-cols-2">
              <div>
                <label htmlFor="sf-method" className="label">
                  Méthode de scan
                </label>
                <select
                  id="sf-method"
                  value={scanMethod}
                  onChange={(event) => {
                    setScanMethod(event.target.value);
                    invalidate();
                  }}
                  className="input mono"
                >
                  <option value="connect">connect (TCP Connect — disponible)</option>
                  {RAW_METHODS.map((method) => (
                    <option key={method} value={method}>
                      {method} — sockets bruts non implémentés (refusé)
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label htmlFor="sf-source-ip" className="label">
                  Adresse source (optionnel)
                </label>
                <input
                  id="sf-source-ip"
                  type="text"
                  value={sourceIp}
                  onChange={(event) => {
                    setSourceIp(event.target.value);
                    invalidate();
                  }}
                  placeholder="interface locale"
                  className="input mono"
                />
              </div>
            </div>
            <div>
              <label htmlFor="sf-exclude-targets" className="label">
                Cibles exclues
              </label>
              <input
                id="sf-exclude-targets"
                type="text"
                value={excludeTargets}
                onChange={(event) => {
                  setExcludeTargets(event.target.value);
                  invalidate();
                }}
                placeholder="ex. 192.168.1.1"
                className="input mono"
              />
            </div>
            <div className="flex flex-wrap gap-5">
              <label className="flex items-center gap-2 text-xs text-muted">
                <input
                  type="checkbox"
                  checked={resolveDns}
                  onChange={(event) => {
                    setResolveDns(event.target.checked);
                    invalidate();
                  }}
                  className="size-4 accent-[var(--color-mint)]"
                />
                Résolution DNS inverse
              </label>
              <label className="flex items-center gap-2 text-xs text-muted">
                <input
                  type="checkbox"
                  checked={serviceDetection}
                  onChange={(event) => {
                    setServiceDetection(event.target.checked);
                    invalidate();
                  }}
                  className="size-4 accent-[var(--color-mint)]"
                />
                Détection de services
              </label>
              <label className="flex items-center gap-2 text-xs text-muted">
                <input
                  type="checkbox"
                  checked={osDetection}
                  onChange={(event) => {
                    setOsDetection(event.target.checked);
                    invalidate();
                  }}
                  className="size-4 accent-[var(--color-mint)]"
                />
                Estimation OS passive
              </label>
            </div>
          </div>
        </details>

        {formError && (
          <div role="alert" className="flex items-start gap-2.5 rounded-xl border border-danger/30 bg-danger/10 px-4 py-3 text-sm text-danger">
            <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <span>{formError}</span>
          </div>
        )}

        <button type="submit" className="btn btn-primary w-full" disabled={planning || creating}>
          {planning ? <Spinner className="size-4" /> : <ShieldCheck className="size-4" aria-hidden="true" />}
          {planning ? 'Validation du plan…' : submitLabel}
        </button>
        <p className="text-center text-[11px] text-faint">
          Aucune sonde n’est émise avant la confirmation explicite du plan.
        </p>
      </form>

      <Modal
        open={preview !== null}
        onClose={() => {
          if (!creating) {
            setPreview(null);
            setCreateError(null);
          }
        }}
        title="Confirmer le plan de scan"
        description="Vérifiez les paramètres exacts avant de créer la tâche en arrière-plan."
        footer={
          preview && (
            <>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => {
                  setPreview(null);
                  setCreateError(null);
                }}
                disabled={creating}
              >
                Modifier
              </button>
              <button type="button" className="btn btn-primary" onClick={() => void handleConfirm()} disabled={creating}>
                {creating ? <Spinner className="size-4" /> : <Play className="size-4" aria-hidden="true" />}
                {creating ? 'Création…' : 'Confirmer et lancer'}
              </button>
            </>
          )
        }
      >
        {preview && (
          <div className="space-y-4">
            <div className="flex flex-wrap items-center gap-2">
              <span className="pill border-info/30 bg-info/10 text-info">{preview.plan.kind_label}</span>
              <span className="pill border-line-strong bg-panel-strong/80 text-muted">
                <Clock className="size-3.5" aria-hidden="true" />
                Jeton valable {Math.max(1, Math.round(preview.expires_in_seconds / 60))} min
              </span>
              {preview.plan.touches_lan && (
                <span className="pill border-warning/30 bg-warning/10 text-warning">Réseau local autorisé</span>
              )}
            </div>
            <dl className="grid grid-cols-2 gap-3 rounded-xl border border-line bg-canvas/50 p-4 text-xs sm:grid-cols-3">
              <div>
                <dt className="text-faint">Cibles</dt>
                <dd className="mono mt-0.5 break-all text-sm text-ink">{preview.plan.targets.join(', ')}</dd>
              </div>
              <div>
                <dt className="text-faint">Profil</dt>
                <dd className="mt-0.5 text-sm text-ink">{profileLabel(preview.plan.profile)}</dd>
              </div>
              <div>
                <dt className="text-faint">Protocole</dt>
                <dd className="mono mt-0.5 text-sm text-ink">{preview.plan.protocol}</dd>
              </div>
              <div>
                <dt className="text-faint">Ports</dt>
                <dd className="mt-0.5 text-sm text-ink">{preview.plan.port_count}</dd>
              </div>
              <div>
                <dt className="text-faint">Délai / sonde</dt>
                <dd className="mt-0.5 text-sm text-ink">{preview.plan.timeout_ms} ms</dd>
              </div>
              <div>
                <dt className="text-faint">Concurrence</dt>
                <dd className="mt-0.5 text-sm text-ink">{preview.plan.max_concurrency}</dd>
              </div>
              <div>
                <dt className="text-faint">Tentatives</dt>
                <dd className="mt-0.5 text-sm text-ink">{preview.plan.retries}</dd>
              </div>
              <div>
                <dt className="text-faint">Délai entre sondes</dt>
                <dd className="mt-0.5 text-sm text-ink">{formatDuration(preview.plan.delay_ms)}</dd>
              </div>
              <div>
                <dt className="text-faint">Politique</dt>
                <dd className="mono mt-0.5 text-sm text-mint">{preview.plan.policy}</dd>
              </div>
              <div>
                <dt className="text-faint">Méthode</dt>
                <dd className="mono mt-0.5 text-sm text-ink">{preview.plan.scan_method}</dd>
              </div>
              <div>
                <dt className="text-faint">Intensité</dt>
                <dd className="mt-0.5 text-sm text-ink">{preview.plan.intensity}</dd>
              </div>
              <div>
                <dt className="text-faint">Services / OS</dt>
                <dd className="mt-0.5 text-sm text-ink">
                  {preview.plan.service_detection ? 'Oui' : 'Non'} / {preview.plan.os_detection ? 'Oui' : 'Non'}
                </dd>
              </div>
            </dl>
            {preview.plan.ports.length > 0 && (
              <p className="mono break-words rounded-xl border border-line bg-canvas/60 px-3.5 py-2.5 text-xs text-mint/90">
                {preview.plan.ports.slice(0, 64).join(', ')}
                {preview.plan.ports.length > 64 ? ` … (+${preview.plan.ports.length - 64})` : ''}
              </p>
            )}
            <p className="flex items-start gap-2 rounded-xl border border-info/25 bg-info/10 px-3.5 py-2.5 text-xs leading-relaxed text-info/90">
              <ShieldCheck className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
              {preview.plan.notice}
            </p>
            {createError && (
              <div role="alert" className="rounded-xl border border-danger/30 bg-danger/10 px-3.5 py-3 text-sm text-danger">
                {createError}
              </div>
            )}
          </div>
        )}
      </Modal>
    </div>
  );
}

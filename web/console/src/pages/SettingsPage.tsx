import { useEffect, useState } from 'react';
import {
  Bot,
  KeyRound,
  Lock,
  Power,
  RefreshCw,
  RotateCcw,
  Save,
  SlidersHorizontal,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import {
  errorMessage,
  getAutostart,
  getSettings,
  setAutostart,
  updateSettings,
} from '../lib/api';
import { Link } from '../lib/router';
import { CopyButton, ErrorBanner, InfoBanner, Pill, Spinner } from '../components/ui';
import type { AutostartView, SettingsResponse, SettingsView } from '../types';

interface SettingsForm {
  default_profile: string;
  default_timeout_ms: string;
  default_concurrency: string;
  auto_update: boolean;
}

function toForm(settings: SettingsView): SettingsForm {
  return {
    default_profile: settings.default_profile,
    default_timeout_ms: String(settings.default_timeout_ms),
    default_concurrency: String(settings.default_concurrency),
    auto_update: settings.auto_update,
  };
}

function parseInteger(value: string): number | null {
  const trimmed = value.trim();
  if (!/^\d+$/.test(trimmed)) {
    return null;
  }
  const parsed = Number(trimmed);
  return Number.isSafeInteger(parsed) ? parsed : null;
}

export function SettingsPage() {
  const { notify, refreshStatus } = useConsole();
  const [saved, setSaved] = useState<SettingsResponse | null>(null);
  const [form, setForm] = useState<SettingsForm>({
    default_profile: 'quick',
    default_timeout_ms: '800',
    default_concurrency: '16',
    auto_update: false,
  });
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [reloadToken, setReloadToken] = useState(0);
  const [autostart, setAutostartState] = useState<AutostartView | null>(null);
  const [autostartError, setAutostartError] = useState<string | null>(null);
  const [autostartBusy, setAutostartBusy] = useState(false);

  useEffect(() => {
    let active = true;
    setAutostartError(null);
    getAutostart()
      .then((view) => {
        if (active) setAutostartState(view);
      })
      .catch((error: unknown) => {
        if (active) setAutostartError(errorMessage(error));
      });
    return () => {
      active = false;
    };
  }, [reloadToken]);

  const toggleAutostart = async () => {
    if (!autostart || autostartBusy) return;
    setAutostartBusy(true);
    setAutostartError(null);
    try {
      const view = await setAutostart(!autostart.enabled);
      setAutostartState(view);
      notify('success', view.enabled ? 'Démarrage automatique activé.' : 'Démarrage automatique désactivé.');
    } catch (error) {
      setAutostartError(errorMessage(error));
    } finally {
      setAutostartBusy(false);
    }
  };

  useEffect(() => {
    let active = true;
    setLoading(true);
    setLoadError(null);
    getSettings()
      .then((response) => {
        if (active) {
          setSaved(response);
          setForm(toForm(response.settings));
          setSaveError(null);
        }
      })
      .catch((error: unknown) => {
        if (active) {
          setLoadError(errorMessage(error));
        }
      })
      .finally(() => {
        if (active) {
          setLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [reloadToken]);

  const isDirty = saved
    ? form.default_profile !== saved.settings.default_profile ||
      form.default_timeout_ms !== String(saved.settings.default_timeout_ms) ||
      form.default_concurrency !== String(saved.settings.default_concurrency) ||
      form.auto_update !== saved.settings.auto_update
    : false;

  const handleSave = async () => {
    if (saving || !saved) {
      return;
    }
    setSaveError(null);
    if (!['quick', 'standard', 'custom'].includes(form.default_profile)) {
      setSaveError('Profil par défaut invalide (attendu : quick, standard ou custom).');
      return;
    }
    const parsedTimeout = parseInteger(form.default_timeout_ms);
    if (parsedTimeout === null || parsedTimeout < 1 || parsedTimeout > 30000) {
      setSaveError('Le délai par défaut doit être un entier compris entre 1 et 30000 ms.');
      return;
    }
    const parsedConcurrency = parseInteger(form.default_concurrency);
    if (parsedConcurrency === null || parsedConcurrency < 1 || parsedConcurrency > 64) {
      setSaveError('La concurrence par défaut doit être un entier compris entre 1 et 64.');
      return;
    }

    setSaving(true);
    try {
      const response = await updateSettings({
        default_profile: form.default_profile,
        default_timeout_ms: parsedTimeout,
        default_concurrency: parsedConcurrency,
        auto_update: form.auto_update,
      });
      setSaved(response);
      setForm(toForm(response.settings));
      notify('success', 'Paramètres enregistrés dans la configuration locale.');
      void refreshStatus();
    } catch (error) {
      setSaveError(errorMessage(error));
    } finally {
      setSaving(false);
    }
  };

  const handleReset = () => {
    if (!saved) {
      return;
    }
    setForm(toForm(saved.settings));
    setSaveError(null);
  };

  if (loading && !saved) {
    return (
      <div className="card flex items-center justify-center gap-2 py-16 text-sm text-muted">
        <Spinner className="size-4 text-mint" />
        Chargement des paramètres…
      </div>
    );
  }

  if (loadError && !saved) {
    return (
      <ErrorBanner
        message={`Impossible de charger les paramètres : ${loadError}`}
        onRetry={() => setReloadToken((value) => value + 1)}
      />
    );
  }

  return (
    <div className="space-y-5">
      {saved && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-line bg-panel/60 px-4 py-3">
          <div className="min-w-0">
            <p className="text-[11px] font-medium uppercase tracking-wider text-faint">
              Fichier de configuration
            </p>
            <p className="mono mt-0.5 truncate text-xs text-muted">{saved.config_path}</p>
          </div>
          <CopyButton value={saved.config_path} label="Copier le chemin de configuration" />
        </div>
      )}

      {loadError && saved && (
        <InfoBanner tone="warning">
          Rechargement impossible : {loadError}. Les valeurs affichées proviennent de la dernière
          lecture réussie.
        </InfoBanner>
      )}

      <form
        className="card space-y-6 p-5 sm:p-6"
        onSubmit={(event) => {
          event.preventDefault();
          void handleSave();
        }}
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="flex items-start gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-line-strong bg-elevated text-mint">
              <SlidersHorizontal className="size-4.5" aria-hidden="true" />
            </div>
            <div>
              <h2 className="text-base font-semibold text-ink">Analyse par défaut</h2>
              <p className="mt-0.5 text-sm text-muted">
                Valeurs proposées lors de la préparation d’un scan et utilisées si aucun paramètre
                n’est fourni à l’API.
              </p>
            </div>
          </div>
          {isDirty && <Pill tone="warning">Modifications non enregistrées</Pill>}
        </div>

        <div className="grid gap-5 lg:grid-cols-3">
          <div>
            <label htmlFor="setting-profile" className="label">
              Profil par défaut
            </label>
            <select
              id="setting-profile"
              value={form.default_profile}
              onChange={(event) => {
                setForm((previous) => ({ ...previous, default_profile: event.target.value }));
                setSaveError(null);
              }}
              className="input"
            >
              <option value="quick">Rapide (quick)</option>
              <option value="standard">Standard (standard)</option>
              <option value="custom">Personnalisé (custom)</option>
            </select>
            <p className="mt-1.5 text-xs leading-relaxed text-muted">
              <span className="text-ink">Rapide</span> : 8 ports locaux courants.{' '}
              <span className="text-ink">Standard</span> : jeu étendu.{' '}
              <span className="text-ink">Personnalisé</span> : nécessite des ports explicites à
              chaque scan.
            </p>
          </div>

          <div>
            <label htmlFor="setting-timeout" className="label">
              Délai par port (ms)
            </label>
            <input
              id="setting-timeout"
              type="number"
              min={1}
              max={30000}
              step={1}
              value={form.default_timeout_ms}
              onChange={(event) => {
                setForm((previous) => ({ ...previous, default_timeout_ms: event.target.value }));
                setSaveError(null);
              }}
              className="input mono"
            />
            <p className="mt-1.5 text-xs text-muted">Entier entre 1 et 30000 ms.</p>
          </div>

          <div>
            <label htmlFor="setting-concurrency" className="label">
              Concurrence maximale
            </label>
            <input
              id="setting-concurrency"
              type="number"
              min={1}
              max={64}
              step={1}
              value={form.default_concurrency}
              onChange={(event) => {
                setForm((previous) => ({
                  ...previous,
                  default_concurrency: event.target.value,
                }));
                setSaveError(null);
              }}
              className="input mono"
            />
            <p className="mt-1.5 text-xs text-muted">Entier entre 1 et 64 sondes parallèles.</p>
          </div>
        </div>

        <div className="border-t border-line pt-5">
          <div className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-line bg-canvas/50 p-4">
            <div>
              <p className="text-sm font-medium text-ink">Mises à jour automatiques</p>
              <p className="mt-0.5 max-w-xl text-xs leading-relaxed text-muted">
                Lors du lancement du CLI, vérifier si une nouvelle version est publiée et proposer
                la mise à jour correspondante.
              </p>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={form.auto_update}
              aria-label="Activer les mises à jour automatiques"
              onClick={() => {
                setForm((previous) => ({ ...previous, auto_update: !previous.auto_update }));
                setSaveError(null);
              }}
              className={
                form.auto_update
                  ? 'relative h-6 w-11 shrink-0 rounded-full border border-mint/50 bg-mint/30 transition'
                  : 'relative h-6 w-11 shrink-0 rounded-full border border-line-strong bg-panel-strong transition'
              }
            >
              <span
                className={
                  form.auto_update
                    ? 'absolute left-[1.375rem] top-1/2 size-4.5 -translate-y-1/2 rounded-full bg-mint shadow transition-all'
                    : 'absolute left-0.5 top-1/2 size-4.5 -translate-y-1/2 rounded-full bg-muted transition-all'
                }
              />
            </button>
          </div>
        </div>

        {saveError && (
          <div
            role="alert"
            className="rounded-xl border border-danger/30 bg-danger/10 px-4 py-3 text-sm text-danger"
          >
            {saveError}
          </div>
        )}

        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-line pt-5">
          <button
            type="button"
            className="btn-sm btn-ghost"
            onClick={() => setReloadToken((value) => value + 1)}
            disabled={loading || saving}
          >
            <RefreshCw
              className={loading ? 'size-3.5 animate-spin' : 'size-3.5'}
              aria-hidden="true"
            />
            Recharger depuis le disque
          </button>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              className="btn btn-secondary"
              onClick={handleReset}
              disabled={!isDirty || saving}
            >
              <RotateCcw className="size-4" aria-hidden="true" />
              Réinitialiser
            </button>
            <button
              type="submit"
              className="btn btn-primary"
              disabled={!isDirty || saving || !saved}
            >
              {saving ? (
                <Spinner className="size-4" />
              ) : (
                <Save className="size-4" aria-hidden="true" />
              )}
              {saving ? 'Enregistrement…' : 'Enregistrer les paramètres'}
            </button>
          </div>
        </div>
      </form>

      {saved && (
        <section className="card space-y-4 p-5 sm:p-6">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div className="flex items-start gap-3">
              <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-line-strong bg-elevated text-mint">
                <Bot className="size-4.5" aria-hidden="true" />
              </div>
              <div>
                <h2 className="text-base font-semibold text-ink">Intelligence artificielle</h2>
                <p className="mt-0.5 text-sm text-muted">
                  Fournisseur, clé API côté backend et politique de contexte sont gérés dans les
                  modules IA dédiés.
                </p>
              </div>
            </div>
            <Link to="/ai-providers" className="btn-sm btn-secondary">
              <KeyRound className="size-3.5" aria-hidden="true" />
              Gérer le fournisseur
            </Link>
          </div>

          <dl className="grid gap-3 sm:grid-cols-2">
            <div className="rounded-xl border border-line bg-canvas/50 px-4 py-3">
              <dt className="text-[11px] font-medium uppercase tracking-wider text-faint">
                Assistant IA
              </dt>
              <dd className="mt-1.5">
                <Pill tone={saved.settings.ai_enabled ? 'mint' : 'muted'} dot>
                  {saved.settings.ai_enabled ? 'Activé' : 'Désactivé'}
                </Pill>
              </dd>
            </div>
            <div className="rounded-xl border border-line bg-canvas/50 px-4 py-3">
              <dt className="text-[11px] font-medium uppercase tracking-wider text-faint">
                Modèle configuré
              </dt>
              <dd className="mono mt-1.5 break-all text-xs text-ink">{saved.settings.ai_model}</dd>
            </div>
            <div className="rounded-xl border border-line bg-canvas/50 px-4 py-3 sm:col-span-2">
              <dt className="text-[11px] font-medium uppercase tracking-wider text-faint">
                Endpoint configuré
              </dt>
              <dd className="mono mt-1.5 break-all text-xs text-ink">
                {saved.settings.ai_endpoint}
              </dd>
            </div>
          </dl>

          <div className="flex items-start gap-2.5 rounded-xl border border-mint/25 bg-mint/10 px-4 py-3 text-xs leading-relaxed text-mint/90">
            <Lock className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
            <span>
              Les fournisseurs IA (NVIDIA en priorité), les clés API et les modèles découverts sont
              gérés exclusivement côté backend : aucune clé n’est exposée au navigateur ni écrite
              dans les journaux, et l’assistant ne peut lancer aucun scan ni action système. Le
              contexte de scan n’est envoyé qu’après activation explicite dans le Ro0t AI Hub.
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Link to="/ai-providers" className="btn-sm btn-secondary">
              <KeyRound className="size-3.5" aria-hidden="true" />
              Fournisseurs IA
            </Link>
            <Link to="/ai-hub" className="btn-sm btn-ghost">
              Ouvrir le Ro0t AI Hub
            </Link>
          </div>
        </section>
      )}

      {saved && (
        <section className="card space-y-4 p-5 sm:p-6">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div className="flex items-start gap-3">
              <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-line-strong bg-elevated text-mint">
                <Power className="size-4.5" aria-hidden="true" />
              </div>
              <div>
                <h2 className="text-base font-semibold text-ink">Démarrage automatique du service</h2>
                <p className="mt-0.5 text-sm text-muted">
                  Optionnel : lance le service local de la console à l’ouverture de session.
                </p>
              </div>
            </div>
            {autostart && (
              <Pill tone={!autostart.supported ? 'muted' : autostart.enabled ? 'mint' : 'info'} dot>
                {!autostart.supported ? 'Non pris en charge' : autostart.enabled ? 'Activé' : 'Désactivé'}
              </Pill>
            )}
          </div>

          {autostartError && <ErrorBanner message={`Démarrage automatique : ${autostartError}`} />}

          {autostart ? (
            <div className="space-y-3">
              <dl className="grid gap-3 sm:grid-cols-2">
                <div className="rounded-xl border border-line bg-canvas/50 px-4 py-3">
                  <dt className="text-[11px] font-medium uppercase tracking-wider text-faint">Mécanisme</dt>
                  <dd className="mt-1.5 text-xs text-ink">{autostart.mechanism}</dd>
                </div>
                <div className="rounded-xl border border-line bg-canvas/50 px-4 py-3">
                  <dt className="text-[11px] font-medium uppercase tracking-wider text-faint">Emplacement</dt>
                  <dd className="mono mt-1.5 break-all text-xs text-ink">{autostart.location}</dd>
                </div>
              </dl>
              <p className="text-xs leading-relaxed text-muted">{autostart.note}</p>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  className="btn btn-secondary"
                  onClick={() => void toggleAutostart()}
                  disabled={!autostart.supported || autostartBusy}
                >
                  {autostartBusy ? <Spinner className="size-4" /> : <Power className="size-4" aria-hidden="true" />}
                  {autostart.enabled ? 'Désactiver le démarrage automatique' : 'Activer le démarrage automatique'}
                </button>
                <span className="text-xs text-faint">
                  Le service reste utilisable via <span className="mono">ro0t dashboard</span> même sans autostart.
                </span>
              </div>
            </div>
          ) : (
            <p className="text-sm text-muted">Chargement de l’état du démarrage automatique…</p>
          )}
        </section>
      )}
    </div>
  );
}

import { useCallback, useEffect, useState, type FormEvent } from 'react';
import {
  CheckCircle2,
  Cloud,
  Eye,
  EyeOff,
  KeyRound,
  RefreshCw,
  Save,
  ShieldCheck,
  Trash2,
  TriangleAlert,
  Wifi,
} from 'lucide-react';
import {
  ErrorBanner,
  InfoBanner,
  Pill,
  Spinner,
} from '../components/ui';
import {
  deleteAiKey,
  deleteAllAiData,
  errorMessage,
  getAiModels,
  getAiStatus,
  saveAiKey,
  testAiProvider,
  updateAiProvider,
} from '../lib/api';
import { formatDateTime } from '../lib/format';
import { Link } from '../lib/router';
import type { AiStatusResponse } from '../types';

export function AiProvidersPage() {
  const [status, setStatus] = useState<AiStatusResponse | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const [endpoint, setEndpoint] = useState('');
  const [mode, setMode] = useState<'auto' | 'manual'>('auto');
  const [selectedModel, setSelectedModel] = useState('');
  const [enabled, setEnabled] = useState(false);
  const [savingProvider, setSavingProvider] = useState(false);

  const [newKey, setNewKey] = useState('');
  const [showKey, setShowKey] = useState(false);
  const [keyBusy, setKeyBusy] = useState(false);
  const [keyMessage, setKeyMessage] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);
  const [modelsRefreshing, setModelsRefreshing] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const applyStatus = (next: AiStatusResponse) => {
    setStatus(next);
    setEndpoint(next.provider.endpoint);
    setMode(next.provider.model_mode === 'manual' ? 'manual' : 'auto');
    setSelectedModel(next.provider.model_selected ?? '');
    setEnabled(next.ai_enabled);
  };

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      applyStatus(await getAiStatus());
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const handleSaveProvider = async (event: FormEvent) => {
    event.preventDefault();
    if (!status || savingProvider) return;
    setSavingProvider(true);
    setActionError(null);
    setKeyMessage(null);
    try {
      const next = await updateAiProvider({
        endpoint: endpoint.trim(),
        model_mode: mode,
        model_selected: mode === 'manual' ? selectedModel || null : null,
        ai_enabled: enabled,
      });
      applyStatus(next);
      setKeyMessage('Paramètres du fournisseur enregistrés.');
    } catch (saveError) {
      setActionError(errorMessage(saveError));
    } finally {
      setSavingProvider(false);
    }
  };

  const handleSaveKey = async (event: FormEvent) => {
    event.preventDefault();
    if (keyBusy || !newKey.trim()) {
      if (!newKey.trim()) setActionError('Saisissez une clé API NVIDIA.');
      return;
    }
    setKeyBusy(true);
    setActionError(null);
    setKeyMessage(null);
    try {
      const response = await saveAiKey(newKey.trim());
      setNewKey('');
      setShowKey(false);
      setKeyMessage(response.message);
      applyStatus(await getAiStatus());
    } catch (saveError) {
      setActionError(errorMessage(saveError));
    } finally {
      setKeyBusy(false);
    }
  };

  const handleDeleteKey = async () => {
    if (keyBusy) return;
    if (!window.confirm('Supprimer la clé API stockée côté backend ? Les conversations locales sont conservées.')) return;
    setKeyBusy(true);
    setActionError(null);
    setKeyMessage(null);
    try {
      const response = await deleteAiKey();
      setKeyMessage(response.message);
      applyStatus(await getAiStatus());
    } catch (deleteError) {
      setActionError(errorMessage(deleteError));
    } finally {
      setKeyBusy(false);
    }
  };

  const handleTest = async () => {
    if (testing) return;
    setTesting(true);
    setActionError(null);
    setKeyMessage(null);
    try {
      const response = await testAiProvider(newKey.trim() || undefined);
      applyStatus(response);
      setNewKey('');
      setShowKey(false);
      setKeyMessage(
        response.provider.last_test_message ??
          'Connexion réussie ; les modèles ont été découverts dynamiquement.',
      );
    } catch (testError) {
      setActionError(errorMessage(testError));
      try {
        applyStatus(await getAiStatus());
      } catch {
        // Le statut courant reste affiché.
      }
    } finally {
      setTesting(false);
    }
  };

  const handleRefreshModels = async () => {
    if (modelsRefreshing) return;
    setModelsRefreshing(true);
    setActionError(null);
    try {
      await getAiModels();
      applyStatus(await getAiStatus());
    } catch (refreshError) {
      setActionError(errorMessage(refreshError));
    } finally {
      setModelsRefreshing(false);
    }
  };

  const handleDeleteAllData = async () => {
    if (!window.confirm('Supprimer toutes les conversations et messages IA locaux ? La clé API est conservée.')) return;
    setActionError(null);
    try {
      const response = await deleteAllAiData();
      setKeyMessage(
        `${response.deleted_conversations} conversation(s) et ${response.deleted_messages} message(s) supprimé(s). Clé conservée : ${response.key_preserved ? 'oui' : 'non'}.`,
      );
      applyStatus(await getAiStatus());
    } catch (deleteError) {
      setActionError(errorMessage(deleteError));
    }
  };

  if (loading && !status) {
    return (
      <div className="card flex items-center justify-center gap-2 p-10 text-sm text-muted">
        <Spinner /> Chargement du fournisseur IA…
      </div>
    );
  }

  if (error && !status) {
    return <ErrorBanner message={error} onRetry={() => void load()} />;
  }

  if (!status) {
    return null;
  }

  const provider = status.provider;
  const modelProfile = selectedModel || provider.model_selected || '';
  const manualMissing = mode === 'manual' && !modelProfile;

  return (
    <div className="space-y-5">
      <InfoBanner tone="info">
        <span className="font-medium">NVIDIA Nemotron 3.5 Bolt via API compatible OpenAI.</span> La clé
        API est conservée uniquement dans le coffre chiffré du backend : elle n’est jamais renvoyée
        au navigateur, affichée en clair ni journalisée. Les identifiants de modèles sont découverts
        dynamiquement via <code className="mono">/v1/models</code> ; aucun modèle n’est codé en dur.
      </InfoBanner>

      {actionError && <ErrorBanner message={actionError} />}
      {keyMessage && (
        <div role="status" className="flex items-start gap-2.5 rounded-xl border border-mint/30 bg-mint/10 px-4 py-3 text-sm text-mint">
          <CheckCircle2 className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          <span>{keyMessage}</span>
        </div>
      )}

      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <div className="card p-4">
          <p className="text-[10px] uppercase tracking-wider text-faint">État du fournisseur</p>
          <div className="mt-1.5 flex flex-wrap items-center gap-2">
            <Pill tone={status.chat_ready ? 'mint' : 'warning'} dot pulse={status.chat_ready}>
              {status.chat_ready ? 'Prêt pour le chat' : 'Configuration requise'}
            </Pill>
            {!status.ai_enabled && <Pill tone="muted">IA désactivée</Pill>}
          </div>
        </div>
        <div className="card p-4">
          <p className="text-[10px] uppercase tracking-wider text-faint">Clé backend</p>
          <p className="mono mt-1.5 flex items-center gap-2 text-sm text-ink">
            <KeyRound className="size-4 text-mint" aria-hidden="true" />
            {provider.key_configured ? provider.key_hint ?? 'configurée' : 'non configurée'}
          </p>
        </div>
        <div className="card p-4">
          <p className="text-[10px] uppercase tracking-wider text-faint">Dernier test</p>
          <p className="mt-1.5 flex items-center gap-2 text-sm text-ink">
            {provider.last_test_status === 'ok' ? (
              <CheckCircle2 className="size-4 text-mint" aria-hidden="true" />
            ) : provider.last_test_status === 'failed' ? (
              <TriangleAlert className="size-4 text-danger" aria-hidden="true" />
            ) : (
              <Wifi className="size-4 text-faint" aria-hidden="true" />
            )}
            {provider.last_test_status === 'ok'
              ? `OK · ${formatDateTime(provider.last_test_at_unix_ms)}`
              : provider.last_test_status === 'failed'
                ? `Échec · ${formatDateTime(provider.last_test_at_unix_ms)}`
                : 'Non testé'}
          </p>
        </div>
        <div className="card p-4">
          <p className="text-[10px] uppercase tracking-wider text-faint">Mode de modèle</p>
          <p className="mono mt-1.5 text-sm text-ink">
            {provider.model_mode === 'manual' ? 'manuel' : 'automatique'}
          </p>
        </div>
      </div>

      {provider.last_test_message && (
        <InfoBanner tone={provider.last_test_status === 'failed' ? 'warning' : 'mint'}>
          {provider.last_test_message}
        </InfoBanner>
      )}

      <div className="grid gap-5 xl:grid-cols-2">
        <form className="card space-y-4 p-5" onSubmit={(event) => void handleSaveProvider(event)}>
          <h2 className="text-base font-semibold text-ink">Configuration du fournisseur</h2>

          <div>
            <label htmlFor="ai-endpoint" className="label">Endpoint compatible OpenAI</label>
            <input
              id="ai-endpoint"
              className="input mono"
              value={endpoint}
              onChange={(event) => setEndpoint(event.target.value)}
              placeholder="https://integrate.api.nvidia.com/v1"
              spellCheck={false}
              autoComplete="off"
            />
            <p className="mt-1.5 text-xs text-muted">
              HTTPS requis (ou HTTP loopback pour un NIM auto-hébergé). Changer l’endpoint efface les
              modèles découverts et impose un nouveau test.
            </p>
          </div>

          <label className="flex items-start gap-2.5 rounded-xl border border-line bg-canvas/40 p-3 text-sm text-ink">
            <input
              type="checkbox"
              checked={enabled}
              onChange={(event) => setEnabled(event.target.checked)}
              className="mt-0.5 size-4 accent-[var(--color-mint)]"
            />
            <span>
              Activer l’envoi de messages vers NVIDIA (cloud).
              <span className="mt-0.5 block text-xs text-muted">
                Désactivé, le Ro0t AI Hub reste consultable hors ligne ; aucun message n’est envoyé.
              </span>
            </span>
          </label>

          <div>
            <span className="label">Sélection du modèle</span>
            <div className="grid gap-2 sm:grid-cols-2">
              <button
                type="button"
                aria-pressed={mode === 'auto'}
                onClick={() => setMode('auto')}
                className={
                  mode === 'auto'
                    ? 'rounded-xl border border-mint/40 bg-mint/10 p-3 text-left'
                    : 'rounded-xl border border-line bg-canvas/50 p-3 text-left hover:border-line-strong'
                }
              >
                <span className="flex items-center gap-2 text-sm font-medium text-ink">
                  Automatique
                  {mode === 'auto' && <CheckCircle2 className="size-3.5 text-mint" aria-hidden="true" />}
                </span>
                <span className="mt-1 block text-[11px] leading-relaxed text-muted">
                  Sélectionne le meilleur modèle Nemotron disponible parmi ceux découverts.
                </span>
              </button>
              <button
                type="button"
                aria-pressed={mode === 'manual'}
                onClick={() => setMode('manual')}
                className={
                  mode === 'manual'
                    ? 'rounded-xl border border-mint/40 bg-mint/10 p-3 text-left'
                    : 'rounded-xl border border-line bg-canvas/50 p-3 text-left hover:border-line-strong'
                }
              >
                <span className="flex items-center gap-2 text-sm font-medium text-ink">
                  Manuel
                  {mode === 'manual' && <CheckCircle2 className="size-3.5 text-mint" aria-hidden="true" />}
                </span>
                <span className="mt-1 block text-[11px] leading-relaxed text-muted">
                  Choisissez un modèle dans le catalogue réellement découvert.
                </span>
              </button>
            </div>
          </div>

          {mode === 'manual' && (
            <div>
              <label htmlFor="ai-model" className="label">Modèle découvert</label>
              {provider.models.length === 0 ? (
                <p className="rounded-xl border border-warning/30 bg-warning/10 px-3.5 py-3 text-xs text-warning">
                  Aucun modèle découvert. Enregistrez la clé puis testez la connexion ou actualisez le catalogue.
                </p>
              ) : (
                <select
                  id="ai-model"
                  className="input mono"
                  value={modelProfile}
                  onChange={(event) => setSelectedModel(event.target.value)}
                >
                  <option value="">— Sélectionner —</option>
                  {provider.models.map((model) => (
                    <option key={model} value={model}>{model}</option>
                  ))}
                </select>
              )}
              {selectedModel && !provider.models.includes(selectedModel) && (
                <p className="mt-1.5 text-xs text-warning">
                  Le modèle sélectionné ne figure plus dans le catalogue découvert ; choisissez-en un autre.
                </p>
              )}
            </div>
          )}

          {mode === 'auto' && (
            <div className="rounded-xl border border-line bg-canvas/40 p-3.5 text-xs leading-relaxed text-muted">
              <p className="font-medium text-ink">
                Modèle résolu :{' '}
                <span className="mono text-mint">{provider.model_resolved ?? 'aucun pour le moment'}</span>
              </p>
              {provider.model_reason && <p className="mt-1">{provider.model_reason}</p>}
              {status.auto_candidate && (
                <p className="mt-1">
                  Candidat automatique actuel : <span className="mono">{status.auto_candidate}</span>
                  {status.auto_candidate_reason ? ` (${status.auto_candidate_reason})` : ''}
                </p>
              )}
              {provider.models.length === 0 && (
                <p className="mt-1 text-warning">
                  Aucun catalogue : testez la connexion pour découvrir les modèles disponibles.
                </p>
              )}
            </div>
          )}

          {manualMissing && (
            <InfoBanner tone="warning">
              Sélectionnez un modèle découvert pour que le mode manuel soit exploitable.
            </InfoBanner>
          )}

          <div className="flex flex-wrap gap-2">
            <button type="submit" className="btn btn-primary" disabled={savingProvider}>
              {savingProvider ? <Spinner className="size-4" /> : <Save className="size-4" aria-hidden="true" />}
              Enregistrer la configuration
            </button>
            <Link to="/ai-hub" className="btn btn-secondary">Ouvrir le Ro0t AI Hub</Link>
          </div>
        </form>

        <div className="space-y-5">
          <form className="card space-y-4 p-5" onSubmit={(event) => void handleSaveKey(event)}>
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="text-base font-semibold text-ink">Clé API NVIDIA (backend uniquement)</h2>
                <p className="mt-0.5 text-sm text-muted">
                  La clé saisie est transmise une seule fois au backend puis effacée du formulaire.
                  Seul un indice masqué est renvoyé.
                </p>
              </div>
              <Pill tone={provider.key_configured ? 'mint' : 'warning'}>
                {provider.key_configured ? 'clé présente' : 'aucune clé'}
              </Pill>
            </div>

            <div className="rounded-xl border border-line bg-canvas/40 p-3 text-xs text-muted">
              <span className="text-faint">Indice stocké : </span>
              <span className="mono text-ink">{provider.key_hint ?? '—'}</span>
            </div>

            <div>
              <label htmlFor="ai-new-key" className="label">Nouvelle clé API</label>
              <div className="flex gap-2">
                <input
                  id="ai-new-key"
                  type={showKey ? 'text' : 'password'}
                  className="input mono"
                  value={newKey}
                  onChange={(event) => setNewKey(event.target.value)}
                  placeholder="nvapi-…"
                  autoComplete="new-password"
                  spellCheck={false}
                />
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => setShowKey((value) => !value)}
                  title={showKey ? 'Masquer la saisie' : 'Afficher la saisie'}
                  aria-label={showKey ? 'Masquer la saisie' : 'Afficher la saisie'}
                >
                  {showKey ? <EyeOff className="size-4" /> : <Eye className="size-4" />}
                </button>
              </div>
              <p className="mt-1.5 text-xs text-muted">
                8 à 512 caractères, sans espace ni caractère de contrôle. Jamais journalisée.
              </p>
            </div>

            <div className="flex flex-wrap gap-2">
              <button type="submit" className="btn btn-primary" disabled={keyBusy || !newKey.trim()}>
                {keyBusy ? <Spinner className="size-4" /> : <KeyRound className="size-4" aria-hidden="true" />}
                Enregistrer la clé
              </button>
              <button type="button" className="btn btn-secondary" onClick={() => void handleTest()} disabled={testing || keyBusy}>
                {testing ? <Spinner className="size-4" /> : <Wifi className="size-4" aria-hidden="true" />}
                {newKey.trim() ? 'Tester avec cette clé' : 'Tester la connexion'}
              </button>
              <button
                type="button"
                className="btn btn-danger"
                onClick={() => void handleDeleteKey()}
                disabled={keyBusy || !provider.key_configured}
              >
                <Trash2 className="size-4" aria-hidden="true" />
                Supprimer la clé
              </button>
            </div>
            <p className="text-[11px] leading-relaxed text-faint">
              Le test interroge <code className="mono">/v1/models</code> via le backend et n’enregistre
              une nouvelle clé qu’en cas de succès. Les messages d’erreur sont expurgés de tout secret.
            </p>
          </form>

          <section className="card space-y-3 p-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="text-base font-semibold text-ink">Catalogue découvert</h2>
                <p className="mt-0.5 text-xs text-muted">
                  {provider.models_fetched_at_unix_ms
                    ? `Dernière découverte : ${formatDateTime(provider.models_fetched_at_unix_ms)}`
                    : 'Aucune découverte effectuée.'}
                </p>
              </div>
              <button type="button" className="btn-sm btn-secondary" onClick={() => void handleRefreshModels()} disabled={modelsRefreshing}>
                {modelsRefreshing ? <Spinner className="size-3.5" /> : <RefreshCw className="size-3.5" aria-hidden="true" />}
                Actualiser
              </button>
            </div>
            {provider.models.length === 0 ? (
              <p className="rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-4 text-center text-sm text-muted">
                Aucun modèle dans le catalogue. Testez la connexion pour interroger le fournisseur.
              </p>
            ) : (
              <div className="flex max-h-40 flex-wrap gap-1.5 overflow-auto">
                {provider.models.map((model) => (
                  <span
                    key={model}
                    className={
                      model === provider.model_resolved
                        ? 'mono rounded-lg border border-mint/35 bg-mint/10 px-2 py-1 text-[11px] text-mint'
                        : 'mono rounded-lg border border-line bg-canvas/60 px-2 py-1 text-[11px] text-muted'
                    }
                  >
                    {model}
                  </span>
                ))}
              </div>
            )}
          </section>
        </div>
      </div>

      <div className="grid gap-5 xl:grid-cols-2">
        <section className="card space-y-3 p-5">
          <h2 className="text-base font-semibold text-ink">Transparence et données</h2>
          <dl className="space-y-2.5 text-xs leading-relaxed">
            <div>
              <dt className="font-medium text-ink">Fournisseur cloud</dt>
              <dd className="text-muted">{status.cloud_disclosure}</dd>
            </div>
            <div>
              <dt className="font-medium text-ink">Stockage de la clé</dt>
              <dd className="text-muted">{status.key_storage}</dd>
            </div>
            <div>
              <dt className="font-medium text-ink">Contexte de scan</dt>
              <dd className="text-muted">{status.context_policy}</dd>
            </div>
            <div>
              <dt className="font-medium text-ink">Mode hors ligne</dt>
              <dd className="text-muted">
                {status.offline_available
                  ? 'Consultation locale des conversations et de l’historique disponible sans fournisseur.'
                  : 'Indisponible.'}
              </dd>
            </div>
          </dl>
          <p className="flex items-start gap-2 text-[11px] leading-relaxed text-faint">
            <Cloud className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
            Les messages envoyés au fournisseur cloud quittent votre machine uniquement lorsque vous
            cliquez sur « Envoyer » avec l’IA activée. Le contexte de scan n’est joint que si vous
            l’activez explicitement dans le AI Hub.
          </p>
        </section>

        <section className="card space-y-3 p-5">
          <h2 className="text-base font-semibold text-ink">Données IA locales</h2>
          <div className="grid grid-cols-2 gap-3">
            <div className="rounded-xl border border-line bg-canvas/40 p-3">
              <p className="text-[10px] uppercase tracking-wider text-faint">Conversations</p>
              <p className="mt-1 text-2xl font-semibold text-ink">{status.active_conversations}</p>
            </div>
            <div className="rounded-xl border border-line bg-canvas/40 p-3">
              <p className="text-[10px] uppercase tracking-wider text-faint">Messages</p>
              <p className="mt-1 text-2xl font-semibold text-ink">{status.stored_messages}</p>
            </div>
          </div>
          <button type="button" className="btn btn-danger" onClick={() => void handleDeleteAllData()}>
            <Trash2 className="size-4" aria-hidden="true" />
            Supprimer toutes les conversations IA locales
          </button>
          <p className="flex items-start gap-2 text-[11px] leading-relaxed text-faint">
            <ShieldCheck className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
            Cette action supprime conversations et messages, mais conserve la clé API backend.
          </p>
        </section>
      </div>
    </div>
  );
}

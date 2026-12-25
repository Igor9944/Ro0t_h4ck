import { useCallback, useEffect, useState, type FormEvent } from 'react';
import {
  FileCode2,
  Play,
  Plus,
  RefreshCw,
  Save,
  ShieldAlert,
  Trash2,
} from 'lucide-react';
import {
  EmptyState,
  ErrorBanner,
  InfoBanner,
  Modal,
  Pill,
  Spinner,
} from '../components/ui';
import {
  createNseScript,
  deleteNseScript,
  errorMessage,
  getNseScript,
  listNseScripts,
  runNseScript,
  updateNseScript,
} from '../lib/api';
import { formatDuration } from '../lib/format';
import type { NseListResponse, NseScriptDetail, RunNseResponse } from '../types';

const SCRIPT_TEMPLATE = `description = "Mon script personnalisé"
categories = { "safe", "info" }
author = "local"

portrule = function(host, port)
  return port.protocol == "tcp" and port.number > 0
end

action = function(host, port)
  return "cible=" .. tostring(host.ip) .. " port=" .. tostring(port.number)
end
`;

export function NsePage() {
  const [catalog, setCatalog] = useState<NseListResponse | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const [detail, setDetail] = useState<NseScriptDetail | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);

  const [editorOpen, setEditorOpen] = useState(false);
  const [editorMode, setEditorMode] = useState<'create' | 'edit'>('create');
  const [scriptId, setScriptId] = useState('');
  const [source, setSource] = useState(SCRIPT_TEMPLATE);
  const [saving, setSaving] = useState(false);
  const [editorError, setEditorError] = useState<string | null>(null);

  const [runScriptId, setRunScriptId] = useState('');
  const [runTarget, setRunTarget] = useState('127.0.0.1');
  const [runPort, setRunPort] = useState('80');
  const [runService, setRunService] = useState('');
  const [runProduct, setRunProduct] = useState('');
  const [runVersion, setRunVersion] = useState('');
  const [runBanner, setRunBanner] = useState('');
  const [runArgs, setRunArgs] = useState('');
  const [runTimeout, setRunTimeout] = useState('3000');
  const [running, setRunning] = useState(false);
  const [runError, setRunError] = useState<string | null>(null);
  const [runResult, setRunResult] = useState<RunNseResponse | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const response = await listNseScripts();
      setCatalog(response);
      setRunScriptId((current) => {
        if (current && response.scripts.some((script) => script.id === current)) return current;
        return response.scripts[0]?.id ?? '';
      });
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const openScript = async (id: string) => {
    setDetailLoading(true);
    setError(null);
    try {
      setDetail(await getNseScript(id));
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setDetailLoading(false);
    }
  };

  const openCreate = () => {
    setEditorMode('create');
    setScriptId('');
    setSource(SCRIPT_TEMPLATE);
    setEditorError(null);
    setEditorOpen(true);
  };

  const openEdit = async (id: string) => {
    setEditorError(null);
    try {
      const loaded = await getNseScript(id);
      if (loaded.info.builtin) {
        setError('Les scripts intégrés sont en lecture seule et ne peuvent pas être modifiés.');
        return;
      }
      setEditorMode('edit');
      setScriptId(loaded.info.id);
      setSource(loaded.source);
      setEditorOpen(true);
    } catch (loadError) {
      setEditorError(errorMessage(loadError));
      setEditorOpen(true);
      setEditorMode('edit');
      setScriptId(id);
    }
  };

  const handleSave = async (event: FormEvent) => {
    event.preventDefault();
    if (saving) return;
    if (editorMode === 'create' && !scriptId.trim()) {
      setEditorError('Indiquez un identifiant de script.');
      return;
    }
    setSaving(true);
    setEditorError(null);
    try {
      if (editorMode === 'create') {
        await createNseScript(scriptId.trim(), source);
      } else {
        await updateNseScript(scriptId, source);
      }
      setEditorOpen(false);
      await load();
      await openScript(scriptId.trim());
    } catch (saveError) {
      setEditorError(errorMessage(saveError));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (id: string, builtin: boolean) => {
    if (builtin) {
      setError('Un script intégré ne peut pas être supprimé.');
      return;
    }
    if (!window.confirm(`Supprimer le script personnalisé « ${id} » ?`)) return;
    try {
      await deleteNseScript(id);
      if (detail?.info.id === id) setDetail(null);
      await load();
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    }
  };

  const handleRun = async (event: FormEvent) => {
    event.preventDefault();
    if (running) return;
    const port = Number(runPort);
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      setRunError('Le port doit être compris entre 1 et 65535.');
      return;
    }
    if (!runScriptId) {
      setRunError('Sélectionnez un script.');
      return;
    }
    const timeout = Number(runTimeout);
    setRunning(true);
    setRunError(null);
    setRunResult(null);
    try {
      const result = await runNseScript({
        script_id: runScriptId,
        target: runTarget.trim() || '127.0.0.1',
        port,
        service: runService.trim() || undefined,
        product: runProduct.trim() || undefined,
        version: runVersion.trim() || undefined,
        banner: runBanner.trim() || undefined,
        script_args: runArgs.trim() || undefined,
        timeout_ms: Number.isFinite(timeout) ? timeout : undefined,
      });
      setRunResult(result);
    } catch (runFailure) {
      setRunError(errorMessage(runFailure));
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="space-y-5">
      <InfoBanner tone="warning">
        <span className="font-medium">Sous-ensemble NSE contrôlé, pas une compatibilité Nmap complète.</span>{' '}
        Les scripts sont exécutés dans un bac à sable Lua 5.4 avec des limites strictes ; l’exécution
        unitaire est réservée aux cibles loopback. Les scripts intégrés sont en lecture seule ; les
        scripts personnalisés sont stockés localement.
      </InfoBanner>

      {error && <ErrorBanner message={error} onRetry={() => void load()} />}

      {catalog && (
        <div className="grid gap-3 sm:grid-cols-3">
          <div className="card p-4">
            <p className="text-[10px] uppercase tracking-wider text-faint">Scripts disponibles</p>
            <p className="mt-1 text-2xl font-semibold text-ink">{catalog.scripts.length}</p>
          </div>
          <div className="card p-4">
            <p className="text-[10px] uppercase tracking-wider text-faint">Taille maximale</p>
            <p className="mt-1 text-2xl font-semibold text-ink">{Math.round(catalog.limits.max_script_bytes / 1024)} Ko</p>
          </div>
          <div className="card p-4">
            <p className="text-[10px] uppercase tracking-wider text-faint">Sortie bornée</p>
            <p className="mt-1 text-2xl font-semibold text-ink">{catalog.limits.max_output_chars} car.</p>
          </div>
        </div>
      )}

      <div className="grid gap-5 xl:grid-cols-[0.95fr_1.05fr]">
        <section className="card p-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 className="text-base font-semibold text-ink">Catalogue de scripts</h2>
              <p className="mt-0.5 text-sm text-muted">Intégrés (lecture seule) et personnalisés locaux.</p>
            </div>
            <div className="flex gap-2">
              <button type="button" className="btn-sm btn-secondary" onClick={() => void load()}>
                <RefreshCw className="size-3.5" aria-hidden="true" />
                Actualiser
              </button>
              <button type="button" className="btn-sm btn-primary" onClick={openCreate}>
                <Plus className="size-3.5" aria-hidden="true" />
                Nouveau script
              </button>
            </div>
          </div>

          {loading && !catalog ? (
            <div className="mt-4 flex items-center gap-2 text-sm text-muted"><Spinner /> Chargement du catalogue…</div>
          ) : catalog && catalog.scripts.length === 0 ? (
            <div className="mt-4">
              <EmptyState
                icon={<FileCode2 className="size-5" aria-hidden="true" />}
                title="Aucun script"
                description="Créez un script personnalisé pour commencer."
              />
            </div>
          ) : (
            <ul className="mt-4 space-y-2">
              {catalog?.scripts.map((script) => (
                <li
                  key={script.id}
                  className="flex flex-wrap items-start justify-between gap-2 rounded-xl border border-line bg-canvas/40 p-3"
                >
                  <button type="button" className="min-w-0 flex-1 text-left" onClick={() => void openScript(script.id)}>
                    <span className="flex flex-wrap items-center gap-2">
                      <span className="mono text-sm font-medium text-ink">{script.id}</span>
                      <Pill tone={script.builtin ? 'info' : 'mint'}>{script.builtin ? 'intégré' : 'personnalisé'}</Pill>
                    </span>
                    <span className="mt-1 block text-xs leading-relaxed text-muted">{script.description || 'Sans description'}</span>
                    <span className="mt-1 block text-[11px] text-faint">
                      {script.categories.join(', ') || 'sans catégorie'} · {script.size_bytes} o
                    </span>
                  </button>
                  <div className="flex shrink-0 gap-1">
                    {!script.builtin && (
                      <>
                        <button
                          type="button"
                          className="btn-sm btn-ghost"
                          onClick={() => void openEdit(script.id)}
                        >
                          Modifier
                        </button>
                        <button
                          type="button"
                          className="icon-btn size-8"
                          title="Supprimer"
                          aria-label={`Supprimer ${script.id}`}
                          onClick={() => void handleDelete(script.id, script.builtin)}
                        >
                          <Trash2 className="size-3.5" />
                        </button>
                      </>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          )}

          {catalog && (
            <p className="mt-4 break-all text-[11px] leading-relaxed text-faint">
              Dossier : <span className="mono">{catalog.scripts_dir}</span>
              <br />
              {catalog.limits.compatibility}
            </p>
          )}
        </section>

        <div className="space-y-5">
          <section className="card p-5">
            <h2 className="text-base font-semibold text-ink">Source du script</h2>
            {detailLoading && (
              <div className="mt-3 flex items-center gap-2 text-sm text-muted"><Spinner /> Chargement…</div>
            )}
            {!detailLoading && !detail && (
              <p className="mt-3 rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-5 text-center text-sm text-muted">
                Sélectionnez un script dans le catalogue pour afficher son code source.
              </p>
            )}
            {detail && (
              <div className="mt-3 space-y-3">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="mono text-sm font-semibold text-mint">{detail.info.id}</span>
                  <Pill tone={detail.info.builtin ? 'info' : 'mint'}>{detail.info.builtin ? 'intégré — lecture seule' : 'personnalisé'}</Pill>
                  {detail.info.author && <span className="text-[11px] text-faint">auteur : {detail.info.author}</span>}
                </div>
                <pre className="code-block mono max-h-80 overflow-auto whitespace-pre-wrap break-words text-[11px] leading-relaxed">
                  {detail.source}
                </pre>
                {!detail.info.builtin && (
                  <div className="flex flex-wrap gap-2">
                    <button type="button" className="btn-sm btn-secondary" onClick={() => void openEdit(detail.info.id)}>
                      Modifier
                    </button>
                    <button
                      type="button"
                      className="btn-sm btn-danger"
                      onClick={() => void handleDelete(detail.info.id, detail.info.builtin)}
                    >
                      <Trash2 className="size-3.5" aria-hidden="true" />
                      Supprimer
                    </button>
                  </div>
                )}
              </div>
            )}
          </section>

          <form className="card space-y-4 p-5" onSubmit={(event) => void handleRun(event)}>
            <div className="flex items-start gap-3">
              <div className="flex size-9 shrink-0 items-center justify-center rounded-xl border border-line-strong bg-elevated text-mint">
                <Play className="size-4" aria-hidden="true" />
              </div>
              <div>
                <h2 className="text-base font-semibold text-ink">Exécution unitaire (loopback)</h2>
                <p className="mt-0.5 text-sm text-muted">
                  Simule le contexte d’un port observé et exécute le script dans le bac à sable.
                </p>
              </div>
            </div>

            <div className="grid gap-4 sm:grid-cols-2">
              <div>
                <label htmlFor="nse-run-script" className="label">Script</label>
                <select id="nse-run-script" className="input mono" value={runScriptId} onChange={(event) => setRunScriptId(event.target.value)}>
                  {catalog?.scripts.map((script) => (
                    <option key={script.id} value={script.id}>{script.id}</option>
                  ))}
                </select>
              </div>
              <div>
                <label htmlFor="nse-run-target" className="label">Cible (loopback)</label>
                <input id="nse-run-target" className="input mono" value={runTarget} onChange={(event) => setRunTarget(event.target.value)} placeholder="127.0.0.1" />
              </div>
              <div>
                <label htmlFor="nse-run-port" className="label">Port</label>
                <input id="nse-run-port" type="number" min={1} max={65535} className="input mono" value={runPort} onChange={(event) => setRunPort(event.target.value)} />
              </div>
              <div>
                <label htmlFor="nse-run-timeout" className="label">Délai max (ms)</label>
                <input id="nse-run-timeout" type="number" min={50} max={10000} className="input mono" value={runTimeout} onChange={(event) => setRunTimeout(event.target.value)} />
              </div>
              <div>
                <label htmlFor="nse-run-service" className="label">Service (optionnel)</label>
                <input id="nse-run-service" className="input mono" value={runService} onChange={(event) => setRunService(event.target.value)} placeholder="http" />
              </div>
              <div>
                <label htmlFor="nse-run-product" className="label">Produit (optionnel)</label>
                <input id="nse-run-product" className="input mono" value={runProduct} onChange={(event) => setRunProduct(event.target.value)} />
              </div>
              <div>
                <label htmlFor="nse-run-version" className="label">Version (optionnel)</label>
                <input id="nse-run-version" className="input mono" value={runVersion} onChange={(event) => setRunVersion(event.target.value)} />
              </div>
              <div>
                <label htmlFor="nse-run-args" className="label">Arguments (optionnel)</label>
                <input id="nse-run-args" className="input mono" value={runArgs} onChange={(event) => setRunArgs(event.target.value)} />
              </div>
            </div>
            <div>
              <label htmlFor="nse-run-banner" className="label">Bannière simulée (optionnel)</label>
              <input id="nse-run-banner" className="input mono" value={runBanner} onChange={(event) => setRunBanner(event.target.value)} placeholder="HTTP/1.1 200 OK…" />
            </div>

            {runError && (
              <div role="alert" className="flex items-start gap-2.5 rounded-xl border border-danger/30 bg-danger/10 px-4 py-3 text-sm text-danger">
                <ShieldAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                <span>{runError}</span>
              </div>
            )}

            <button type="submit" className="btn btn-primary w-full" disabled={running || !runScriptId}>
              {running ? <Spinner className="size-4" /> : <Play className="size-4" aria-hidden="true" />}
              {running ? 'Exécution sandbox…' : 'Exécuter le script'}
            </button>

            {runResult && (
              <div className="rounded-xl border border-mint/25 bg-mint/[0.06] p-3.5">
                <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                  <span className="font-medium text-mint">
                    {runResult.script_id} sur {runResult.ip}:{runResult.port}
                  </span>
                  <span className="text-faint">
                    {formatDuration(runResult.elapsed_ms)} · sortie bornée {runResult.bounded ? 'oui' : 'non'}
                  </span>
                </div>
                <pre className="mono mt-2 max-h-56 overflow-auto whitespace-pre-wrap break-words rounded-lg border border-line bg-canvas/60 p-3 text-[11px] leading-relaxed text-ink">
                  {runResult.output || '(sortie vide)'}
                </pre>
                <p className="mt-2 text-[11px] text-faint">{runResult.notice}</p>
              </div>
            )}
          </form>
        </div>
      </div>

      <Modal
        open={editorOpen}
        onClose={() => !saving && setEditorOpen(false)}
        title={editorMode === 'create' ? 'Nouveau script NSE personnalisé' : `Modifier ${scriptId}`}
        description="Sous-ensemble Lua 5.4 sandboxé : portrule, action, host/port et http.get limité à la cible."
        maxWidth="max-w-3xl"
        footer={
          <>
            <button type="button" className="btn btn-secondary" onClick={() => setEditorOpen(false)} disabled={saving}>
              Annuler
            </button>
            <button type="submit" form="nse-editor-form" className="btn btn-primary" disabled={saving}>
              {saving ? <Spinner className="size-4" /> : <Save className="size-4" aria-hidden="true" />}
              Enregistrer
            </button>
          </>
        }
      >
        <form id="nse-editor-form" className="space-y-4" onSubmit={(event) => void handleSave(event)}>
          <div>
            <label htmlFor="nse-editor-id" className="label">Identifiant du script</label>
            <input
              id="nse-editor-id"
              className="input mono"
              value={scriptId}
              onChange={(event) => setScriptId(event.target.value)}
              disabled={editorMode === 'edit'}
              placeholder="mon-script-local"
              spellCheck={false}
            />
            <p className="mt-1.5 text-xs text-muted">
              Lettres minuscules, chiffres, tirets et underscores. Les scripts intégrés restent en lecture seule.
            </p>
          </div>
          <div>
            <label htmlFor="nse-editor-source" className="label">Code source Lua</label>
            <textarea
              id="nse-editor-source"
              className="input mono min-h-[320px] text-xs leading-relaxed"
              value={source}
              onChange={(event) => setSource(event.target.value)}
              spellCheck={false}
            />
          </div>
          {editorError && (
            <div role="alert" className="rounded-xl border border-danger/30 bg-danger/10 px-3.5 py-3 text-sm text-danger">
              {editorError}
            </div>
          )}
        </form>
      </Modal>
    </div>
  );
}

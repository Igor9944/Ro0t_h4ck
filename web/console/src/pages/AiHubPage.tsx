import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from 'react';
import {
  Bot,
  Check,
  Cloud,
  Edit3,
  MessageSquarePlus,
  Send,
  ShieldAlert,
  Trash2,
  WifiOff,
  X,
} from 'lucide-react';
import {
  ErrorBanner,
  InfoBanner,
  Modal,
  Pill,
  Spinner,
} from '../components/ui';
import { useConsole } from '../context/ConsoleContext';
import {
  createConversation,
  deleteConversation,
  errorMessage,
  getAiStatus,
  getConversation,
  listConversations,
  listScanResults,
  renameConversation,
  sendMessage,
} from '../lib/api';
import {
  formatDateTime,
  formatDuration,
  kindLabel,
  shortId,
} from '../lib/format';
import { Link } from '../lib/router';
import type {
  AiStatusResponse,
  ConversationDetail,
  ConversationRecord,
  MessageRecord,
  ScanResultRow,
} from '../types';

export function AiHubPage() {
  const { notify } = useConsole();
  const [status, setStatus] = useState<AiStatusResponse | null>(null);
  const [conversations, setConversations] = useState<ConversationRecord[]>([]);
  const [scans, setScans] = useState<ScanResultRow[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [detail, setDetail] = useState<ConversationDetail | null>(null);
  const [loadingList, setLoadingList] = useState(true);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [sendError, setSendError] = useState<string | null>(null);

  const [content, setContent] = useState('');
  const [sending, setSending] = useState(false);
  const [includeContext, setIncludeContext] = useState(false);
  const [selectedScans, setSelectedScans] = useState<string[]>([]);

  const [renameOpen, setRenameOpen] = useState(false);
  const [renameId, setRenameId] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState('');
  const [renaming, setRenaming] = useState(false);

  const messagesEndRef = useRef<HTMLDivElement | null>(null);

  const loadConversation = useCallback(async (id: string) => {
    setLoadingDetail(true);
    setSendError(null);
    try {
      const response = await getConversation(id);
      setDetail(response);
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoadingDetail(false);
    }
  }, []);

  const loadAll = useCallback(async () => {
    setLoadingList(true);
    setError(null);
    try {
      const [aiStatus, conversationList, scanRows] = await Promise.all([
        getAiStatus(),
        listConversations(),
        listScanResults({ limit: 12 }).catch(() => [] as ScanResultRow[]),
      ]);
      setStatus(aiStatus);
      setConversations(conversationList);
      setScans(scanRows);
      setSelectedId((current) => {
        if (current && conversationList.some((item) => item.id === current)) {
          return current;
        }
        return conversationList[0]?.id ?? null;
      });
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoadingList(false);
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  useEffect(() => {
    if (selectedId) {
      void loadConversation(selectedId);
    } else {
      setDetail(null);
    }
  }, [selectedId, loadConversation]);

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth', block: 'end' });
  }, [detail?.messages.length, sending]);

  const chatReady = Boolean(status?.chat_ready);
  const aiEnabled = Boolean(status?.ai_enabled);
  const selectedScanSet = useMemo(() => new Set(selectedScans), [selectedScans]);

  const handleNewConversation = async () => {
    setError(null);
    try {
      const record = await createConversation();
      setConversations((current) => [record, ...current]);
      setSelectedId(record.id);
      setIncludeContext(false);
      setSelectedScans([]);
    } catch (createError) {
      setError(errorMessage(createError));
    }
  };

  const handleDeleteConversation = async (record: ConversationRecord) => {
    if (!window.confirm(`Supprimer la conversation « ${record.title} » et tous ses messages ?`)) return;
    setError(null);
    try {
      await deleteConversation(record.id);
      setConversations((current) => {
        const next = current.filter((item) => item.id !== record.id);
        if (selectedId === record.id) {
          setSelectedId(next[0]?.id ?? null);
          setDetail(null);
        }
        return next;
      });
      notify('success', 'Conversation supprimée localement.');
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    }
  };

  const handleOpenRename = () => {
    if (!detail) return;
    setRenameId(detail.conversation.id);
    setRenameValue(detail.conversation.title);
    setRenameOpen(true);
  };

  const handleRename = async (event: FormEvent) => {
    event.preventDefault();
    if (!renameId || renaming || !renameValue.trim()) return;
    setRenaming(true);
    try {
      const record = await renameConversation(renameId, renameValue.trim());
      setConversations((current) => current.map((item) => (item.id === record.id ? record : item)));
      setDetail((current) =>
        current && current.conversation.id === record.id ? { ...current, conversation: record } : current,
      );
      setRenameOpen(false);
    } catch (renameError) {
      setError(errorMessage(renameError));
    } finally {
      setRenaming(false);
    }
  };

  const handleSend = async (event: FormEvent) => {
    event.preventDefault();
    if (sending || !detail) return;
    const trimmed = content.trim();
    if (!trimmed) {
      setSendError('Écrivez un message avant de l’envoyer.');
      return;
    }
    if (trimmed.length > 12000) {
      setSendError('Le message dépasse la limite de 12 000 caractères.');
      return;
    }
    if (includeContext && selectedScans.length === 0) {
      setSendError('Sélectionnez au moins un scan à partager, ou désactivez le partage de contexte.');
      return;
    }
    setSending(true);
    setSendError(null);
    try {
      const payload = includeContext
        ? { content: trimmed, include_scan_context: true, scan_ids: selectedScans }
        : { content: trimmed, include_scan_context: false };
      const response = await sendMessage(detail.conversation.id, payload);
      setContent('');
      setIncludeContext(false);
      setSelectedScans([]);
      if (response.context_shared.activated) {
        notify(
          'info',
          `Contexte partagé explicitement : ${response.context_shared.scan_ids.length} scan(s), ${response.context_shared.characters} caractères.`,
        );
      }
      await loadConversation(detail.conversation.id);
      const list = await listConversations().catch(() => null);
      if (list) setConversations(list);
      const freshStatus = await getAiStatus().catch(() => null);
      if (freshStatus) setStatus(freshStatus);
    } catch (sendFailure) {
      setSendError(errorMessage(sendFailure));
      await loadConversation(detail.conversation.id);
    } finally {
      setSending(false);
    }
  };

  const toggleScan = (id: string) => {
    setSelectedScans((current) =>
      current.includes(id) ? current.filter((item) => item !== id) : [...current, id],
    );
    setSendError(null);
  };

  return (
    <div className="space-y-5">
      {status && !aiEnabled && (
        <InfoBanner tone="warning">
          <span className="font-medium">Mode hors ligne — IA désactivée.</span> Vous pouvez consulter
          les conversations locales, mais aucun message ne sera envoyé au fournisseur cloud.{' '}
          <Link to="/ai-providers" className="underline">Activer l’IA dans la gestion des fournisseurs</Link>.
        </InfoBanner>
      )}
      {status && aiEnabled && !chatReady && (
        <InfoBanner tone="warning">
          <span className="font-medium">Chat indisponible : configuration incomplète.</span> Vérifiez la
          clé API et le modèle résolu dans{' '}
          <Link to="/ai-providers" className="underline">Gestion des fournisseurs IA</Link>.
        </InfoBanner>
      )}
      {status && chatReady && (
        <InfoBanner tone="info">
          <span className="font-medium">Fournisseur cloud NVIDIA.</span>{' '}
          {status.cloud_disclosure} Modèle actif :{' '}
          <span className="mono">{status.provider.model_resolved ?? '—'}</span>. Le contexte d’un scan
          n’est joint que si vous l’activez explicitement pour le message en cours. L’assistant ne
          lance aucun scan et n’exécute aucune action système.
        </InfoBanner>
      )}

      {error && <ErrorBanner message={error} onRetry={() => void loadAll()} />}

      <div className="grid gap-5 lg:grid-cols-[290px_1fr]">
        <section className="card flex max-h-[70vh] flex-col p-4">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-sm font-semibold text-ink">Conversations</h2>
            <button type="button" className="btn-sm btn-primary" onClick={() => void handleNewConversation()}>
              <MessageSquarePlus className="size-3.5" aria-hidden="true" />
              Nouvelle
            </button>
          </div>
          <div className="mt-3 flex-1 space-y-1.5 overflow-y-auto pr-1">
            {loadingList && conversations.length === 0 ? (
              <div className="flex items-center gap-2 px-2 py-4 text-xs text-muted"><Spinner /> Chargement…</div>
            ) : conversations.length === 0 ? (
              <p className="rounded-xl border border-dashed border-line-strong bg-canvas/40 px-3 py-5 text-center text-xs text-muted">
                Aucune conversation locale. Créez-en une pour commencer.
              </p>
            ) : (
              conversations.map((record) => {
                const active = record.id === selectedId;
                return (
                  <div
                    key={record.id}
                    className={
                      active
                        ? 'group rounded-xl border border-mint/30 bg-mint/10 p-2.5'
                        : 'group rounded-xl border border-transparent p-2.5 hover:border-line hover:bg-elevated/60'
                    }
                  >
                    <button
                      type="button"
                      className="block w-full text-left"
                      onClick={() => setSelectedId(record.id)}
                    >
                      <span className={active ? 'block truncate text-sm font-medium text-mint' : 'block truncate text-sm font-medium text-ink'}>
                        {record.title}
                      </span>
                      <span className="mt-0.5 block text-[11px] text-faint">
                        {record.message_count} message(s) · {formatDateTime(record.updated_at_unix_ms)}
                      </span>
                    </button>
                    <div className="mt-1.5 flex justify-end gap-1 opacity-80">
                      <button
                        type="button"
                        className="icon-btn size-7"
                        title="Renommer"
                        aria-label={`Renommer ${record.title}`}
                        onClick={() => {
                          setRenameId(record.id);
                          setRenameValue(record.title);
                          setRenameOpen(true);
                        }}
                      >
                        <Edit3 className="size-3" />
                      </button>
                      <button
                        type="button"
                        className="icon-btn size-7"
                        title="Supprimer"
                        aria-label={`Supprimer ${record.title}`}
                        onClick={() => void handleDeleteConversation(record)}
                      >
                        <Trash2 className="size-3" />
                      </button>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </section>

        <section className="card flex min-h-[60vh] flex-col">
          {detail ? (
            <>
              <header className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-5 py-3.5">
                <div className="min-w-0">
                  <h2 className="truncate text-base font-semibold text-ink">{detail.conversation.title}</h2>
                  <p className="mt-0.5 text-[11px] text-faint">
                    Historique local · {detail.messages.length} message(s) · {formatDateTime(detail.conversation.updated_at_unix_ms)}
                  </p>
                </div>
                <div className="flex items-center gap-1.5">
                  <Pill tone={chatReady ? 'mint' : 'warning'} dot pulse={chatReady}>
                    {chatReady ? 'Prêt' : aiEnabled ? 'Configuration requise' : 'Hors ligne'}
                  </Pill>
                  <button type="button" className="icon-btn size-8" title="Renommer" aria-label="Renommer la conversation" onClick={handleOpenRename}>
                    <Edit3 className="size-3.5" />
                  </button>
                </div>
              </header>

              <div className="flex-1 space-y-4 overflow-y-auto px-5 py-5" style={{ maxHeight: '52vh' }}>
                {loadingDetail && !detail ? (
                  <div className="flex items-center gap-2 text-sm text-muted"><Spinner /> Chargement…</div>
                ) : detail.messages.length === 0 ? (
                  <div className="mx-auto flex max-w-md flex-col items-center justify-center py-10 text-center">
                    <div className="flex size-12 items-center justify-center rounded-2xl border border-line bg-elevated text-mint">
                      <Bot className="size-5" aria-hidden="true" />
                    </div>
                    <h3 className="mt-3 text-sm font-semibold text-ink">Conversation vide</h3>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                      Posez une question sur la sécurité réseau ou demandez une synthèse. Le contexte
                      de scan n’est jamais joint automatiquement.
                    </p>
                  </div>
                ) : (
                  detail.messages.map((message) => <MessageBubble key={message.id} message={message} />)
                )}
                <div ref={messagesEndRef} />
              </div>

              <form className="space-y-3 border-t border-line bg-panel/40 px-5 py-4" onSubmit={(event) => void handleSend(event)}>
                <div className="rounded-xl border border-line bg-canvas/40 p-3">
                  <label className="flex items-start gap-2.5 text-xs leading-relaxed text-ink">
                    <input
                      type="checkbox"
                      checked={includeContext}
                      onChange={(event) => {
                        const next = event.target.checked;
                        setIncludeContext(next);
                        if (!next) setSelectedScans([]);
                        setSendError(null);
                      }}
                      className="mt-0.5 size-4 accent-[var(--color-warning)]"
                    />
                    <span>
                      <span className="font-medium">Joindre explicitement le contexte de scans à ce message</span>
                      <span className="mt-0.5 block text-muted">
                        Les métadonnées des scans sélectionnés seront envoyées au fournisseur cloud
                        NVIDIA avec ce message. Sans cette case, aucun scan n’est partagé.
                      </span>
                    </span>
                  </label>

                  {includeContext && (
                    <div className="mt-3 space-y-2 border-t border-line pt-3">
                      {scans.length === 0 ? (
                        <p className="text-xs text-muted">Aucun scan disponible à partager.</p>
                      ) : (
                        <div className="max-h-36 space-y-1.5 overflow-y-auto pr-1">
                          {scans.map((scan) => {
                            const checked = selectedScanSet.has(scan.id);
                            return (
                              <button
                                key={scan.id}
                                type="button"
                                onClick={() => toggleScan(scan.id)}
                                className={
                                  checked
                                    ? 'flex w-full items-center gap-2.5 rounded-lg border border-warning/35 bg-warning/10 px-2.5 py-2 text-left'
                                    : 'flex w-full items-center gap-2.5 rounded-lg border border-line bg-panel-strong/50 px-2.5 py-2 text-left hover:border-line-strong'
                                }
                              >
                                <span className={checked ? 'flex size-4 shrink-0 items-center justify-center rounded border border-warning/50 bg-warning/20 text-warning' : 'flex size-4 shrink-0 items-center justify-center rounded border border-line-strong'}>
                                  {checked && <Check className="size-3" aria-hidden="true" />}
                                </span>
                                <span className="min-w-0 flex-1">
                                  <span className="mono block truncate text-xs text-ink">{scan.target_spec}</span>
                                  <span className="block truncate text-[11px] text-faint">
                                    {kindLabel(scan.kind)} · {formatDateTime(scan.started_at_unix_ms)} · {scan.host_count} hôte(s) · {formatDuration(scan.elapsed_ms)} · scan {shortId(scan.id)}
                                  </span>
                                </span>
                              </button>
                            );
                          })}
                        </div>
                      )}
                      {selectedScans.length > 0 && (
                        <p className="flex items-center gap-1.5 text-[11px] text-warning">
                          <Cloud className="size-3.5" aria-hidden="true" />
                          {selectedScans.length} scan(s) seront envoyés à NVIDIA (cloud) avec ce message.
                        </p>
                      )}
                    </div>
                  )}
                </div>

                {sendError && (
                  <div role="alert" className="flex items-start gap-2 rounded-xl border border-danger/30 bg-danger/10 px-3.5 py-2.5 text-xs text-danger">
                    <ShieldAlert className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
                    <span>{sendError}</span>
                  </div>
                )}

                <div className="flex items-end gap-2">
                  <textarea
                    value={content}
                    onChange={(event) => setContent(event.target.value)}
                    rows={3}
                    maxLength={12000}
                    disabled={!chatReady || sending}
                    placeholder={
                      !aiEnabled
                        ? 'IA désactivée — activez-la dans Gestion des fournisseurs IA.'
                        : !chatReady
                          ? 'Configurez la clé API et testez la connexion pour discuter.'
                          : 'Votre message… (12 000 caractères maximum)'
                    }
                    className="input min-h-[84px] flex-1 resize-y"
                    aria-label="Message à envoyer"
                  />
                  <button
                    type="submit"
                    className="btn btn-primary shrink-0"
                    disabled={!chatReady || sending || !content.trim()}
                  >
                    {sending ? <Spinner className="size-4" /> : <Send className="size-4" aria-hidden="true" />}
                    <span className="hidden sm:inline">{sending ? 'Envoi…' : 'Envoyer'}</span>
                  </button>
                </div>
                {!chatReady && (
                  <p className="flex items-center gap-1.5 text-[11px] text-faint">
                    <WifiOff className="size-3.5" aria-hidden="true" />
                    {aiEnabled
                      ? 'Chat en attente de configuration.'
                      : 'Mode hors ligne : consultation locale uniquement.'}{' '}
                    <Link to="/ai-providers" className="text-mint underline">Gérer le fournisseur</Link>
                  </p>
                )}
              </form>
            </>
          ) : (
            <div className="flex flex-1 flex-col items-center justify-center p-10 text-center">
              <div className="flex size-12 items-center justify-center rounded-2xl border border-line bg-elevated text-mint">
                <Bot className="size-5" aria-hidden="true" />
              </div>
              <h2 className="mt-4 text-base font-semibold text-ink">Ro0t AI Hub</h2>
              <p className="mt-1.5 max-w-md text-sm leading-relaxed text-muted">
                Sélectionnez une conversation ou créez-en une nouvelle. Les conversations et messages
                sont stockés localement et peuvent être supprimés à tout moment.
              </p>
              <button type="button" className="btn btn-primary mt-5" onClick={() => void handleNewConversation()}>
                <MessageSquarePlus className="size-4" aria-hidden="true" />
                Nouvelle conversation
              </button>
            </div>
          )}
        </section>
      </div>

      <Modal
        open={renameOpen}
        onClose={() => !renaming && setRenameOpen(false)}
        title="Renommer la conversation"
        footer={
          <>
            <button type="button" className="btn btn-secondary" onClick={() => setRenameOpen(false)} disabled={renaming}>
              Annuler
            </button>
            <button type="submit" form="rename-form" className="btn btn-primary" disabled={renaming || !renameValue.trim()}>
              {renaming ? <Spinner className="size-4" /> : <Check className="size-4" aria-hidden="true" />}
              Enregistrer
            </button>
          </>
        }
      >
        <form id="rename-form" onSubmit={(event) => void handleRename(event)}>
          <label htmlFor="rename-title" className="label">Titre</label>
          <input
            id="rename-title"
            className="input"
            value={renameValue}
            onChange={(event) => setRenameValue(event.target.value)}
            maxLength={120}
            autoFocus
          />
        </form>
      </Modal>
    </div>
  );
}

function MessageBubble({ message }: { message: MessageRecord }) {
  if (message.role === 'system') {
    return null;
  }
  const isUser = message.role === 'user';
  const isError = message.role === 'error';
  const context = message.context as
    | { activated?: boolean; scan_ids?: string[]; characters?: number; preview?: string | null }
    | null
    | undefined;

  return (
    <div className={isUser ? 'flex justify-end' : 'flex justify-start'}>
      <div
        className={
          isUser
            ? 'max-w-[85%] rounded-2xl rounded-br-md border border-mint/25 bg-mint/10 px-4 py-3'
            : isError
              ? 'max-w-[85%] rounded-2xl rounded-bl-md border border-danger/30 bg-danger/10 px-4 py-3'
              : 'max-w-[85%] rounded-2xl rounded-bl-md border border-line bg-panel-strong/80 px-4 py-3'
        }
      >
        <div className="mb-1 flex flex-wrap items-center gap-2 text-[10px] uppercase tracking-wider text-faint">
          <span className={isUser ? 'text-mint/80' : isError ? 'text-danger' : 'text-info'}>
            {isUser ? 'Vous' : isError ? 'Erreur fournisseur' : 'Assistant'}
          </span>
          {message.model && <span className="mono normal-case tracking-normal text-muted">{message.model}</span>}
          <span>{formatDateTime(message.created_at_unix_ms)}</span>
        </div>

        {isUser && context?.activated && (
          <div className="mb-2 rounded-lg border border-warning/25 bg-warning/10 px-2.5 py-1.5 text-[11px] leading-relaxed text-warning">
            Contexte partagé explicitement : {context.scan_ids?.length ?? 0} scan(s),{' '}
            {context.characters ?? 0} caractères.
            {context.preview && (
              <span className="mt-0.5 block truncate text-warning/80" title={context.preview}>
                {context.preview}
              </span>
            )}
          </div>
        )}
        {isUser && context && !context.activated && (
          <div className="mb-2 inline-flex items-center gap-1 rounded-lg border border-line px-2 py-0.5 text-[10px] text-faint">
            <X className="size-3" aria-hidden="true" />
            Aucun contexte de scan partagé
          </div>
        )}

        <p className="whitespace-pre-wrap break-words text-sm leading-relaxed text-ink">{message.content}</p>
      </div>
    </div>
  );
}

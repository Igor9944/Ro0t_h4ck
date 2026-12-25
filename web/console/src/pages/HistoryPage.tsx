import { useCallback, useEffect, useState, type FormEvent } from 'react';
import {
  Archive,
  ArchiveRestore,
  Clock,
  Eye,
  FileText,
  GitCompareArrows,
  History,
  Pencil,
  Play,
  RefreshCw,
  Search,
  Trash2,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import {
  compareScans,
  deleteScan,
  errorMessage,
  getScan,
  listScanResults,
  patchScan,
} from '../lib/api';
import { cx } from '../lib/cx';
import {
  availabilityLabel,
  availabilityTone,
  formatDateTime,
  formatDuration,
  kindLabel,
  observedStateLabel,
  observedStateTone,
  outcomeStateLabel,
  outcomeStateTone,
  profileLabel,
  shortId,
  truncatePorts,
} from '../lib/format';
import { Link, useRouter } from '../lib/router';
import {
  CopyButton,
  EmptyState,
  ErrorBanner,
  InfoBanner,
  Modal,
  Pill,
  Spinner,
} from '../components/ui';
import type {
  HostScan,
  PortObservation,
  ScanComparison,
  ScanDetail,
  ScanResultRow,
} from '../types';

type ArchivedFilter = 'active' | 'archived' | 'all';

const KIND_OPTIONS = [
  'tcp_scan',
  'udp_scan',
  'host_discovery',
  'service_scan',
  'os_scan',
  'complete_scan',
  'nse_scan',
];

const STATE_OPTIONS = ['Completed', 'Partial', 'Failed', 'Cancelled'];

function dateStartMs(value: string): number | undefined {
  if (!value) return undefined;
  const parsed = new Date(`${value}T00:00:00`).getTime();
  return Number.isFinite(parsed) ? parsed : undefined;
}

function dateEndMs(value: string): number | undefined {
  if (!value) return undefined;
  const parsed = new Date(`${value}T23:59:59.999`).getTime();
  return Number.isFinite(parsed) ? parsed : undefined;
}

export function HistoryPage() {
  const { notify, refreshScans } = useConsole();
  const { search, navigate } = useRouter();
  const selectedId = new URLSearchParams(search).get('scan');

  const [query, setQuery] = useState('');
  const [kind, setKind] = useState('');
  const [state, setState] = useState('');
  const [archivedFilter, setArchivedFilter] = useState<ArchivedFilter>('all');
  const [fromDate, setFromDate] = useState('');
  const [toDate, setToDate] = useState('');
  const [rows, setRows] = useState<ScanResultRow[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reload, setReload] = useState(0);

  const [detail, setDetail] = useState<ScanDetail | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [detailReload, setDetailReload] = useState(0);

  const [compareIds, setCompareIds] = useState<string[]>([]);
  const [comparison, setComparison] = useState<ScanComparison | null>(null);
  const [compareOpen, setCompareOpen] = useState(false);
  const [compareError, setCompareError] = useState<string | null>(null);

  const [labelId, setLabelId] = useState<string | null>(null);
  const [labelValue, setLabelValue] = useState('');
  const [labelSaving, setLabelSaving] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const scans = await listScanResults({
        limit: 200,
        kind: kind || undefined,
        state: state || undefined,
        query: query.trim() || undefined,
        archived: archivedFilter === 'all' ? undefined : archivedFilter === 'archived',
        from_unix_ms: dateStartMs(fromDate),
        to_unix_ms: dateEndMs(toDate),
      });
      setRows(scans);
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoading(false);
    }
  }, [kind, state, query, archivedFilter, fromDate, toDate]);

  useEffect(() => {
    const timer = window.setTimeout(() => void load(), 220);
    return () => window.clearTimeout(timer);
  }, [load, reload]);

  useEffect(() => {
    if (!selectedId) {
      setDetail(null);
      setDetailError(null);
      setDetailLoading(false);
      return;
    }
    let active = true;
    setDetail(null);
    setDetailError(null);
    setDetailLoading(true);
    getScan(selectedId)
      .then((scan) => {
        if (active) {
          setDetail(scan);
          setDetailLoading(false);
        }
      })
      .catch((loadError: unknown) => {
        if (active) {
          setDetailError(errorMessage(loadError));
          setDetailLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [selectedId, detailReload]);

  const hasFilters =
    Boolean(query.trim()) || Boolean(kind) || Boolean(state) || archivedFilter !== 'all' || Boolean(fromDate) || Boolean(toDate);

  const resetFilters = () => {
    setQuery('');
    setKind('');
    setState('');
    setArchivedFilter('all');
    setFromDate('');
    setToDate('');
  };

  const toggleCompare = (id: string) => {
    setCompareIds((current) => {
      if (current.includes(id)) return current.filter((item) => item !== id);
      if (current.length < 2) return [...current, id];
      return [current[1], id];
    });
  };

  const runCompare = async () => {
    if (compareIds.length !== 2) return;
    setCompareError(null);
    setCompareOpen(true);
    setComparison(null);
    try {
      const result = await compareScans(compareIds[0], compareIds[1]);
      setComparison(result);
    } catch (compareFailure) {
      setCompareError(errorMessage(compareFailure));
    }
  };

  const handleArchive = async (row: ScanResultRow) => {
    try {
      await patchScan(row.id, { archived: !row.archived });
      notify('success', row.archived ? 'Scan désarchivé.' : 'Scan archivé.');
      setReload((value) => value + 1);
      void refreshScans();
    } catch (patchError) {
      notify('error', errorMessage(patchError));
    }
  };

  const openLabel = (row: ScanResultRow) => {
    setLabelId(row.id);
    setLabelValue(row.label ?? '');
  };

  const saveLabel = async (event: FormEvent) => {
    event.preventDefault();
    if (!labelId || labelSaving) return;
    setLabelSaving(true);
    try {
      const record = await patchScan(labelId, { label: labelValue.trim() });
      notify('success', record.label ? 'Libellé enregistré.' : 'Libellé supprimé.');
      setLabelId(null);
      setReload((value) => value + 1);
      if (selectedId === record.id) setDetailReload((value) => value + 1);
    } catch (patchError) {
      notify('error', errorMessage(patchError));
    } finally {
      setLabelSaving(false);
    }
  };

  const handleDelete = async (row: ScanResultRow) => {
    if (!window.confirm(`Supprimer définitivement le scan ${shortId(row.id)} et ses observations ?`)) {
      return;
    }
    try {
      await deleteScan(row.id);
      setCompareIds((current) => current.filter((item) => item !== row.id));
      notify('success', 'Scan supprimé de la base locale.');
      if (selectedId === row.id) navigate('/history');
      setReload((value) => value + 1);
      void refreshScans();
    } catch (deleteError) {
      notify('error', errorMessage(deleteError));
    }
  };

  return (
    <div className="space-y-5">
      <InfoBanner tone="info">
        <span className="font-medium">Historique persistant.</span> Tous les scans (TCP, UDP,
        découverte, services, OS, NSE) sont stockés dans SQLite local. Filtrez, archivez, libellez,
        comparez ou supprimez les entrées ; chaque suppression est locale et irréversible.
      </InfoBanner>

      <section className="card space-y-3 p-4">
        <div className="flex flex-wrap items-end gap-3">
          <div className="relative min-w-[220px] flex-1">
            <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-faint" aria-hidden="true" />
            <input
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Cible, UUID, profil, port ouvert, libellé…"
              aria-label="Rechercher dans l’historique"
              className="input pl-9"
            />
          </div>
          <div>
            <label htmlFor="hist-kind" className="label">Type</label>
            <select id="hist-kind" className="input" value={kind} onChange={(event) => setKind(event.target.value)}>
              <option value="">Tous</option>
              {KIND_OPTIONS.map((value) => (
                <option key={value} value={value}>{kindLabel(value)}</option>
              ))}
            </select>
          </div>
          <div>
            <label htmlFor="hist-state" className="label">État</label>
            <select id="hist-state" className="input" value={state} onChange={(event) => setState(event.target.value)}>
              <option value="">Tous</option>
              {STATE_OPTIONS.map((value) => (
                <option key={value} value={value}>{outcomeStateLabel(value)}</option>
              ))}
            </select>
          </div>
          <div>
            <span className="label">Archivage</span>
            <div className="inline-flex rounded-xl border border-line bg-canvas/60 p-1" role="group" aria-label="Filtrer par archivage">
              {([
                ['active', 'Actifs'],
                ['archived', 'Archivés'],
                ['all', 'Tous'],
              ] as const).map(([value, text]) => (
                <button
                  key={value}
                  type="button"
                  aria-pressed={archivedFilter === value}
                  onClick={() => setArchivedFilter(value)}
                  className={cx(
                    'rounded-lg px-2.5 py-1.5 text-xs font-medium transition',
                    archivedFilter === value ? 'bg-mint/15 text-mint' : 'text-muted hover:text-ink',
                  )}
                >
                  {text}
                </button>
              ))}
            </div>
          </div>
        </div>
        <div className="flex flex-wrap items-end gap-3">
          <div>
            <label htmlFor="hist-from" className="label">Depuis</label>
            <input id="hist-from" type="date" className="input" value={fromDate} onChange={(event) => setFromDate(event.target.value)} />
          </div>
          <div>
            <label htmlFor="hist-to" className="label">Jusqu’au</label>
            <input id="hist-to" type="date" className="input" value={toDate} onChange={(event) => setToDate(event.target.value)} />
          </div>
          {hasFilters && (
            <button type="button" className="btn-sm btn-ghost" onClick={resetFilters}>
              Réinitialiser les filtres
            </button>
          )}
          <div className="ml-auto flex flex-wrap items-center gap-2">
            <span className="text-xs text-faint">{rows.length} scan{rows.length > 1 ? 's' : ''}</span>
            <button
              type="button"
              className="btn-sm btn-secondary"
              onClick={() => void runCompare()}
              disabled={compareIds.length !== 2}
              title="Sélectionnez exactement deux scans"
            >
              <GitCompareArrows className="size-3.5" aria-hidden="true" />
              Comparer ({compareIds.length}/2)
            </button>
            <button
              type="button"
              className="icon-btn"
              onClick={() => setReload((value) => value + 1)}
              title="Actualiser l’historique"
              aria-label="Actualiser l’historique"
              disabled={loading}
            >
              <RefreshCw className={cx('size-4', loading && 'animate-spin')} aria-hidden="true" />
            </button>
          </div>
        </div>
      </section>

      {error && <ErrorBanner message={error} onRetry={() => setReload((value) => value + 1)} />}

      {loading && rows.length === 0 ? (
        <div className="card flex items-center justify-center gap-2 py-12 text-sm text-muted">
          <Spinner className="size-4 text-mint" />
          Chargement de l’historique…
        </div>
      ) : rows.length === 0 ? (
        <EmptyState
          icon={<History className="size-5" aria-hidden="true" />}
          title={hasFilters ? 'Aucun scan correspondant' : 'Aucun scan enregistré'}
          description={
            hasFilters
              ? 'Aucun scan ne correspond aux filtres actuels.'
              : 'Les scans terminés ou annulés sont persistés ici automatiquement. Lancez votre premier scan pour commencer.'
          }
          action={
            hasFilters ? (
              <button type="button" className="btn-sm btn-secondary" onClick={resetFilters}>
                Réinitialiser les filtres
              </button>
            ) : (
              <Link to="/network/scanner" className="btn btn-primary">
                <Play className="size-4" aria-hidden="true" />
                Ouvrir le scanner réseau
              </Link>
            )
          }
        />
      ) : (
        <ul className="space-y-2.5">
          {rows.map((row) => {
            const selected = compareIds.includes(row.id);
            return (
              <li key={row.id} className={cx('card p-4 transition sm:p-5', selected && 'border-mint/40')}>
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <label className="mt-1 inline-flex cursor-pointer items-center gap-2" title="Sélectionner pour comparaison">
                    <input
                      type="checkbox"
                      checked={selected}
                      onChange={() => toggleCompare(row.id)}
                      aria-label={`Sélectionner le scan ${shortId(row.id)} pour comparaison`}
                      className="size-4 accent-[--color-mint]"
                    />
                  </label>
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="mono text-sm font-semibold text-ink">{row.target}</span>
                      <Pill tone={outcomeStateTone(row.state)}>{outcomeStateLabel(row.state)}</Pill>
                      <Pill tone="info">{kindLabel(row.kind)}</Pill>
                      {row.open_count > 0 && (
                        <Pill tone="mint">{row.open_count} port{row.open_count > 1 ? 's' : ''} ouvert{row.open_count > 1 ? 's' : ''}</Pill>
                      )}
                      {row.archived && <Pill tone="warning">Archivé</Pill>}
                      {row.legacy && <Pill tone="muted">ancien format</Pill>}
                      {row.label && <Pill tone="mint">{row.label}</Pill>}
                    </div>

                    <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-faint">
                      <span className="inline-flex items-center gap-1">
                        <Clock className="size-3" aria-hidden="true" />
                        {formatDateTime(row.started_at_unix_ms)}
                      </span>
                      <span>Durée {formatDuration(row.elapsed_ms)}</span>
                      <span>{row.observed_ports_count} / {row.selected_ports_count} ports observés</span>
                      <span>{row.host_count} hôte{row.host_count > 1 ? 's' : ''} · {row.active_host_count} actif{row.active_host_count > 1 ? 's' : ''}</span>
                      <span>{row.service_count} service{row.service_count > 1 ? 's' : ''}</span>
                      <span>{profileLabel(row.profile)} · {row.protocol}</span>
                      <span className="inline-flex items-center gap-1">
                        <span className="mono">{shortId(row.id)}</span>
                        <CopyButton value={row.id} label="Copier l’UUID du scan" className="size-6" />
                      </span>
                    </div>

                    {row.open_ports.length > 0 && (
                      <p className="mono mt-2 text-[11px] text-mint/90">
                        Ports ouverts : {truncatePorts(row.open_ports, 14)}
                      </p>
                    )}
                  </div>

                  <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                    <button type="button" className="btn-sm btn-secondary" onClick={() => navigate(`/history?scan=${encodeURIComponent(row.id)}`)}>
                      <Eye className="size-3.5" aria-hidden="true" />
                      Détails
                    </button>
                    <Link to={`/reports?scan=${row.id}`} className="btn-sm btn-primary">
                      <FileText className="size-3.5" aria-hidden="true" />
                      Rapport
                    </Link>
                    <button type="button" className="icon-btn size-8" title="Libellé" aria-label="Modifier le libellé" onClick={() => openLabel(row)}>
                      <Pencil className="size-3.5" />
                    </button>
                    <button
                      type="button"
                      className="icon-btn size-8"
                      title={row.archived ? 'Désarchiver' : 'Archiver'}
                      aria-label={row.archived ? 'Désarchiver le scan' : 'Archiver le scan'}
                      onClick={() => void handleArchive(row)}
                    >
                      {row.archived ? <ArchiveRestore className="size-3.5" /> : <Archive className="size-3.5" />}
                    </button>
                    <button
                      type="button"
                      className="icon-btn size-8 text-danger hover:border-danger/40 hover:text-danger"
                      title="Supprimer"
                      aria-label="Supprimer le scan"
                      onClick={() => void handleDelete(row)}
                    >
                      <Trash2 className="size-3.5" />
                    </button>
                  </div>
                </div>
              </li>
            );
          })}
        </ul>
      )}

      <Modal
        open={selectedId !== null}
        onClose={() => navigate('/history')}
        title={detail ? `Scan ${shortId(detail.id)}` : 'Détail du scan'}
        description={selectedId ?? undefined}
        maxWidth="max-w-5xl"
        footer={
          <>
            {detail && (
              <>
                <CopyButton value={JSON.stringify(detail, null, 2)} label="Copier le JSON" showText />
                <Link to={`/reports?scan=${detail.id}`} className="btn btn-primary">
                  <FileText className="size-4" aria-hidden="true" />
                  Ouvrir le rapport
                </Link>
              </>
            )}
            <button type="button" className="btn btn-secondary" onClick={() => navigate('/history')}>
              Fermer
            </button>
          </>
        }
      >
        {detailError ? (
          <ErrorBanner message={`Impossible de charger ce scan : ${detailError}`} onRetry={() => setDetailReload((value) => value + 1)} />
        ) : detailLoading && !detail ? (
          <div className="flex items-center justify-center gap-2 py-10 text-sm text-muted">
            <Spinner className="size-4 text-mint" />
            Chargement du scan…
          </div>
        ) : detail ? (
          <ScanDetailView detail={detail} />
        ) : null}
      </Modal>

      <Modal
        open={labelId !== null}
        onClose={() => !labelSaving && setLabelId(null)}
        title="Libellé du scan"
        footer={
          <>
            <button type="button" className="btn btn-secondary" onClick={() => setLabelId(null)} disabled={labelSaving}>
              Annuler
            </button>
            <button type="submit" form="label-form" className="btn btn-primary" disabled={labelSaving}>
              {labelSaving ? <Spinner className="size-4" /> : 'Enregistrer'}
            </button>
          </>
        }
      >
        <form id="label-form" className="space-y-3" onSubmit={(event) => void saveLabel(event)}>
          <label htmlFor="scan-label" className="label">Libellé (vide pour effacer)</label>
          <input id="scan-label" className="input" value={labelValue} maxLength={80} onChange={(event) => setLabelValue(event.target.value)} placeholder="Audit local web" />
          <p className="text-xs text-muted">Le libellé reste stocké dans SQLite local et n’est jamais envoyé à un fournisseur IA.</p>
        </form>
      </Modal>

      <Modal
        open={compareOpen}
        onClose={() => setCompareOpen(false)}
        title="Comparaison de scans"
        description={compareIds.length === 2 ? `${shortId(compareIds[0])} → ${shortId(compareIds[1])}` : undefined}
        maxWidth="max-w-4xl"
        footer={
          <button type="button" className="btn btn-secondary" onClick={() => setCompareOpen(false)}>
            Fermer
          </button>
        }
      >
        {compareError ? (
          <ErrorBanner message={`Comparaison impossible : ${compareError}`} />
        ) : !comparison ? (
          <div className="flex items-center justify-center gap-2 py-10 text-sm text-muted">
            <Spinner className="size-4 text-mint" />
            Comparaison en cours…
          </div>
        ) : (
          <div className="space-y-4">
            <div className="grid gap-2 sm:grid-cols-4">
              {([
                ['Hôtes ajoutés', comparison.summary.hosts_added],
                ['Hôtes retirés', comparison.summary.hosts_removed],
                ['Hôtes modifiés', comparison.summary.hosts_changed],
                ['Ports ajoutés', comparison.summary.ports_added],
                ['Ports retirés', comparison.summary.ports_removed],
                ['Ports changés', comparison.summary.ports_changed],
                ['Services changés', comparison.summary.services_changed],
              ] as const).map(([label, value]) => (
                <div key={label} className="rounded-xl border border-line bg-canvas/50 px-3 py-2.5">
                  <p className="text-[11px] uppercase tracking-wider text-faint">{label}</p>
                  <p className="mono mt-1 text-lg font-semibold text-ink">{value}</p>
                </div>
              ))}
            </div>
            {comparison.hosts_added.length > 0 && (
              <div>
                <p className="mb-1 text-xs font-medium text-mint">Hôtes ajoutés</p>
                <p className="mono text-xs text-muted">{comparison.hosts_added.join(', ')}</p>
              </div>
            )}
            {comparison.hosts_removed.length > 0 && (
              <div>
                <p className="mb-1 text-xs font-medium text-warning">Hôtes retirés</p>
                <p className="mono text-xs text-muted">{comparison.hosts_removed.join(', ')}</p>
              </div>
            )}
            {comparison.hosts.length === 0 ? (
              <p className="rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-6 text-center text-sm text-muted">
                Aucune différence observée entre ces deux scans.
              </p>
            ) : (
              <ul className="space-y-2">
                {comparison.hosts.map((entry) => (
                  <li key={entry.host} className="rounded-xl border border-line bg-canvas/40 p-3">
                    <p className="mono text-sm font-medium text-ink">{entry.host}</p>
                    <div className="mt-2 grid gap-2 text-xs sm:grid-cols-2">
                      <div>
                        <p className="text-mint">Ports ajoutés ({entry.ports_added.length})</p>
                        <p className="mono mt-0.5 break-all text-muted">
                          {entry.ports_added.length === 0
                            ? '—'
                            : entry.ports_added.map((port) => `${port.port}/${port.protocol ?? 'tcp'}`).join(', ')}
                        </p>
                      </div>
                      <div>
                        <p className="text-warning">Ports retirés ({entry.ports_removed.length})</p>
                        <p className="mono mt-0.5 break-all text-muted">
                          {entry.ports_removed.length === 0
                            ? '—'
                            : entry.ports_removed.map((port) => `${port.port}/${port.protocol ?? 'tcp'}`).join(', ')}
                        </p>
                      </div>
                      <div>
                        <p className="text-faint">Ports changés ({entry.ports_changed.length})</p>
                        <p className="mono mt-0.5 break-all text-muted">
                          {entry.ports_changed.length === 0
                            ? '—'
                            : entry.ports_changed.map((change) => JSON.stringify(change)).join(' · ')}
                        </p>
                      </div>
                      <div>
                        <p className="text-faint">Services changés ({entry.services_changed.length})</p>
                        <p className="mono mt-0.5 break-all text-muted">
                          {entry.services_changed.length === 0
                            ? '—'
                            : entry.services_changed.map((change) => JSON.stringify(change)).join(' · ')}
                        </p>
                      </div>
                    </div>
                  </li>
                ))}
              </ul>
            )}
            <p className="text-[11px] text-faint">
              Comparaison calculée côté backend entre {shortId(comparison.left_id)} ({kindLabel(comparison.left_kind)}) et {shortId(comparison.right_id)} ({kindLabel(comparison.right_kind)}).
            </p>
          </div>
        )}
      </Modal>
    </div>
  );
}

function PortRows({ ports, protocol }: { ports: PortObservation[]; protocol: string }) {
  if (ports.length === 0) return null;
  return (
    <div className="overflow-auto rounded-xl border border-line">
      <table className="w-full border-collapse text-left">
        <thead className="bg-panel-strong">
          <tr>
            <th className="table-head">Port</th>
            <th className="table-head">Protocole</th>
            <th className="table-head">État</th>
            <th className="table-head text-right">Durée</th>
          </tr>
        </thead>
        <tbody>
          {ports.map((port) => (
            <tr key={`${port.target ?? ''}-${port.protocol ?? protocol}-${port.port}`}>
              <td className="table-cell mono py-2">{port.port}</td>
              <td className="table-cell py-2 text-muted">{port.protocol ?? protocol}</td>
              <td className="table-cell py-2">
                <Pill tone={observedStateTone(port.state)}>{observedStateLabel(port.state)}</Pill>
              </td>
              <td className="table-cell mono py-2 text-right text-muted">
                {port.elapsed_ms !== undefined ? `${port.elapsed_ms} ms` : '—'}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function HostCard({ host }: { host: HostScan }) {
  const allPorts = [...host.tcp_ports, ...host.udp_ports];
  const openCount = allPorts.filter((port) => (port.state ?? '').toLowerCase() === 'open').length;
  return (
    <section className="rounded-xl border border-line bg-canvas/40 p-4">
      <div className="flex flex-wrap items-center gap-2">
        <span className="mono text-sm font-semibold text-ink">{host.ip}</span>
        {host.hostname && <span className="text-xs text-muted">{host.hostname}</span>}
        <Pill tone={availabilityTone(host.availability)}>{availabilityLabel(host.availability)}</Pill>
        {openCount > 0 && <Pill tone="mint">{openCount} ouvert{openCount > 1 ? 's' : ''}</Pill>}
        {host.mac && <span className="mono text-[11px] text-faint">MAC {host.mac}</span>}
      </div>

      {allPorts.length === 0 ? (
        <p className="mt-3 text-xs text-muted">Aucun port observé pour cet hôte.</p>
      ) : (
        <div className="mt-3 space-y-2">
          <PortRows ports={host.tcp_ports} protocol="tcp" />
          <PortRows ports={host.udp_ports} protocol="udp" />
        </div>
      )}

      {host.services.length > 0 && (
        <div className="mt-3">
          <p className="mb-1.5 text-[11px] font-medium uppercase tracking-wider text-faint">Services identifiés ({host.services.length})</p>
          <ul className="space-y-1.5">
            {host.services.map((service) => (
              <li key={`${service.port}-${service.protocol}-${service.method}`} className="rounded-lg border border-line bg-panel-strong/50 px-3 py-2 text-xs">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="mono text-mint">{service.port}/{service.protocol}</span>
                  <span className="text-ink">{service.name ?? 'non identifié'}</span>
                  {service.product && <span className="text-muted">{service.product}{service.version ? ` ${service.version}` : ''}</span>}
                  <Pill tone={service.confidence >= 70 ? 'mint' : service.confidence >= 40 ? 'info' : 'warning'}>
                    {service.confidence}% · {service.method}
                  </Pill>
                </div>
                {service.extra_info && <p className="mt-1 text-muted">{service.extra_info}</p>}
                {service.banner && (
                  <pre className="mono mt-1.5 max-h-24 overflow-auto whitespace-pre-wrap break-words rounded-md border border-line bg-canvas/60 px-2 py-1 text-[11px] text-muted">
                    {service.banner}
                  </pre>
                )}
              </li>
            ))}
          </ul>
        </div>
      )}

      {host.os && (
        <div className="mt-3 rounded-lg border border-line bg-panel-strong/50 px-3 py-2 text-xs">
          <p className="text-[11px] font-medium uppercase tracking-wider text-faint">Système estimé</p>
          <p className="mt-1 text-ink">
            {host.os.family ?? 'Famille inconnue'}
            {host.os.generation ? ` · ${host.os.generation}` : ''}
            {host.os.device_type ? ` · ${host.os.device_type}` : ''} · précision {host.os.accuracy}% · méthode {host.os.method}
          </p>
          {host.os.notes && <p className="mt-1 text-muted">{host.os.notes}</p>}
        </div>
      )}

      {host.scripts.length > 0 && (
        <div className="mt-3">
          <p className="mb-1.5 text-[11px] font-medium uppercase tracking-wider text-faint">Scripts NSE ({host.scripts.length})</p>
          <ul className="space-y-1.5">
            {host.scripts.map((script, index) => (
              <li key={`${script.id}-${script.port ?? 'host'}-${index}`} className="rounded-lg border border-line bg-panel-strong/50 px-3 py-2 text-xs">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="mono text-mint">{script.id}</span>
                  {script.port !== null && <span className="mono text-muted">port {script.port}</span>}
                  <span className="text-faint">{script.categories.join(', ') || 'sans catégorie'} · {script.elapsed_ms} ms</span>
                </div>
                <pre className="mono mt-1.5 max-h-36 overflow-auto whitespace-pre-wrap break-words text-[11px] text-muted">{script.output || '(sortie vide)'}</pre>
                {script.error && <p className="mt-1 text-danger">{script.error}</p>}
              </li>
            ))}
          </ul>
        </div>
      )}

      {host.errors.length > 0 && (
        <div className="mt-3 rounded-lg border border-danger/30 bg-danger/10 px-3 py-2 text-xs text-danger">
          {host.errors.map((message) => <p key={message}>{message}</p>)}
        </div>
      )}
    </section>
  );
}

function ScanDetailView({ detail }: { detail: ScanDetail }) {
  const profile = typeof detail.config.profile === 'string' ? detail.config.profile : null;
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2">
        <Pill tone={outcomeStateTone(detail.state)}>{outcomeStateLabel(detail.state)}</Pill>
        <Pill tone="info">{kindLabel(detail.kind)}</Pill>
        {profile && <Pill tone="muted">{profileLabel(profile)}</Pill>}
        {detail.cancelled && <Pill tone="warning">Annulé</Pill>}
        {detail.archived && <Pill tone="warning">Archivé</Pill>}
        {detail.label && <Pill tone="mint">{detail.label}</Pill>}
        {detail.policy === 'authorized_private_lab' && <Pill tone="warning">Réseau privé autorisé</Pill>}
      </div>

      <div className="flex items-center justify-between gap-2 rounded-xl border border-line bg-canvas/60 px-3.5 py-2.5">
        <code className="mono min-w-0 truncate text-xs text-mint">{detail.id}</code>
        <CopyButton value={detail.id} label="Copier l’UUID" showText />
      </div>

      <dl className="grid grid-cols-2 gap-3 text-xs sm:grid-cols-4">
        <div>
          <dt className="text-faint">Cibles</dt>
          <dd className="mono mt-0.5 break-all text-sm text-ink">{detail.target_spec}</dd>
        </div>
        <div>
          <dt className="text-faint">Date</dt>
          <dd className="mt-0.5 text-sm text-ink">{formatDateTime(detail.started_at_unix_ms)}</dd>
        </div>
        <div>
          <dt className="text-faint">Durée</dt>
          <dd className="mt-0.5 text-sm text-ink">{formatDuration(detail.elapsed_ms)}</dd>
        </div>
        <div>
          <dt className="text-faint">Ports sélectionnés</dt>
          <dd className="mt-0.5 text-sm text-ink">{detail.selected_ports.length}</dd>
        </div>
      </dl>

      {detail.warnings.length > 0 && (
        <InfoBanner tone="warning">
          {detail.warnings.map((message) => <p key={message}>{message}</p>)}
        </InfoBanner>
      )}
      {detail.errors.length > 0 && (
        <div className="rounded-xl border border-danger/30 bg-danger/10 px-4 py-3 text-sm text-danger">
          {detail.errors.map((message) => <p key={message}>{message}</p>)}
        </div>
      )}

      {detail.hosts.length > 0 ? (
        <div className="space-y-3">
          <p className="text-[11px] font-medium uppercase tracking-wider text-faint">
            Hôtes observés ({detail.hosts.length})
          </p>
          {detail.hosts.map((host) => (
            <HostCard key={host.ip} host={host} />
          ))}
        </div>
      ) : detail.ports.length > 0 ? (
        <div>
          <p className="mb-2 text-[11px] font-medium uppercase tracking-wider text-faint">
            Observations de ports ({detail.ports.length})
          </p>
          <PortRows ports={detail.ports} protocol="tcp" />
        </div>
      ) : (
        <p className="rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-6 text-center text-sm text-muted">
          Aucune observation enregistrée pour ce scan.
        </p>
      )}

      {detail.selected_ports.length > 0 && (
        <div>
          <p className="mb-1.5 text-[11px] font-medium uppercase tracking-wider text-faint">Ports sélectionnés</p>
          <p className="mono break-words rounded-xl border border-line bg-canvas/60 px-3.5 py-2.5 text-xs leading-relaxed text-muted">
            {truncatePorts(detail.selected_ports, 80)}
          </p>
        </div>
      )}
    </div>
  );
}

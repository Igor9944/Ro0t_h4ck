import { useEffect, useState } from 'react';
import {
  Clock,
  Eye,
  FileText,
  History,
  Play,
  RefreshCw,
  Search,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import { errorMessage, getScan } from '../lib/api';
import { cx } from '../lib/cx';
import {
  formatDateTime,
  formatDuration,
  profileLabel,
  scanStateLabel,
  shortId,
  truncatePorts,
} from '../lib/format';
import { Link, useRouter } from '../lib/router';
import {
  CopyButton,
  EmptyState,
  ErrorBanner,
  Modal,
  Pill,
  PortStatusBadge,
  ScanStateBadge,
  Spinner,
} from '../components/ui';
import type { ScanRecord } from '../types';

export function HistoryPage() {
  const { scans, scansLoading, refreshScans } = useConsole();
  const { search, navigate } = useRouter();
  const selectedId = new URLSearchParams(search).get('scan');

  const [query, setQuery] = useState('');
  const [openOnly, setOpenOnly] = useState(false);
  const [detail, setDetail] = useState<ScanRecord | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [detailReload, setDetailReload] = useState(0);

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
      .catch((error: unknown) => {
        if (active) {
          setDetailError(errorMessage(error));
          setDetailLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [selectedId, detailReload]);

  const filtered = scans.filter((scan) => {
    if (openOnly && scan.open_count === 0) {
      return false;
    }
    const needle = query.trim().toLowerCase();
    if (!needle) {
      return true;
    }
    return (
      scan.id.toLowerCase().includes(needle) ||
      scan.target.toLowerCase().includes(needle) ||
      scan.profile.toLowerCase().includes(needle) ||
      scanStateLabel(scan.state).toLowerCase().includes(needle)
    );
  });

  const openDetail = (id: string) => {
    navigate(`/history?scan=${encodeURIComponent(id)}`);
  };

  const closeDetail = () => {
    navigate('/history');
  };

  return (
    <div className="space-y-5">
      <div className="rounded-xl border border-line bg-panel/60 px-4 py-3 text-xs leading-relaxed text-muted">
        <span className="font-medium text-ink">Historique persistant.</span> Chaque scan terminé est
        enregistré dans la base SQLite locale avec ses observations de ports (ouvert, fermé, délai
        dépassé). Les scans annulés conservent les ports déjà observés.
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-1 flex-wrap items-center gap-2">
          <div className="relative min-w-[14rem] flex-1 sm:max-w-sm">
            <Search
              className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-faint"
              aria-hidden="true"
            />
            <input
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Cible, UUID, profil, état…"
              aria-label="Rechercher un scan"
              className="input py-2 pl-9 text-xs"
            />
          </div>
          <button
            type="button"
            aria-pressed={openOnly}
            onClick={() => setOpenOnly((value) => !value)}
            className={cx(
              'inline-flex items-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-medium transition',
              openOnly
                ? 'border-mint/35 bg-mint/10 text-mint'
                : 'border-line bg-panel/60 text-muted hover:border-line-strong hover:text-ink',
            )}
          >
            <span
              className={cx(
                'size-1.5 rounded-full',
                openOnly ? 'bg-mint' : 'bg-faint',
              )}
              aria-hidden="true"
            />
            Ports ouverts uniquement
          </button>
        </div>

        <div className="flex items-center gap-2">
          <span className="text-xs text-faint">
            {filtered.length} scan{filtered.length > 1 ? 's' : ''} sur {scans.length}
          </span>
          <button
            type="button"
            className="icon-btn"
            onClick={() => void refreshScans()}
            title="Actualiser l’historique"
            aria-label="Actualiser l’historique"
            disabled={scansLoading}
          >
            <RefreshCw className={cx('size-4', scansLoading && 'animate-spin')} aria-hidden="true" />
          </button>
        </div>
      </div>

      {scansLoading && scans.length === 0 ? (
        <div className="card flex items-center justify-center gap-2 py-12 text-sm text-muted">
          <Spinner className="size-4 text-mint" />
          Chargement de l’historique…
        </div>
      ) : scans.length === 0 ? (
        <EmptyState
          icon={<History className="size-5" aria-hidden="true" />}
          title="Aucun scan enregistré"
          description="Les scans terminés ou annulés sont persistés ici automatiquement. Lancez votre premier scan loopback pour commencer."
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
          title="Aucun scan correspondant"
          description="Aucun scan ne correspond à votre recherche ou au filtre « ports ouverts uniquement »."
          action={
            <button
              type="button"
              className="btn-sm btn-secondary"
              onClick={() => {
                setQuery('');
                setOpenOnly(false);
              }}
            >
              Réinitialiser les filtres
            </button>
          }
        />
      ) : (
        <ul className="space-y-2.5">
          {filtered.map((scan) => (
            <li key={scan.id} className="card p-4 transition hover:border-line-strong sm:p-5">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="mono text-sm font-semibold text-ink">{scan.target}</span>
                    <ScanStateBadge state={scan.state} />
                    {scan.open_count > 0 && (
                      <Pill tone="mint">
                        {scan.open_count} port{scan.open_count > 1 ? 's' : ''} ouvert
                        {scan.open_count > 1 ? 's' : ''}
                      </Pill>
                    )}
                    <span className="pill border-line-strong bg-panel-strong/80 text-muted">
                      {profileLabel(scan.profile)}
                    </span>
                  </div>

                  <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-faint">
                    <span className="inline-flex items-center gap-1">
                      <Clock className="size-3" aria-hidden="true" />
                      {formatDateTime(scan.started_at_unix_ms)}
                    </span>
                    <span>Durée {formatDuration(scan.elapsed_ms)}</span>
                    <span>
                      {scan.observed_ports_count} / {scan.selected_ports_count} ports observés
                    </span>
                    <span>Délai {scan.timeout_ms} ms</span>
                    <span>Concurrence {scan.max_concurrency}</span>
                    <span className="inline-flex items-center gap-1">
                      <span className="mono">{shortId(scan.id)}</span>
                      <CopyButton
                        value={scan.id}
                        label="Copier l’UUID du scan"
                        className="size-6"
                      />
                    </span>
                  </div>

                  {scan.open_ports.length > 0 && (
                    <div className="mt-2.5 flex flex-wrap gap-1.5">
                      {scan.open_ports.slice(0, 16).map((port) => (
                        <span
                          key={port}
                          className="mono rounded-md border border-mint/25 bg-mint/10 px-2 py-0.5 text-[11px] text-mint"
                        >
                          {port}
                        </span>
                      ))}
                      {scan.open_ports.length > 16 && (
                        <span className="pill border-line text-muted">
                          +{scan.open_ports.length - 16}
                        </span>
                      )}
                    </div>
                  )}
                </div>

                <div className="flex shrink-0 flex-wrap items-center gap-2">
                  <button
                    type="button"
                    className="btn-sm btn-secondary"
                    onClick={() => openDetail(scan.id)}
                  >
                    <Eye className="size-3.5" aria-hidden="true" />
                    Détails
                  </button>
                  <Link to={`/reports?scan=${scan.id}`} className="btn-sm btn-primary">
                    <FileText className="size-3.5" aria-hidden="true" />
                    Rapport
                  </Link>
                </div>
              </div>
            </li>
          ))}
        </ul>
      )}

      <Modal
        open={selectedId !== null}
        onClose={closeDetail}
        title={detail ? `Scan ${shortId(detail.id)}` : 'Détail du scan'}
        description={selectedId ?? undefined}
        maxWidth="max-w-4xl"
        footer={
          <>
            {detail && (
              <>
                <CopyButton
                  value={JSON.stringify(detail, null, 2)}
                  label="Copier le JSON"
                  showText
                />
                <Link to={`/reports?scan=${detail.id}`} className="btn btn-primary">
                  <FileText className="size-4" aria-hidden="true" />
                  Ouvrir le rapport
                </Link>
              </>
            )}
            <button type="button" className="btn btn-secondary" onClick={closeDetail}>
              Fermer
            </button>
          </>
        }
      >
        {detailError ? (
          <ErrorBanner
            message={`Impossible de charger ce scan : ${detailError}`}
            onRetry={() => setDetailReload((value) => value + 1)}
          />
        ) : detailLoading && !detail ? (
          <div className="flex items-center justify-center gap-2 py-10 text-sm text-muted">
            <Spinner className="size-4 text-mint" />
            Chargement du scan…
          </div>
        ) : detail ? (
          <ScanDetail scan={detail} />
        ) : null}
      </Modal>
    </div>
  );
}

function ScanDetail({ scan }: { scan: ScanRecord }) {
  const openPorts = scan.ports.filter((port) => port.status === 'Open').length;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2">
        <ScanStateBadge state={scan.state} />
        <Pill tone="muted">{profileLabel(scan.profile)}</Pill>
        {scan.cancelled && <Pill tone="warning">Annulé</Pill>}
        {openPorts > 0 && (
          <Pill tone="mint">
            {openPorts} port{openPorts > 1 ? 's' : ''} ouvert{openPorts > 1 ? 's' : ''}
          </Pill>
        )}
      </div>

      <div className="flex items-center justify-between gap-2 rounded-xl border border-line bg-canvas/60 px-3.5 py-2.5">
        <code className="mono min-w-0 truncate text-xs text-mint">{scan.id}</code>
        <CopyButton value={scan.id} label="Copier l’UUID" showText />
      </div>

      <dl className="grid grid-cols-2 gap-3 text-xs sm:grid-cols-4">
        <div>
          <dt className="text-faint">Cible</dt>
          <dd className="mono mt-0.5 text-sm text-ink">{scan.target}</dd>
        </div>
        <div>
          <dt className="text-faint">Date</dt>
          <dd className="mt-0.5 text-sm text-ink">{formatDateTime(scan.started_at_unix_ms)}</dd>
        </div>
        <div>
          <dt className="text-faint">Durée</dt>
          <dd className="mt-0.5 text-sm text-ink">{formatDuration(scan.elapsed_ms)}</dd>
        </div>
        <div>
          <dt className="text-faint">Ports sélectionnés</dt>
          <dd className="mt-0.5 text-sm text-ink">{scan.selected_ports.length}</dd>
        </div>
        <div>
          <dt className="text-faint">Ports observés</dt>
          <dd className="mt-0.5 text-sm text-ink">{scan.ports.length}</dd>
        </div>
        <div>
          <dt className="text-faint">Délai par port</dt>
          <dd className="mt-0.5 text-sm text-ink">{scan.timeout_ms} ms</dd>
        </div>
        <div>
          <dt className="text-faint">Concurrence</dt>
          <dd className="mt-0.5 text-sm text-ink">{scan.max_concurrency}</dd>
        </div>
        <div>
          <dt className="text-faint">Ports ouverts</dt>
          <dd className="mt-0.5 text-sm font-medium text-mint">{openPorts}</dd>
        </div>
      </dl>

      <div>
        <p className="mb-2 text-[11px] font-medium uppercase tracking-wider text-faint">
          Observations de ports ({scan.ports.length})
        </p>
        {scan.ports.length === 0 ? (
          <p className="rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-6 text-center text-sm text-muted">
            Aucune observation enregistrée pour ce scan.
          </p>
        ) : (
          <div className="max-h-80 overflow-auto rounded-xl border border-line">
            <table className="w-full border-collapse text-left">
              <thead className="sticky top-0 z-10 bg-panel-strong">
                <tr>
                  <th className="table-head">Port</th>
                  <th className="table-head">Statut</th>
                  <th className="table-head text-right">Durée</th>
                </tr>
              </thead>
              <tbody>
                {scan.ports.map((port) => (
                  <tr
                    key={port.port}
                    className={port.status === 'Open' ? 'bg-mint/5' : undefined}
                  >
                    <td className="table-cell mono py-2.5">{port.port}</td>
                    <td className="table-cell py-2.5">
                      <PortStatusBadge status={port.status} />
                    </td>
                    <td className="table-cell mono py-2.5 text-right text-muted">
                      {port.elapsed_ms} ms
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {scan.selected_ports.length > 0 && (
        <div>
          <p className="mb-1.5 text-[11px] font-medium uppercase tracking-wider text-faint">
            Ports sélectionnés
          </p>
          <p className="mono break-words rounded-xl border border-line bg-canvas/60 px-3.5 py-2.5 text-xs leading-relaxed text-muted">
            {truncatePorts(scan.selected_ports, 80)}
          </p>
        </div>
      )}
    </div>
  );
}

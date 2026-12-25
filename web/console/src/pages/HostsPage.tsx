import { useCallback, useEffect, useState } from 'react';
import { ExternalLink, RefreshCw, Search, Server } from 'lucide-react';
import {
  EmptyState,
  ErrorBanner,
  InfoBanner,
  Pill,
  Spinner,
} from '../components/ui';
import { errorMessage, listHosts } from '../lib/api';
import {
  availabilityLabel,
  availabilityTone,
  formatDateTime,
  kindLabel,
  observedStateLabel,
  observedStateTone,
  shortId,
  truncatePorts,
} from '../lib/format';
import { Link } from '../lib/router';
import type { HostExplorerRow } from '../types';

export function HostsPage() {
  const [query, setQuery] = useState('');
  const [rows, setRows] = useState<HostExplorerRow[]>([]);
  const [note, setNote] = useState('');
  const [examined, setExamined] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async (search: string) => {
    setLoading(true);
    setError(null);
    try {
      const response = await listHosts(300, search.trim());
      setRows(response.hosts);
      setNote(response.note);
      setExamined(response.scans_examined);
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => void load(query), 250);
    return () => window.clearTimeout(timer);
  }, [query, load]);

  return (
    <div className="space-y-5">
      <InfoBanner tone="info">
        Vue dérivée des scans persistés localement : disponibilité observée, ports, compteurs de
        services et de scripts. Aucune collecte externe n’est effectuée ici.
      </InfoBanner>

      <section className="card p-4">
        <div className="flex flex-wrap items-center gap-3">
          <div className="relative min-w-[220px] flex-1">
            <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-faint" aria-hidden="true" />
            <input
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Filtrer par IP, hostname, MAC, type de scan…"
              className="input pl-9"
              aria-label="Rechercher un hôte"
            />
          </div>
          <button type="button" className="btn-sm btn-secondary" onClick={() => void load(query)}>
            <RefreshCw className="size-3.5" aria-hidden="true" />
            Actualiser
          </button>
          <span className="text-xs text-faint">{examined} scan(s) examiné(s)</span>
        </div>
      </section>

      {error && <ErrorBanner message={error} onRetry={() => void load(query)} />}

      {loading && rows.length === 0 ? (
        <div className="card flex items-center justify-center gap-2 p-10 text-sm text-muted">
          <Spinner /> Chargement des hôtes…
        </div>
      ) : rows.length === 0 ? (
        <EmptyState
          icon={<Server className="size-5" aria-hidden="true" />}
          title="Aucun hôte observé"
          description="Lancez une découverte ou un scan pour alimenter cette vue. Les résultats des scans existants apparaissent automatiquement."
          action={<Link to="/network/scanner" className="btn btn-primary">Ouvrir le scanner réseau</Link>}
        />
      ) : (
        <div className="space-y-3">
          {rows.map((row) => (
            <article key={`${row.scan_id}-${row.ip}`} className="card p-4 sm:p-5">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="mono text-sm font-semibold text-ink">{row.ip}</span>
                    {row.hostname && <span className="text-sm text-muted">{row.hostname}</span>}
                    <Pill tone={availabilityTone(row.availability)}>{availabilityLabel(row.availability)}</Pill>
                  </div>
                  <p className="mt-1 text-[11px] text-faint">
                    {kindLabel(row.scan_kind)} · {formatDateTime(row.scan_started_at_unix_ms)} · scan{' '}
                    <span className="mono">{shortId(row.scan_id)}</span>
                    {row.mac ? ` · MAC ${row.mac}` : ''}
                  </p>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <Link to={`/history?scan=${row.scan_id}`} className="btn-sm btn-secondary">
                    <ExternalLink className="size-3.5" aria-hidden="true" />
                    Détail du scan
                  </Link>
                  <Link to={`/reports?scan=${row.scan_id}`} className="btn-sm btn-ghost">
                    Rapport
                  </Link>
                </div>
              </div>

              <div className="mt-4 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                <div className="rounded-xl border border-line bg-canvas/40 p-3">
                  <p className="text-[10px] uppercase tracking-wider text-faint">Ports ouverts</p>
                  <p className="mono mt-1 text-sm text-mint">{row.open_ports.length > 0 ? truncatePorts(row.open_ports, 12) : '—'}</p>
                </div>
                <div className="rounded-xl border border-line bg-canvas/40 p-3">
                  <p className="text-[10px] uppercase tracking-wider text-faint">Services détectés</p>
                  <p className="mt-1 text-sm text-ink">{row.services_count}</p>
                </div>
                <div className="rounded-xl border border-line bg-canvas/40 p-3">
                  <p className="text-[10px] uppercase tracking-wider text-faint">Scripts exécutés</p>
                  <p className="mt-1 text-sm text-ink">{row.scripts_count}</p>
                </div>
                <div className="rounded-xl border border-line bg-canvas/40 p-3">
                  <p className="text-[10px] uppercase tracking-wider text-faint">Empreinte OS</p>
                  <p className="mt-1 text-sm text-ink">{row.has_os ? 'Estimation disponible' : 'Non observée'}</p>
                </div>
              </div>

              {row.ports.length > 0 && (
                <div className="mt-3 flex flex-wrap gap-1.5">
                  {row.ports.slice(0, 24).map((port) => (
                    <span
                      key={`${port.port}-${port.protocol ?? 'tcp'}-${port.state ?? port.status ?? ''}`}
                      className="mono inline-flex items-center gap-1 rounded-lg border border-line bg-panel-strong/70 px-2 py-0.5 text-[11px] text-muted"
                    >
                      {port.port}/{port.protocol ?? 'tcp'}
                      <span className={observedStateTone(port.state) === 'mint' ? 'text-mint' : observedStateTone(port.state) === 'warning' ? 'text-warning' : 'text-faint'}>
                        {observedStateLabel(port.state ?? port.status)}
                      </span>
                    </span>
                  ))}
                  {row.ports.length > 24 && <span className="text-[11px] text-faint">+{row.ports.length - 24}</span>}
                </div>
              )}
            </article>
          ))}
        </div>
      )}

      {note && <p className="text-[11px] leading-relaxed text-faint">{note}</p>}
    </div>
  );
}

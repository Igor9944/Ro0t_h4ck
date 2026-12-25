import { useCallback, useEffect, useState } from 'react';
import { Boxes, ExternalLink, RefreshCw, Search } from 'lucide-react';
import {
  EmptyState,
  ErrorBanner,
  InfoBanner,
  Pill,
  Spinner,
} from '../components/ui';
import { errorMessage, listServices } from '../lib/api';
import { formatDateTime, kindLabel, shortId } from '../lib/format';
import { Link } from '../lib/router';
import type { ServiceExplorerRow } from '../types';

export function ServicesPage() {
  const [query, setQuery] = useState('');
  const [rows, setRows] = useState<ServiceExplorerRow[]>([]);
  const [note, setNote] = useState('');
  const [examined, setExamined] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async (search: string) => {
    setLoading(true);
    setError(null);
    try {
      const response = await listServices(300, search.trim());
      setRows(response.services);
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
        Services identifiés par heuristiques passives sur les ports observés (bannières, ports
        typiques). Le niveau de confiance et la méthode sont affichés ; aucune conclusion absolue
        n’est tirée d’une bannière seule.
      </InfoBanner>

      <section className="card p-4">
        <div className="flex flex-wrap items-center gap-3">
          <div className="relative min-w-[220px] flex-1">
            <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-faint" aria-hidden="true" />
            <input
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Filtrer par hôte, port, service, produit, version…"
              className="input pl-9"
              aria-label="Rechercher un service"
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
          <Spinner /> Chargement des services…
        </div>
      ) : rows.length === 0 ? (
        <EmptyState
          icon={<Boxes className="size-5" aria-hidden="true" />}
          title="Aucun service détecté"
          description="Lancez un scan avec détection de services (ou un scan complet) pour identifier les services exposés."
          action={<Link to="/network/scanner" className="btn btn-primary">Ouvrir le scanner réseau</Link>}
        />
      ) : (
        <div className="grid gap-3 lg:grid-cols-2">
          {rows.map((row) => (
            <article key={`${row.scan_id}-${row.host}-${row.port}-${row.protocol}-${row.method}`} className="card p-4">
              <div className="flex flex-wrap items-start justify-between gap-2">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="mono text-sm font-semibold text-mint">{row.host}:{row.port}</span>
                    <Pill tone="muted">{row.protocol}</Pill>
                    <Pill tone={row.confidence >= 70 ? 'mint' : row.confidence >= 40 ? 'info' : 'warning'}>
                      Confiance {row.confidence}%
                    </Pill>
                  </div>
                  <p className="mt-1.5 text-sm text-ink">
                    {row.name || 'Service non identifié'}
                    {row.product ? ` · ${row.product}` : ''}
                    {row.version ? ` ${row.version}` : ''}
                  </p>
                  {row.extra_info && <p className="mt-0.5 text-xs text-muted">{row.extra_info}</p>}
                  <p className="mt-1 text-[11px] text-faint">
                    Méthode {row.method} · {kindLabel(row.scan_kind)} · {formatDateTime(row.scan_started_at_unix_ms)} · scan {shortId(row.scan_id)}
                  </p>
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  <Link to={`/history?scan=${row.scan_id}`} className="icon-btn size-8" title="Détail du scan" aria-label="Détail du scan">
                    <ExternalLink className="size-3.5" />
                  </Link>
                </div>
              </div>
              {row.banner && (
                <pre className="mono mt-3 max-h-28 overflow-auto whitespace-pre-wrap break-words rounded-xl border border-line bg-canvas/60 px-3 py-2 text-[11px] leading-relaxed text-muted">
                  {row.banner}
                </pre>
              )}
            </article>
          ))}
        </div>
      )}

      {note && <p className="text-[11px] leading-relaxed text-faint">{note}</p>}
    </div>
  );
}

import { useCallback, useEffect, useState } from 'react';
import {
  Download,
  FileText,
  History,
  Play,
  RefreshCw,
  ShieldCheck,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import { errorMessage, fetchReport, getScan, listScanResults, type ReportFile } from '../lib/api';
import { cx } from '../lib/cx';
import {
  formatBytes,
  formatDateTime,
  kindLabel,
  outcomeStateLabel,
  outcomeStateTone,
  shortId,
} from '../lib/format';
import { Link, useRouter } from '../lib/router';
import { EmptyState, ErrorBanner, Pill, Spinner } from '../components/ui';
import type { ReportFormat, ScanDetail, ScanResultRow } from '../types';

const FORMATS: { value: ReportFormat; label: string; hint: string }[] = [
  { value: 'text', label: 'Texte', hint: 'Texte brut lisible' },
  { value: 'json', label: 'JSON', hint: 'JSON structuré complet' },
  { value: 'html', label: 'HTML', hint: 'HTML sandboxé' },
  { value: 'xml', label: 'XML', hint: 'XML structuré' },
  { value: 'normal', label: 'Normal (style Nmap)', hint: 'Sortie texte inspirée du format normal Nmap' },
  { value: 'grepable', label: 'Grepable (style Nmap)', hint: 'Sortie texte inspirée du format grepable Nmap' },
  { value: 'csv', label: 'CSV', hint: 'Tableau CSV des hôtes et ports' },
];

export function ReportsPage() {
  const { notify } = useConsole();
  const { search, navigate } = useRouter();
  const queryScanId = new URLSearchParams(search).get('scan');

  const [scans, setScans] = useState<ScanResultRow[]>([]);
  const [scansLoading, setScansLoading] = useState(true);
  const [scansError, setScansError] = useState<string | null>(null);
  const [scansReload, setScansReload] = useState(0);

  const [format, setFormat] = useState<ReportFormat>('text');
  const [host, setHost] = useState('');
  const [detail, setDetail] = useState<ScanDetail | null>(null);
  const [report, setReport] = useState<ReportFile | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [downloading, setDownloading] = useState(false);
  const [reload, setReload] = useState(0);

  const selectedId = queryScanId ?? scans[0]?.id ?? null;
  const selectedScan = selectedId ? (scans.find((scan) => scan.id === selectedId) ?? null) : null;
  const queryScanMissing = Boolean(queryScanId && !scansLoading && !selectedScan);

  useEffect(() => {
    let active = true;
    setScansLoading(true);
    setScansError(null);
    listScanResults({ limit: 200 })
      .then((rows) => {
        if (active) {
          setScans(rows);
          setScansLoading(false);
        }
      })
      .catch((loadError: unknown) => {
        if (active) {
          setScansError(errorMessage(loadError));
          setScansLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [scansReload]);

  useEffect(() => {
    setHost('');
  }, [selectedId]);

  useEffect(() => {
    if (!selectedId) {
      setDetail(null);
      return;
    }
    let active = true;
    getScan(selectedId)
      .then((scan) => {
        if (active) setDetail(scan);
      })
      .catch(() => {
        if (active) setDetail(null);
      });
    return () => {
      active = false;
    };
  }, [selectedId, reload]);

  useEffect(() => {
    if (!selectedId) {
      setReport(null);
      setError(null);
      setLoading(false);
      return;
    }
    let active = true;
    setLoading(true);
    setError(null);
    setReport(null);
    fetchReport(selectedId, format, false, host || undefined)
      .then((file) => {
        if (active) {
          setReport(file);
          setLoading(false);
        }
      })
      .catch((fetchError: unknown) => {
        if (active) {
          setError(errorMessage(fetchError));
          setLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [selectedId, format, host, reload]);

  const refresh = useCallback(() => {
    setScansReload((value) => value + 1);
    setReload((value) => value + 1);
  }, []);

  const handleDownload = async () => {
    if (!selectedId || downloading) {
      return;
    }
    setDownloading(true);
    try {
      const file = await fetchReport(selectedId, format, true, host || undefined);
      const url = URL.createObjectURL(file.blob);
      const anchor = document.createElement('a');
      anchor.href = url;
      anchor.download = file.filename;
      document.body.appendChild(anchor);
      anchor.click();
      anchor.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1500);
      notify('success', `Rapport ${format.toUpperCase()} téléchargé : ${file.filename}`);
    } catch (downloadError) {
      notify('error', `Téléchargement impossible : ${errorMessage(downloadError)}`);
    } finally {
      setDownloading(false);
    }
  };

  if (scansLoading && scans.length === 0) {
    return (
      <div className="card flex items-center justify-center gap-2 py-16 text-sm text-muted">
        <Spinner className="size-4 text-mint" />
        Chargement des scans disponibles…
      </div>
    );
  }

  if (scansError && scans.length === 0) {
    return (
      <ErrorBanner
        message={`Impossible de charger les scans : ${scansError}`}
        onRetry={() => setScansReload((value) => value + 1)}
      />
    );
  }

  if (!selectedId) {
    return (
      <div className="space-y-5">
        <div className="rounded-xl border border-line bg-panel/60 px-4 py-3 text-xs leading-relaxed text-muted">
          <span className="font-medium text-ink">Rapports locaux.</span> Les rapports sont générés à
          la demande depuis les scans persistés en SQLite, au format texte, JSON, HTML, XML, normal,
          grepable ou CSV.
        </div>
        <EmptyState
          icon={<FileText className="size-5" aria-hidden="true" />}
          title="Aucun rapport disponible"
          description="Un rapport devient disponible dès qu’un scan a été enregistré dans l’historique. Lancez un scan pour commencer."
          action={
            <Link to="/network/scanner" className="btn btn-primary">
              <Play className="size-4" aria-hidden="true" />
              Ouvrir le scanner réseau
            </Link>
          }
        />
      </div>
    );
  }

  const hostOptions = detail ? detail.hosts.map((item) => item.ip) : [];
  const activeFormat = FORMATS.find((item) => item.value === format);

  return (
    <div className="space-y-5">
      <div className="rounded-xl border border-line bg-panel/60 px-4 py-3 text-xs leading-relaxed text-muted">
        <span className="font-medium text-ink">Rapports locaux.</span> Sélectionnez un scan, un
        format et éventuellement un hôte pour prévisualiser le rapport. Le téléchargement est
        produit par le backend local à partir des données SQLite.
      </div>

      {scansError && (
        <div className="rounded-xl border border-warning/30 bg-warning/10 px-4 py-3 text-xs text-warning">
          Actualisation de la liste impossible : {scansError}
        </div>
      )}

      <section className="card space-y-4 p-5">
        <div className="flex flex-wrap items-end gap-3">
          <div className="min-w-0 flex-1 basis-72">
            <label htmlFor="report-scan" className="label">
              Scan
            </label>
            <select
              id="report-scan"
              value={selectedId}
              onChange={(event) =>
                navigate(`/reports?scan=${encodeURIComponent(event.target.value)}`)
              }
              className="input text-xs sm:text-sm"
            >
              {queryScanMissing && (
                <option value={selectedId}>Scan {shortId(selectedId)} (hors des 200 derniers)</option>
              )}
              {scans.map((scan) => (
                <option key={scan.id} value={scan.id}>
                  {formatDateTime(scan.started_at_unix_ms)} · {scan.target} · {kindLabel(scan.kind)} ·{' '}
                  {outcomeStateLabel(scan.state)} · {shortId(scan.id)} · {scan.open_count} ouvert
                  {scan.open_count > 1 ? 's' : ''}
                </option>
              ))}
            </select>
          </div>

          <div className="min-w-[12rem]">
            <label htmlFor="report-host" className="label">
              Hôte (optionnel)
            </label>
            <select
              id="report-host"
              value={host}
              onChange={(event) => setHost(event.target.value)}
              className="input text-xs sm:text-sm"
              disabled={hostOptions.length === 0}
            >
              <option value="">Tous les hôtes</option>
              {hostOptions.map((ip) => (
                <option key={ip} value={ip}>{ip}</option>
              ))}
            </select>
          </div>

          <div className="flex flex-wrap items-end gap-2">
            <button
              type="button"
              className="icon-btn"
              onClick={refresh}
              title="Régénérer l’aperçu"
              aria-label="Régénérer l’aperçu"
              disabled={loading}
            >
              <RefreshCw className={cx('size-4', loading && 'animate-spin')} aria-hidden="true" />
            </button>
            <button
              type="button"
              className="btn btn-primary px-3.5 py-2.5 text-xs"
              onClick={() => void handleDownload()}
              disabled={downloading || loading}
            >
              {downloading ? <Spinner className="size-4" /> : <Download className="size-4" aria-hidden="true" />}
              {downloading ? 'Téléchargement…' : `Télécharger (${format})`}
            </button>
          </div>
        </div>

        <div>
          <span className="label">Format</span>
          <div className="flex flex-wrap gap-1.5" role="group" aria-label="Format du rapport">
            {FORMATS.map((item) => (
              <button
                key={item.value}
                type="button"
                aria-pressed={format === item.value}
                title={item.hint}
                onClick={() => setFormat(item.value)}
                className={cx(
                  'rounded-lg border px-3 py-1.5 text-xs font-medium transition',
                  format === item.value
                    ? 'border-mint/40 bg-mint/15 text-mint'
                    : 'border-line bg-canvas/50 text-muted hover:border-line-strong hover:text-ink',
                )}
              >
                {item.label}
              </button>
            ))}
          </div>
          {activeFormat && <p className="mt-1.5 text-[11px] text-faint">{activeFormat.hint}</p>}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-line bg-canvas/45 px-3.5 py-3">
          <div className="flex flex-wrap items-center gap-2">
            {selectedScan ? (
              <>
                <span className="mono text-xs font-medium text-ink">{selectedScan.kind === 'host_discovery' || selectedScan.kind === 'complete_scan' ? selectedScan.target_spec : selectedScan.target}</span>
                <Pill tone={outcomeStateTone(selectedScan.state)}>{outcomeStateLabel(selectedScan.state)}</Pill>
                <Pill tone="info">{kindLabel(selectedScan.kind)}</Pill>
                <span className="text-xs text-muted">
                  {selectedScan.open_count} port{selectedScan.open_count > 1 ? 's' : ''} ouvert
                  {selectedScan.open_count > 1 ? 's' : ''} · {shortId(selectedScan.id)}
                  {host ? ` · hôte ${host}` : ''}
                </span>
              </>
            ) : (
              <span className="text-xs text-muted">
                Scan {shortId(selectedId)} · résumé hors des 200 derniers scans chargés
              </span>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-3 text-[11px] text-faint">
            {report && (
              <>
                <span className="mono">{report.filename}</span>
                <span>{formatBytes(report.blob.size)}</span>
                <span>{report.contentType}</span>
              </>
            )}
            <Link
              to={`/history?scan=${selectedId}`}
              className="inline-flex items-center gap-1 text-muted transition hover:text-mint"
            >
              <History className="size-3.5" aria-hidden="true" />
              Détail du scan
            </Link>
          </div>
        </div>
      </section>

      <section className="card overflow-hidden">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line px-5 py-3.5">
          <h2 className="text-sm font-semibold text-ink">Aperçu du rapport</h2>
          <span className="pill border-line bg-panel-strong/70 text-muted">
            {activeFormat?.label ?? format}
          </span>
        </div>

        <div className="p-4 sm:p-5">
          {loading ? (
            <div className="flex items-center justify-center gap-2 py-16 text-sm text-muted">
              <Spinner className="size-4 text-mint" />
              Génération de l’aperçu {format.toUpperCase()}…
            </div>
          ) : error ? (
            <ErrorBanner
              message={`Impossible de générer le rapport : ${error}`}
              onRetry={() => setReload((value) => value + 1)}
            />
          ) : report ? (
            format === 'html' ? (
              <iframe
                title="Aperçu du rapport HTML"
                sandbox=""
                srcDoc={report.text}
                className="h-[65vh] min-h-[420px] w-full rounded-xl border border-line bg-white"
              />
            ) : (
              <pre className="code-block max-h-[65vh] whitespace-pre-wrap break-words text-[11px] sm:text-xs">
                {report.text}
              </pre>
            )
          ) : (
            <p className="py-10 text-center text-sm text-muted">Aucun aperçu disponible.</p>
          )}
        </div>
      </section>

      <div className="flex flex-wrap items-center justify-between gap-3 text-xs text-faint">
        <p className="flex items-start gap-2 leading-relaxed">
          <ShieldCheck className="mt-0.5 size-3.5 shrink-0 text-mint/70" aria-hidden="true" />
          Le rapport est généré localement à partir de SQLite. L’aperçu HTML est rendu dans une
          iframe sandboxée sans exécution de script. Les formats normal et grepable sont des sorties
          inspirées de Nmap, pas une compatibilité Nmap complète.
        </p>
        <button type="button" className="btn-sm btn-ghost" onClick={refresh}>
          <RefreshCw className="size-3.5" aria-hidden="true" />
          Actualiser
        </button>
      </div>
    </div>
  );
}

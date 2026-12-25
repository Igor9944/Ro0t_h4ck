import { useEffect, useState } from 'react';
import {
  Download,
  FileText,
  History,
  Play,
  RefreshCw,
  ShieldCheck,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import { errorMessage, fetchReport, type ReportFile } from '../lib/api';
import { cx } from '../lib/cx';
import {
  formatBytes,
  formatDateTime,
  profileLabel,
  scanStateLabel,
  shortId,
} from '../lib/format';
import { Link, useRouter } from '../lib/router';
import { EmptyState, ErrorBanner, ScanStateBadge, Spinner } from '../components/ui';

type ReportFormat = 'text' | 'json' | 'html';

const FORMATS: { value: ReportFormat; label: string }[] = [
  { value: 'text', label: 'Texte' },
  { value: 'json', label: 'JSON' },
  { value: 'html', label: 'HTML' },
];

export function ReportsPage() {
  const { scans, notify, refreshScans } = useConsole();
  const { search, navigate } = useRouter();
  const queryScanId = new URLSearchParams(search).get('scan');

  const [format, setFormat] = useState<ReportFormat>('text');
  const [report, setReport] = useState<ReportFile | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [downloading, setDownloading] = useState(false);
  const [reload, setReload] = useState(0);

  const selectedId = queryScanId ?? scans[0]?.id ?? null;
  const selectedScan = selectedId ? (scans.find((scan) => scan.id === selectedId) ?? null) : null;
  const queryScanMissing = Boolean(queryScanId && !scans.some((scan) => scan.id === queryScanId));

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
    fetchReport(selectedId, format, false)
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
  }, [selectedId, format, reload]);

  const handleDownload = async () => {
    if (!selectedId || downloading) {
      return;
    }
    setDownloading(true);
    try {
      const file = await fetchReport(selectedId, format, true);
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

  if (!selectedId) {
    return (
      <div className="space-y-5">
        <div className="rounded-xl border border-line bg-panel/60 px-4 py-3 text-xs leading-relaxed text-muted">
          <span className="font-medium text-ink">Rapports locaux.</span> Les rapports sont générés à
          la demande depuis les scans persistés en SQLite, au format Texte, JSON ou HTML.
        </div>
        <EmptyState
          icon={<FileText className="size-5" aria-hidden="true" />}
          title="Aucun rapport disponible"
          description="Un rapport devient disponible dès qu’un scan a été enregistré dans l’historique. Lancez un scan loopback pour commencer."
          action={
            <Link to="/port-scanner" className="btn btn-primary">
              <Play className="size-4" aria-hidden="true" />
              Lancer un scan loopback
            </Link>
          }
        />
      </div>
    );
  }

  return (
    <div className="space-y-5">
      <div className="rounded-xl border border-line bg-panel/60 px-4 py-3 text-xs leading-relaxed text-muted">
        <span className="font-medium text-ink">Rapports locaux.</span> Sélectionnez un scan puis un
        format pour prévisualiser le rapport. Le téléchargement est produit par le backend local à
        partir des données SQLite.
      </div>

      <section className="card space-y-4 p-5">
        <div className="flex flex-wrap items-end justify-between gap-3">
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
                  {formatDateTime(scan.started_at_unix_ms)} · {scan.target} ·{' '}
                  {profileLabel(scan.profile)} · {shortId(scan.id)} · {scan.open_count} ouvert
                  {scan.open_count > 1 ? 's' : ''}
                </option>
              ))}
            </select>
          </div>

          <div className="flex flex-wrap items-end gap-2">
            <div>
              <span className="label">Format</span>
              <div
                className="inline-flex rounded-xl border border-line bg-canvas/60 p-1"
                role="group"
                aria-label="Format du rapport"
              >
                {FORMATS.map((item) => (
                  <button
                    key={item.value}
                    type="button"
                    aria-pressed={format === item.value}
                    onClick={() => setFormat(item.value)}
                    className={cx(
                      'rounded-lg px-3 py-1.5 text-xs font-medium transition',
                      format === item.value
                        ? 'bg-mint/15 text-mint'
                        : 'text-muted hover:text-ink',
                    )}
                  >
                    {item.label}
                  </button>
                ))}
              </div>
            </div>

            <button
              type="button"
              className="icon-btn"
              onClick={() => setReload((value) => value + 1)}
              title="Régénérer l’aperçu"
              aria-label="Régénérer l’aperçu"
              disabled={loading}
            >
              <RefreshCw
                className={cx('size-4', loading && 'animate-spin')}
                aria-hidden="true"
              />
            </button>

            <button
              type="button"
              className="btn btn-primary px-3.5 py-2.5 text-xs"
              onClick={() => void handleDownload()}
              disabled={downloading || loading}
            >
              {downloading ? (
                <Spinner className="size-4" />
              ) : (
                <Download className="size-4" aria-hidden="true" />
              )}
              {downloading ? 'Téléchargement…' : `Télécharger (${format === 'text' ? 'txt' : format})`}
            </button>
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-line bg-canvas/45 px-3.5 py-3">
          <div className="flex flex-wrap items-center gap-2">
            {selectedScan ? (
              <>
                <span className="mono text-xs font-medium text-ink">{selectedScan.target}</span>
                <ScanStateBadge state={selectedScan.state} />
                <span className="text-xs text-muted">
                  {profileLabel(selectedScan.profile)} · {selectedScan.open_count} port
                  {selectedScan.open_count > 1 ? 's' : ''} ouvert
                  {selectedScan.open_count > 1 ? 's' : ''} · {shortId(selectedScan.id)}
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

        {selectedScan && (
          <p className="text-[11px] text-faint">
            Démarré le {formatDateTime(selectedScan.started_at_unix_ms)} · état{' '}
            {scanStateLabel(selectedScan.state)} · délai {selectedScan.timeout_ms} ms ·
            concurrence {selectedScan.max_concurrency}
          </p>
        )}
      </section>

      <section className="card overflow-hidden">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line px-5 py-3.5">
          <h2 className="text-sm font-semibold text-ink">Aperçu du rapport</h2>
          <span className="pill border-line bg-panel-strong/70 text-muted">
            {format === 'html' ? 'HTML sandboxé' : format === 'json' ? 'JSON' : 'Texte brut'}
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
          iframe sandboxée sans exécution de script.
        </p>
        <button
          type="button"
          className="btn-sm btn-ghost"
          onClick={() => void refreshScans()}
        >
          <RefreshCw className="size-3.5" aria-hidden="true" />
          Actualiser la liste des scans
        </button>
      </div>
    </div>
  );
}

import { useEffect, useState } from 'react';
import { Power, Square, Terminal, TriangleAlert } from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import { ApiError, errorMessage } from '../lib/api';
import {
  isJobActive,
  jobProfileName,
  progressPercent,
  shortId,
  targetLabel,
} from '../lib/format';
import { CopyButton, JobStatusBadge, Modal, Spinner } from './ui';

export function QuitDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { jobs, cancelJob, performShutdown, refreshJobs } = useConsole();
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const activeJobs = jobs.filter((job) => isJobActive(job.status));
  const hasActive = activeJobs.length > 0;

  useEffect(() => {
    if (open) {
      setError(null);
      setBusy(null);
    }
  }, [open]);

  const handleClose = () => {
    if (busy === null) {
      onClose();
    }
  };

  const handleCancel = async (id: string) => {
    setBusy(`cancel:${id}`);
    setError(null);
    await cancelJob(id);
    setBusy(null);
  };

  const handleShutdown = async (force: boolean) => {
    setBusy(force ? 'force' : 'quit');
    setError(null);
    try {
      await performShutdown(force);
    } catch (shutdownError) {
      if (shutdownError instanceof ApiError && shutdownError.status === 409) {
        setError(
          `Des tâches sont encore actives (${
            shutdownError.activeJobs ?? activeJobs.length
          }). Annulez-les ci-dessous ou utilisez « Interrompre et quitter ».`,
        );
        void refreshJobs();
      } else {
        setError(errorMessage(shutdownError));
      }
      setBusy(null);
    }
  };

  const command = hasActive ? 'ro0t stop --force' : 'ro0t stop';

  return (
    <Modal
      open={open}
      onClose={handleClose}
      title="Quitter Ro0t"
      description="Fermer la console locale et arrêter proprement le serveur."
      maxWidth="max-w-xl"
      footer={
        <>
          <button type="button" className="btn btn-secondary" onClick={handleClose} disabled={busy !== null}>
            Rester dans la console
          </button>
          <button
            type="button"
            className="btn btn-danger"
            onClick={() => void handleShutdown(hasActive)}
            disabled={busy !== null}
          >
            {busy === 'quit' || busy === 'force' ? (
              <Spinner className="size-4" />
            ) : hasActive ? (
              <TriangleAlert className="size-4" aria-hidden="true" />
            ) : (
              <Power className="size-4" aria-hidden="true" />
            )}
            {busy === 'force'
              ? 'Interruption en cours…'
              : busy === 'quit'
                ? 'Arrêt en cours…'
                : hasActive
                  ? 'Interrompre et quitter'
                  : 'Quitter Ro0t'}
          </button>
        </>
      }
    >
      <div className="space-y-5">
        {hasActive ? (
          <div className="rounded-xl border border-warning/35 bg-warning/10 p-4">
            <div className="flex items-start gap-2.5 text-sm text-warning">
              <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
              <div>
                <p className="font-medium">
                  {activeJobs.length} tâche{activeJobs.length > 1 ? 's' : ''} active
                  {activeJobs.length > 1 ? 's' : ''} en cours
                </p>
                <p className="mt-1 text-xs leading-relaxed text-warning/85">
                  Quitter maintenant interrompra ces tâches. Pour un arrêt propre, annulez-les
                  ci-dessous puis cliquez sur « Quitter Ro0t ».
                </p>
              </div>
            </div>
            <div className="mt-3 space-y-2">
              {activeJobs.map((job) => (
                <div
                  key={job.id}
                  className="flex items-center justify-between gap-3 rounded-xl border border-line bg-canvas/70 px-3.5 py-3"
                >
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="mono text-xs font-medium text-ink">{shortId(job.id)}</span>
                      <JobStatusBadge status={job.status} />
                    </div>
                    <p className="mt-1 truncate text-xs text-muted">
                      {targetLabel(job)} · {jobProfileName(job)} · {progressPercent(job)} %
                    </p>
                  </div>
                  <button
                    type="button"
                    className="btn-sm btn-secondary shrink-0"
                    onClick={() => void handleCancel(job.id)}
                    disabled={busy !== null || job.status === 'cancelling'}
                  >
                    {busy === `cancel:${job.id}` ? (
                      <Spinner className="size-3.5" />
                    ) : (
                      <Square className="size-3.5" aria-hidden="true" />
                    )}
                    Annuler la tâche
                  </button>
                </div>
              ))}
            </div>
          </div>
        ) : (
          <div className="rounded-xl border border-mint/25 bg-mint/10 px-4 py-3 text-sm text-mint">
            Aucune tâche active. Le serveur local peut s’arrêter immédiatement et proprement.
          </div>
        )}

        <div className="space-y-2 text-sm leading-relaxed text-muted">
          <p>
            L’arrêt ferme le serveur local, invalide le jeton de session et supprime le fichier
            d’exécution. Les scans et l’historique restent enregistrés dans SQLite.
          </p>
          <p>
            Vous pouvez aussi arrêter la console depuis le terminal avec{' '}
            <code className="mono text-ink">ro0t stop</code> (ou{' '}
            <code className="mono text-ink">ro0t stop --force</code> pour interrompre les tâches
            actives), ou avec <kbd className="mono text-ink">Ctrl+C</kbd> dans le terminal qui
            héberge la console.
          </p>
        </div>

        <div className="flex items-center justify-between gap-3 rounded-xl border border-line bg-canvas/60 px-3.5 py-2.5">
          <div className="flex min-w-0 items-center gap-2.5">
            <Terminal className="size-4 shrink-0 text-mint" aria-hidden="true" />
            <code className="mono truncate text-sm text-mint">{command}</code>
          </div>
          <CopyButton value={command} label="Copier la commande d’arrêt" />
        </div>

        {error && (
          <div
            role="alert"
            className="rounded-xl border border-danger/35 bg-danger/10 px-4 py-3 text-sm text-danger"
          >
            {error}
          </div>
        )}
      </div>
    </Modal>
  );
}

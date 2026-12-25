import { useState } from 'react';
import { Power, RefreshCw, ShieldCheck, Terminal, WifiOff } from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import { CopyButton } from './ui';

export function DisconnectedScreen() {
  const { retryConnection } = useConsole();
  const [retrying, setRetrying] = useState(false);

  const handleRetry = () => {
    setRetrying(true);
    retryConnection();
    window.setTimeout(() => setRetrying(false), 2000);
  };

  return (
    <div className="flex min-h-screen items-center justify-center px-4 py-10">
      <div className="card-strong w-full max-w-lg animate-slide-up p-7 shadow-glow sm:p-8">
        <div className="mb-5 flex size-12 items-center justify-center rounded-2xl border border-warning/30 bg-warning/10 text-warning">
          <WifiOff className="size-5" aria-hidden="true" />
        </div>
        <h1 className="text-xl font-semibold text-ink">Connexion à la console interrompue</h1>
        <p className="mt-2 text-sm leading-relaxed text-muted">
          Le serveur local ne répond plus. Il a probablement été arrêté depuis le terminal
          (<code className="mono text-ink">ro0t stop</code> ou Ctrl+C) ou le processus a été fermé.
        </p>

        <div className="mt-6 space-y-3 rounded-xl border border-line bg-canvas/60 p-4">
          <p className="flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-muted">
            <Terminal className="size-3.5 text-mint" aria-hidden="true" />
            Pour relancer la console
          </p>
          <div className="flex items-center justify-between gap-3 rounded-lg border border-line bg-panel px-3 py-2">
            <code className="mono text-sm text-mint">ro0t dashboard</code>
            <CopyButton value="ro0t dashboard" label="Copier la commande" />
          </div>
          <p className="text-xs leading-relaxed text-muted">
            Chaque lancement génère un nouveau jeton : rouvrez ensuite l’URL affichée dans le
            terminal. Si la console tourne encore, « Réessayer » rétablit la session.
          </p>
        </div>

        <div className="mt-6 flex flex-wrap items-center gap-2">
          <button
            type="button"
            className="btn btn-primary"
            onClick={handleRetry}
            disabled={retrying}
          >
            <RefreshCw className={`size-4 ${retrying ? 'animate-spin' : ''}`} aria-hidden="true" />
            {retrying ? 'Tentative de reconnexion…' : 'Réessayer la connexion'}
          </button>
        </div>

        <p className="mt-6 flex items-start gap-2 text-xs leading-relaxed text-faint">
          <ShieldCheck className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
          Aucune donnée n’est perdue : scans, tâches et préférences restent dans la base SQLite
          locale. Les tâches en cours au moment de l’arrêt sont marquées « Interrompue ».
        </p>
      </div>
    </div>
  );
}

export function ShutdownScreen({ cancelledJobs }: { cancelledJobs: number }) {
  return (
    <div className="flex min-h-screen items-center justify-center px-4 py-10">
      <div className="card-strong w-full max-w-lg animate-slide-up p-7 text-center shadow-glow sm:p-9">
        <div className="mx-auto mb-5 flex size-14 items-center justify-center rounded-2xl border border-mint/30 bg-mint/10 text-mint">
          <Power className="size-6" aria-hidden="true" />
        </div>
        <h1 className="text-xl font-semibold text-ink">Ro0t Security Console est arrêtée</h1>
        <p className="mt-2 text-sm leading-relaxed text-muted">
          Le serveur local a été arrêté proprement et le jeton de session a été invalidé.
          {cancelledJobs > 0 ? (
            <>
              {' '}
              <span className="text-warning">
                {cancelledJobs} tâche{cancelledJobs > 1 ? 's' : ''} active
                {cancelledJobs > 1 ? 's ont été interrompues' : ' a été interrompue'}.
              </span>
            </>
          ) : (
            ' Aucune tâche active n’a été interrompue.'
          )}
        </p>
        <p className="mt-3 text-sm text-muted">Vous pouvez fermer cet onglet en toute sécurité.</p>

        <div className="mt-7 rounded-xl border border-line bg-canvas/60 p-4 text-left">
          <p className="mb-2 flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-muted">
            <Terminal className="size-3.5 text-mint" aria-hidden="true" />
            Redémarrer plus tard
          </p>
          <div className="flex items-center justify-between gap-3 rounded-lg border border-line bg-panel px-3 py-2">
            <code className="mono text-sm text-mint">ro0t dashboard</code>
            <CopyButton value="ro0t dashboard" label="Copier la commande" />
          </div>
          <p className="mt-2 text-xs leading-relaxed text-muted">
            Le terminal qui hébergeait la console est revenu à l’invite de commandes. Les scans et
            l’historique restent disponibles au prochain démarrage.
          </p>
        </div>
      </div>
    </div>
  );
}

import { useEffect, useState, type FormEvent } from 'react';
import {
  Activity,
  ArrowRight,
  Database,
  KeyRound,
  Lock,
  ShieldCheck,
  Terminal,
  WifiOff,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import { getHealth } from '../lib/api';
import { BrandGlyph, RadarMotif } from './Brand';

export function LockScreen() {
  const { unlock, lockMessage } = useConsole();
  const [value, setValue] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [health, setHealth] = useState<'checking' | 'ok' | 'down'>('checking');
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    getHealth()
      .then((response) => {
        if (active) {
          setHealth('ok');
          setVersion(response.version);
        }
      })
      .catch(() => {
        if (active) {
          setHealth('down');
        }
      });
    return () => {
      active = false;
    };
  }, []);

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    if (busy) {
      return;
    }
    setError(null);
    if (!value.trim()) {
      setError('Collez l’URL affichée par `ro0t dashboard` ou son jeton de session.');
      return;
    }
    setBusy(true);
    const result = await unlock(value);
    if (!result.ok) {
      setError(result.error ?? 'Impossible de déverrouiller la console.');
      setBusy(false);
    }
  };

  return (
    <div className="relative isolate flex min-h-screen items-center justify-center overflow-hidden px-4 py-10">
      <div className="pointer-events-none absolute inset-x-0 top-0 -z-10 h-72 bg-gradient-to-b from-mint/10 to-transparent" />
      <RadarMotif className="-right-32 -top-32 -z-10 hidden size-[560px] opacity-60 lg:block" />
      <div className="relative grid w-full max-w-5xl items-center gap-10 lg:grid-cols-[1.05fr_0.95fr]">
        <section className="animate-fade-in space-y-8">
          <div className="flex items-center gap-3">
            <BrandGlyph pulse className="size-11" />
            <div>
              <p className="font-mono text-sm font-semibold tracking-wide text-ink">Ro0t_h4ck</p>
              <p className="text-xs text-muted">Security Console · Espace local persistant</p>
            </div>
          </div>

          <div className="space-y-4">
            <div className="pill border-mint/30 bg-mint/10 text-mint">
              <ShieldCheck className="size-3.5" aria-hidden="true" />
              Console locale · 127.0.0.1 uniquement
            </div>
            <h1 className="text-3xl font-semibold tracking-tight text-ink sm:text-4xl">
              Ro0t Security{' '}
              <span className="bg-gradient-to-r from-mint to-info bg-clip-text text-transparent">
                Console
              </span>
            </h1>
            <p className="max-w-xl text-sm leading-relaxed text-muted sm:text-base">
              Votre espace de travail local pour lancer des analyses loopback, suivre les tâches en
              arrière-plan et consulter les résultats persistés — sans jamais exposer vos données
              hors de la machine.
            </p>
          </div>

          <ul className="grid gap-3 sm:grid-cols-2">
            {[
              {
                icon: ShieldCheck,
                title: 'Périmètre loopback',
                text: 'Les sondes actives restent strictement sur 127.0.0.0/8 et ::1.',
              },
              {
                icon: KeyRound,
                title: 'Jeton par lancement',
                text: 'Chaque démarrage génère un jeton de session requis par l’API.',
              },
              {
                icon: Database,
                title: 'Persistance SQLite',
                text: 'Scans, tâches et préférences restent stockés localement.',
              },
              {
                icon: Activity,
                title: 'Tâches en arrière-plan',
                text: 'Progression en direct, annulation et récupération au redémarrage.',
              },
            ].map((item) => (
              <li
                key={item.title}
                className="card flex items-start gap-3 p-4 transition hover:border-line-strong"
              >
                <item.icon className="mt-0.5 size-4 shrink-0 text-mint" aria-hidden="true" />
                <div>
                  <p className="text-sm font-medium text-ink">{item.title}</p>
                  <p className="mt-0.5 text-xs leading-relaxed text-muted">{item.text}</p>
                </div>
              </li>
            ))}
          </ul>
        </section>

        <section className="card-strong animate-slide-up relative overflow-hidden p-6 shadow-glow sm:p-8">
          <div className="pointer-events-none absolute inset-x-0 top-0 h-px bg-gradient-to-r from-transparent via-mint/50 to-transparent" />
          <div className="mb-6 flex items-start gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-line-strong bg-elevated text-mint">
              <Lock className="size-4.5" aria-hidden="true" />
            </div>
            <div>
              <h2 className="text-lg font-semibold text-ink">Déverrouiller la console</h2>
              <p className="mt-1 text-sm text-muted">
                Collez l’URL complète affichée par <code className="mono text-mint">ro0t dashboard</code>{' '}
                ou son jeton de session.
              </p>
            </div>
          </div>

          <div
            className={`mb-5 flex items-center gap-2 rounded-xl border px-3.5 py-2.5 text-xs ${
              health === 'ok'
                ? 'border-mint/25 bg-mint/10 text-mint'
                : health === 'down'
                  ? 'border-danger/30 bg-danger/10 text-danger'
                  : 'border-line bg-panel text-muted'
            }`}
          >
            <span
              className={`size-1.5 rounded-full ${
                health === 'ok'
                  ? 'animate-pulse-soft bg-mint'
                  : health === 'down'
                    ? 'bg-danger'
                    : 'bg-faint'
              }`}
              aria-hidden="true"
            />
            {health === 'ok' && (
              <span>
                Console locale détectée{version ? ` · version ${version}` : ''}
              </span>
            )}
            {health === 'down' && (
              <span>
                Console injoignable. Lancez <code className="mono">ro0t dashboard</code> dans un
                terminal, puis rouvrez l’URL affichée.
              </span>
            )}
            {health === 'checking' && <span>Vérification de la console locale…</span>}
          </div>

          {lockMessage && (
            <div
              role="alert"
              className="mb-5 rounded-xl border border-warning/30 bg-warning/10 px-3.5 py-3 text-sm text-warning"
            >
              {lockMessage}
            </div>
          )}

          <form onSubmit={(event) => void handleSubmit(event)} className="space-y-4">
            <div>
              <label htmlFor="unlock-token" className="label">
                URL ou jeton de session
              </label>
              <input
                id="unlock-token"
                type="text"
                autoFocus
                autoComplete="off"
                spellCheck={false}
                value={value}
                onChange={(event) => setValue(event.target.value)}
                placeholder="http://127.0.0.1:3000/#ro0t_token=…"
                className="input mono text-xs sm:text-sm"
                aria-invalid={Boolean(error)}
                aria-describedby={error ? 'unlock-error' : undefined}
              />
            </div>

            {error && (
              <div
                id="unlock-error"
                role="alert"
                className="rounded-xl border border-danger/30 bg-danger/10 px-3.5 py-3 text-sm text-danger"
              >
                {error}
              </div>
            )}

            <button type="submit" className="btn btn-primary w-full" disabled={busy}>
              {busy ? (
                <>
                  <span className="size-4 animate-spin rounded-full border-2 border-[#03110c]/30 border-t-[#03110c]" />
                  Vérification…
                </>
              ) : (
                <>
                  Accéder à la console
                  <ArrowRight className="size-4" aria-hidden="true" />
                </>
              )}
            </button>
          </form>

          <div className="mt-6 space-y-3 border-t border-line pt-5 text-xs leading-relaxed text-muted">
            <p className="flex items-start gap-2">
              <Terminal className="mt-0.5 size-3.5 shrink-0 text-mint/80" aria-hidden="true" />
              <span>
                Dans votre terminal : <code className="mono text-ink">ro0t dashboard</code>, puis
                ouvrez l’URL <code className="mono text-ink">http://127.0.0.1:3000/#ro0t_token=…</code>{' '}
                qu’il affiche.
              </span>
            </p>
            <p className="flex items-start gap-2">
              <WifiOff className="mt-0.5 size-3.5 shrink-0 text-mint/80" aria-hidden="true" />
              <span>
                Le jeton n’est jamais envoyé à un service externe et change à chaque lancement. Il
                reste uniquement en mémoire de cet onglet.
              </span>
            </p>
          </div>
        </section>
      </div>
    </div>
  );
}

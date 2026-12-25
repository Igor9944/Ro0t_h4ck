import { CircleAlert, CircleCheck, Info, X } from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import { cx } from '../lib/cx';

export function ToastViewport() {
  const { toasts, dismissToast } = useConsole();
  if (toasts.length === 0) {
    return null;
  }
  return (
    <div
      className="pointer-events-none fixed right-4 top-20 z-[70] flex w-[min(380px,calc(100vw-2rem))] flex-col gap-2 sm:right-6"
      aria-live="polite"
      aria-atomic="false"
    >
      {toasts.map((toast) => {
        const tone =
          toast.kind === 'success'
            ? 'border-mint/35 bg-panel-strong text-ink'
            : toast.kind === 'error'
              ? 'border-danger/40 bg-panel-strong text-ink'
              : 'border-info/35 bg-panel-strong text-ink';
        const Icon =
          toast.kind === 'success' ? CircleCheck : toast.kind === 'error' ? CircleAlert : Info;
        const iconClass =
          toast.kind === 'success'
            ? 'text-mint'
            : toast.kind === 'error'
              ? 'text-danger'
              : 'text-info';
        return (
          <div
            key={toast.id}
            role={toast.kind === 'error' ? 'alert' : 'status'}
            className={cx(
              'pointer-events-auto flex animate-slide-up items-start gap-3 rounded-xl border px-3.5 py-3 shadow-glow',
              tone,
            )}
          >
            <Icon className={cx('mt-0.5 size-4 shrink-0', iconClass)} aria-hidden="true" />
            <p className="flex-1 text-sm leading-relaxed">{toast.message}</p>
            <button
              type="button"
              onClick={() => dismissToast(toast.id)}
              className="text-muted transition hover:text-ink"
              aria-label="Fermer la notification"
            >
              <X className="size-4" />
            </button>
          </div>
        );
      })}
    </div>
  );
}

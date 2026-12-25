import {
  useEffect,
  useState,
  type ReactNode,
} from 'react';
import { createPortal } from 'react-dom';
import { Check, Copy, LoaderCircle, TriangleAlert, X } from 'lucide-react';
import { cx } from '../lib/cx';
import {
  jobStatusLabel,
  jobStatusTone,
  portStatusLabel,
  portStatusTone,
  scanStateLabel,
  scanStateTone,
  type Tone,
} from '../lib/format';
import type { JobStatus, PortStatus, ScanLifecycle } from '../types';

const TONE_CLASSES: Record<Tone, string> = {
  mint: 'border-mint/30 bg-mint/10 text-mint',
  info: 'border-info/30 bg-info/10 text-info',
  warning: 'border-warning/30 bg-warning/10 text-warning',
  danger: 'border-danger/30 bg-danger/10 text-danger',
  muted: 'border-line-strong bg-panel-strong/80 text-muted',
};

const DOT_CLASSES: Record<Tone, string> = {
  mint: 'bg-mint',
  info: 'bg-info',
  warning: 'bg-warning',
  danger: 'bg-danger',
  muted: 'bg-faint',
};

export function Pill({
  tone = 'muted',
  children,
  dot = false,
  pulse = false,
  className,
}: {
  tone?: Tone;
  children: ReactNode;
  dot?: boolean;
  pulse?: boolean;
  className?: string;
}) {
  return (
    <span className={cx('pill', TONE_CLASSES[tone], className)}>
      {dot && (
        <span
          className={cx('size-1.5 rounded-full', DOT_CLASSES[tone], pulse && 'animate-pulse-soft')}
          aria-hidden="true"
        />
      )}
      {children}
    </span>
  );
}

export function JobStatusBadge({ status }: { status: JobStatus }) {
  const tone = jobStatusTone(status);
  return (
    <Pill tone={tone} dot pulse={status === 'running' || status === 'cancelling'}>
      {jobStatusLabel(status)}
    </Pill>
  );
}

export function ScanStateBadge({ state }: { state: ScanLifecycle }) {
  return <Pill tone={scanStateTone(state)}>{scanStateLabel(state)}</Pill>;
}

export function PortStatusBadge({ status }: { status: PortStatus }) {
  return <Pill tone={portStatusTone(status)}>{portStatusLabel(status)}</Pill>;
}

export function ProgressBar({ percent, active = false }: { percent: number; active?: boolean }) {
  const clamped = Math.max(0, Math.min(100, percent));
  return (
    <div
      className="h-2 w-full overflow-hidden rounded-full bg-canvas ring-1 ring-line/80"
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={clamped}
    >
      <div
        className={cx(
          'h-full rounded-full bg-gradient-to-r from-mint-dim to-mint transition-[width] duration-300 ease-out',
          active && 'shadow-[0_0_12px_rgba(82,242,176,0.45)]',
        )}
        style={{ width: `${clamped}%` }}
      />
    </div>
  );
}

export function Spinner({ className }: { className?: string }) {
  return <LoaderCircle className={cx('size-4 animate-spin', className)} aria-hidden="true" />;
}

export function CopyButton({
  value,
  label = 'Copier',
  className,
  showText = false,
}: {
  value: string;
  label?: string;
  className?: string;
  showText?: boolean;
}) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) {
      return;
    }
    const timer = window.setTimeout(() => setCopied(false), 1600);
    return () => window.clearTimeout(timer);
  }, [copied]);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  };

  if (showText) {
    return (
      <button
        type="button"
        onClick={() => void handleCopy()}
        className={cx('btn-sm btn-secondary', className)}
        aria-label={copied ? 'Copié' : label}
      >
        {copied ? <Check className="size-3.5 text-mint" /> : <Copy className="size-3.5" />}
        {copied ? 'Copié' : label}
      </button>
    );
  }

  return (
    <button
      type="button"
      onClick={() => void handleCopy()}
      className={cx('icon-btn size-8', className)}
      title={copied ? 'Copié' : label}
      aria-label={copied ? 'Copié' : label}
    >
      {copied ? <Check className="size-3.5 text-mint" /> : <Copy className="size-3.5" />}
    </button>
  );
}

export function EmptyState({
  icon,
  title,
  description,
  action,
}: {
  icon: ReactNode;
  title: string;
  description: string;
  action?: ReactNode;
}) {
  return (
    <div className="flex flex-col items-center justify-center rounded-2xl border border-dashed border-line-strong bg-panel/40 px-6 py-12 text-center">
      <div className="mb-4 flex size-12 items-center justify-center rounded-2xl border border-line bg-panel-strong text-mint/80">
        {icon}
      </div>
      <h3 className="text-base font-semibold text-ink">{title}</h3>
      <p className="mt-1.5 max-w-md text-sm leading-relaxed text-muted">{description}</p>
      {action && <div className="mt-5">{action}</div>}
    </div>
  );
}

export function ErrorBanner({
  message,
  onRetry,
}: {
  message: string;
  onRetry?: () => void;
}) {
  return (
    <div
      role="alert"
      className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-danger/30 bg-danger/10 px-4 py-3 text-sm text-danger"
    >
      <div className="flex items-center gap-2.5">
        <TriangleAlert className="size-4 shrink-0" aria-hidden="true" />
        <span>{message}</span>
      </div>
      {onRetry && (
        <button type="button" className="btn-sm btn-secondary" onClick={onRetry}>
          Réessayer
        </button>
      )}
    </div>
  );
}

export function InfoBanner({
  children,
  tone = 'info',
  className,
}: {
  children: ReactNode;
  tone?: 'info' | 'mint' | 'warning';
  className?: string;
}) {
  const styles = {
    info: 'border-info/25 bg-info/10 text-info/90',
    mint: 'border-mint/25 bg-mint/10 text-mint/90',
    warning: 'border-warning/30 bg-warning/10 text-warning/90',
  } as const;
  return (
    <div className={cx('rounded-xl border px-4 py-3 text-sm leading-relaxed', styles[tone], className)}>
      {children}
    </div>
  );
}

export function Modal({
  open,
  onClose,
  title,
  description,
  children,
  footer,
  maxWidth = 'max-w-2xl',
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  children: ReactNode;
  footer?: ReactNode;
  maxWidth?: string;
}) {
  useEffect(() => {
    if (!open) {
      return;
    }
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        onClose();
      }
    };
    document.addEventListener('keydown', handleKey);
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      document.removeEventListener('keydown', handleKey);
      document.body.style.overflow = previousOverflow;
    };
  }, [open, onClose]);

  if (!open) {
    return null;
  }

  return createPortal(
    <div
      className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto bg-black/70 p-4 backdrop-blur-sm sm:items-center sm:p-6"
      role="dialog"
      aria-modal="true"
      aria-label={title}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        className={cx(
          'my-auto w-full animate-slide-up overflow-hidden rounded-2xl border border-line-strong bg-panel-strong shadow-glow',
          maxWidth,
        )}
      >
        <div className="flex items-start justify-between gap-4 border-b border-line px-5 py-4 sm:px-6">
          <div>
            <h2 className="text-base font-semibold text-ink sm:text-lg">{title}</h2>
            {description && <p className="mt-1 text-sm text-muted">{description}</p>}
          </div>
          <button
            type="button"
            onClick={onClose}
            className="icon-btn size-8 shrink-0"
            aria-label="Fermer"
          >
            <X className="size-4" />
          </button>
        </div>
        <div className="max-h-[70vh] overflow-y-auto px-5 py-5 sm:px-6">{children}</div>
        {footer && (
          <div className="flex flex-wrap items-center justify-end gap-2 border-t border-line bg-panel/60 px-5 py-4 sm:px-6">
            {footer}
          </div>
        )}
      </div>
    </div>,
    document.body,
  );
}

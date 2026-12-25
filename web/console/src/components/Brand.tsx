import { useId } from 'react';
import { cx } from '../lib/cx';

export function BrandGlyph({
  className,
  pulse = false,
}: {
  className?: string;
  pulse?: boolean;
}) {
  const uid = useId().replace(/[^a-zA-Z0-9_-]/g, '');
  const bgId = `brand-bg-${uid}`;
  const inkId = `brand-ink-${uid}`;

  return (
    <span
      className={cx(
        'relative inline-flex shrink-0 items-center justify-center rounded-xl border border-mint/35 bg-[#07110e] shadow-[0_0_28px_-10px_rgba(82,242,176,0.85)]',
        className,
      )}
      aria-hidden="true"
    >
      <svg viewBox="0 0 40 40" fill="none" className="size-full rounded-xl">
        <defs>
          <linearGradient id={bgId} x1="4" y1="4" x2="36" y2="37" gradientUnits="userSpaceOnUse">
            <stop stopColor="#143a2d" />
            <stop offset="1" stopColor="#07130f" />
          </linearGradient>
          <linearGradient id={inkId} x1="13" y1="11" x2="29" y2="30" gradientUnits="userSpaceOnUse">
            <stop stopColor="#9bffd9" />
            <stop offset="1" stopColor="#2bbd87" />
          </linearGradient>
        </defs>
        <rect x="1" y="1" width="38" height="38" rx="11" fill={`url(#${bgId})`} />
        <rect
          x="1.6"
          y="1.6"
          width="36.8"
          height="36.8"
          rx="10.4"
          stroke="rgba(82,242,176,0.28)"
          strokeWidth="1.2"
        />
        <path
          d="M12.6 29.2V12.4h8.5c3.9 0 6.4 2.3 6.4 5.8 0 2.7-1.6 4.7-4.1 5.4l4 5.6h-4.5l-3.4-5.1h-3.3v5.1h-3.6Zm3.6-8.2h4.3c1.9 0 3-.9 3-2.5s-1.1-2.4-3-2.4h-4.3v4.9Z"
          fill={`url(#${inkId})`}
        />
        {pulse && (
          <circle
            cx="30.4"
            cy="11"
            r="4.2"
            stroke="rgba(82,242,176,0.5)"
            strokeWidth="1.1"
            className="origin-[30.4px_11px] animate-ping-slow"
          />
        )}
        <circle cx="30.4" cy="11" r="2.6" fill="#52f2b0" />
        <path
          d="M30.4 5.4a5.6 5.6 0 0 1 5.6 5.6"
          stroke="rgba(82,242,176,0.6)"
          strokeWidth="1.3"
          strokeLinecap="round"
        />
      </svg>
    </span>
  );
}

export function RadarMotif({ className }: { className?: string }) {
  return (
    <div
      aria-hidden="true"
      className={cx('pointer-events-none absolute aspect-square select-none', className)}
    >
      <div className="absolute inset-0 rounded-full border border-mint/10" />
      <div className="absolute inset-[13%] rounded-full border border-mint/10" />
      <div className="absolute inset-[26%] rounded-full border border-mint/12" />
      <div className="absolute inset-[39%] rounded-full border border-mint/15 bg-mint/[0.025]" />
      <div className="absolute inset-[26%] animate-radar-spin rounded-full bg-[conic-gradient(from_0deg,transparent_0deg,rgba(82,242,176,0.22)_42deg,transparent_86deg)]" />
      <div className="absolute left-1/2 top-1/2 size-2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-mint shadow-[0_0_18px_4px_rgba(82,242,176,0.55)]" />
      <span className="absolute left-[66%] top-[34%] size-1.5 rounded-full bg-info shadow-[0_0_10px_rgba(108,200,255,0.85)]" />
      <span className="absolute left-[30%] top-[62%] size-1 rounded-full bg-mint/80 shadow-[0_0_8px_rgba(82,242,176,0.8)]" />
    </div>
  );
}

import { useEffect, useState, type ReactNode } from 'react';
import {
  Bot,
  Menu,
  Power,
  RefreshCw,
  ShieldCheck,
  X,
} from 'lucide-react';
import { useConsole } from '../context/ConsoleContext';
import { cx } from '../lib/cx';
import { isJobActive } from '../lib/format';
import { ALL_NAV_ITEMS, NAV_SECTIONS, type NavItem } from '../lib/nav';
import { Link, useRouter } from '../lib/router';
import { BrandGlyph } from './Brand';
import { QuitDialog } from './QuitDialog';
import { Pill } from './ui';

function isItemActive(item: NavItem, pathname: string): boolean {
  if (item.to === '/') {
    return pathname === '/';
  }
  return pathname === item.to || pathname.startsWith(`${item.to}/`);
}

function BrandMark() {
  return (
    <Link to="/" className="group flex items-center gap-3" aria-label="Accueil Ro0t Security Console">
      <BrandGlyph
        pulse
        className="size-10 transition group-hover:border-mint/60 group-hover:shadow-[0_0_32px_-8px_rgba(82,242,176,0.9)]"
      />
      <span className="min-w-0">
        <span className="block truncate font-mono text-sm font-semibold tracking-wide text-ink">
          Ro0t_h4ck
        </span>
        <span className="block truncate text-[11px] uppercase tracking-[0.18em] text-mint/70">
          Security Console
        </span>
      </span>
    </Link>
  );
}

function SidebarContent({ onNavigate }: { onNavigate?: () => void }) {
  const { pathname } = useRouter();
  const { status, jobs } = useConsole();
  const [quitOpen, setQuitOpen] = useState(false);
  const activeJobs = jobs.filter((job) => isJobActive(job.status)).length;

  return (
    <>
      <div className="flex h-full flex-col">
        <div className="flex items-center justify-between gap-3 border-b border-line px-5 py-4">
          <BrandMark />
        </div>

        <nav className="flex-1 overflow-y-auto px-3 py-4" aria-label="Navigation principale">
          <div className="space-y-5">
            {NAV_SECTIONS.map((section) => (
              <div key={section.title}>
                <p className="px-3 pb-2 text-[10px] font-semibold uppercase tracking-[0.18em] text-faint">
                  {section.title}
                </p>
                <ul className="space-y-1">
                  {section.items.map((item) => {
                    const active = isItemActive(item, pathname);
                    const Icon = item.icon;
                    return (
                      <li key={item.to}>
                        <Link
                          to={item.to}
                          onClick={onNavigate}
                          aria-current={active ? 'page' : undefined}
                          title={item.description}
                          className={cx(
                            'group flex items-center gap-3 rounded-xl border px-3 py-2.5 text-sm transition',
                            active
                              ? 'border-mint/25 bg-mint/10 text-mint shadow-[inset_2px_0_0_0_var(--color-mint)]'
                              : 'border-transparent text-muted hover:border-line hover:bg-elevated hover:text-ink',
                          )}
                        >
                          <Icon
                            className={cx(
                              'size-4 shrink-0 transition',
                              active ? 'text-mint' : 'text-faint group-hover:text-mint/80',
                            )}
                            aria-hidden="true"
                          />
                          <span className="flex-1 truncate font-medium">{item.label}</span>
                          {item.soon && (
                            <span
                              className={cx(
                                'rounded-md border px-1.5 py-0.5 font-mono text-[9px] uppercase tracking-wide',
                                active
                                  ? 'border-mint/25 text-mint/80'
                                  : 'border-line-strong text-faint',
                              )}
                            >
                              {item.soon === 'Phase 2' ? 'P2' : 'P3'}
                            </span>
                          )}
                          {item.to === '/jobs' && activeJobs > 0 && (
                            <span className="flex min-w-5 items-center justify-center rounded-full bg-mint px-1.5 py-0.5 font-mono text-[10px] font-semibold text-[#03110c]">
                              {activeJobs}
                            </span>
                          )}
                        </Link>
                      </li>
                    );
                  })}
                </ul>
              </div>
            ))}
          </div>
        </nav>

        <div className="space-y-3 border-t border-line p-3">
          <div className="rounded-2xl border border-line bg-panel-strong/70 p-3.5">
            <div className="flex items-center justify-between gap-2">
              <span className="flex items-center gap-1.5 text-xs font-medium text-mint">
                <ShieldCheck className="size-3.5" aria-hidden="true" />
                Loopback uniquement
              </span>
              <span className="font-mono text-[10px] text-faint">
                v{status?.version ?? '…'}
              </span>
            </div>
            <p className="mt-1.5 truncate font-mono text-[11px] text-muted">
              127.0.0.1:{status?.port ?? '—'}
            </p>
            <button
              type="button"
              className="btn btn-danger mt-3 w-full py-2 text-xs"
              onClick={() => setQuitOpen(true)}
            >
              <Power className="size-3.5" aria-hidden="true" />
              Quitter Ro0t
            </button>
          </div>
        </div>
      </div>
      <QuitDialog open={quitOpen} onClose={() => setQuitOpen(false)} />
    </>
  );
}

export function Layout({ children }: { children: ReactNode }) {
  const { pathname, navigate } = useRouter();
  const { connection, jobs, status, refreshAll } = useConsole();
  const [mobileOpen, setMobileOpen] = useState(false);
  const [quitOpen, setQuitOpen] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const activeItem = ALL_NAV_ITEMS.find((item) => isItemActive(item, pathname));
  const activeJobs = jobs.filter((job) => isJobActive(job.status)).length;

  useEffect(() => {
    setMobileOpen(false);
  }, [pathname]);

  useEffect(() => {
    if (!mobileOpen) {
      return;
    }
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setMobileOpen(false);
      }
    };
    document.addEventListener('keydown', handleKey);
    return () => document.removeEventListener('keydown', handleKey);
  }, [mobileOpen]);

  const handleRefresh = async () => {
    if (refreshing) {
      return;
    }
    setRefreshing(true);
    await refreshAll();
    window.setTimeout(() => setRefreshing(false), 350);
  };

  return (
    <div className="min-h-screen lg:flex">
      <aside className="fixed inset-y-0 left-0 z-30 hidden w-72 border-r border-line bg-panel/75 backdrop-blur-xl lg:block">
        <div className="pointer-events-none absolute inset-x-0 top-0 h-56 bg-gradient-to-b from-mint/[0.06] via-transparent to-transparent" />
        <div className="relative h-full">
          <SidebarContent />
        </div>
      </aside>

      {mobileOpen && (
        <div className="fixed inset-0 z-50 lg:hidden" role="dialog" aria-modal="true" aria-label="Menu">
          <button
            type="button"
            className="absolute inset-0 cursor-default bg-black/70 backdrop-blur-sm"
            onClick={() => setMobileOpen(false)}
            aria-label="Fermer le menu"
          />
          <div className="absolute inset-y-0 left-0 w-[min(19rem,88vw)] animate-slide-up border-r border-line-strong bg-panel shadow-glow">
            <button
              type="button"
              className="icon-btn absolute right-3 top-4 z-10"
              onClick={() => setMobileOpen(false)}
              aria-label="Fermer le menu"
            >
              <X className="size-4" />
            </button>
            <SidebarContent onNavigate={() => setMobileOpen(false)} />
          </div>
        </div>
      )}

      <div className="flex min-h-screen min-w-0 flex-1 flex-col lg:pl-72">
        <header className="sticky top-0 z-20 border-b border-line bg-canvas/80 backdrop-blur-xl">
          <div className="flex h-16 items-center justify-between gap-3 px-4 sm:px-6 lg:px-8">
            <div className="flex min-w-0 items-center gap-3">
              <button
                type="button"
                className="icon-btn lg:hidden"
                onClick={() => setMobileOpen(true)}
                aria-label="Ouvrir le menu"
              >
                <Menu className="size-4.5" />
              </button>
              <div className="min-w-0">
                <h1 className="truncate text-base font-semibold text-ink sm:text-lg">
                  {activeItem?.label ?? 'Console'}
                </h1>
                <p className="hidden truncate text-xs text-muted xl:block">
                  {activeItem?.description ?? 'Ro0t Security Console'}
                </p>
              </div>
            </div>

            <div className="flex shrink-0 items-center gap-2">
              {connection === 'online' ? (
                <Pill tone="mint" dot pulse className="hidden sm:inline-flex">
                  Temps réel connecté
                </Pill>
              ) : (
                <Pill tone="warning" dot pulse className="hidden sm:inline-flex">
                  {connection === 'connecting' ? 'Connexion…' : 'Reconnexion…'}
                </Pill>
              )}
              {activeJobs > 0 && (
                <Link
                  to="/jobs"
                  className="pill border-info/30 bg-info/10 text-info transition hover:border-info/60"
                >
                  <span className="size-1.5 animate-pulse-soft rounded-full bg-info" aria-hidden="true" />
                  {activeJobs} active{activeJobs > 1 ? 's' : ''}
                </Link>
              )}
              <button
                type="button"
                className="icon-btn"
                onClick={() => void handleRefresh()}
                title="Actualiser les données"
                aria-label="Actualiser les données"
                disabled={refreshing}
              >
                <RefreshCw className={cx('size-4', refreshing && 'animate-spin')} />
              </button>
              <button
                type="button"
                className="btn btn-danger hidden px-3 py-2 text-xs sm:inline-flex"
                onClick={() => setQuitOpen(true)}
              >
                <Power className="size-3.5" aria-hidden="true" />
                Quitter
              </button>
            </div>
          </div>
        </header>

        <main className="mx-auto w-full max-w-[1440px] flex-1 px-4 py-6 sm:px-6 lg:px-8 lg:py-8">
          <div key={pathname} className="animate-fade-in">
            {children}
          </div>
        </main>

        <footer className="border-t border-line/70 px-4 py-4 text-center text-[11px] text-faint sm:px-6 lg:px-8">
          Ro0t Security Console · Phase 1 · API locale protégée par jeton · {status?.scan_policy === 'loopback_only' ? 'Sondes loopback uniquement' : 'Politique loopback'}
        </footer>
      </div>

      <button
        type="button"
        onClick={() => navigate('/assistant')}
        className="fixed bottom-5 right-5 z-30 flex items-center gap-2 rounded-full border border-mint/35 bg-panel-strong/95 px-3.5 py-3 text-sm font-medium text-mint shadow-glow backdrop-blur transition hover:border-mint/70 hover:bg-elevated"
        title="Assistant IA — disponible en Phase 3"
        aria-label="Ouvrir l’Assistant IA (Phase 3)"
      >
        <Bot className="size-4.5" aria-hidden="true" />
        <span className="hidden sm:inline">Assistant IA</span>
        <span className="rounded-md border border-mint/25 px-1.5 py-0.5 font-mono text-[9px] uppercase tracking-wide text-mint/80">
          P3
        </span>
      </button>

      <QuitDialog open={quitOpen} onClose={() => setQuitOpen(false)} />
    </div>
  );
}

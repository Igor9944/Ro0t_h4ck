import { ArrowRight, ShieldCheck, Sparkles, type LucideIcon } from 'lucide-react';
import { Link } from '../lib/router';
import { Pill } from './ui';

export interface PlaceholderLink {
  to: string;
  label: string;
  primary?: boolean;
}

export interface PlaceholderPageProps {
  icon: LucideIcon;
  phase: 'Phase 2' | 'Phase 3';
  title: string;
  description: string;
  features: string[];
  note: string;
  links: PlaceholderLink[];
}

export function PlaceholderPage({
  icon: Icon,
  phase,
  title,
  description,
  features,
  note,
  links,
}: PlaceholderPageProps) {
  return (
    <div className="space-y-5">
      <section className="card-strong relative overflow-hidden p-6 sm:p-8">
        <div className="pointer-events-none absolute -right-24 -top-28 size-72 rounded-full bg-mint/10 blur-3xl" />
        <div className="relative flex flex-wrap items-start justify-between gap-6">
          <div className="min-w-0 max-w-2xl">
            <Pill tone={phase === 'Phase 2' ? 'info' : 'mint'} dot>
              Feuille de route · {phase}
            </Pill>
            <h2 className="mt-4 text-2xl font-semibold tracking-tight text-ink sm:text-3xl">
              {title}
            </h2>
            <p className="mt-2 text-sm leading-relaxed text-muted sm:text-base">{description}</p>
            <p className="mt-4 text-xs leading-relaxed text-faint">
              Ce module fait partie intégrante de la navigation permanente de la console. Il sera
              activé progressivement, sans réécrire le moteur Rust existant.
            </p>
          </div>
          <div className="flex size-16 shrink-0 items-center justify-center rounded-2xl border border-mint/30 bg-mint/10 text-mint shadow-[0_0_32px_-10px_rgba(82,242,176,0.7)]">
            <Icon className="size-7" aria-hidden="true" />
          </div>
        </div>
      </section>

      <div className="grid gap-5 lg:grid-cols-[1.2fr_0.8fr]">
        <section className="card p-5 sm:p-6">
          <p className="section-title">Fonctionnalités prévues</p>
          <ul className="mt-4 grid gap-3 sm:grid-cols-2">
            {features.map((feature) => (
              <li
                key={feature}
                className="flex items-start gap-2.5 rounded-xl border border-line bg-canvas/45 px-3.5 py-3 text-sm leading-relaxed text-muted"
              >
                <Sparkles className="mt-0.5 size-3.5 shrink-0 text-mint" aria-hidden="true" />
                <span>{feature}</span>
              </li>
            ))}
          </ul>
        </section>

        <section className="card flex flex-col gap-4 p-5 sm:p-6">
          <div>
            <p className="section-title">Bon à savoir</p>
            <p className="mt-3 text-sm leading-relaxed text-muted">{note}</p>
          </div>
          <div className="mt-auto space-y-2">
            {links.map((link) => (
              <Link
                key={link.to}
                to={link.to}
                className={link.primary ? 'btn btn-primary w-full' : 'btn btn-secondary w-full'}
              >
                {link.label}
                <ArrowRight className="size-4" aria-hidden="true" />
              </Link>
            ))}
          </div>
        </section>
      </div>

      <p className="flex items-start gap-2 text-xs leading-relaxed text-faint">
        <ShieldCheck className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
        Les modules déjà actifs en Phase 1 (Scanner de ports, Tâches, Historique, Rapports,
        Paramètres, Stockage local) restent pleinement opérationnels pendant que les modules
        suivants sont construits étape par étape.
      </p>
    </div>
  );
}

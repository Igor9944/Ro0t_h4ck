import { useEffect, useState, type ReactNode } from 'react';
import {
  Database,
  FileText,
  HardDrive,
  Layers,
  Lock,
  RefreshCw,
  ShieldCheck,
  Terminal,
} from 'lucide-react';
import { errorMessage, getStorage } from '../lib/api';
import { cx } from '../lib/cx';
import { formatBytes } from '../lib/format';
import { CopyButton, ErrorBanner, InfoBanner, Pill, Spinner } from '../components/ui';
import type { StorageInfo } from '../types';

export function StoragePage() {
  const [storage, setStorage] = useState<StorageInfo | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadToken, setReloadToken] = useState(0);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError(null);
    getStorage()
      .then((info) => {
        if (active) {
          setStorage(info);
        }
      })
      .catch((loadError: unknown) => {
        if (active) {
          setError(errorMessage(loadError));
        }
      })
      .finally(() => {
        if (active) {
          setLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [reloadToken]);

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="flex items-start gap-2 text-xs leading-relaxed text-muted">
          <ShieldCheck className="mt-0.5 size-3.5 shrink-0 text-mint" aria-hidden="true" />
          Toutes les données de la console restent sur cette machine : base SQLite, configuration
          TOML et fichier d’exécution du serveur local. Rien n’est envoyé à l’extérieur.
        </p>
        <button
          type="button"
          className="btn-sm btn-secondary shrink-0"
          onClick={() => setReloadToken((value) => value + 1)}
          disabled={loading}
        >
          <RefreshCw
            className={cx('size-3.5', loading && 'animate-spin')}
            aria-hidden="true"
          />
          Actualiser
        </button>
      </div>

      {loading && !storage ? (
        <div className="card flex items-center justify-center gap-2 py-16 text-sm text-muted">
          <Spinner className="size-4 text-mint" />
          Lecture des informations de stockage…
        </div>
      ) : error && !storage ? (
        <ErrorBanner
          message={`Impossible de lire les informations de stockage : ${error}`}
          onRetry={() => setReloadToken((value) => value + 1)}
        />
      ) : storage ? (
        <StorageContent storage={storage} />
      ) : null}
    </div>
  );
}

function StorageContent({ storage }: { storage: StorageInfo }) {
  return (
    <div className="space-y-5">
      <section className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <MiniStat
          icon={<Database className="size-4" aria-hidden="true" />}
          label="Scans stockés"
          value={String(storage.scan_count)}
        />
        <MiniStat
          icon={<Layers className="size-4" aria-hidden="true" />}
          label="Tâches stockées"
          value={String(storage.job_count)}
        />
        <MiniStat
          icon={<FileText className="size-4" aria-hidden="true" />}
          label="Préférences"
          value={String(storage.preference_count)}
        />
        <MiniStat
          icon={<HardDrive className="size-4" aria-hidden="true" />}
          label="Taille de la base"
          value={formatBytes(storage.database_size_bytes)}
          hint={`Schéma v${storage.schema_version}`}
        />
      </section>

      <section className="grid gap-4 xl:grid-cols-2">
        <InfoCard
          icon={<Database className="size-4" aria-hidden="true" />}
          title="Base de données SQLite"
          description="Historique des scans, tâches du gestionnaire central et préférences de la console."
        >
          <PathRow label="Chemin de la base" value={storage.database_path} />
          <dl className="grid grid-cols-2 gap-3 text-xs">
            <div>
              <dt className="text-faint">Taille</dt>
              <dd className="mt-0.5 text-ink">{formatBytes(storage.database_size_bytes)}</dd>
            </div>
            <div>
              <dt className="text-faint">Version du schéma</dt>
              <dd className="mt-0.5 font-mono text-ink">v{storage.schema_version}</dd>
            </div>
          </dl>
        </InfoCard>

        <InfoCard
          icon={<FileText className="size-4" aria-hidden="true" />}
          title="Configuration"
          description="Fichier TOML contenant les préférences d’analyse, la mise à jour automatique et les paramètres IA hérités."
        >
          <PathRow label="Chemin de configuration" value={storage.config_path} />
          <div className="flex flex-wrap items-center gap-2">
            <Pill tone={storage.config_exists ? 'mint' : 'muted'} dot>
              {storage.config_exists ? 'Fichier présent' : 'Valeur par défaut (fichier non créé)'}
            </Pill>
          </div>
        </InfoCard>

        <InfoCard
          icon={<Terminal className="size-4" aria-hidden="true" />}
          title="Fichier d’exécution de la console"
          description="Permet à `ro0t stop` de joindre proprement le serveur local en cours d’exécution."
        >
          <PathRow label="Chemin du fichier d’exécution" value={storage.runtime_path} />
          <div className="flex flex-wrap items-center gap-2">
            <Pill tone={storage.runtime_file_present ? 'mint' : 'muted'} dot>
              {storage.runtime_file_present
                ? 'Présent — console en cours d’exécution'
                : 'Absent — aucune console active'}
            </Pill>
          </div>
          <p className="flex items-start gap-2 rounded-xl border border-warning/25 bg-warning/10 px-3.5 py-2.5 text-xs leading-relaxed text-warning/90">
            <Lock className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
            Ce fichier contient le jeton de session nécessaire à l’arrêt depuis le terminal. Ses
            permissions sont restreintes (0600) sur Unix et il est supprimé à l’arrêt propre. Ne le
            partagez pas et ne le versionnez pas.
          </p>
        </InfoCard>

        <InfoCard
          icon={<Layers className="size-4" aria-hidden="true" />}
          title="Console embarquée"
          description="L’interface React est compilée puis intégrée au binaire Rust pour un fonctionnement hors ligne."
        >
          <div className="flex flex-wrap items-center gap-2">
            <Pill tone={storage.console_embedded ? 'mint' : 'warning'} dot>
              {storage.console_embedded
                ? 'Assets de la console embarqués dans le binaire'
                : 'Mode développement (assets non embarqués)'}
            </Pill>
          </div>
          <p className="text-xs leading-relaxed text-muted">
            {storage.console_embedded
              ? 'Le serveur local sert directement les fichiers compilés de la console, sans accès réseau externe.'
              : 'Le binaire ne contient pas les assets compilés : compilez web/console puis rebuild le CLI pour les embarquer.'}
          </p>
        </InfoCard>
      </section>

      <InfoBanner tone="info">
        <span className="font-medium">Rétention locale.</span> {storage.retention_note}
      </InfoBanner>

      <p className="flex items-start gap-2 text-xs leading-relaxed text-faint">
        <ShieldCheck className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
        Sauvegarder ou déplacer ces fichiers n’est nécessaire que pour conserver l’historique, les
        conversations ou la configuration entre machines. Aucune donnée n’est transmise à un
        service distant, sauf le contexte de scan explicitement activé dans le Ro0t AI Hub vers le
        fournisseur IA configuré.
      </p>
    </div>
  );
}

function MiniStat({
  icon,
  label,
  value,
  hint,
}: {
  icon: ReactNode;
  label: string;
  value: string;
  hint?: string;
}) {
  return (
    <div className="card p-4 transition hover:border-line-strong">
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] font-semibold uppercase tracking-[0.14em] text-faint">
          {label}
        </span>
        <span className="flex size-8 items-center justify-center rounded-lg border border-line bg-elevated text-mint">
          {icon}
        </span>
      </div>
      <p className="mt-2.5 text-2xl font-semibold tracking-tight text-ink">{value}</p>
      {hint && <p className="mt-1 text-xs text-muted">{hint}</p>}
    </div>
  );
}

function InfoCard({
  icon,
  title,
  description,
  children,
}: {
  icon: ReactNode;
  title: string;
  description: string;
  children: ReactNode;
}) {
  return (
    <section className="card space-y-3.5 p-5">
      <div className="flex items-start gap-3">
        <div className="flex size-9 shrink-0 items-center justify-center rounded-xl border border-line-strong bg-elevated text-mint">
          {icon}
        </div>
        <div>
          <h2 className="text-sm font-semibold text-ink">{title}</h2>
          <p className="mt-0.5 text-xs leading-relaxed text-muted">{description}</p>
        </div>
      </div>
      {children}
    </section>
  );
}

function PathRow({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <p className="mb-1 text-[11px] font-medium uppercase tracking-wider text-faint">{label}</p>
      <div className="flex items-center justify-between gap-2 rounded-xl border border-line bg-canvas/60 px-3.5 py-2.5">
        <code className="mono min-w-0 break-all text-xs leading-relaxed text-mint/90">{value}</code>
        <CopyButton value={value} label={`Copier : ${label}`} />
      </div>
    </div>
  );
}

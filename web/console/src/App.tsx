import type { ReactNode } from 'react';
import { Bot, Boxes, KeyRound, Network, Radar, Server, ShieldCheck } from 'lucide-react';
import { useConsole } from './context/ConsoleContext';
import { useRouter, Link } from './lib/router';
import { BrandGlyph } from './components/Brand';
import { DisconnectedScreen, ShutdownScreen } from './components/ConnectionScreens';
import { Layout } from './components/Layout';
import { LockScreen } from './components/LockScreen';
import { PlaceholderPage } from './components/PlaceholderPage';
import { ToastViewport } from './components/ToastViewport';
import { Spinner } from './components/ui';
import { HistoryPage } from './pages/HistoryPage';
import { HomePage } from './pages/HomePage';
import { JobsPage } from './pages/JobsPage';
import { PortScannerPage } from './pages/PortScannerPage';
import { ReportsPage } from './pages/ReportsPage';
import { SettingsPage } from './pages/SettingsPage';
import { StoragePage } from './pages/StoragePage';

export function App() {
  const { token, connection, status, shutdownInfo } = useConsole();
  const { pathname } = useRouter();

  let screen: ReactNode;
  if (shutdownInfo) {
    screen = <ShutdownScreen cancelledJobs={shutdownInfo.cancelledJobs} />;
  } else if (!token) {
    screen = <LockScreen />;
  } else if (connection === 'offline') {
    screen = <DisconnectedScreen />;
  } else if (!status) {
    screen = <BootScreen />;
  } else {
    screen = <Layout>{renderRoute(pathname)}</Layout>;
  }

  return (
    <>
      {screen}
      <ToastViewport />
    </>
  );
}

function renderRoute(pathname: string): ReactNode {
  switch (pathname) {
    case '/':
      return <HomePage />;
    case '/port-scanner':
      return <PortScannerPage />;
    case '/jobs':
      return <JobsPage />;
    case '/history':
      return <HistoryPage />;
    case '/reports':
      return <ReportsPage />;
    case '/settings':
      return <SettingsPage />;
    case '/storage':
      return <StoragePage />;
    case '/network/discovery':
      return (
        <PlaceholderPage
          icon={Radar}
          phase="Phase 2"
          title="Découverte réseau"
          description="Inventaire des interfaces locales, hôtes observés et sondes UDP contrôlées, dans le respect strict du périmètre loopback."
          features={[
            'Inventaire des interfaces et routes de la machine',
            'Découverte des hôtes sur 127.0.0.0/8 et ::1',
            'Sondes UDP contrôlées avec délais et limites explicites',
            'Résultats persistés et réutilisables dans l’historique',
          ]}
          note="En Phase 1, les sondes actives restent strictement limitées au loopback. L’ouverture opt-in au réseau local privé (RFC1918) ne sera proposée qu’en Phase 2, avec un avertissement explicite et une confirmation manuelle."
          links={[
            { to: '/port-scanner', label: 'Scanner de ports (disponible)', primary: true },
            { to: '/jobs', label: 'Gestionnaire de tâches' },
          ]}
        />
      );
    case '/network/scanner':
      return (
        <PlaceholderPage
          icon={Network}
          phase="Phase 2"
          title="Scanner réseau"
          description="Analyse consolidée et évaluation défensive des cibles loopback, orchestrée par le gestionnaire de tâches central."
          features={[
            'Analyse consolidée des ports et services observés',
            'Évaluation défensive et points d’attention',
            'Orchestration de plusieurs sondes avec suivi en temps réel',
            'Synthèse exploitable directement dans les rapports',
          ]}
          note="Le scanner réseau réutilisera le moteur TCP existant et le gestionnaire de tâches UUID. Les résultats resteront persistés dans la même base SQLite locale."
          links={[
            { to: '/port-scanner', label: 'Scanner de ports (disponible)', primary: true },
            { to: '/reports', label: 'Rapports actuels' },
          ]}
        />
      );
    case '/services':
      return (
        <PlaceholderPage
          icon={Boxes}
          phase="Phase 2"
          title="Explorateur de services"
          description="Détection de bannières et identification des services exposés sur les ports observés en loopback."
          features={[
            'Empreinte de bannières sur les ports ouverts',
            'Identification de services locaux (HTTP, SSH, bases, etc.)',
            'Historique des services observés par hôte',
            'Liens directs vers les observations et les rapports',
          ]}
          note="La détection de services restera passive ou strictement limitée aux cibles loopback. Aucune exploitation ni action intrusive ne sera intégrée."
          links={[
            { to: '/port-scanner', label: 'Scanner de ports (disponible)', primary: true },
            { to: '/history', label: 'Historique des scans' },
          ]}
        />
      );
    case '/hosts':
      return (
        <PlaceholderPage
          icon={Server}
          phase="Phase 2"
          title="Explorateur d’hôtes"
          description="Vue consolidée de la disponibilité des hôtes loopback et de l’empreinte système locale."
          features={[
            'Disponibilité des hôtes loopback observés',
            'Empreinte système locale (OS, pile réseau)',
            'Vue consolidée par cible et par période',
            'Conservation locale des observations',
          ]}
          note="Les informations d’hôtes seront dérivées des observations déjà collectées et stockées localement, sans collecte externe ni télémétrie."
          links={[
            { to: '/history', label: 'Historique des scans', primary: true },
            { to: '/port-scanner', label: 'Scanner de ports' },
          ]}
        />
      );
    case '/assistant':
      return (
        <PlaceholderPage
          icon={Bot}
          phase="Phase 3"
          title="Assistant IA"
          description="Assistant conversationnel local avec historique multi-conversations, profils spécialisés et contexte de scan explicitement sélectionné."
          features={[
            'Chat multi-conversations avec historique local',
            'Streaming des réponses et bouton d’arrêt',
            'Profils : Cybersecurity Tutor, SOC Analyst Assistant, Technical Assistant',
            'Bibliothèque de prompts, base de connaissances locale et contexte de scan choisi explicitement',
          ]}
          note="L’AI Hub utilisera NVIDIA en priorité (API compatible OpenAI /v1/chat/completions et /v1/models), avec des fournisseurs remplaçables. Les appels passeront exclusivement par le backend Rust : les clés ne seront jamais exposées au navigateur ni journalisées. L’assistant ne pourra lancer aucun scan ni exécuter d’action système — toute action restera manuelle et confirmée."
          links={[
            { to: '/ai-providers', label: 'Fournisseurs IA (Phase 3)', primary: true },
            { to: '/port-scanner', label: 'Scanner de ports (disponible)' },
            { to: '/settings', label: 'Paramètres IA actuels' },
          ]}
        />
      );
    case '/ai-providers':
      return (
        <PlaceholderPage
          icon={KeyRound}
          phase="Phase 3"
          title="Fournisseurs IA"
          description="Configuration des fournisseurs d’IA avec NVIDIA en priorité, clés API conservées exclusivement côté backend."
          features={[
            'NVIDIA en fournisseur prioritaire (cloud ou NIM auto-hébergé)',
            'Saisie, remplacement et suppression de clé API côté backend',
            'Chargement des modèles via /v1/models et test de connexion',
            'Architecture multi-fournisseurs remplaçables',
          ]}
          note="Aucune clé API n’est demandée ni stockée en Phase 1. En Phase 3, les secrets seront conservés localement côté backend, jamais renvoyés au navigateur et jamais écrits dans les journaux. L’endpoint et le modèle par défaut sont déjà visibles dans Paramètres."
          links={[
            { to: '/assistant', label: 'Assistant IA (Phase 3)', primary: true },
            { to: '/settings', label: 'Paramètres actuels' },
            { to: '/storage', label: 'Stockage local' },
          ]}
        />
      );
    default:
      return <NotFoundPage />;
  }
}

function BootScreen() {
  return (
    <div className="flex min-h-screen flex-col items-center justify-center gap-4 px-4 text-center">
      <BrandGlyph pulse className="size-14" />
      <div className="flex items-center gap-2 text-sm text-muted">
        <Spinner className="size-4 text-mint" />
        Connexion à la console locale…
      </div>
      <p className="max-w-sm text-xs leading-relaxed text-faint">
        Vérification du jeton de session et de la liaison temps réel avec le serveur local.
      </p>
    </div>
  );
}

function NotFoundPage() {
  return (
    <div className="card-strong mx-auto max-w-lg p-8 text-center">
      <div className="mx-auto flex size-12 items-center justify-center rounded-2xl border border-line bg-elevated text-mint">
        <ShieldCheck className="size-5" aria-hidden="true" />
      </div>
      <h2 className="mt-4 text-lg font-semibold text-ink">Vue introuvable</h2>
      <p className="mt-1.5 text-sm leading-relaxed text-muted">
        La route demandée n’existe pas dans cette version de la console. Utilisez la navigation
        latérale pour rejoindre un module actif.
      </p>
      <Link to="/" className="btn btn-primary mt-5">
        Retour à l’accueil
      </Link>
    </div>
  );
}

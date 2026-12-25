import type { ReactNode } from 'react';
import { ShieldCheck } from 'lucide-react';
import { useConsole } from './context/ConsoleContext';
import { useRouter, Link } from './lib/router';
import { BrandGlyph } from './components/Brand';
import { DisconnectedScreen, ShutdownScreen } from './components/ConnectionScreens';
import { Layout } from './components/Layout';
import { LockScreen } from './components/LockScreen';
import { ToastViewport } from './components/ToastViewport';
import { Spinner } from './components/ui';
import { AiHubPage } from './pages/AiHubPage';
import { AiProvidersPage } from './pages/AiProvidersPage';
import { HistoryPage } from './pages/HistoryPage';
import { HomePage } from './pages/HomePage';
import { HostsPage } from './pages/HostsPage';
import { JobsPage } from './pages/JobsPage';
import { NetworkDiscoveryPage } from './pages/NetworkDiscoveryPage';
import { NetworkScannerPage } from './pages/NetworkScannerPage';
import { NsePage } from './pages/NsePage';
import { PortScannerPage } from './pages/PortScannerPage';
import { ReportsPage } from './pages/ReportsPage';
import { ScanBuilderPage } from './pages/ScanBuilderPage';
import { ServicesPage } from './pages/ServicesPage';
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
    case '/network/discovery':
      return <NetworkDiscoveryPage />;
    case '/network/scanner':
      return <NetworkScannerPage />;
    case '/port-scanner':
      return <PortScannerPage />;
    case '/hosts':
      return <HostsPage />;
    case '/services':
      return <ServicesPage />;
    case '/nse':
      return <NsePage />;
    case '/scan-builder':
      return <ScanBuilderPage />;
    case '/jobs':
      return <JobsPage />;
    case '/history':
      return <HistoryPage />;
    case '/reports':
      return <ReportsPage />;
    case '/ai-hub':
    case '/assistant':
      return <AiHubPage />;
    case '/ai-providers':
      return <AiProvidersPage />;
    case '/settings':
      return <SettingsPage />;
    case '/storage':
      return <StoragePage />;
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

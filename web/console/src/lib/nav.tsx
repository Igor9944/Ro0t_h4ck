import {
  Activity,
  Bot,
  Boxes,
  Database,
  FileText,
  History,
  KeyRound,
  LayoutDashboard,
  Network,
  Radar,
  ScanLine,
  Server,
  Settings,
  type LucideIcon,
} from 'lucide-react';

export interface NavItem {
  to: string;
  label: string;
  icon: LucideIcon;
  description: string;
  soon?: 'Phase 2' | 'Phase 3';
}

export interface NavSection {
  title: string;
  items: NavItem[];
}

export const NAV_SECTIONS: NavSection[] = [
  {
    title: "Vue d'ensemble",
    items: [
      {
        to: '/',
        label: 'Accueil',
        icon: LayoutDashboard,
        description: 'État de la console, tâches actives et derniers résultats.',
      },
    ],
  },
  {
    title: 'Découverte & analyse',
    items: [
      {
        to: '/network/discovery',
        label: 'Découverte réseau',
        icon: Radar,
        description: 'Interfaces locales, hôtes observés et sondes UDP en loopback.',
        soon: 'Phase 2',
      },
      {
        to: '/network/scanner',
        label: 'Scanner réseau',
        icon: Network,
        description: 'Analyse consolidée et évaluation défensive des cibles loopback.',
        soon: 'Phase 2',
      },
      {
        to: '/port-scanner',
        label: 'Scanner de ports',
        icon: ScanLine,
        description: 'Sonde TCP Connect loopback, plan confirmé et tâche en arrière-plan.',
      },
      {
        to: '/services',
        label: 'Explorateur de services',
        icon: Boxes,
        description: 'Détection de bannières et de services sur les ports observés.',
        soon: 'Phase 2',
      },
      {
        to: '/hosts',
        label: "Explorateur d'hôtes",
        icon: Server,
        description: 'Disponibilité des hôtes et empreinte système locale.',
        soon: 'Phase 2',
      },
    ],
  },
  {
    title: 'Activité',
    items: [
      {
        to: '/jobs',
        label: 'Tâches',
        icon: Activity,
        description: 'Gestionnaire central des tâches : progression, résultats et annulation.',
      },
      {
        to: '/history',
        label: 'Historique des scans',
        icon: History,
        description: 'Scans persistés en SQLite avec leurs observations de ports.',
      },
      {
        to: '/reports',
        label: 'Rapports',
        icon: FileText,
        description: 'Aperçu et export des rapports Texte, JSON et HTML.',
      },
    ],
  },
  {
    title: 'Intelligence',
    items: [
      {
        to: '/assistant',
        label: 'Assistant IA',
        icon: Bot,
        description: 'Assistant conversationnel local avec contexte de scan explicite.',
        soon: 'Phase 3',
      },
      {
        to: '/ai-providers',
        label: 'Fournisseurs IA',
        icon: KeyRound,
        description: 'NVIDIA en priorité, clés conservées côté backend uniquement.',
        soon: 'Phase 3',
      },
    ],
  },
  {
    title: 'Système',
    items: [
      {
        to: '/settings',
        label: 'Paramètres',
        icon: Settings,
        description: 'Profil, délais et concurrence par défaut de la console.',
      },
      {
        to: '/storage',
        label: 'Stockage local',
        icon: Database,
        description: 'Base SQLite, configuration et fichier d’exécution local.',
      },
    ],
  },
];

export const ALL_NAV_ITEMS: NavItem[] = NAV_SECTIONS.flatMap((section) => section.items);

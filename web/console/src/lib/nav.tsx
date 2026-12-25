import {
  Activity,
  Bot,
  Boxes,
  Database,
  FileCode2,
  FileText,
  History,
  KeyRound,
  LayoutDashboard,
  Network,
  Radar,
  ScanLine,
  Server,
  Settings,
  SlidersHorizontal,
  type LucideIcon,
} from 'lucide-react';

export interface NavItem {
  to: string;
  label: string;
  icon: LucideIcon;
  description: string;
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
        description: 'État du service, tâches actives, indicateurs et accès rapides.',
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
        description: 'Interfaces locales, groupes de cibles et découverte d’hôtes.',
      },
      {
        to: '/network/scanner',
        label: 'Scanner réseau',
        icon: Network,
        description: 'Analyse consolidée des cibles loopback ou LAN privé explicitement autorisé.',
      },
      {
        to: '/port-scanner',
        label: 'Scanner de ports',
        icon: ScanLine,
        description: 'Sonde TCP/UDP contrôlée, plan confirmé et tâche en arrière-plan.',
      },
      {
        to: '/hosts',
        label: 'Exploration des hôtes',
        icon: Server,
        description: 'Hôtes observés, disponibilité, ports, OS et scripts.',
      },
      {
        to: '/services',
        label: 'Exploration des services',
        icon: Boxes,
        description: 'Services détectés, bannières, versions et niveaux de confiance.',
      },
      {
        to: '/nse',
        label: 'Scripts NSE',
        icon: FileCode2,
        description: 'Catalogue de scripts sandboxés, édition locale et exécution loopback.',
      },
      {
        to: '/scan-builder',
        label: 'Constructeur de scans personnalisés',
        icon: SlidersHorizontal,
        description: 'Profils, groupes de cibles et paramètres avancés de scan.',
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
        label: 'Historique',
        icon: History,
        description: 'Scans persistés en SQLite : filtres, archivage, étiquettes, comparaison.',
      },
      {
        to: '/reports',
        label: 'Rapports',
        icon: FileText,
        description: 'Aperçu et export dans les sept formats de rapport.',
      },
    ],
  },
  {
    title: 'Intelligence',
    items: [
      {
        to: '/ai-hub',
        label: 'Ro0t AI Hub',
        icon: Bot,
        description: 'Conversations locales et partage explicite de contexte de scan.',
      },
      {
        to: '/ai-providers',
        label: 'Gestion des fournisseurs IA',
        icon: KeyRound,
        description: 'NVIDIA Nemotron, clé backend masquée, modèles découverts dynamiquement.',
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
        description: 'Profils, délais, concurrence, démarrage automatique et informations.',
      },
      {
        to: '/storage',
        label: 'Stockage local',
        icon: Database,
        description: 'Base SQLite, configuration, journal d’audit et fichier d’exécution.',
      },
    ],
  },
];

export const ALL_NAV_ITEMS: NavItem[] = NAV_SECTIONS.flatMap((section) => section.items);

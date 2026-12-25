import { Network } from 'lucide-react';
import { ScanForm } from '../components/ScanForm';
import { InfoBanner } from '../components/ui';

export function NetworkScannerPage() {
  return (
    <div className="space-y-6">
      <InfoBanner tone="mint">
        <span className="font-medium">Scanner réseau consolidé.</span> Réutilise le moteur d’analyse
        existant (TCP Connect, UDP contrôlé, détection de services, heuristique OS, scripts NSE
        sandboxés) via le gestionnaire de tâches central. Le loopback reste la politique par défaut ;
        toute cible privée exige une activation et une confirmation explicites. Les méthodes à
        sockets bruts (SYN, ACK, FIN, XMAS, etc.) sont listées comme indisponibles et refusées.
      </InfoBanner>

      <div className="grid gap-5 xl:grid-cols-[1.1fr_0.9fr]">
        <ScanForm
          defaultKind="complete_scan"
          title="Analyse réseau complète"
          description="Choisissez le type de scan, les cibles et les limites. Le plan est toujours validé avant exécution."
          submitLabel="Préparer le plan d’analyse"
        />
        <section className="card h-fit p-5">
          <div className="flex items-start gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-line-strong bg-elevated text-mint">
              <Network className="size-4.5" aria-hidden="true" />
            </div>
            <div>
              <h2 className="text-base font-semibold text-ink">Périmètre et garanties</h2>
              <p className="mt-1 text-sm leading-relaxed text-muted">
                Chaque plan est validé côté Rust avant toute sonde : adresses autorisées, taille de
                plage (/22 IPv4 max, 256 cibles), ports, délais, concurrence et méthode. Les scans
                s’exécutent en arrière-plan et restent consultables dans l’historique même si vous
                naviguez ou fermez le navigateur.
              </p>
            </div>
          </div>
          <ul className="mt-5 space-y-2.5 text-xs leading-relaxed text-muted">
            <li>• <span className="font-medium text-ink">Découverte :</span> sondes TCP légères, sans énumération de ports.</li>
            <li>• <span className="font-medium text-ink">TCP / UDP :</span> TCP Connect ou sondes UDP contrôlées (réponse ou filtre).</li>
            <li>• <span className="font-medium text-ink">Services / OS :</span> heuristiques passives à partir des bannières observées, jamais de conclusion absolue.</li>
            <li>• <span className="font-medium text-ink">NSE :</span> sous-ensemble Lua sandboxé, cibles loopback pour l’exécution unitaire.</li>
            <li>• <span className="font-medium text-ink">Rapports :</span> JSON, texte, HTML, XML, normal, grepable et CSV.</li>
          </ul>
        </section>
      </div>
    </div>
  );
}

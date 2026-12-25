import { useCallback, useEffect, useState, type FormEvent } from 'react';
import {
  Edit3,
  Network,
  Plus,
  Radar,
  RefreshCw,
  Trash2,
} from 'lucide-react';
import { ScanForm } from '../components/ScanForm';
import {
  ErrorBanner,
  InfoBanner,
  Modal,
  Pill,
  Spinner,
} from '../components/ui';
import {
  createTargetGroup,
  deleteTargetGroup,
  errorMessage,
  getNetworkInterfaces,
  listHosts,
  listTargetGroups,
  updateTargetGroup,
} from '../lib/api';
import { formatDateTime, shortId } from '../lib/format';
import { Link } from '../lib/router';
import type {
  HostExplorerRow,
  NetworkInterfacesResponse,
  TargetGroupRecord,
} from '../types';

export function NetworkDiscoveryPage() {
  const [interfaces, setInterfaces] = useState<NetworkInterfacesResponse | null>(null);
  const [interfaceError, setInterfaceError] = useState<string | null>(null);
  const [groups, setGroups] = useState<TargetGroupRecord[]>([]);
  const [groupsError, setGroupsError] = useState<string | null>(null);
  const [hosts, setHosts] = useState<HostExplorerRow[]>([]);
  const [hostsNote, setHostsNote] = useState('');
  const [hostsError, setHostsError] = useState<string | null>(null);
  const [loadingHosts, setLoadingHosts] = useState(false);

  const [selectedGroup, setSelectedGroup] = useState<TargetGroupRecord | null>(null);
  const [scanKey, setScanKey] = useState(0);
  const [scanTargets, setScanTargets] = useState('127.0.0.1');

  const [editorOpen, setEditorOpen] = useState(false);
  const [editing, setEditing] = useState<TargetGroupRecord | null>(null);
  const [groupName, setGroupName] = useState('');
  const [groupTargets, setGroupTargets] = useState('');
  const [groupExcludes, setGroupExcludes] = useState('');
  const [savingGroup, setSavingGroup] = useState(false);
  const [groupFormError, setGroupFormError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setInterfaceError(null);
    setGroupsError(null);
    try {
      setInterfaces(await getNetworkInterfaces());
    } catch (error) {
      setInterfaceError(errorMessage(error));
    }
    try {
      setGroups(await listTargetGroups());
    } catch (error) {
      setGroupsError(errorMessage(error));
    }
    setLoadingHosts(true);
    setHostsError(null);
    try {
      const response = await listHosts(50);
      setHosts(response.hosts);
      setHostsNote(response.note);
    } catch (error) {
      setHostsError(errorMessage(error));
    } finally {
      setLoadingHosts(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const openCreate = () => {
    setEditing(null);
    setGroupName('');
    setGroupTargets('127.0.0.1');
    setGroupExcludes('');
    setGroupFormError(null);
    setEditorOpen(true);
  };

  const openEdit = (group: TargetGroupRecord) => {
    setEditing(group);
    setGroupName(group.name);
    setGroupTargets(group.targets);
    setGroupExcludes(group.exclude_targets);
    setGroupFormError(null);
    setEditorOpen(true);
  };

  const handleSaveGroup = async (event: FormEvent) => {
    event.preventDefault();
    if (savingGroup) return;
    if (!groupName.trim() || !groupTargets.trim()) {
      setGroupFormError('Le nom et les cibles sont obligatoires.');
      return;
    }
    setSavingGroup(true);
    setGroupFormError(null);
    try {
      const payload = {
        name: groupName.trim(),
        targets: groupTargets.trim(),
        exclude_targets: groupExcludes.trim(),
      };
      if (editing) {
        await updateTargetGroup(editing.id, payload);
      } else {
        await createTargetGroup(payload);
      }
      setEditorOpen(false);
      setGroups(await listTargetGroups());
    } catch (error) {
      setGroupFormError(errorMessage(error));
    } finally {
      setSavingGroup(false);
    }
  };

  const handleDeleteGroup = async (group: TargetGroupRecord) => {
    if (!window.confirm(`Supprimer le groupe de cibles « ${group.name} » ?`)) return;
    try {
      await deleteTargetGroup(group.id);
      if (selectedGroup?.id === group.id) setSelectedGroup(null);
      setGroups(await listTargetGroups());
    } catch (error) {
      setGroupsError(errorMessage(error));
    }
  };

  const latestHosts = hosts.slice(0, 10);

  return (
    <div className="space-y-6">
      <InfoBanner tone="info">
        La découverte réseau combine l’inventaire passif des interfaces locales, des groupes de cibles
        enregistrés et le moteur de découverte d’hôtes. Par défaut, les sondes restent limitées au
        loopback ; le réseau local privé exige une double confirmation explicite dans le formulaire.
      </InfoBanner>

      <div className="grid gap-5 xl:grid-cols-[0.95fr_1.05fr]">
        <div className="space-y-5">
          <section className="card p-5">
            <div className="flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <div className="flex size-9 items-center justify-center rounded-xl border border-line-strong bg-elevated text-mint">
                  <Network className="size-4" aria-hidden="true" />
                </div>
                <div>
                  <h2 className="text-base font-semibold text-ink">Interfaces locales</h2>
                  <p className="text-xs text-muted">Inventaire passif, sans émission de paquet.</p>
                </div>
              </div>
              <button type="button" className="icon-btn" onClick={() => void refresh()} aria-label="Actualiser">
                <RefreshCw className="size-4" />
              </button>
            </div>
            {interfaceError && <div className="mt-4"><ErrorBanner message={interfaceError} onRetry={() => void refresh()} /></div>}
            {!interfaces && !interfaceError && (
              <div className="mt-4 flex items-center gap-2 text-sm text-muted"><Spinner /> Chargement…</div>
            )}
            {interfaces && (
              <>
                <ul className="mt-4 space-y-2">
                  {interfaces.interfaces.map((iface) => (
                    <li key={`${iface.index}-${iface.name}`} className="rounded-xl border border-line bg-canvas/50 p-3">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="mono text-sm font-medium text-ink">{iface.name}</span>
                        <Pill tone={iface.internal ? 'muted' : 'mint'}>{iface.internal ? 'interne' : 'externe'}</Pill>
                        {iface.mac_address && <span className="mono text-[11px] text-faint">{iface.mac_address}</span>}
                      </div>
                      <ul className="mt-2 space-y-1">
                        {iface.addresses.map((addr) => (
                          <li key={addr.address} className="flex flex-wrap items-center gap-2 text-xs">
                            <span className="mono text-mint/90">{addr.address}{addr.prefix_len !== null ? `/${addr.prefix_len}` : ''}</span>
                            {addr.subnet && <span className="mono text-muted">réseau {addr.subnet}</span>}
                          </li>
                        ))}
                      </ul>
                    </li>
                  ))}
                </ul>
                <p className="mt-3 text-xs leading-relaxed text-muted">{interfaces.note}</p>
              </>
            )}
          </section>

          <section className="card p-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="text-base font-semibold text-ink">Groupes de cibles</h2>
                <p className="mt-0.5 text-sm text-muted">Réutilisables dans le constructeur de scans.</p>
              </div>
              <button type="button" className="btn-sm btn-primary" onClick={openCreate}>
                <Plus className="size-3.5" aria-hidden="true" />
                Nouveau groupe
              </button>
            </div>
            {groupsError && <div className="mt-3"><ErrorBanner message={groupsError} /></div>}
            {groups.length === 0 ? (
              <p className="mt-4 rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-5 text-center text-sm text-muted">
                Aucun groupe enregistré. Créez-en un pour préremplir vos scans.
              </p>
            ) : (
              <ul className="mt-4 space-y-2">
                {groups.map((group) => (
                  <li key={group.id} className="rounded-xl border border-line bg-canvas/50 p-3">
                    <div className="flex flex-wrap items-start justify-between gap-2">
                      <div className="min-w-0">
                        <p className="text-sm font-medium text-ink">{group.name}</p>
                        <p className="mono mt-1 break-all text-xs text-muted">{group.targets}</p>
                        {group.exclude_targets && (
                          <p className="mono mt-0.5 break-all text-[11px] text-faint">exclus : {group.exclude_targets}</p>
                        )}
                      </div>
                      <div className="flex shrink-0 items-center gap-1">
                        <button
                          type="button"
                          className="icon-btn size-8"
                          title="Préremplir la découverte"
                          aria-label={`Utiliser le groupe ${group.name}`}
                          onClick={() => {
                            setSelectedGroup(group);
                            setScanTargets(group.targets);
                            setScanKey((value) => value + 1);
                          }}
                        >
                          <Radar className="size-3.5" />
                        </button>
                        <button
                          type="button"
                          className="icon-btn size-8"
                          title="Modifier"
                          aria-label={`Modifier ${group.name}`}
                          onClick={() => openEdit(group)}
                        >
                          <Edit3 className="size-3.5" />
                        </button>
                        <button
                          type="button"
                          className="icon-btn size-8"
                          title="Supprimer"
                          aria-label={`Supprimer ${group.name}`}
                          onClick={() => void handleDeleteGroup(group)}
                        >
                          <Trash2 className="size-3.5" />
                        </button>
                      </div>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section className="card p-5">
            <div className="flex items-center justify-between gap-3">
              <h2 className="text-base font-semibold text-ink">Derniers hôtes observés</h2>
              <Link to="/hosts" className="btn-sm btn-secondary">Tout explorer</Link>
            </div>
            {hostsError && <div className="mt-3"><ErrorBanner message={hostsError} /></div>}
            {loadingHosts && latestHosts.length === 0 ? (
              <div className="mt-4 flex items-center gap-2 text-sm text-muted"><Spinner /> Chargement…</div>
            ) : latestHosts.length === 0 ? (
              <p className="mt-4 rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-5 text-center text-sm text-muted">
                Aucun hôte observé pour le moment. Lancez une découverte pour commencer.
              </p>
            ) : (
              <ul className="mt-4 divide-y divide-line/70">
                {latestHosts.map((host) => (
                  <li key={`${host.scan_id}-${host.ip}`} className="flex flex-wrap items-center justify-between gap-2 py-2.5 first:pt-0 last:pb-0">
                    <div className="min-w-0">
                      <span className="mono text-xs font-medium text-ink">{host.ip}</span>
                      {host.hostname && <span className="ml-2 text-xs text-muted">{host.hostname}</span>}
                      <p className="mt-0.5 text-[11px] text-faint">
                        {formatDateTime(host.scan_started_at_unix_ms)} · {host.open_ports.length} port(s) ouvert(s) · scan {shortId(host.scan_id)}
                      </p>
                    </div>
                    <Pill tone={host.availability === 'Available' ? 'mint' : host.availability === 'Uncertain' ? 'warning' : 'muted'}>
                      {host.availability === 'Available' ? 'Disponible' : host.availability === 'Uncertain' ? 'Incertain' : 'Non observé'}
                    </Pill>
                  </li>
                ))}
              </ul>
            )}
            {hostsNote && <p className="mt-3 text-[11px] text-faint">{hostsNote}</p>}
          </section>
        </div>

        <div className="space-y-3">
          {selectedGroup && (
            <InfoBanner tone="mint">
              Groupe « {selectedGroup.name} » chargé dans le formulaire de découverte.
              {selectedGroup.exclude_targets ? ` Exclusions : ${selectedGroup.exclude_targets}.` : ''}
            </InfoBanner>
          )}
          <ScanForm
            key={scanKey}
            defaultKind="host_discovery"
            initialTargets={scanTargets}
            initialExcludeTargets={selectedGroup?.exclude_targets ?? ''}
            title="Lancer une découverte d’hôtes"
            description="Découverte TCP légère. Confirmez le plan avant toute émission de sonde."
            submitLabel="Préparer le plan de découverte"
          />
        </div>
      </div>

      <Modal
        open={editorOpen}
        onClose={() => !savingGroup && setEditorOpen(false)}
        title={editing ? 'Modifier le groupe de cibles' : 'Nouveau groupe de cibles'}
        footer={
          <>
            <button type="button" className="btn btn-secondary" onClick={() => setEditorOpen(false)} disabled={savingGroup}>
              Annuler
            </button>
            <button type="submit" form="target-group-form" className="btn btn-primary" disabled={savingGroup}>
              {savingGroup ? <Spinner className="size-4" /> : null}
              Enregistrer
            </button>
          </>
        }
      >
        <form id="target-group-form" className="space-y-4" onSubmit={(event) => void handleSaveGroup(event)}>
          <div>
            <label htmlFor="tg-name" className="label">Nom</label>
            <input id="tg-name" className="input" value={groupName} onChange={(event) => setGroupName(event.target.value)} placeholder="Labo local" />
          </div>
          <div>
            <label htmlFor="tg-targets" className="label">Cibles</label>
            <textarea id="tg-targets" className="input mono" rows={3} value={groupTargets} onChange={(event) => setGroupTargets(event.target.value)} placeholder="127.0.0.1, 192.168.1.10-192.168.1.20" />
          </div>
          <div>
            <label htmlFor="tg-excludes" className="label">Cibles exclues (optionnel)</label>
            <input id="tg-excludes" className="input mono" value={groupExcludes} onChange={(event) => setGroupExcludes(event.target.value)} placeholder="192.168.1.1" />
          </div>
          {groupFormError && <div role="alert" className="rounded-xl border border-danger/30 bg-danger/10 px-3.5 py-3 text-sm text-danger">{groupFormError}</div>}
        </form>
      </Modal>
    </div>
  );
}

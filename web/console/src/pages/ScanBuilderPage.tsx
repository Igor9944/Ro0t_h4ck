import { useCallback, useEffect, useState, type FormEvent } from 'react';
import {
  Edit3,
  Plus,
  Save,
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
  createProfile,
  deleteProfile,
  errorMessage,
  listProfiles,
  listTargetGroups,
  updateProfile,
} from '../lib/api';
import type { ScanProfileRecord, TargetGroupRecord } from '../types';

export function ScanBuilderPage() {
  const [profiles, setProfiles] = useState<ScanProfileRecord[]>([]);
  const [groups, setGroups] = useState<TargetGroupRecord[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const [formKey, setFormKey] = useState(0);
  const [builderTargets, setBuilderTargets] = useState('127.0.0.1');
  const [builderExcludes, setBuilderExcludes] = useState('');
  const [selectionNote, setSelectionNote] = useState<string | null>(null);

  const [editorOpen, setEditorOpen] = useState(false);
  const [editing, setEditing] = useState<ScanProfileRecord | null>(null);
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [ports, setPorts] = useState('22,80,443,8000-8010');
  const [protocol, setProtocol] = useState('tcp');
  const [saving, setSaving] = useState(false);
  const [editorError, setEditorError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [profileList, groupList] = await Promise.all([listProfiles(), listTargetGroups()]);
      setProfiles(profileList);
      setGroups(groupList);
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const openCreate = () => {
    setEditing(null);
    setName('');
    setDescription('');
    setPorts('22,80,443,8000-8010');
    setProtocol('tcp');
    setEditorError(null);
    setEditorOpen(true);
  };

  const openEdit = (record: ScanProfileRecord) => {
    if (record.builtin) {
      setError('Les profils intégrés sont en lecture seule.');
      return;
    }
    setEditing(record);
    setName(record.name);
    setDescription(record.description);
    setPorts(record.ports);
    setProtocol(record.protocol || 'tcp');
    setEditorError(null);
    setEditorOpen(true);
  };

  const handleSave = async (event: FormEvent) => {
    event.preventDefault();
    if (saving) return;
    if (!name.trim() || !ports.trim()) {
      setEditorError('Le nom et la liste de ports sont obligatoires.');
      return;
    }
    setSaving(true);
    setEditorError(null);
    try {
      const payload = {
        name: name.trim(),
        description: description.trim(),
        ports: ports.trim(),
        protocol,
      };
      if (editing) {
        await updateProfile(editing.id, payload);
      } else {
        await createProfile(payload);
      }
      setEditorOpen(false);
      await load();
    } catch (saveError) {
      setEditorError(errorMessage(saveError));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (record: ScanProfileRecord) => {
    if (record.builtin) {
      setError('Un profil intégré ne peut pas être supprimé.');
      return;
    }
    if (!window.confirm(`Supprimer le profil « ${record.name} » ?`)) return;
    try {
      await deleteProfile(record.id);
      await load();
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    }
  };

  const useTargets = (label: string, targets: string, excludes: string) => {
    setBuilderTargets(targets);
    setBuilderExcludes(excludes);
    setSelectionNote(`Cibles de « ${label} » chargées dans le constructeur.`);
    setFormKey((value) => value + 1);
  };

  const customProfiles = profiles.filter((record) => !record.builtin);
  const builtinProfiles = profiles.filter((record) => record.builtin);

  return (
    <div className="space-y-5">
      <InfoBanner tone="info">
        Le constructeur combine un formulaire complet (type de scan, cibles, ports, options
        avancées) avec la gestion de profils personnalisés et de groupes de cibles. Les profils
        intégrés restent en lecture seule. Toute cible privée exige la double confirmation opt-in
        dans le formulaire.
      </InfoBanner>

      {error && <ErrorBanner message={error} onRetry={() => void load()} />}

      {selectionNote && <InfoBanner tone="mint">{selectionNote}</InfoBanner>}

      <div className="grid gap-5 xl:grid-cols-[0.9fr_1.1fr]">
        <div className="space-y-5">
          <section className="card p-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="text-base font-semibold text-ink">Profils de ports personnalisés</h2>
                <p className="mt-0.5 text-sm text-muted">Réutilisables dans le type de scan et les profils.</p>
              </div>
              <button type="button" className="btn-sm btn-primary" onClick={openCreate}>
                <Plus className="size-3.5" aria-hidden="true" />
                Nouveau profil
              </button>
            </div>

            {loading && profiles.length === 0 ? (
              <div className="mt-4 flex items-center gap-2 text-sm text-muted"><Spinner /> Chargement…</div>
            ) : (
              <>
                {customProfiles.length > 0 && (
                  <ul className="mt-4 space-y-2">
                    {customProfiles.map((record) => (
                      <li key={record.id} className="rounded-xl border border-mint/25 bg-mint/[0.04] p-3">
                        <div className="flex flex-wrap items-start justify-between gap-2">
                          <div className="min-w-0">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="text-sm font-medium text-ink">{record.name}</span>
                              <Pill tone="mint">personnalisé</Pill>
                              <span className="mono text-[11px] text-faint">{record.id}</span>
                            </div>
                            {record.description && <p className="mt-1 text-xs text-muted">{record.description}</p>}
                            <p className="mono mt-1 break-all text-xs text-mint/90">{record.ports}</p>
                            <p className="mt-0.5 text-[11px] text-faint">protocole {record.protocol}</p>
                          </div>
                          <div className="flex shrink-0 gap-1">
                            <button type="button" className="icon-btn size-8" title="Modifier" aria-label={`Modifier ${record.name}`} onClick={() => openEdit(record)}>
                              <Edit3 className="size-3.5" />
                            </button>
                            <button type="button" className="icon-btn size-8" title="Supprimer" aria-label={`Supprimer ${record.name}`} onClick={() => void handleDelete(record)}>
                              <Trash2 className="size-3.5" />
                            </button>
                          </div>
                        </div>
                      </li>
                    ))}
                  </ul>
                )}

                <details className="mt-4 rounded-xl border border-line bg-canvas/40 p-3.5" open={customProfiles.length === 0}>
                  <summary className="cursor-pointer text-sm font-medium text-ink">
                    Profils intégrés ({builtinProfiles.length}) — lecture seule
                  </summary>
                  <ul className="mt-3 space-y-2">
                    {builtinProfiles.map((record) => (
                      <li key={record.id} className="rounded-lg border border-line bg-panel-strong/50 p-2.5">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-sm text-ink">{record.name}</span>
                          <Pill tone="info">intégré</Pill>
                          <span className="mono text-[11px] text-faint">{record.id}</span>
                        </div>
                        {record.description && <p className="mt-1 text-xs text-muted">{record.description}</p>}
                      </li>
                    ))}
                  </ul>
                </details>
              </>
            )}
          </section>

          <section className="card p-5">
            <h2 className="text-base font-semibold text-ink">Groupes de cibles</h2>
            <p className="mt-0.5 text-sm text-muted">
              Charger un groupe préremplit les cibles du constructeur. Gérez-les dans Découverte réseau.
            </p>
            {groups.length === 0 ? (
              <p className="mt-4 rounded-xl border border-dashed border-line-strong bg-canvas/40 px-4 py-5 text-center text-sm text-muted">
                Aucun groupe de cibles enregistré.
              </p>
            ) : (
              <ul className="mt-4 space-y-2">
                {groups.map((group) => (
                  <li key={group.id} className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-line bg-canvas/40 p-3">
                    <div className="min-w-0">
                      <p className="text-sm font-medium text-ink">{group.name}</p>
                      <p className="mono mt-0.5 break-all text-xs text-muted">{group.targets}</p>
                    </div>
                    <button
                      type="button"
                      className="btn-sm btn-secondary"
                      onClick={() => useTargets(group.name, group.targets, group.exclude_targets)}
                    >
                      Utiliser
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>

        <ScanForm
          key={formKey}
          defaultKind="tcp_scan"
          initialTargets={builderTargets}
          initialExcludeTargets={builderExcludes}
          title="Constructeur de scan"
          description="Tous les paramètres du plan au même endroit, avec validation backend avant exécution."
          submitLabel="Préparer le plan personnalisé"
        />
      </div>

      <Modal
        open={editorOpen}
        onClose={() => !saving && setEditorOpen(false)}
        title={editing ? `Modifier le profil ${editing.name}` : 'Nouveau profil de ports'}
        footer={
          <>
            <button type="button" className="btn btn-secondary" onClick={() => setEditorOpen(false)} disabled={saving}>
              Annuler
            </button>
            <button type="submit" form="profile-form" className="btn btn-primary" disabled={saving}>
              {saving ? <Spinner className="size-4" /> : <Save className="size-4" aria-hidden="true" />}
              Enregistrer
            </button>
          </>
        }
      >
        <form id="profile-form" className="space-y-4" onSubmit={(event) => void handleSave(event)}>
          <div>
            <label htmlFor="pr-name" className="label">Nom</label>
            <input id="pr-name" className="input" value={name} onChange={(event) => setName(event.target.value)} placeholder="Web locale" />
          </div>
          <div>
            <label htmlFor="pr-desc" className="label">Description (optionnel)</label>
            <input id="pr-desc" className="input" value={description} onChange={(event) => setDescription(event.target.value)} />
          </div>
          <div>
            <label htmlFor="pr-ports" className="label">Ports (liste et/ou plages)</label>
            <input id="pr-ports" className="input mono" value={ports} onChange={(event) => setPorts(event.target.value)} placeholder="22,80,8000-8010" spellCheck={false} />
          </div>
          <div>
            <label htmlFor="pr-proto" className="label">Protocole indicatif</label>
            <select id="pr-proto" className="input mono" value={protocol} onChange={(event) => setProtocol(event.target.value)}>
              <option value="tcp">tcp</option>
              <option value="udp">udp</option>
              <option value="both">both</option>
            </select>
          </div>
          {editorError && (
            <div role="alert" className="rounded-xl border border-danger/30 bg-danger/10 px-3.5 py-3 text-sm text-danger">
              {editorError}
            </div>
          )}
        </form>
      </Modal>
    </div>
  );
}

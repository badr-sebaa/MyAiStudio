import clsx from "clsx";
import { FileText, Film, Image as ImageIcon, Link2, Music, Palette, Plus, Save, Sparkles, Trash2, Upload } from "lucide-react";
import { useEffect, useState } from "react";
import { TextModelPicker, VisualEditor, VoiceEditor } from "../components/pickers";
import { Button, Card, CardHeader, confirmAction, Empty, Field, IconButton, Input, Notice, PageHeader, Select, Slider, Spinner, Textarea, Toggle, toast } from "../components/ui";
import { api, errorText, isTauri, pickFiles } from "../lib/api";
import { FORMATS } from "../lib/format";
import { useAsync } from "../lib/hooks";
import type { AppSettings, Style, StyleReference } from "../lib/types";

const KIND_ICON = { video: Film, image: ImageIcon, audio: Music, text: FileText, youtube: Link2 };
const KIND_LABEL = { video: "Vidéo", image: "Image", audio: "Audio", text: "Texte", youtube: "Lien YouTube" };

function blank(): Style {
  return { id: "", name: "Nouveau style", description: "", instructions: "", analysis: "", references: [], overrides: {}, createdAt: 0, updatedAt: 0 };
}

const newRef = (kind: StyleReference["kind"], value: string): StyleReference => ({ id: `tmp-${Math.random().toString(36).slice(2)}`, kind, value, note: "" });

export default function Styles() {
  const list = useAsync(() => api.listStyles());
  const settings = useAsync(() => api.getSettings());
  const configured = useAsync(() => api.configuredProviders());
  const [current, setCurrent] = useState<Style | null>(null);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [analyzing, setAnalyzing] = useState(false);
  const [yt, setYt] = useState("");

  useEffect(() => {
    if (!current && list.data?.length) setCurrent(list.data[0]);
  }, [list.data, current]);

  const update = (patch: Partial<Style>) => {
    if (!current) return;
    setCurrent({ ...current, ...patch });
    setDirty(true);
  };

  const save = async (s = current): Promise<Style | null> => {
    if (!s) return null;
    setSaving(true);
    try {
      const saved = await api.saveStyle(s);
      setCurrent(saved);
      setDirty(false);
      await list.reload();
      toast("Style enregistré", "success");
      return saved;
    } catch (e) {
      toast(errorText(e), "danger");
      return null;
    } finally {
      setSaving(false);
    }
  };

  const analyze = async () => {
    if (!current) return;
    const saved = dirty || !current.id ? await save() : current;
    if (!saved) return;
    setAnalyzing(true);
    try {
      const analysis = await api.analyzeStyle(saved.id);
      setCurrent({ ...saved, analysis });
      await list.reload();
      toast("Analyse terminée : le guide de style sera utilisé pour chaque script.", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setAnalyzing(false);
    }
  };

  const addFiles = async () => {
    const paths = await pickFiles({
      multiple: true,
      filters: [{ name: "Références", extensions: ["mp4", "mov", "webm", "mkv", "m4v", "png", "jpg", "jpeg", "webp", "mp3", "wav", "m4a", "txt", "md"] }],
    });
    if (!paths.length || !current) return;
    const kinds = await api.classifyFiles(paths);
    update({ references: [...current.references, ...kinds.map((k) => newRef(k.kind, k.path))] });
  };

  const remove = async () => {
    if (!current?.id) {
      setCurrent(list.data?.[0] ?? null);
      return;
    }
    if (!(await confirmAction(`Supprimer le style « ${current.name} » ?`))) return;
    try {
      await api.deleteStyle(current.id);
      setCurrent(null);
      await list.reload();
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  return (
    <div>
      <PageHeader
        title="Styles & références"
        subtitle="Donne à l'IA des vidéos, images, liens YouTube ou scripts d'exemple. Elle en tire un guide de style (structure, ton, rythme, visuels) réutilisé pour chaque nouvelle vidéo."
        actions={
          <Button variant="primary" icon={<Plus className="size-4" />} onClick={() => { setCurrent(blank()); setDirty(true); }}>
            Nouveau style
          </Button>
        }
      />
      <div className="grid gap-6 lg:grid-cols-[280px_1fr]">
        <Card className="h-fit overflow-hidden">
          {list.loading && !list.data ? (
            <Spinner className="m-6" />
          ) : list.data?.length ? (
            <div className="divide-y divide-line">
              {list.data.map((s) => (
                <button
                  key={s.id}
                  onClick={() => { setCurrent(s); setDirty(false); }}
                  className={clsx("flex w-full flex-col items-start gap-0.5 px-4 py-3 text-left transition hover:bg-panel-2", current?.id === s.id && "bg-panel-2")}
                >
                  <span className="font-medium text-ink">{s.name}</span>
                  <span className="text-xs text-ink-3">
                    {s.references.length} réf. · {s.analysis ? "analysé ✔" : "non analysé"}
                  </span>
                </button>
              ))}
            </div>
          ) : (
            <Empty icon={<Palette className="size-5" />} title="Aucun style">Crée ton premier style à partir de vidéos que tu aimes.</Empty>
          )}
        </Card>

        {current ? (
          <div className="flex flex-col gap-5">
            <Card>
              <CardHeader
                title={current.id ? current.name : "Nouveau style"}
                actions={
                  <>
                    <IconButton label="Supprimer" onClick={remove}>
                      <Trash2 className="size-4" />
                    </IconButton>
                    <Button size="sm" variant="primary" loading={saving} disabled={!dirty} onClick={() => save()} icon={<Save className="size-3.5" />}>
                      Enregistrer
                    </Button>
                  </>
                }
              />
              <div className="grid gap-4 p-5 md:grid-cols-2">
                <Field label="Nom">
                  <Input value={current.name} onChange={(e) => update({ name: e.target.value })} />
                </Field>
                <Field label="Description courte">
                  <Input value={current.description} onChange={(e) => update({ description: e.target.value })} placeholder="Ex. faits historiques surprenants, ton mystérieux" />
                </Field>
                <Field label="Consignes permanentes" hint="Toujours appliquées aux scripts de ce style (hook, appel à l'action, interdits...)." className="md:col-span-2">
                  <Textarea value={current.instructions} onChange={(e) => update({ instructions: e.target.value })} placeholder="Commence toujours par une question choc. Termine par « Abonne-toi pour la partie 2 »." />
                </Field>
              </div>
            </Card>

            <Card>
              <CardHeader
                title="Références"
                subtitle="Gemini regarde directement les vidéos et liens YouTube ; avec Claude ou GPT, MyIAStudio extrait des images clés et transcrit la voix."
                actions={
                  <Button size="sm" icon={<Upload className="size-3.5" />} onClick={addFiles} disabled={!isTauri}>
                    Ajouter des fichiers
                  </Button>
                }
              />
              <div className="flex flex-col gap-3 p-5">
                <div className="flex gap-2">
                  <Input value={yt} onChange={(e) => setYt(e.target.value)} placeholder="Coller un lien YouTube (vidéo ou Short)..." />
                  <Button
                    disabled={!/^https?:\/\/(www\.)?(youtube\.com|youtu\.be)\//.test(yt.trim())}
                    onClick={() => {
                      update({ references: [...current.references, newRef("youtube", yt.trim())] });
                      setYt("");
                    }}
                  >
                    Ajouter
                  </Button>
                  <Button variant="ghost" onClick={() => update({ references: [...current.references, newRef("text", "")] })}>
                    + Texte
                  </Button>
                </div>
                {current.references.length === 0 && <p className="py-4 text-center text-[13px] text-ink-3">Aucune référence. Ajoute 1 à 5 vidéos représentatives du style voulu.</p>}
                {current.references.map((r, i) => {
                  const Icon = KIND_ICON[r.kind] ?? FileText;
                  return (
                    <div key={r.id} className="flex gap-3 rounded-xl border border-line bg-bg/50 p-3">
                      <div className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-accent/12 text-accent shadow-[inset_0_1px_0_rgb(255_255_255/0.1)]">
                        <Icon className="size-4" />
                      </div>
                      <div className="flex min-w-0 flex-1 flex-col gap-2">
                        <div className="flex items-center gap-2">
                          <span className="text-xs font-semibold text-ink-2">{KIND_LABEL[r.kind]}</span>
                          {r.kind !== "text" && <span className="selectable truncate font-mono text-xs text-ink-3" title={r.value}>{r.value}</span>}
                        </div>
                        {r.kind === "text" && (
                          <Textarea
                            value={r.value}
                            onChange={(e) => update({ references: current.references.map((x, j) => (j === i ? { ...x, value: e.target.value } : x)) })}
                            placeholder="Colle ici un script ou un texte d'exemple..."
                            className="min-h-20"
                          />
                        )}
                        <Input
                          value={r.note}
                          onChange={(e) => update({ references: current.references.map((x, j) => (j === i ? { ...x, note: e.target.value } : x)) })}
                          placeholder="Note : ce que tu aimes dans cette référence (optionnel)"
                          className="h-8 text-[13px]"
                        />
                      </div>
                      <IconButton label="Retirer" onClick={() => update({ references: current.references.filter((_, j) => j !== i) })}>
                        <Trash2 className="size-4" />
                      </IconButton>
                    </div>
                  );
                })}
              </div>
            </Card>

            <Card>
              <CardHeader
                title="Guide de style (analyse IA)"
                subtitle="Généré à partir des références — modifiable à la main. Injecté dans le prompt de chaque script."
                actions={
                  <Button size="sm" variant="primary" loading={analyzing} disabled={!current.references.length} onClick={analyze} icon={<Sparkles className="size-3.5" />}>
                    {current.analysis ? "Ré-analyser" : "Analyser avec l'IA"}
                  </Button>
                }
              />
              <div className="p-5">
                {analyzing && <Notice>Analyse en cours... (jusqu'à quelques minutes pour des vidéos longues)</Notice>}
                <Textarea value={current.analysis} onChange={(e) => update({ analysis: e.target.value })} placeholder="Lance l'analyse ou écris toi-même le guide de style." className="mt-2 min-h-56 font-mono text-xs" />
              </div>
            </Card>

            {settings.data && <StyleOverrides style={current} settings={settings.data} configured={configured.data} onChange={(overrides) => update({ overrides })} />}
          </div>
        ) : (
          <Card>
            <Empty icon={<Palette className="size-5" />} title="Choisis ou crée un style" />
          </Card>
        )}
      </div>
    </div>
  );
}

function StyleOverrides({
  style,
  settings,
  configured,
  onChange,
}: {
  style: Style;
  settings: AppSettings;
  configured?: string[];
  onChange: (o: Style["overrides"]) => void;
}) {
  const o = style.overrides ?? {};
  const set = (patch: Partial<Style["overrides"]>) => onChange({ ...o, ...patch });
  return (
    <Card>
      <CardHeader title="Réglages propres à ce style" subtitle="Optionnel : remplacent les réglages globaux pour les vidéos de ce style (modifiables encore à la création)." />
      <div className="grid gap-5 p-5">
        <div className="grid gap-4 md:grid-cols-3">
          <Field label="Format">
            <Select
              value={o.format ?? ""}
              onChange={(e) => set({ format: e.target.value || null })}
              options={[{ value: "", label: "Par défaut" }, ...FORMATS.map((f) => ({ value: f.id, label: f.label }))]}
            />
          </Field>
          <Field label="Langue">
            <Input value={o.language ?? ""} onChange={(e) => set({ language: e.target.value || null })} placeholder={`Par défaut (${settings.language})`} />
          </Field>
          <Field label={`Durée${o.durationSec ? "" : " (par défaut)"}`}>
            <Slider value={o.durationSec ?? settings.durationSec} onChange={(v) => set({ durationSec: v })} min={15} max={180} step={5} format={(v) => `${v} s`} />
          </Field>
        </div>
        <Toggle checked={!!o.script} onChange={(v) => set({ script: v ? settings.script : null })} label="IA du script spécifique" />
        {o.script && <TextModelPicker label="IA du script" value={o.script} onChange={(script) => set({ script })} configured={configured} />}
        <Toggle checked={!!o.visuals} onChange={(v) => set({ visuals: v ? settings.visuals : null })} label="Visuels spécifiques" />
        {o.visuals && <VisualEditor value={o.visuals} onChange={(visuals) => set({ visuals })} configured={configured} />}
        <Toggle checked={!!o.voice} onChange={(v) => set({ voice: v ? settings.voice : null })} label="Voix spécifique" />
        {o.voice && <VoiceEditor value={o.voice} onChange={(voice) => set({ voice })} />}
        <Toggle checked={!!o.subtitles} onChange={(v) => set({ subtitles: v ? settings.subtitles : null })} label="Sous-titres spécifiques (style réglé dans Réglages, puis copié ici)" />
      </div>
    </Card>
  );
}

import clsx from "clsx";
import {
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  Check,
  Copy,
  ExternalLink,
  FolderOpen,
  Image as ImageIcon,
  Mic,
  Play,
  Plus,
  RotateCcw,
  Save,
  Send,
  Sparkles,
  Square,
  Trash2,
  Wand2,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { PlatformIcon, PostBadge, ProjectBadge, StepTrack, Thumb } from "../components/common";
import { TextModelPicker, VisualEditor, VoiceEditor } from "../components/pickers";
import PublishDialog from "../components/PublishDialog";
import { Button, Card, CardHeader, confirmAction, Field, IconButton, Input, Notice, Spinner, Tabs, Textarea, toast } from "../components/ui";
import { api, errorText, fileUrl } from "../lib/api";
import { duration, formatDate, parseHashtags, STEP_LABELS } from "../lib/format";
import { useAsync, useEvent, useReloadOn } from "../lib/hooks";
import type { LogEvent, LogLine, ProjectConfig, ProjectDetail as Detail, Scene, SceneInput } from "../lib/types";

type Tab = "script" | "publish" | "config" | "logs";

export default function ProjectDetail() {
  const { id = "" } = useParams();
  const navigate = useNavigate();
  const { data, error, reload } = useAsync(() => api.projectDetail(id), [id]);
  useReloadOn(["project-updated", "projects-changed", "posts-changed"], reload);
  const [tab, setTab] = useState<Tab>("script");
  const [publishOpen, setPublishOpen] = useState(false);
  const [logs, setLogs] = useState<LogLine[]>([]);

  useEffect(() => setLogs(data?.logs ?? []), [data?.logs]);
  useEvent<LogEvent>("project-log", (e) => {
    if (e.projectId === id) setLogs((l) => [...l.slice(-400), { id: Date.now(), ts: e.ts, level: e.level, message: e.message }]);
  });

  if (error) return <Notice tone="danger">{error}</Notice>;
  if (!data) return <Spinner className="m-10 size-6" />;
  const p = data.project;
  const busy = data.running || p.status === "queued" || p.status === "running";

  const act = async (fn: () => Promise<unknown>, ok?: string) => {
    try {
      await fn();
      if (ok) toast(ok, "success");
      void reload();
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  const remove = async () => {
    if (!(await confirmAction(`Supprimer « ${p.title} » et ses fichiers (vidéo, voix, visuels) ?`))) return;
    await act(async () => {
      await api.deleteProject(p.id, true);
      navigate("/projects");
    });
  };

  return (
    <div>
      <Link to="/projects" className="mb-4 inline-flex items-center gap-1.5 text-[13px] text-ink-3 hover:text-ink">
        <ArrowLeft className="size-4" /> Projets
      </Link>

      <div className="mb-5 flex flex-wrap items-start justify-between gap-4">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-3">
            <h1 className="text-2xl font-bold tracking-tight">{p.title}</h1>
            <ProjectBadge status={p.status} />
          </div>
          <p className="mt-1 text-[13px] text-ink-3">
            {data.styleName ?? "Sans style"} · {p.config.format} · {p.config.language} · créé le {formatDate(p.createdAt)}
            {p.config.variationCount > 1 && ` · variante ${p.config.variation}/${p.config.variationCount}`}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          {busy ? (
            <Button variant="danger" icon={<Square className="size-4" />} onClick={() => act(() => api.cancelProject(p.id), "Annulation demandée")}>
              Annuler
            </Button>
          ) : p.status === "review" ? (
            <Button variant="primary" icon={<Check className="size-4" />} onClick={() => act(() => api.approveScript(p.id), "Génération lancée")}>
              Valider le script et générer
            </Button>
          ) : p.status !== "done" ? (
            <Button variant="primary" icon={<Play className="size-4" />} onClick={() => act(() => api.startProject(p.id), "Génération lancée")}>
              {p.status === "draft" ? "Lancer la génération" : "Reprendre"}
            </Button>
          ) : (
            <Button variant="primary" icon={<Send className="size-4" />} onClick={() => setPublishOpen(true)}>
              Publier
            </Button>
          )}
          <Button icon={<Copy className="size-4" />} onClick={() => act(async () => navigate(`/projects/${await api.duplicateProject(p.id, true)}`), "Nouvelle variante en cours")}>
            Variante
          </Button>
          <IconButton label="Ouvrir le dossier" onClick={() => act(() => api.revealPath(p.outputPath ?? p.dir))} className="h-10 w-10 border border-line">
            <FolderOpen className="size-4" />
          </IconButton>
          <IconButton label="Supprimer" onClick={remove} disabled={busy} className="h-10 w-10 border border-line hover:text-red-300">
            <Trash2 className="size-4" />
          </IconButton>
        </div>
      </div>

      {p.error && p.status === "error" && (
        <div className="mb-5">
          <Notice tone="danger" title="La génération s'est arrêtée">
            <span className="selectable">{p.error}</span>
            <br />
            Corrige le problème (clé, crédits, prompt, fournisseur...) puis clique sur « Reprendre » : ce qui est déjà fait est conservé.
          </Notice>
        </div>
      )}
      {p.status === "review" && (
        <div className="mb-5">
          <Notice tone="warning" title="Script prêt à relire">
            Modifie les scènes ci-dessous si besoin (texte lu, visuel, texte à l'écran), enregistre, puis clique sur « Valider le script et générer ».
          </Notice>
        </div>
      )}

      <div className="grid gap-6 xl:grid-cols-[340px_1fr]">
        <div className="flex flex-col gap-4">
          <Card className="overflow-hidden">
            {p.outputPath ? (
              <video
                key={p.updatedAt}
                src={fileUrl(p.outputPath, p.updatedAt)}
                poster={fileUrl(p.thumbnailPath, p.updatedAt)}
                controls
                className={clsx("w-full bg-black", p.config.format === "16:9" ? "aspect-video" : p.config.format === "1:1" ? "aspect-square" : "aspect-[9/16]")}
              />
            ) : (
              <Thumb path={p.thumbnailPath} format={p.config.format} className="rounded-none border-0" />
            )}
            <div className="flex flex-col gap-3 p-4">
              <StepTrack steps={data.steps} />
              {data.steps.filter((s) => s.status === "running" || s.status === "error").map((s) => (
                <p key={s.step} className={clsx("text-xs", s.status === "error" ? "text-red-300" : "text-ink-2")}>
                  {STEP_LABELS[s.step]} : {s.message ?? "en cours..."}
                </p>
              ))}
              {p.outputPath && (
                <div className="flex flex-wrap gap-2">
                  <Button size="sm" icon={<Play className="size-3.5" />} onClick={() => act(() => api.openPath(p.outputPath!))}>
                    Ouvrir
                  </Button>
                  <Button size="sm" icon={<FolderOpen className="size-3.5" />} onClick={() => act(() => api.revealPath(p.outputPath!))}>
                    Dans le dossier
                  </Button>
                  <span className="ml-auto self-center text-xs text-ink-3">{duration(p.duration)}</span>
                </div>
              )}
            </div>
          </Card>
          <MetadataCard detail={data} onSaved={reload} />
        </div>

        <div className="min-w-0">
          <div className="mb-4">
            <Tabs
              value={tab}
              onChange={setTab}
              tabs={[
                { id: "script", label: `Script & scènes (${data.scenes.length})` },
                { id: "publish", label: `Publications (${data.posts.length})` },
                { id: "config", label: "Modèles de ce projet" },
                { id: "logs", label: "Journal" },
              ]}
            />
          </div>
          {tab === "script" && <ScenesEditor detail={data} busy={busy} onChanged={reload} />}
          {tab === "publish" && <PostsTab detail={data} onPublish={() => setPublishOpen(true)} onChanged={reload} />}
          {tab === "config" && <ConfigTab detail={data} busy={busy} onChanged={reload} />}
          {tab === "logs" && <LogsTab logs={logs} />}
        </div>
      </div>

      <PublishDialog project={p} open={publishOpen} onClose={() => setPublishOpen(false)} onDone={reload} />
    </div>
  );
}

// ───────────────────────────── Métadonnées ─────────────────────────────

function MetadataCard({ detail, onSaved }: { detail: Detail; onSaved: () => void }) {
  const p = detail.project;
  const [title, setTitle] = useState("");
  const [desc, setDesc] = useState("");
  const [tags, setTags] = useState("");
  const [busy, setBusy] = useState<"save" | "ai" | null>(null);
  useEffect(() => {
    setTitle(p.metadata?.title ?? p.title);
    setDesc(p.metadata?.description ?? "");
    setTags((p.metadata?.hashtags ?? []).join(" "));
  }, [p.metadata, p.title]);

  const save = async () => {
    setBusy("save");
    try {
      await api.updateMetadata(p.id, { title, description: desc, hashtags: parseHashtags(tags) });
      toast("Textes enregistrés", "success");
      onSaved();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };
  const regen = async () => {
    setBusy("ai");
    try {
      const m = await api.regenerateMetadata(p.id);
      setTitle(m.title);
      setDesc(m.description);
      setTags(m.hashtags.join(" "));
      toast("Nouveaux titre, description et hashtags proposés", "success");
      onSaved();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };

  return (
    <Card>
      <CardHeader
        title="Titre, description & hashtags"
        subtitle="Utilisés par défaut pour la publication."
        actions={
          <IconButton label="Régénérer avec l'IA" onClick={regen} disabled={!!busy || !detail.scenes.length}>
            {busy === "ai" ? <Spinner /> : <Sparkles className="size-4" />}
          </IconButton>
        }
      />
      <div className="grid gap-3 p-4">
        <Input value={title} onChange={(e) => setTitle(e.target.value)} placeholder="Titre" />
        <Textarea value={desc} onChange={(e) => setDesc(e.target.value)} placeholder="Description" className="min-h-20" />
        <Input value={tags} onChange={(e) => setTags(e.target.value)} placeholder="#hashtags" />
        <Button size="sm" onClick={save} loading={busy === "save"} icon={<Save className="size-3.5" />}>
          Enregistrer
        </Button>
      </div>
    </Card>
  );
}

// ───────────────────────────── Scènes ─────────────────────────────

function toInput(s: Scene): SceneInput {
  return { narration: s.narration, visualPrompt: s.visualPrompt, searchQuery: s.searchQuery, onScreenText: s.onScreenText };
}

function ScenesEditor({ detail, busy, onChanged }: { detail: Detail; busy: boolean; onChanged: () => void }) {
  const [edit, setEdit] = useState<SceneInput[] | null>(null);
  const [saving, setSaving] = useState(false);
  const p = detail.project;
  const scenes = detail.scenes;

  if (!scenes.length)
    return (
      <Card>
        <p className="p-6 text-[13px] text-ink-3">{busy ? "Le script est en cours d'écriture..." : "Le script n'est pas encore généré. Lance la génération."}</p>
      </Card>
    );

  const save = async () => {
    if (!edit) return;
    setSaving(true);
    try {
      await api.updateScenes(p.id, edit);
      toast("Script enregistré : seules les scènes modifiées seront régénérées.", "success");
      setEdit(null);
      onChanged();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setSaving(false);
    }
  };

  const regen = async (idx: number, what: "voice" | "visual") => {
    try {
      await api.regenerateScene(p.id, idx, what, true);
      toast(what === "voice" ? "Nouvelle voix en cours..." : "Nouveau visuel en cours...", "info");
      onChanged();
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  const words = scenes.reduce((n, s) => n + s.narration.split(/\s+/).filter(Boolean).length, 0);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-[13px] text-ink-3">
          {scenes.length} scènes · {words} mots · ≈ {Math.round(words / 2.5)} s de voix
        </p>
        {edit ? (
          <div className="flex gap-2">
            <Button size="sm" variant="ghost" onClick={() => setEdit(null)}>
              Annuler
            </Button>
            <Button size="sm" variant="primary" loading={saving} onClick={save} icon={<Save className="size-3.5" />}>
              Enregistrer le script
            </Button>
          </div>
        ) : (
          <Button size="sm" disabled={busy} onClick={() => setEdit(scenes.map(toInput))}>
            Modifier le script
          </Button>
        )}
      </div>

      {edit
        ? edit.map((s, i) => (
            <Card key={i} className="p-4">
              <div className="mb-3 flex items-center justify-between">
                <span className="text-[13px] font-semibold">Scène {i + 1}</span>
                <div className="flex gap-1">
                  <IconButton label="Monter" disabled={i === 0} onClick={() => setEdit(swap(edit, i, i - 1))}>
                    <ArrowUp className="size-4" />
                  </IconButton>
                  <IconButton label="Descendre" disabled={i === edit.length - 1} onClick={() => setEdit(swap(edit, i, i + 1))}>
                    <ArrowDown className="size-4" />
                  </IconButton>
                  <IconButton label="Supprimer la scène" onClick={() => setEdit(edit.filter((_, j) => j !== i))}>
                    <Trash2 className="size-4" />
                  </IconButton>
                </div>
              </div>
              <div className="grid gap-3">
                <Field label="Texte lu par la voix">
                  <Textarea value={s.narration} onChange={(e) => setEdit(patch(edit, i, { narration: e.target.value }))} className="min-h-16" />
                </Field>
                <div className="grid gap-3 md:grid-cols-[1.6fr_1fr_1fr]">
                  <Field label="Prompt visuel (anglais)">
                    <Textarea value={s.visualPrompt} onChange={(e) => setEdit(patch(edit, i, { visualPrompt: e.target.value }))} className="min-h-16" />
                  </Field>
                  <Field label="Mots-clés (banque vidéo)">
                    <Input value={s.searchQuery} onChange={(e) => setEdit(patch(edit, i, { searchQuery: e.target.value }))} />
                  </Field>
                  <Field label="Texte à l'écran">
                    <Input value={s.onScreenText} onChange={(e) => setEdit(patch(edit, i, { onScreenText: e.target.value }))} />
                  </Field>
                </div>
              </div>
            </Card>
          ))
        : scenes.map((s) => <SceneCard key={s.idx} scene={s} format={p.config.format} busy={busy} onRegen={regen} bust={p.updatedAt} />)}
      {edit && (
        <Button icon={<Plus className="size-4" />} onClick={() => setEdit([...edit, { narration: "", visualPrompt: "", searchQuery: "", onScreenText: "" }])}>
          Ajouter une scène
        </Button>
      )}
    </div>
  );
}

function swap<T>(arr: T[], a: number, b: number): T[] {
  const c = [...arr];
  [c[a], c[b]] = [c[b], c[a]];
  return c;
}

function patch(arr: SceneInput[], i: number, v: Partial<SceneInput>): SceneInput[] {
  return arr.map((s, j) => (j === i ? { ...s, ...v } : s));
}

function SceneCard({ scene, format, busy, onRegen, bust }: { scene: Scene; format: string; busy: boolean; onRegen: (idx: number, what: "voice" | "visual") => void; bust: number }) {
  const audio = useRef<HTMLAudioElement | null>(null);
  const [playing, setPlaying] = useState(false);
  const visual = fileUrl(scene.visualPath, bust);
  const ratio = format === "16:9" ? "aspect-video w-36" : format === "1:1" ? "aspect-square w-24" : "aspect-[9/16] w-20";

  const play = () => {
    const url = fileUrl(scene.audioPath, bust);
    if (!url) return;
    if (playing) {
      audio.current?.pause();
      setPlaying(false);
      return;
    }
    audio.current = new Audio(url);
    audio.current.onended = () => setPlaying(false);
    void audio.current.play();
    setPlaying(true);
  };

  return (
    <Card className="flex gap-4 p-4">
      <div className={clsx("relative shrink-0 overflow-hidden rounded-[14px] border border-white/10 bg-white/5", ratio)}>
        {visual && scene.visualKind === "video" ? (
          <video src={visual} muted loop playsInline className="size-full object-cover" onMouseEnter={(e) => void e.currentTarget.play()} onMouseLeave={(e) => e.currentTarget.pause()} />
        ) : visual ? (
          <img src={visual} alt="" className="size-full object-cover" draggable={false} />
        ) : (
          <div className="flex size-full items-center justify-center">
            {scene.status === "running" ? <Spinner /> : <ImageIcon className="size-5 text-ink-3" />}
          </div>
        )}
      </div>
      <div className="flex min-w-0 flex-1 flex-col gap-1.5">
        <div className="flex items-center gap-2 text-xs text-ink-3">
          <span className="font-semibold text-ink-2">Scène {scene.idx + 1}</span>
          {scene.audioDuration != null && <span>· {scene.audioDuration.toFixed(1)} s</span>}
          {scene.voiceAccount && <span>· voix : {scene.voiceAccount}</span>}
          {scene.onScreenText && <span className="truncate rounded bg-panel-2 px-1.5 text-ink-2">« {scene.onScreenText} »</span>}
        </div>
        <p className="selectable leading-relaxed text-ink">{scene.narration}</p>
        <p className="selectable line-clamp-2 text-xs text-ink-3" title={scene.visualPrompt}>
          🎬 {scene.visualPrompt || scene.searchQuery}
        </p>
        {scene.error && <p className="text-xs text-red-300">{scene.error}</p>}
        <div className="mt-1 flex flex-wrap gap-1.5">
          <Button size="sm" variant="ghost" icon={<Mic className="size-3.5" />} disabled={!scene.audioPath} onClick={play}>
            {playing ? "Stop" : "Écouter"}
          </Button>
          <Button size="sm" variant="ghost" icon={<RotateCcw className="size-3.5" />} disabled={busy} onClick={() => onRegen(scene.idx, "voice")}>
            Nouvelle voix
          </Button>
          <Button size="sm" variant="ghost" icon={<Wand2 className="size-3.5" />} disabled={busy} onClick={() => onRegen(scene.idx, "visual")}>
            Nouveau visuel
          </Button>
        </div>
      </div>
    </Card>
  );
}

// ───────────────────────────── Publications ─────────────────────────────

function PostsTab({ detail, onPublish, onChanged }: { detail: Detail; onPublish: () => void; onChanged: () => void }) {
  const ready = detail.project.status === "done" && !!detail.project.outputPath;
  const act = async (fn: () => Promise<unknown>) => {
    try {
      await fn();
      onChanged();
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };
  return (
    <Card>
      <CardHeader
        title="Publications de cette vidéo"
        actions={
          <Button size="sm" variant="primary" disabled={!ready} onClick={onPublish} icon={<Send className="size-3.5" />}>
            Publier / programmer
          </Button>
        }
      />
      {!ready && <p className="px-5 pt-4 text-[13px] text-ink-3">La vidéo doit être terminée avant d'être publiée.</p>}
      {detail.posts.length === 0 ? (
        <p className="px-5 py-6 text-[13px] text-ink-3">Aucune publication pour l'instant.</p>
      ) : (
        <div className="divide-y divide-line">
          {detail.posts.map((x) => (
            <div key={x.id} className="flex items-center gap-3 px-5 py-3">
              <PlatformIcon platform={x.platform} />
              <div className="min-w-0 flex-1">
                <p className="text-[13px] font-medium">{x.accountName}</p>
                <p className="truncate text-xs text-ink-3" title={x.error ?? undefined}>
                  {x.error ?? formatDate(x.scheduledAt)}
                </p>
              </div>
              <PostBadge status={x.status} />
              {x.externalUrl && (
                <IconButton label="Ouvrir" onClick={() => act(() => api.openUrl(x.externalUrl!))}>
                  <ExternalLink className="size-4" />
                </IconButton>
              )}
              {(x.status === "failed" || x.status === "cancelled") && (
                <Button size="sm" variant="ghost" onClick={() => act(() => api.publishPostNow(x.id))}>
                  Réessayer
                </Button>
              )}
              {x.status === "scheduled" && (
                <Button size="sm" variant="ghost" onClick={() => act(() => api.cancelPost(x.id))}>
                  Annuler
                </Button>
              )}
            </div>
          ))}
        </div>
      )}
    </Card>
  );
}

// ───────────────────────────── Modèles du projet ─────────────────────────────

function ConfigTab({ detail, busy, onChanged }: { detail: Detail; busy: boolean; onChanged: () => void }) {
  const [cfg, setCfg] = useState<ProjectConfig>(detail.project.config);
  const configured = useAsync(() => api.configuredProviders());
  const [saving, setSaving] = useState(false);
  useEffect(() => setCfg(detail.project.config), [detail.project.config]);

  const save = async (redo?: string) => {
    setSaving(true);
    try {
      await api.updateProjectConfig(detail.project.id, cfg);
      if (redo) await api.regenerateStep(detail.project.id, redo, true);
      toast(redo ? "Réglages enregistrés, régénération lancée" : "Réglages du projet enregistrés", "success");
      onChanged();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <Notice>
        Ces réglages ne concernent que cette vidéo. Après un changement, régénère l'étape concernée : les autres parties sont conservées.
      </Notice>
      <Card className="p-5">
        <TextModelPicker label="IA du script" value={cfg.script} onChange={(script) => setCfg({ ...cfg, script })} configured={configured.data} />
        <div className="mt-3 flex justify-end">
          <Button size="sm" disabled={busy} loading={saving} onClick={() => save("script")} icon={<RotateCcw className="size-3.5" />}>
            Réécrire le script
          </Button>
        </div>
      </Card>
      <Card className="p-5">
        <VisualEditor value={cfg.visuals} onChange={(visuals) => setCfg({ ...cfg, visuals })} configured={configured.data} />
        <div className="mt-3 flex justify-end">
          <Button size="sm" disabled={busy} loading={saving} onClick={() => save("visuals")} icon={<RotateCcw className="size-3.5" />}>
            Refaire tous les visuels
          </Button>
        </div>
      </Card>
      <Card className="p-5">
        <VoiceEditor value={cfg.voice} onChange={(voice) => setCfg({ ...cfg, voice })} />
        <div className="mt-3 flex justify-end">
          <Button size="sm" disabled={busy} loading={saving} onClick={() => save("voice")} icon={<RotateCcw className="size-3.5" />}>
            Refaire toutes les voix
          </Button>
        </div>
      </Card>
      <Card className="p-5">
        <Field label="Consignes de la vidéo">
          <Textarea value={cfg.instructions} onChange={(e) => setCfg({ ...cfg, instructions: e.target.value })} />
        </Field>
        <div className="mt-3 flex justify-end gap-2">
          <Button size="sm" disabled={busy} loading={saving} onClick={() => save("render")} icon={<RotateCcw className="size-3.5" />}>
            Refaire uniquement le montage
          </Button>
          <Button size="sm" variant="primary" disabled={busy} loading={saving} onClick={() => save()} icon={<Save className="size-3.5" />}>
            Enregistrer
          </Button>
        </div>
      </Card>
    </div>
  );
}

// ───────────────────────────── Journal ─────────────────────────────

function LogsTab({ logs }: { logs: LogLine[] }) {
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => end.current?.scrollIntoView({ block: "end" }), [logs.length]);
  return (
    <Card className="max-h-[70vh] overflow-y-auto p-4 font-mono text-xs">
      {logs.length === 0 && <p className="text-ink-3">Aucun événement.</p>}
      {logs.map((l) => (
        <div key={`${l.id}-${l.ts}`} className="selectable flex gap-3 py-0.5">
          <span className="shrink-0 text-ink-3">{new Date(l.ts * 1000).toLocaleTimeString("fr-FR")}</span>
          <span
            className={clsx(
              l.level === "error" && "text-red-300",
              l.level === "warn" && "text-amber-300",
              l.level === "success" && "text-emerald-300",
              l.level === "info" && "text-ink-2",
            )}
          >
            {l.message}
          </span>
        </div>
      ))}
      <div ref={end} />
    </Card>
  );
}

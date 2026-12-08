// Éléments partagés par les pages de l'onglet VoiceStudio : état de l'application, voix, langues,
// brouillons gardés d'une page à l'autre, fichiers produits, travaux longs.

import clsx from "clsx";
import { CircleAlert, Download, FolderOpen, Loader2, Pause, Play, Square, Trash2, Upload, X } from "lucide-react";
import { createContext, useCallback, useContext, useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { Badge, Button, IconButton, Input, Progress, toast } from "../../components/ui";
import { shortName } from "../../components/VoiceStudio";
import { api, errorText, pickFiles, pickSavePath } from "../../lib/api";
import { duration as fmtDuration, relative } from "../../lib/format";
import { useEvent } from "../../lib/hooks";
import type { VsCatalog, VsEngine, VsJob, VsOutput, VsVoice } from "../../lib/types";

// ───────────────────────────── État de VoiceStudio ─────────────────────────────

export interface VsCtx {
  catalog: VsCatalog | null;
  ready: boolean;
  loading: boolean;
  reload: () => void;
  /** Ajoute tout de suite une voix qui vient d'être créée. */
  remember: (v: VsVoice) => void;
  voices: VsVoice[];
  engines: VsEngine[];
  active: VsEngine | undefined;
  /** Livres audio et doublages de la session. */
  jobs: VsJob[];
  reloadJobs: () => void;
}

export const VsContext = createContext<VsCtx | null>(null);

export function useVs(): VsCtx {
  const v = useContext(VsContext);
  if (!v) throw new Error("useVs hors de l'onglet VoiceStudio");
  return v;
}

// ───────────────────────────── Brouillons ─────────────────────────────

const drafts = new Map<string, unknown>();
const listeners = new Map<string, Set<() => void>>();

function writeDraft<T>(key: string, next: T) {
  drafts.set(key, next);
  listeners.get(key)?.forEach((l) => l());
}

/** État gardé tant que l'application est ouverte : on retrouve son texte en revenant sur la page, et un
 *  travail lancé avant d'en partir y range quand même son résultat. */
export function useDraft<T>(key: string, initial: T): [T, (v: T | ((prev: T) => T)) => void] {
  const init = useRef(initial);
  const subscribe = useCallback(
    (cb: () => void) => {
      let set = listeners.get(key);
      if (!set) listeners.set(key, (set = new Set()));
      set.add(cb);
      return () => void set.delete(cb);
    },
    [key],
  );
  const value = useSyncExternalStore(subscribe, () => (drafts.has(key) ? drafts.get(key) : init.current) as T);
  const set = useCallback(
    (v: T | ((prev: T) => T)) => {
      const prev = (drafts.has(key) ? drafts.get(key) : init.current) as T;
      writeDraft(key, typeof v === "function" ? (v as (p: T) => T)(prev) : v);
    },
    [key],
  );
  return [value, set];
}

/** Prépare un brouillon avant d'ouvrir une page (ex. « Parler avec cette voix »). */
export function setDraft<T>(key: string, update: (prev: T | undefined) => T) {
  writeDraft(key, update(drafts.get(key) as T | undefined));
}

/** La page est-elle encore affichée ? (pas de lecture automatique d'un résultat arrivé après un départ) */
export function useAlive() {
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);
  return alive;
}

// ───────────────────────────── Langues et voix ─────────────────────────────

export const VS_LANGUAGES = [
  { code: "fr", label: "Français" },
  { code: "en", label: "Anglais" },
  { code: "es", label: "Espagnol" },
  { code: "de", label: "Allemand" },
  { code: "it", label: "Italien" },
  { code: "pt", label: "Portugais" },
  { code: "nl", label: "Néerlandais" },
  { code: "ar", label: "Arabe" },
  { code: "ru", label: "Russe" },
  { code: "zh", label: "Chinois" },
  { code: "ja", label: "Japonais" },
  { code: "ko", label: "Coréen" },
  { code: "hi", label: "Hindi" },
  { code: "tr", label: "Turc" },
  { code: "pl", label: "Polonais" },
  { code: "uk", label: "Ukrainien" },
  { code: "sv", label: "Suédois" },
  { code: "ro", label: "Roumain" },
  { code: "el", label: "Grec" },
  { code: "id", label: "Indonésien" },
  { code: "vi", label: "Vietnamien" },
  { code: "he", label: "Hébreu" },
];

const ENGLISH_NAMES: Record<string, string> = {
  french: "fr",
  english: "en",
  spanish: "es",
  german: "de",
  italian: "it",
  portuguese: "pt",
  dutch: "nl",
  arabic: "ar",
  russian: "ru",
  chinese: "zh",
  japanese: "ja",
  korean: "ko",
  hindi: "hi",
};

/** « fr », « French » → « Français » ; vide ou « Auto » → null. */
export function languageLabel(lang: string | null | undefined): string | null {
  const v = (lang ?? "").trim();
  if (!v || v.toLowerCase() === "auto") return null;
  const code = ENGLISH_NAMES[v.toLowerCase()] ?? v.toLowerCase().split(/[-_]/)[0];
  return VS_LANGUAGES.find((l) => l.code === code)?.label ?? v;
}

export const languageOptions = (autoLabel: string) => [{ value: "", label: autoLabel }, ...VS_LANGUAGES.map((l) => ({ value: l.code, label: l.label }))];

/** Choix d'une voix : « default », « profile:<id> » ou « preset:<nom> ». */
export function voiceOptions(voices: VsVoice[], engine: VsEngine | undefined, opts: { presets?: boolean; defaultLabel?: string } = {}) {
  return [
    { value: "default", label: opts.defaultLabel ?? "Voix par défaut" },
    ...voices.map((v) => ({ value: `profile:${v.id}`, label: `${v.name} · ${v.kind === "design" ? "conçue" : "clonée"}` })),
    ...(opts.presets === false ? [] : (engine?.presets ?? []).map((p) => ({ value: `preset:${p}`, label: `${p} · voix du moteur` }))),
  ];
}

export function parseVoice(value: string): { voiceKind: "default" | "profile" | "preset"; voiceId: string } {
  if (value.startsWith("profile:")) return { voiceKind: "profile", voiceId: value.slice(8) };
  if (value.startsWith("preset:")) return { voiceKind: "preset", voiceId: value.slice(7) };
  return { voiceKind: "default", voiceId: "" };
}

/** Nom lisible d'une voix enregistrée (ou de la voix par défaut). */
export function voiceName(voices: VsVoice[], profileId: string | null | undefined, fallback = "Voix par défaut") {
  if (!profileId) return fallback;
  return voices.find((v) => v.id === profileId)?.name ?? "Voix supprimée";
}

export function engineOptions(engines: VsEngine[], active: VsEngine | undefined, activeId: string | null) {
  return [
    { value: "", label: active ? `Moteur actif : ${shortName(active)}` : activeId ? `Moteur actif : ${activeId}` : "Moteur actif de VoiceStudio" },
    ...engines.filter((e) => e.available).map((e) => ({ value: e.id, label: shortName(e) })),
  ];
}

// ───────────────────────────── Mise en page ─────────────────────────────

export function SectionHeader({ icon, title, subtitle, actions }: { icon: ReactNode; title: string; subtitle: ReactNode; actions?: ReactNode }) {
  return (
    <div className="mb-6 flex flex-wrap items-start justify-between gap-4">
      <div className="flex min-w-0 items-start gap-3.5">
        <span className="gradient-bg flex size-11 shrink-0 items-center justify-center rounded-2xl text-white shadow-[0_10px_24px_-10px_rgb(192_38_211/0.8)] [&_svg]:size-5">
          {icon}
        </span>
        <div className="min-w-0">
          <h1 className="font-display text-[22px] font-semibold tracking-tight">{title}</h1>
          <p className="mt-0.5 max-w-2xl text-[14px] leading-relaxed text-ink-2">{subtitle}</p>
        </div>
      </div>
      {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
    </div>
  );
}

export function Panel({ title, children, className, actions }: { title?: ReactNode; children: ReactNode; className?: string; actions?: ReactNode }) {
  return (
    <section className={clsx("tile rounded-3xl p-5", className)}>
      {(title || actions) && (
        <div className="mb-4 flex items-center justify-between gap-3">
          {title && <h2 className="font-display text-[15px] font-semibold">{title}</h2>}
          {actions}
        </div>
      )}
      {children}
    </section>
  );
}

/** Choix d'un fichier sur l'ordinateur (nom affiché, bouton « Choisir »). */
export function FilePick({
  value,
  onChange,
  extensions,
  kind,
  placeholder = "Aucun fichier choisi",
}: {
  value: string;
  onChange: (path: string) => void;
  extensions: string[];
  kind: string;
  placeholder?: string;
}) {
  const name = value.split(/[\\/]/).pop() ?? "";
  const choose = async () => {
    const [p] = await pickFiles({ filters: [{ name: kind, extensions }] });
    if (p) onChange(p);
  };
  return (
    <div className="flex gap-2">
      <Input value={name} readOnly placeholder={placeholder} title={value} onClick={() => void choose()} className="cursor-pointer" />
      <Button onClick={() => void choose()} icon={<Upload className="size-4" />}>
        Choisir
      </Button>
    </div>
  );
}

export const MEDIA_FILES = ["mp4", "mov", "m4v", "mkv", "webm", "avi", "mp3", "wav", "m4a", "aac", "ogg", "flac"];
export const VIDEO_FILES = ["mp4", "mov", "m4v", "mkv", "webm", "avi"];

/** Enregistre un fichier de VoiceStudio à l'endroit choisi. */
export async function exportMedia(path: string, suggested: string) {
  const ext = path.split(/[?#]/)[0].split(".").pop()?.toLowerCase() || "wav";
  const base =
    suggested
      .replace(/[\\/:*?"<>|]+/g, " ")
      .trim()
      .slice(0, 80) || "VoiceStudio";
  const dest = await pickSavePath({ defaultPath: `${base}.${ext}`, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
  if (!dest) return;
  try {
    await api.vsExport(path, dest);
    toast("Fichier enregistré ✔", "success");
  } catch (e) {
    toast(errorText(e), "danger");
  }
}

export async function openFolder() {
  try {
    await api.openPath(await api.vsFolder());
  } catch (e) {
    toast(errorText(e), "danger");
  }
}

// ───────────────────────────── Écoute ─────────────────────────────

/** Icône d'un bouton d'écoute : chargement, pause (en lecture) ou lecture. */
export function PlayPauseIcon({ state }: { state: "loading" | "playing" | undefined }) {
  if (state === "loading") return <Loader2 className="size-4 animate-spin" />;
  if (state === "playing") return <Pause className="size-4" />;
  return <Play className="size-4 translate-x-px" />;
}

// ───────────────────────────── Fichiers produits par les outils ─────────────────────────────

export interface ToolResult {
  key: string;
  title: string;
  output: VsOutput;
  at: number;
}

/** Résultat d'un outil : écoute, enregistrement (audio, et vidéo pour le changeur de voix). */
export function OutputCard({
  result,
  status,
  onPlay,
  onRemove,
}: {
  result: ToolResult;
  status: "loading" | "playing" | undefined;
  onPlay: () => void;
  onRemove: () => void;
}) {
  const o = result.output;
  return (
    <div className="tile flex items-center gap-3 rounded-2xl p-3">
      <IconButton label={status === "playing" ? "Pause" : "Écouter"} className="size-10 shrink-0 border border-line" onClick={onPlay}>
        <PlayPauseIcon state={status} />
      </IconButton>
      <div className="min-w-0 flex-1">
        <p className="truncate text-[14px] font-medium text-ink">{result.title}</p>
        <p className="truncate text-xs text-ink-3">{[o.duration ? fmtDuration(o.duration) : null, relative(result.at), o.note].filter(Boolean).join(" · ")}</p>
        {o.text && o.text !== result.title && <p className="mt-1 line-clamp-2 text-xs text-ink-2">« {o.text} »</p>}
      </div>
      {o.videoPath && (
        <Button size="sm" onClick={() => void exportMedia(o.videoPath as string, result.title)} icon={<Download className="size-3.5" />}>
          Vidéo
        </Button>
      )}
      <Button size="sm" onClick={() => void exportMedia(o.audioPath, result.title)} icon={<Download className="size-3.5" />}>
        {o.videoPath ? "Son" : "Enregistrer"}
      </Button>
      <IconButton label="Retirer de la liste" onClick={onRemove}>
        <X className="size-4" />
      </IconButton>
    </div>
  );
}

// ───────────────────────────── Travaux longs ─────────────────────────────

/** Travaux de la session (livres audio, doublages), tenus à jour en direct. */
export function useVsJobs() {
  const [jobs, setJobs] = useState<VsJob[]>([]);
  const reload = useCallback(async () => {
    try {
      setJobs(await api.vsJobs());
    } catch {
      // La liste reste telle quelle : elle se met à jour au prochain événement.
    }
  }, []);
  useEffect(() => void reload(), [reload]);
  useEvent<VsJob>("voicestudio-job", (job) => {
    setJobs((list) => {
      const i = list.findIndex((j) => j.id === job.id);
      if (i < 0) return [job, ...list];
      const next = [...list];
      next[i] = job;
      return next;
    });
  });
  // Filet de sécurité (et aperçu navigateur) : relecture régulière tant qu'un travail tourne.
  const running = jobs.some((j) => j.status === "running");
  const timer = useRef<ReturnType<typeof setInterval> | undefined>(undefined);
  useEffect(() => {
    if (!running) return;
    timer.current = setInterval(() => void reload(), 2500);
    return () => clearInterval(timer.current);
  }, [running, reload]);
  return { jobs, reload, setJobs };
}

const STATUS_BADGE: Record<VsJob["status"], { label: string; tone: "info" | "success" | "danger" | "neutral" }> = {
  running: { label: "en cours", tone: "info" },
  done: { label: "terminé", tone: "success" },
  error: { label: "échec", tone: "danger" },
  cancelled: { label: "arrêté", tone: "neutral" },
};

export function JobCard({ job, onChanged }: { job: VsJob; onChanged: () => void }) {
  const badge = STATUS_BADGE[job.status];
  const elapsed = (job.finishedAt ?? Math.floor(Date.now() / 1000)) - job.startedAt;
  const stop = async () => {
    await api.vsJobCancel(job.id).catch(() => false);
    toast("Arrêt demandé : VoiceStudio termine l'étape en cours puis s'arrête.", "warning");
    onChanged();
  };
  const dismiss = async () => {
    await api.vsJobDismiss(job.id).catch(() => {});
    onChanged();
  };
  return (
    <div className={clsx("tile rounded-2xl p-4", job.status === "running" && "ring-1 ring-accent/30")}>
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <p className="flex items-center gap-2 text-[14px] font-medium text-ink">
            <span className="truncate" title={job.title}>
              {job.title}
            </span>
            <Badge tone={badge.tone}>{badge.label}</Badge>
          </p>
          <p className="mt-0.5 text-xs text-ink-3">
            {job.status === "running"
              ? job.stage
              : job.status === "done"
                ? `Terminé en ${fmtDuration(elapsed)}`
                : job.status === "cancelled"
                  ? `Arrêté après ${fmtDuration(elapsed)}`
                  : job.stage
                    ? `Échec à l'étape « ${job.stage} »`
                    : "Échec"}
            {job.status === "running" && job.detail ? ` — ${job.detail}` : ""}
          </p>
        </div>
        {job.status === "running" ? (
          <Button size="sm" variant="ghost" onClick={() => void stop()} icon={<Square className="size-3.5" />}>
            Arrêter
          </Button>
        ) : (
          <IconButton label="Retirer de la liste" onClick={() => void dismiss()}>
            <Trash2 className="size-4" />
          </IconButton>
        )}
      </div>
      {job.status === "running" && (
        <div className="mt-3">
          <Progress value={job.progress ?? 0.04} active={job.progress == null} />
        </div>
      )}
      {job.error && (
        <p className="mt-2 flex items-start gap-1.5 text-[13px] leading-relaxed text-red-300">
          <CircleAlert className="mt-0.5 size-4 shrink-0" /> {job.error}
        </p>
      )}
      {job.notes.length > 0 && (
        <ul className="mt-2 grid gap-1 text-xs leading-relaxed text-amber-200/90">
          {job.notes.map((n) => (
            <li key={n}>• {n}</li>
          ))}
        </ul>
      )}
      {job.status === "done" && job.output && (
        <div className="mt-3 flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant="primary"
            onClick={() => void api.openPath(job.output as string).catch((e) => toast(errorText(e), "danger"))}
            icon={<Play className="size-3.5" />}
          >
            Ouvrir
          </Button>
          <Button
            size="sm"
            onClick={() => void api.revealPath(job.output as string).catch((e) => toast(errorText(e), "danger"))}
            icon={<FolderOpen className="size-3.5" />}
          >
            Afficher dans le dossier
          </Button>
          <span className="min-w-0 truncate text-xs text-ink-3" title={job.output}>
            {job.output.split(/[\\/]/).pop()}
          </span>
        </div>
      )}
    </div>
  );
}

/** Travaux d'un type (livres audio ou doublages), le plus récent d'abord. */
export function JobList({ jobs, kind, empty, onChanged }: { jobs: VsJob[]; kind: VsJob["kind"]; empty: string; onChanged: () => void }) {
  const mine = jobs.filter((j) => j.kind === kind);
  return (
    <Panel className="mt-6" title={kind === "book" ? "Livres audio" : "Doublages"}>
      {mine.length === 0 ? (
        <p className="py-3 text-center text-[13px] text-ink-3">{empty}</p>
      ) : (
        <div className="grid gap-2.5">
          {mine.map((j) => (
            <JobCard key={j.id} job={j} onChanged={onChanged} />
          ))}
        </div>
      )}
    </Panel>
  );
}

// Libellés et formats d'affichage (français).

import type { Platform, PostStatus, ProjectStatus, Step } from "./types";

export const TEXT_PROVIDERS = [
  { id: "anthropic", label: "Claude (Anthropic)" },
  { id: "openai", label: "GPT (OpenAI)" },
  { id: "gemini", label: "Gemini (Google)" },
];

export const VISUAL_PROVIDERS = [
  { id: "gemini_image", label: "Images IA animées — Gemini / Imagen", needs: "gemini" },
  { id: "openai_image", label: "Images IA animées — OpenAI", needs: "openai" },
  { id: "veo", label: "Vidéo IA — Google Veo", needs: "gemini" },
  { id: "fal", label: "Vidéo/Image IA — fal.ai (Kling, Wan, Seedance...)", needs: "fal" },
  { id: "pexels", label: "Banque vidéo gratuite — Pexels", needs: "pexels" },
  { id: "local", label: "Mes propres vidéos / images", needs: null },
];

export const DEFAULT_VISUAL_MODELS: Record<string, string> = {
  gemini_image: "gemini-2.5-flash-image",
  openai_image: "gpt-image-1",
  veo: "veo-3.0-fast-generate-001",
  fal: "fal-ai/kling-video/v2.1/standard/text-to-video",
  pexels: "",
  local: "",
};

export const DEFAULT_TEXT_MODELS: Record<string, string> = {
  anthropic: "claude-sonnet-5-5",
  openai: "gpt-5",
  gemini: "gemini-flash-latest",
};

export const FORMATS = [
  { id: "9:16", label: "Vertical 9:16 (Shorts, TikTok, Reels)" },
  { id: "16:9", label: "Horizontal 16:9 (YouTube)" },
  { id: "1:1", label: "Carré 1:1" },
];

export const LANGUAGES = ["français", "anglais", "espagnol", "allemand", "italien", "portugais", "arabe", "néerlandais"];

export const STEP_LABELS: Record<Step["step"], string> = {
  script: "Script",
  voice: "Voix",
  visuals: "Visuels",
  subtitles: "Sous-titres",
  render: "Montage",
};

export const PROJECT_STATUS: Record<ProjectStatus, { label: string; tone: Tone }> = {
  draft: { label: "Brouillon", tone: "neutral" },
  queued: { label: "En file d'attente", tone: "info" },
  running: { label: "En génération", tone: "info" },
  review: { label: "Script à valider", tone: "warning" },
  done: { label: "Terminée", tone: "success" },
  error: { label: "Erreur", tone: "danger" },
  cancelled: { label: "Annulée", tone: "neutral" },
};

export const POST_STATUS: Record<PostStatus, { label: string; tone: Tone }> = {
  scheduled: { label: "Programmée", tone: "info" },
  uploading: { label: "Envoi en cours", tone: "info" },
  processing: { label: "En traitement", tone: "info" },
  published: { label: "Publiée", tone: "success" },
  platform_scheduled: { label: "Programmée sur la plateforme", tone: "success" },
  draft_sent: { label: "Envoyée en brouillon", tone: "warning" },
  failed: { label: "Échec", tone: "danger" },
  cancelled: { label: "Annulée", tone: "neutral" },
};

export const PLATFORM_LABEL: Record<Platform, string> = {
  youtube: "YouTube",
  tiktok: "TikTok",
  instagram: "Instagram",
};

export type Tone = "neutral" | "info" | "success" | "warning" | "danger";

const dateFmt = new Intl.DateTimeFormat("fr-FR", { dateStyle: "medium", timeStyle: "short" });
const dayFmt = new Intl.DateTimeFormat("fr-FR", { weekday: "long", day: "numeric", month: "long" });
const timeFmt = new Intl.DateTimeFormat("fr-FR", { timeStyle: "short" });

export function formatDate(ts: number | null | undefined): string {
  if (!ts) return "—";
  return dateFmt.format(new Date(ts * 1000));
}

export function formatDay(ts: number): string {
  return dayFmt.format(new Date(ts * 1000));
}

export function formatTime(ts: number): string {
  return timeFmt.format(new Date(ts * 1000));
}

export function relative(ts: number | null | undefined): string {
  if (!ts) return "—";
  const diff = ts - Date.now() / 1000;
  const abs = Math.abs(diff);
  const rtf = new Intl.RelativeTimeFormat("fr", { numeric: "auto" });
  if (abs < 60) return rtf.format(Math.round(diff), "second");
  if (abs < 3600) return rtf.format(Math.round(diff / 60), "minute");
  if (abs < 86400) return rtf.format(Math.round(diff / 3600), "hour");
  return rtf.format(Math.round(diff / 86400), "day");
}

export function duration(sec: number | null | undefined): string {
  if (sec == null) return "—";
  const s = Math.round(sec);
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${String(s % 60).padStart(2, "0")}`;
}

export function number(n: number): string {
  return new Intl.NumberFormat("fr-FR").format(n);
}

/** Valeur pour <input type="datetime-local"> à partir d'un timestamp (heure locale). */
export function toLocalInput(ts: number): string {
  const d = new Date(ts * 1000);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function fromLocalInput(v: string): number {
  const t = new Date(v).getTime();
  return Number.isNaN(t) ? Math.floor(Date.now() / 1000) : Math.floor(t / 1000);
}

export function nowTs(): number {
  return Math.floor(Date.now() / 1000);
}

/** « #a #b » ou « a, b » → ["#a", "#b"] */
export function parseHashtags(text: string): string[] {
  const out: string[] = [];
  for (const raw of text.split(/[\s,;]+/)) {
    const t = raw.replace(/^#+/, "").replace(/[^\p{L}\p{N}_]/gu, "");
    if (!t) continue;
    const tag = `#${t}`;
    if (!out.some((o) => o.toLowerCase() === tag.toLowerCase())) out.push(tag);
  }
  return out;
}

export function overallProgress(steps: Step[]): number {
  if (!steps.length) return 0;
  const weights: Record<string, number> = { script: 0.1, voice: 0.2, visuals: 0.4, subtitles: 0.05, render: 0.25 };
  let total = 0;
  for (const s of steps) {
    const w = weights[s.step] ?? 0.2;
    total += w * (s.status === "done" || s.status === "skipped" ? 1 : s.status === "running" ? s.progress : 0);
  }
  return Math.min(1, total);
}

// Studio : à gauche la conversation avec l'IA (réponses en haut, chat en bas avec le bouton
// d'ajout de médias), à droite l'aperçu de la vidéo ; bouton Paramètres en bas, sur la séparation.

import clsx from "clsx";
import {
  ArrowUp,
  Check,
  ChevronRight,
  Clapperboard,
  FileAudio,
  FileText,
  Film,
  FolderOpen,
  History,
  ImagePlus,
  LayoutGrid,
  Mic,
  Plus,
  RefreshCw,
  Settings as SettingsIcon,
  Sparkles,
  Square,
  Trash2,
  TriangleAlert,
  Undo2,
  X,
} from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useNavigate } from "react-router";
import { Button, confirmAction, CopyButton, IconButton, MenuItem, Popover, Progress, Spinner, toast } from "../components/ui";
import { api, errorText, fileUrl, isTauri, onFileDrop, pickFiles } from "../lib/api";
import { FORMAT_SHORT, overallProgress, relative, STEP_LABELS, VISUAL_PROVIDERS } from "../lib/format";
import { useEvent } from "../lib/hooks";
import type { AppSettings, Attachment, ChatMessage, Conversation, Plan, StudioState } from "../lib/types";

const CURRENT_KEY = "myiastudio.studio.current";
const MEDIA_EXT = ["mp4", "mov", "m4v", "webm", "mkv", "avi", "png", "jpg", "jpeg", "webp", "gif", "mp3", "wav", "m4a", "aac", "ogg", "txt", "md"];

const SUGGESTIONS = [
  "Une vidéo TikTok de 30 secondes : 3 faits étonnants sur l'espace",
  "Un Short YouTube motivant pour bien commencer la semaine",
  "Une vidéo Instagram qui présente mon produit à partir des photos jointes",
];

function readCurrent(): string | null {
  try {
    return localStorage.getItem(CURRENT_KEY);
  } catch {
    return null;
  }
}

function writeCurrent(id: string | null) {
  try {
    if (id) localStorage.setItem(CURRENT_KEY, id);
    else localStorage.removeItem(CURRENT_KEY);
  } catch {
    /* stockage indisponible : la conversation n'est simplement pas mémorisée */
  }
}

/** Ouvre cette conversation au prochain affichage du Studio (depuis le Dashboard). */
export function openInStudio(id: string) {
  writeCurrent(id);
}

const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;
const extOf = (p: string) => (p.split(".").pop() ?? "").toLowerCase();
const kindOf = (p: string): Attachment["kind"] =>
  ["mp4", "mov", "m4v", "webm", "mkv", "avi"].includes(extOf(p))
    ? "video"
    : ["mp3", "wav", "m4a", "aac", "ogg"].includes(extOf(p))
      ? "audio"
      : ["txt", "md"].includes(extOf(p))
        ? "text"
        : "image";

// ───────────────────────────── Médias joints ─────────────────────────────

function MediaThumb({ path, kind, name, onRemove, small }: { path: string; kind: Attachment["kind"]; name: string; onRemove?: () => void; small?: boolean }) {
  const url = fileUrl(path);
  const size = small ? "size-14" : "size-24";
  return (
    <div className={clsx("group relative shrink-0 overflow-hidden rounded-xl bg-black/30 ring-1 ring-white/10", size)} title={name}>
      {kind === "image" && url ? (
        <img src={url} alt={name} className="size-full object-cover" draggable={false} />
      ) : kind === "video" && url ? (
        <video src={url} muted preload="metadata" className="size-full object-cover" />
      ) : (
        <div className="flex size-full flex-col items-center justify-center gap-1 px-1.5 text-ink-2">
          {kind === "video" ? <Film className="size-5" /> : kind === "audio" ? <FileAudio className="size-5" /> : kind === "text" ? <FileText className="size-5" /> : <ImagePlus className="size-5" />}
          <span className="w-full truncate text-center text-[10px] leading-tight">{name}</span>
        </div>
      )}
      {kind === "video" && url && (
        <span className="absolute bottom-1 left-1 rounded-md bg-black/60 px-1 py-0.5 text-[10px] font-medium text-white">vidéo</span>
      )}
      {onRemove && (
        <button
          type="button"
          onClick={onRemove}
          aria-label={`Retirer ${name}`}
          className="absolute top-1 right-1 flex size-5 items-center justify-center rounded-full bg-black/70 text-white opacity-90 transition hover:bg-black"
        >
          <X className="size-3" />
        </button>
      )}
    </div>
  );
}

// ───────────────────────────── Messages ─────────────────────────────

function UserBubble({ text, attachments, pending }: { text: string; attachments: Attachment[]; pending?: boolean }) {
  return (
    <div className={clsx("flex flex-col items-end gap-2", pending && "opacity-70")}>
      {attachments.length > 0 && (
        <div className="flex max-w-[85%] flex-wrap justify-end gap-2">
          {attachments.map((a) => (
            <MediaThumb key={a.path} {...a} />
          ))}
        </div>
      )}
      {text && (
        <div className="max-w-[85%] rounded-[22px] rounded-br-md bg-gradient-to-br from-violet-500/30 to-fuchsia-500/20 px-4 py-2.5 whitespace-pre-wrap text-ink shadow-[inset_0_1px_0_rgb(255_255_255/0.12),inset_0_0_0_1px_rgb(255_255_255/0.08)] selectable">
          {text}
        </div>
      )}
    </div>
  );
}

function AiAvatar() {
  return (
    <div className="flex size-9 shrink-0 items-center justify-center rounded-full bg-white/8 shadow-[inset_0_1px_0_rgb(255_255_255/0.14)]">
      <img src="/logo.svg" alt="" className="size-6" draggable={false} />
    </div>
  );
}

function Section({ label, action, children }: { label: string; action?: ReactNode; children: ReactNode }) {
  return (
    <div className="mt-4">
      <div className="mb-1.5 flex items-center justify-between gap-2">
        <span className="text-xs font-semibold tracking-wide text-ink-3 uppercase">{label}</span>
        {action}
      </div>
      {children}
    </div>
  );
}

function PlanCard({ plan, latest, onNewMeta, metaBusy }: { plan: Plan; latest: boolean; onNewMeta: () => void; metaBusy: boolean }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="tile mt-3 rounded-2xl p-4">
      <p className="text-xs font-semibold tracking-wide text-accent uppercase">Plan de la vidéo</p>
      <h3 className="mt-1 font-display text-[18px] leading-snug font-semibold text-ink selectable">{plan.title}</h3>
      <p className="mt-1 text-[13px] text-ink-3">
        {FORMAT_SHORT[plan.format] ?? plan.format} · {plan.duration} s · {plan.language} · {plan.scenes.length} scènes
      </p>

      <button
        type="button"
        onClick={() => setOpen(!open)}
        className="mt-3 flex items-center gap-1.5 text-[14px] font-medium text-ink-2 transition hover:text-ink"
      >
        <ChevronRight className={clsx("size-4 transition-transform", open && "rotate-90")} />
        {open ? "Masquer le script" : "Voir le script"}
      </button>
      {open && (
        <ol className="mt-2 grid gap-2.5">
          {plan.scenes.map((s, i) => (
            <li key={i} className="flex gap-3">
              <span className="mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-full bg-white/8 text-xs font-semibold text-ink-2">{i + 1}</span>
              <div className="min-w-0">
                <p className="leading-relaxed text-ink selectable">{s.narration}</p>
                {s.onScreenText && <p className="mt-0.5 text-xs font-semibold text-amber-200/90">À l'écran : {s.onScreenText}</p>}
              </div>
            </li>
          ))}
        </ol>
      )}

      {plan.description && (
        <Section label="Description" action={<CopyButton text={plan.description} />}>
          <p className="leading-relaxed text-ink-2 selectable">{plan.description}</p>
        </Section>
      )}
      {plan.hashtags.length > 0 && (
        <Section label="Hashtags" action={<CopyButton text={plan.hashtags.join(" ")} />}>
          <div className="flex flex-wrap gap-1.5">
            {plan.hashtags.map((t) => (
              <span key={t} className="rounded-full bg-sky-400/10 px-2.5 py-1 text-[13px] font-medium text-sky-200 selectable">
                {t}
              </span>
            ))}
          </div>
        </Section>
      )}
      {latest && (
        <div className="mt-4 border-t border-line pt-3">
          <Button size="sm" variant="ghost" loading={metaBusy} onClick={onNewMeta} icon={<RefreshCw className="size-3.5" />}>
            Autre description et hashtags
          </Button>
        </div>
      )}
    </div>
  );
}

function AssistantBubble({ message, latestPlan, onNewMeta, metaBusy }: { message: ChatMessage; latestPlan: boolean; onNewMeta: () => void; metaBusy: boolean }) {
  return (
    <div className="flex gap-3">
      <AiAvatar />
      <div className="min-w-0 flex-1 pt-1.5">
        <p className="leading-relaxed whitespace-pre-wrap text-ink selectable">{message.content}</p>
        {message.plan && <PlanCard plan={message.plan} latest={latestPlan} onNewMeta={onNewMeta} metaBusy={metaBusy} />}
      </div>
    </div>
  );
}

function Typing() {
  return (
    <div className="flex gap-3">
      <AiAvatar />
      <div className="flex items-center gap-3 pt-1.5 text-ink-3">
        <span className="typing text-accent">
          <i />
          <i />
          <i />
        </span>
        <span className="text-[14px]">L'IA écrit le plan de ta vidéo…</span>
      </div>
    </div>
  );
}

function Welcome({ onPick }: { onPick: (s: string) => void }) {
  return (
    <div className="flex h-full flex-col items-center justify-center px-6 py-10 text-center">
      <img src="/logo.svg" alt="" className="size-16 drop-shadow-[0_10px_30px_rgb(192_38_211/0.5)]" draggable={false} />
      <h2 className="mt-5 font-display text-[26px] leading-tight font-semibold tracking-[-0.01em]">Quelle vidéo veux-tu créer ?</h2>
      <p className="mt-2 max-w-md text-ink-2">
        Décris ton idée et joins des vidéos ou des photos d'exemple. L'IA écrit le script, la description et les hashtags.
      </p>
      <div className="mt-7 grid w-full max-w-lg gap-2">
        {SUGGESTIONS.map((s) => (
          <button
            key={s}
            type="button"
            onClick={() => onPick(s)}
            className="tile glow rounded-2xl px-4 py-3 text-left text-[14px] text-ink-2 transition hover:text-ink"
          >
            {s}
          </button>
        ))}
      </div>
    </div>
  );
}

// ───────────────────────────── Historique ─────────────────────────────

function HistoryMenu({ currentId, onOpen, onDeleted }: { currentId: string | null; onOpen: (id: string) => void; onDeleted: (id: string) => void }) {
  const [list, setList] = useState<Conversation[] | null>(null);
  return (
    <Popover
      className="w-[380px] p-2"
      trigger={(open, toggle) => (
        <Button
          size="sm"
          variant="ghost"
          icon={<History className="size-4" />}
          className={clsx(open && "bg-white/8 text-ink")}
          onClick={() => {
            if (!open) api.studioRecent().then(setList).catch((e) => toast(errorText(e), "danger"));
            toggle();
          }}
        >
          Historique
        </Button>
      )}
    >
      {(close) => (
        <div className="max-h-[60vh] overflow-y-auto">
          <p className="px-3 pt-1.5 pb-2 text-xs font-semibold tracking-wide text-ink-3 uppercase">Vidéos récentes</p>
          {!list ? (
            <Spinner className="m-4" />
          ) : list.length === 0 ? (
            <p className="px-3 pb-3 text-[14px] text-ink-3">Aucune vidéo pour l'instant.</p>
          ) : (
            list.map((c) => (
              <div
                key={c.id}
                className={clsx("group flex items-center gap-1 rounded-xl transition hover:bg-white/8", c.id === currentId && "bg-white/6")}
              >
                <button
                  type="button"
                  onClick={() => {
                    onOpen(c.id);
                    close();
                  }}
                  className="flex min-w-0 flex-1 items-center gap-3 px-3 py-2.5 text-left"
                >
                  <span
                    className={clsx(
                      "size-2 shrink-0 rounded-full",
                      c.approved ? "bg-ok" : c.running ? "animate-pulse bg-info" : c.status === "error" ? "bg-bad" : c.status === "done" ? "bg-accent" : "bg-white/25",
                    )}
                  />
                  <span className="min-w-0">
                    <span className="block truncate text-[14px] font-medium text-ink">{c.title}</span>
                    <span className="block text-xs text-ink-3">
                      {c.approved ? "Approuvée" : c.running ? "En cours de génération" : c.status === "done" ? "Prête à approuver" : c.status === "error" ? "Erreur" : "Brouillon"} ·{" "}
                      {relative(c.updatedAt)}
                    </span>
                  </span>
                </button>
                <IconButton
                  label="Supprimer cette vidéo"
                  className="mr-1.5 opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
                  onClick={async () => {
                    if (!(await confirmAction(`Supprimer « ${c.title} » et ses fichiers ?`))) return;
                    try {
                      await api.deleteProject(c.id, true);
                      setList((l) => (l ?? []).filter((x) => x.id !== c.id));
                      onDeleted(c.id);
                    } catch (e) {
                      toast(errorText(e), "danger");
                    }
                  }}
                >
                  <Trash2 className="size-4" />
                </IconButton>
              </div>
            ))
          )}
        </div>
      )}
    </Popover>
  );
}

// ───────────────────────────── Aperçu ─────────────────────────────

function Frame({ format, children, className }: { format: string; children: ReactNode; className?: string }) {
  return (
    <div
      className={clsx(
        "relative max-h-full max-w-full overflow-hidden rounded-[26px] bg-black/40 shadow-[inset_0_0_0_1px_rgb(255_255_255/0.1),0_30px_60px_-30px_rgb(0_0_0/0.9)]",
        format === "16:9" ? "aspect-video w-full" : format === "1:1" ? "aspect-square h-full" : "aspect-[9/16] h-full",
        className,
      )}
    >
      {children}
    </div>
  );
}

function settingsSummary(s: AppSettings | null): string | null {
  if (!s) return null;
  const service = s.voice.provider === "voicestudio" ? "VoiceStudio" : "ElevenLabs";
  const voice = s.voice.provider === "openai" ? `${s.voice.voiceId} (OpenAI)` : `${s.voice.voiceName || "voix"} (${service})`;
  const visuals = VISUAL_PROVIDERS.find((v) => v.id === s.visuals.provider)?.short ?? s.visuals.provider;
  return `Voix ${voice} · ${visuals}${s.freeOnly ? " · mode gratuit" : ""}`;
}

function PreviewPanel({
  state,
  settings,
  busy,
  onGenerate,
  onCancel,
  onApprove,
  onUnapprove,
  onRedo,
}: {
  state: StudioState | null;
  settings: AppSettings | null;
  busy: string | null;
  onGenerate: () => void;
  onCancel: () => void;
  onApprove: () => void;
  onUnapprove: () => void;
  onRedo: (what: "voice" | "visuals") => void;
}) {
  const navigate = useNavigate();
  const p = state?.project;
  const format = p?.config.format ?? "9:16";
  const running = !!state && (state.running || p?.status === "running" || p?.status === "queued");
  const hasPlan = (state?.sceneCount ?? 0) > 0;
  const video = p?.outputPath ? fileUrl(p.outputPath, p.updatedAt) : undefined;
  const hasVideo = !!p?.outputPath;
  const done = p?.status === "done" && hasVideo;
  const outdated = hasVideo && !done && !running && hasPlan;
  const approved = p?.videoApprovedAt != null;
  const progress = state ? overallProgress(state.steps) : 0;
  const current = state?.steps.find((s) => s.status === "running");

  let body: ReactNode;
  if (!p || (!hasPlan && !hasVideo)) {
    body = (
      <Frame format={format}>
        <div className="flex size-full flex-col items-center justify-center gap-3 p-6 text-center">
          <div className="flex size-14 items-center justify-center rounded-2xl bg-white/6 text-ink-3">
            <Film className="size-7" />
          </div>
          <p className="font-medium text-ink-2">L'aperçu de ta vidéo apparaîtra ici</p>
          <p className="text-[13px] text-ink-3">Décris ta vidéo dans le chat : l'IA écrit le script, puis tu la génères en un clic.</p>
        </div>
      </Frame>
    );
  } else if (running) {
    body = (
      <Frame format={format}>
        {p.thumbnailPath && <img src={fileUrl(p.thumbnailPath, p.updatedAt)} alt="" className="absolute inset-0 size-full object-cover opacity-25 blur-sm" />}
        <div className="relative flex size-full flex-col items-center justify-center gap-4 p-6 text-center">
          <div className="relative flex size-16 items-center justify-center">
            <span className="absolute inset-0 animate-ping rounded-full bg-accent/20" />
            <Sparkles className="size-7 text-accent" />
          </div>
          <div>
            <p className="font-display text-[20px] font-semibold">{Math.round(progress * 100)} %</p>
            <p className="mt-1 text-[14px] text-ink-2">
              {p.status === "queued" ? "En file d'attente…" : current ? `${STEP_LABELS[current.step]}${current.message ? ` — ${current.message}` : "…"}` : "Préparation…"}
            </p>
          </div>
          <div className="w-full max-w-[220px]">
            <Progress value={progress} active />
          </div>
          <p className="text-xs text-ink-3">Tu peux continuer à utiliser l'application pendant la génération.</p>
        </div>
      </Frame>
    );
  } else if (hasVideo && video) {
    body = (
      <Frame format={format}>
        <video key={video} src={video} poster={fileUrl(p.thumbnailPath, p.updatedAt)} controls playsInline className={clsx("absolute inset-0 size-full bg-black object-contain", outdated && "opacity-50")} />
        {outdated && (
          <div className="pointer-events-none absolute inset-x-3 top-3 rounded-xl bg-black/70 px-3 py-2 text-center text-[13px] text-amber-200">
            Le plan a changé : mets la vidéo à jour.
          </div>
        )}
      </Frame>
    );
  } else if (hasVideo) {
    // Aperçu navigateur : pas d'accès aux fichiers locaux.
    body = (
      <Frame format={format}>
        <div className="flex size-full flex-col items-center justify-center gap-2 p-6 text-center text-ink-3">
          <Film className="size-8" />
          <p className="text-[14px]">Vidéo prête</p>
        </div>
      </Frame>
    );
  } else {
    body = (
      <Frame format={format}>
        <div className="flex size-full flex-col items-center justify-center gap-3 p-6 text-center">
          <div className="flex size-14 items-center justify-center rounded-2xl bg-accent/15 text-accent">
            <Clapperboard className="size-7" />
          </div>
          <p className="font-display text-[18px] leading-snug font-semibold text-ink">{p.title}</p>
          <p className="text-[13px] text-ink-3">
            {state?.sceneCount} scènes · {p.config.durationSec} s · {FORMAT_SHORT[format] ?? format}
          </p>
          {p.status === "error" && p.error && (
            <p className="mt-1 flex items-start gap-2 rounded-xl bg-red-500/10 px-3 py-2 text-left text-[13px] text-red-200">
              <TriangleAlert className="mt-0.5 size-4 shrink-0" /> {p.error}
            </p>
          )}
        </div>
      </Frame>
    );
  }

  return (
    <section className="relative flex min-h-0 flex-col">
      <header className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-line px-5 pl-8">
        <h2 className="font-display text-[16px] font-semibold">Aperçu de la vidéo</h2>
        {p && hasPlan && <span className="rounded-full bg-white/7 px-2.5 py-1 text-xs font-medium text-ink-2">{FORMAT_SHORT[format] ?? format}</span>}
      </header>
      <div className="flex min-h-0 flex-1 items-center justify-center p-5 pl-8">{body}</div>
      <footer className="shrink-0 border-t border-line px-5 py-3.5 pl-10">
        {!p || !hasPlan ? (
          <p className="text-[13px] text-ink-3">Le bouton « Générer la vidéo » apparaîtra dès que l'IA aura proposé un plan.</p>
        ) : running ? (
          <Button variant="secondary" onClick={onCancel} loading={busy === "cancel"} icon={<Square className="size-3.5" />} className="w-full">
            Annuler la génération
          </Button>
        ) : done && approved ? (
          <div className="grid gap-2">
            <p className="flex items-center justify-center gap-2 text-[14px] font-medium text-emerald-300">
              <Check className="size-4" /> Vidéo approuvée : elle est dans le Dashboard
            </p>
            <div className="flex gap-2">
              <Button variant="primary" className="flex-1" icon={<LayoutGrid className="size-4" />} onClick={() => navigate("/dashboard")}>
                Voir le Dashboard
              </Button>
              <Button variant="ghost" onClick={onUnapprove} loading={busy === "unapprove"} icon={<Undo2 className="size-4" />}>
                Retirer
              </Button>
            </div>
          </div>
        ) : done ? (
          <div className="flex gap-2">
            <Button variant="primary" className="flex-1" onClick={onApprove} loading={busy === "approve"} icon={<Check className="size-4" />}>
              Approuver la vidéo
            </Button>
            <Popover
              side="top"
              trigger={(_, toggle) => (
                <Button variant="secondary" onClick={toggle} icon={<RefreshCw className="size-4" />}>
                  Refaire
                </Button>
              )}
            >
              {(close) => (
                <>
                  <MenuItem
                    icon={<Mic />}
                    hint="Avec la voix choisie dans les paramètres"
                    onClick={() => {
                      close();
                      onRedo("voice");
                    }}
                  >
                    Refaire la voix
                  </MenuItem>
                  <MenuItem
                    icon={<ImagePlus />}
                    hint="Nouvelles images ou vidéos pour chaque scène"
                    onClick={() => {
                      close();
                      onRedo("visuals");
                    }}
                  >
                    Refaire les visuels
                  </MenuItem>
                  {isTauri && p.outputPath && (
                    <MenuItem
                      icon={<FolderOpen />}
                      onClick={() => {
                        close();
                        api.revealPath(p.outputPath!).catch((e) => toast(errorText(e), "danger"));
                      }}
                    >
                      Afficher le fichier
                    </MenuItem>
                  )}
                </>
              )}
            </Popover>
          </div>
        ) : (
          <div className="grid gap-2">
            <Button variant="primary" className="h-11 w-full text-[15px]" onClick={onGenerate} loading={busy === "generate"} icon={<Clapperboard className="size-4" />}>
              {p.status === "error" ? "Réessayer" : outdated ? "Mettre à jour la vidéo" : "Générer la vidéo"}
            </Button>
            {settingsSummary(settings) && (
              <p className="truncate text-center text-xs text-ink-3" title={settingsSummary(settings) ?? ""}>
                {settingsSummary(settings)}
              </p>
            )}
          </div>
        )}
      </footer>
      <button
        type="button"
        onClick={() => navigate("/parametres")}
        title="Paramètres"
        aria-label="Paramètres"
        className="btn-glass glow absolute bottom-3.5 left-0 z-10 flex size-11 -translate-x-1/2 items-center justify-center rounded-full text-ink-2 transition hover:text-ink active:scale-95"
      >
        <SettingsIcon className="size-5" />
      </button>
    </section>
  );
}

// ───────────────────────────── Page ─────────────────────────────

export default function Studio() {
  const [currentId, setCurrentId] = useState<string | null>(readCurrent);
  const [state, setState] = useState<StudioState | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [text, setText] = useState("");
  const [files, setFiles] = useState<string[]>([]);
  const [pending, setPending] = useState<{ text: string; files: string[] } | null>(null);
  const [sendError, setSendError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [dragOver, setDragOver] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);

  const open = useCallback((id: string | null) => {
    writeCurrent(id);
    setCurrentId(id);
    setSendError(null);
    if (!id) setState(null);
  }, []);

  const load = useCallback(async () => {
    if (!currentId) return;
    try {
      setState(await api.studioGet(currentId));
    } catch {
      // Conversation supprimée entre-temps.
      open(null);
    }
  }, [currentId, open]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    api.getSettings().then(setSettings).catch(() => {});
  }, []);

  // Mises à jour de la génération en cours.
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEvent<{ projectId: string }>("project-updated", (e) => {
    if (e.projectId !== currentId) return;
    clearTimeout(timer.current);
    timer.current = setTimeout(() => void load(), 200);
  });
  useEffect(() => () => clearTimeout(timer.current), []);

  // Glisser-déposer de médias d'exemple sur la fenêtre.
  useEffect(() => {
    let off: (() => void) | undefined;
    let cancelled = false;
    void onFileDrop({
      over: setDragOver,
      drop: (paths) => {
        const ok = paths.filter((p) => MEDIA_EXT.includes(extOf(p)));
        if (ok.length < paths.length) toast("Certains fichiers ont été ignorés : seuls les vidéos, images, audios et textes sont acceptés.", "warning");
        if (ok.length) setFiles((f) => [...f, ...ok.filter((p) => !f.includes(p))]);
      },
    }).then((u) => (cancelled ? u() : (off = u)));
    return () => {
      cancelled = true;
      off?.();
    };
  }, []);

  const messages = state?.messages ?? [];
  const lastPlanId = [...messages].reverse().find((m) => m.plan)?.id;

  // Défile jusqu'au dernier message.
  useLayoutEffect(() => {
    const el = scroller.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [messages.length, pending, sendError]);

  // Hauteur automatique de la zone de saisie.
  useLayoutEffect(() => {
    const el = input.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 200)}px`;
  }, [text]);

  const send = async () => {
    const t = text.trim();
    if ((!t && !files.length) || pending) return;
    const sentFiles = files;
    setPending({ text: t, files: sentFiles });
    setSendError(null);
    setText("");
    setFiles([]);
    try {
      const s = await api.studioSend(currentId, t, sentFiles);
      setState(s);
      if (s.project.id !== currentId) {
        writeCurrent(s.project.id);
        setCurrentId(s.project.id);
      }
    } catch (e) {
      setSendError(errorText(e));
      setText(t);
      setFiles(sentFiles);
    } finally {
      setPending(null);
      input.current?.focus();
    }
  };

  const run = async (what: string, fn: () => Promise<unknown>, success?: string) => {
    setBusy(what);
    try {
      await fn();
      if (success) toast(success, "success");
      await load();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };

  const pickMedia = async () => {
    const picked = await pickFiles({ multiple: true, filters: [{ name: "Vidéos, images, audio ou texte", extensions: MEDIA_EXT }] });
    if (picked.length) setFiles((f) => [...f, ...picked.filter((p) => !f.includes(p))]);
  };

  const id = state?.project.id;
  const locked = !!state && (state.running || state.project.status === "running" || state.project.status === "queued");
  // Si le tout premier message échoue, on quitte l'accueil pour afficher l'erreur.
  const empty = !messages.length && !pending && !sendError;

  return (
    <div className="glass grid h-full grid-cols-[minmax(0,1fr)_minmax(360px,38%)] overflow-hidden rounded-[30px]">
      {/* Conversation */}
      <section className="relative flex min-h-0 flex-col border-r border-line">
        <header className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-line px-5">
          <h2 className="min-w-0 truncate font-display text-[16px] font-semibold">{state ? state.project.title : "Nouvelle vidéo"}</h2>
          <div className="flex shrink-0 items-center gap-1">
            <HistoryMenu currentId={currentId} onOpen={open} onDeleted={(d) => d === currentId && open(null)} />
            <Button size="sm" variant="secondary" icon={<Plus className="size-4" />} onClick={() => open(null)} disabled={!currentId && !pending}>
              Nouvelle vidéo
            </Button>
          </div>
        </header>

        <div ref={scroller} className="min-h-0 flex-1 overflow-y-auto">
          {empty ? (
            <Welcome
              onPick={(s) => {
                setText(s);
                input.current?.focus();
              }}
            />
          ) : (
            <div className="mx-auto grid max-w-3xl gap-6 px-6 py-6">
              {messages.map((m) =>
                m.role === "user" ? (
                  <UserBubble key={m.id} text={m.content} attachments={m.attachments} />
                ) : (
                  <AssistantBubble
                    key={m.id}
                    message={m}
                    latestPlan={m.id === lastPlanId && !locked}
                    metaBusy={busy === "meta"}
                    onNewMeta={() =>
                      id &&
                      void run("meta", async () => setState(await api.studioNewMetadata(id)), "Nouvelle description et nouveaux hashtags ✔")
                    }
                  />
                ),
              )}
              {pending && (
                <>
                  <UserBubble pending text={pending.text} attachments={pending.files.map((p) => ({ path: p, kind: kindOf(p), name: fileName(p) }))} />
                  <Typing />
                </>
              )}
              {sendError && (
                <div className="flex items-start gap-3 rounded-2xl border border-red-500/30 bg-red-500/10 px-4 py-3 text-[14px] text-red-100">
                  <TriangleAlert className="mt-0.5 size-4 shrink-0 text-red-300" />
                  <div className="min-w-0 flex-1 selectable">
                    <p className="font-medium">L'IA n'a pas pu répondre</p>
                    <p className="mt-0.5 text-red-200/90">{sendError}</p>
                  </div>
                  <Button size="sm" variant="secondary" onClick={() => void send()}>
                    Réessayer
                  </Button>
                </div>
              )}
            </div>
          )}
        </div>

        {/* Chat */}
        <div className="shrink-0 border-t border-line px-4 pt-3 pb-3 pr-9">
          {files.length > 0 && (
            <div className="mb-2.5 flex flex-wrap gap-2">
              {files.map((f) => (
                <MediaThumb key={f} small path={f} kind={kindOf(f)} name={fileName(f)} onRemove={() => setFiles(files.filter((x) => x !== f))} />
              ))}
            </div>
          )}
          <div className="field flex items-end gap-2 rounded-[24px] p-1.5">
            <IconButton label="Ajouter des vidéos ou des photos d'exemple" onClick={pickMedia} className="size-10 shrink-0 text-ink-2" disabled={!!pending}>
              <ImagePlus className="size-5" />
            </IconButton>
            <textarea
              ref={input}
              rows={1}
              value={text}
              onChange={(e) => setText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                  e.preventDefault();
                  void send();
                }
              }}
              disabled={locked}
              placeholder={locked ? "Génération en cours… tu pourras modifier la vidéo ensuite." : empty ? "Décris la vidéo que tu veux créer…" : "Demande une modification, ou décris une autre idée…"}
              className="max-h-[200px] min-h-10 flex-1 resize-none bg-transparent px-1 py-2 text-[15px] leading-normal text-ink outline-none placeholder:text-ink-3 disabled:opacity-60"
            />
            <button
              type="button"
              onClick={() => void send()}
              disabled={(!text.trim() && !files.length) || !!pending || locked}
              aria-label="Envoyer"
              title="Envoyer (Entrée)"
              className="btn-tinted flex size-10 shrink-0 items-center justify-center rounded-full transition active:scale-95 disabled:cursor-not-allowed disabled:opacity-40"
            >
              {pending ? <Spinner className="text-white" /> : <ArrowUp className="size-5" />}
            </button>
          </div>
          <p className="mt-1.5 px-2 text-xs text-ink-3">Entrée pour envoyer · Maj + Entrée pour aller à la ligne · glisse tes vidéos ou photos ici</p>
        </div>

        {dragOver && (
          <div className="pointer-events-none absolute inset-3 z-20 flex flex-col items-center justify-center gap-2 rounded-[24px] border-2 border-dashed border-accent/70 bg-violet-950/70 text-center">
            <ImagePlus className="size-8 text-accent" />
            <p className="font-medium">Dépose tes vidéos ou photos d'exemple</p>
          </div>
        )}
      </section>

      {/* Aperçu */}
      <PreviewPanel
        state={state}
        settings={settings}
        busy={busy}
        onGenerate={() => id && void run("generate", () => api.studioGenerate(id))}
        onCancel={() => id && void run("cancel", () => api.cancelProject(id))}
        onApprove={() => id && void run("approve", () => api.setVideoApproved(id, true), "Vidéo approuvée : elle est dans le Dashboard ✔")}
        onUnapprove={() => id && void run("unapprove", () => api.setVideoApproved(id, false))}
        onRedo={(what) => id && void run("redo", () => api.studioRedo(id, what))}
      />
    </div>
  );
}

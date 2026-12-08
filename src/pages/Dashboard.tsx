// Dashboard : les vidéos approuvées après l'aperçu, prêtes à publier sur YouTube, TikTok et Instagram.

import clsx from "clsx";
import { Copy, Film, FolderOpen, Languages, MessageSquareText, MoreHorizontal, Play, Send, SquareArrowOutUpRight, Trash2, Undo2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useNavigate } from "react-router";
import { PlatformIcon } from "../components/common";
import PublishDialog from "../components/PublishDialog";
import { Button, confirmAction, Field, IconButton, MenuItem, Modal, Notice, Popover, Select, toast } from "../components/ui";
import { api, errorText, fileUrl, isTauri } from "../lib/api";
import { duration, FORMAT_SHORT, LANGUAGES, nowTs, PLATFORM_LABEL, relative, shortWhen } from "../lib/format";
import { useReloadOn } from "../lib/hooks";
import type { ApprovedVideo, Platform, Post, PostStatus } from "../lib/types";
import { openInStudio } from "./Studio";

const PLATFORMS: Platform[] = ["youtube", "tiktok", "instagram"];

/** Publication la plus parlante par plateforme (en ligne > programmée > échec...). */
const RANK: Record<PostStatus, number> = {
  published: 7,
  platform_scheduled: 6,
  uploading: 5,
  processing: 5,
  scheduled: 4,
  draft_sent: 3,
  failed: 2,
  cancelled: 1,
};

function postLabel(p: Post): { text: string; tone: "ok" | "info" | "warn" | "bad" | "idle" } {
  switch (p.status) {
    case "published":
      return { text: "Publiée", tone: "ok" };
    case "platform_scheduled":
      return p.scheduledAt > nowTs() ? { text: `Programmée ${shortWhen(p.scheduledAt)}`, tone: "info" } : { text: "Publiée", tone: "ok" };
    case "scheduled":
      return { text: `Programmée ${shortWhen(p.scheduledAt)}`, tone: "info" };
    case "uploading":
    case "processing":
      return { text: "Envoi…", tone: "info" };
    case "draft_sent":
      return { text: "Brouillon envoyé", tone: "warn" };
    case "failed":
      return { text: "Échec", tone: "bad" };
    default:
      return { text: "Annulée", tone: "idle" };
  }
}

function PlatformChips({ posts, onOpen }: { posts: Post[]; onOpen: (p: Platform) => void }) {
  const items = PLATFORMS.flatMap((platform) => {
    const list = posts.filter((p) => p.platform === platform);
    if (!list.length) return [];
    return [{ platform, post: list.reduce((a, b) => (RANK[b.status] > RANK[a.status] ? b : a)) }];
  });
  if (!items.length) return <p className="text-[13px] text-ink-3">Pas encore publiée</p>;
  return (
    <div className="flex flex-wrap gap-1.5">
      {items.map(({ platform, post }) => {
        const l = postLabel(post);
        return (
          <button
            key={platform}
            type="button"
            onClick={() => onOpen(platform)}
            title={`${PLATFORM_LABEL[platform]} — ${post.accountName}`}
            className={clsx(
              "flex h-7 items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium transition hover:brightness-125",
              l.tone === "ok" && "border-emerald-400/30 bg-emerald-400/10 text-emerald-200",
              l.tone === "info" && "border-sky-400/30 bg-sky-400/10 text-sky-200",
              l.tone === "warn" && "border-amber-400/30 bg-amber-400/10 text-amber-200",
              l.tone === "bad" && "border-red-400/35 bg-red-400/10 text-red-200",
              l.tone === "idle" && "border-line-strong bg-white/5 text-ink-3",
            )}
          >
            <PlatformIcon platform={platform} className="size-3.5" />
            {l.text}
          </button>
        );
      })}
    </div>
  );
}

function VideoCard({
  video,
  onPlay,
  onPublish,
  onTranslate,
  onChanged,
}: {
  video: ApprovedVideo;
  onPlay: () => void;
  onPublish: () => void;
  onTranslate: () => void;
  onChanged: () => void;
}) {
  const navigate = useNavigate();
  const thumb = fileUrl(video.thumbnailPath, video.updatedAt);
  const meta = video.metadata;
  const title = meta?.title || video.title;
  const text = [meta?.description ?? "", (meta?.hashtags ?? []).join(" ")].filter(Boolean).join("\n\n");

  const run = async (fn: () => Promise<unknown>, ok?: string) => {
    try {
      await fn();
      if (ok) toast(ok, "success");
      onChanged();
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  return (
    <article className="glass flex flex-col rounded-[26px] p-2.5">
      <button type="button" onClick={onPlay} className="group relative aspect-[4/5] overflow-hidden rounded-[18px] bg-black/40" aria-label={`Regarder « ${title} »`}>
        {thumb ? (
          <>
            <img src={thumb} alt="" aria-hidden="true" className="absolute inset-0 size-full scale-125 object-cover opacity-45 blur-2xl" draggable={false} />
            <img src={thumb} alt="" className="relative size-full object-contain" draggable={false} />
          </>
        ) : (
          <div className="flex size-full items-center justify-center bg-gradient-to-br from-violet-900/50 via-fuchsia-900/25 to-rose-900/35">
            <Film className="size-8 text-ink-3" />
          </div>
        )}
        <span className="absolute inset-0 flex items-center justify-center bg-black/0 transition group-hover:bg-black/20">
          <span className="flex size-14 items-center justify-center rounded-full bg-black/45 ring-1 ring-white/30 backdrop-blur-md transition duration-300 ease-spring group-hover:scale-110">
            <Play className="ml-0.5 size-6 fill-white text-white" />
          </span>
        </span>
        <span className="absolute top-2.5 left-2.5 rounded-full bg-black/55 px-2.5 py-1 text-xs font-medium text-white/90 backdrop-blur-md">
          {FORMAT_SHORT[video.config.format] ?? video.config.format}
        </span>
        {video.duration != null && (
          <span className="absolute right-2.5 bottom-2.5 rounded-full bg-black/55 px-2.5 py-1 text-xs font-medium text-white/90 tabular-nums backdrop-blur-md">{duration(video.duration)}</span>
        )}
      </button>

      <div className="flex flex-1 flex-col gap-2.5 px-2 pt-3.5 pb-1.5">
        <div>
          <h3 className="line-clamp-2 font-display text-[16px] leading-snug font-semibold text-ink" title={title}>
            {title}
          </h3>
          <p className="mt-1 text-xs text-ink-3">Approuvée {relative(video.videoApprovedAt)}</p>
        </div>
        {meta?.description && <p className="line-clamp-2 text-[13px] leading-relaxed text-ink-2">{meta.description}</p>}
        {meta?.hashtags && meta.hashtags.length > 0 && <p className="line-clamp-1 text-[13px] text-accent">{meta.hashtags.join(" ")}</p>}
        <PlatformChips posts={video.posts} onOpen={(p) => navigate(`/${p}`)} />

        <div className="mt-auto flex items-center gap-1.5 pt-1.5">
          <Button variant="primary" className="flex-1" onClick={onPublish} icon={<Send className="size-4" />}>
            Publier
          </Button>
          <Popover
            side="top"
            className="w-72"
            trigger={(open, toggle) => (
              <IconButton label="Plus d'actions" onClick={toggle} className={clsx("size-10 border border-line", open && "bg-white/10 text-ink")}>
                <MoreHorizontal className="size-5" />
              </IconButton>
            )}
          >
            {(close) => (
              <>
                <MenuItem
                  icon={<Copy />}
                  onClick={() => {
                    close();
                    void navigator.clipboard?.writeText(text).then(() => toast("Description et hashtags copiés", "success"));
                  }}
                >
                  Copier description et hashtags
                </MenuItem>
                <MenuItem
                  icon={<MessageSquareText />}
                  onClick={() => {
                    close();
                    openInStudio(video.id);
                    navigate("/");
                  }}
                >
                  Ouvrir dans le Studio
                </MenuItem>
                <MenuItem
                  icon={<Languages />}
                  hint="Texte traduit par l'IA, mêmes images."
                  onClick={() => {
                    close();
                    onTranslate();
                  }}
                >
                  Version dans une autre langue
                </MenuItem>
                {isTauri && video.outputPath && (
                  <>
                    <MenuItem icon={<SquareArrowOutUpRight />} onClick={() => (close(), void run(() => api.openPath(video.outputPath!)))}>
                      Ouvrir le fichier
                    </MenuItem>
                    <MenuItem icon={<FolderOpen />} onClick={() => (close(), void run(() => api.revealPath(video.outputPath!)))}>
                      Afficher dans le dossier
                    </MenuItem>
                  </>
                )}
                <div className="my-1 h-px bg-line" />
                <MenuItem
                  icon={<Undo2 />}
                  hint="Elle reste dans l'historique du Studio."
                  onClick={() => {
                    close();
                    void run(() => api.setVideoApproved(video.id, false), "Vidéo retirée du Dashboard");
                  }}
                >
                  Retirer du Dashboard
                </MenuItem>
                <MenuItem
                  icon={<Trash2 />}
                  danger
                  onClick={async () => {
                    close();
                    if (await confirmAction(`Supprimer « ${title} » et ses fichiers ? Les vidéos déjà en ligne ne sont pas supprimées des réseaux.`))
                      await run(() => api.deleteProject(video.id, true), "Vidéo supprimée");
                  }}
                >
                  Supprimer la vidéo
                </MenuItem>
              </>
            )}
          </Popover>
        </div>
      </div>
    </article>
  );
}

/** Version de la vidéo dans une autre langue : l'IA traduit le texte, les images restent, la voix et les sous-titres sont refaits. */
function TranslateDialog({ video, onClose }: { video: ApprovedVideo; onClose: () => void }) {
  const navigate = useNavigate();
  const choices = LANGUAGES.filter((l) => l !== video.config.language);
  const [language, setLanguage] = useState(choices.includes("anglais") ? "anglais" : choices[0]);
  const [busy, setBusy] = useState(false);
  const title = video.metadata?.title || video.title;
  const start = async () => {
    setBusy(true);
    try {
      const id = await api.studioTranslate(video.id, language);
      toast(`Version en ${language} lancée : elle se fabrique dans le Studio.`, "success");
      openInStudio(id);
      navigate("/");
    } catch (e) {
      toast(errorText(e), "danger");
      setBusy(false);
    }
  };
  return (
    <Modal
      open
      onClose={() => !busy && onClose()}
      title="Version dans une autre langue"
      footer={
        <>
          <Button variant="ghost" onClick={onClose} disabled={busy}>
            Annuler
          </Button>
          <Button variant="primary" loading={busy} onClick={start} icon={<Languages className="size-4" />}>
            Créer la version
          </Button>
        </>
      }
    >
      <div className="grid gap-4">
        <p className="text-[14px] leading-relaxed text-ink-2">
          L'IA traduit « {title} » : voix off, textes à l'écran, titre, description et hashtags. Les images restent les mêmes ; la voix et les sous-titres sont refaits
          dans la nouvelle langue.
        </p>
        <Field label="Langue">
          <Select value={language} onChange={(e) => setLanguage(e.target.value)} options={choices.map((l) => ({ value: l, label: l.charAt(0).toUpperCase() + l.slice(1) }))} />
        </Field>
        <p className="text-[13px] leading-relaxed text-ink-3">
          Elle se fabrique dans une nouvelle conversation du Studio, avec la voix choisie dans Paramètres. Regarde-la puis approuve-la pour la retrouver ici.
        </p>
      </div>
    </Modal>
  );
}

export default function Dashboard() {
  const navigate = useNavigate();
  const [videos, setVideos] = useState<ApprovedVideo[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [playing, setPlaying] = useState<ApprovedVideo | null>(null);
  const [publishing, setPublishing] = useState<ApprovedVideo | null>(null);
  const [translating, setTranslating] = useState<ApprovedVideo | null>(null);

  const load = useCallback(
    () =>
      api
        .approvedVideos()
        .then((v) => {
          setVideos(v);
          setError(null);
        })
        .catch((e) => setError(errorText(e))),
    [],
  );
  useEffect(() => {
    void load();
  }, [load]);
  useReloadOn(["projects-changed", "posts-changed", "post-finished"], () => void load());

  const published = videos?.filter((v) => v.posts.some((p) => p.status === "published" || p.status === "platform_scheduled")).length ?? 0;
  const playUrl = playing ? fileUrl(playing.outputPath, playing.updatedAt) : undefined;

  return (
    <>
      <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="font-display text-[30px] leading-tight font-semibold tracking-[-0.02em]">Dashboard</h1>
          <p className="mt-1 text-ink-2">
            {videos && videos.length > 0
              ? `${videos.length} vidéo${videos.length > 1 ? "s" : ""} approuvée${videos.length > 1 ? "s" : ""}${published ? ` · ${published} déjà publiée${published > 1 ? "s" : ""} ou programmée${published > 1 ? "s" : ""}` : ""}. Publie-les sur YouTube, TikTok et Instagram.`
              : "Tes vidéos approuvées après l'aperçu, prêtes à publier."}
          </p>
        </div>
        <Button onClick={() => navigate("/")} icon={<MessageSquareText className="size-4" />}>
          Créer une vidéo
        </Button>
      </div>

      {error && <Notice tone="danger">{error}</Notice>}

      {videos === null && !error ? (
        <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
          {[0, 1, 2, 3].map((i) => (
            <div key={i} className="glass h-[520px] animate-pulse rounded-[26px] opacity-60" />
          ))}
        </div>
      ) : videos && videos.length === 0 ? (
        <div className="glass flex flex-col items-center gap-4 rounded-[28px] px-6 py-16 text-center">
          <div className="flex size-16 items-center justify-center rounded-[20px] bg-white/6 ring-1 ring-white/10">
            <Film className="size-7 text-ink-2" />
          </div>
          <div>
            <p className="font-display text-[20px] font-semibold">Aucune vidéo approuvée pour l'instant</p>
            <p className="mx-auto mt-1.5 max-w-md text-ink-3">
              Décris ta vidéo dans le Studio, regarde l'aperçu, puis clique sur « Approuver la vidéo » : elle arrivera ici, prête à publier.
            </p>
          </div>
          <Button variant="primary" onClick={() => navigate("/")} icon={<MessageSquareText className="size-4" />}>
            Aller au Studio
          </Button>
        </div>
      ) : (
        <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
          {videos?.map((v) => (
            <VideoCard
              key={v.id}
              video={v}
              onPlay={() => setPlaying(v)}
              onPublish={() => setPublishing(v)}
              onTranslate={() => setTranslating(v)}
              onChanged={() => void load()}
            />
          ))}
        </div>
      )}

      <Modal open={!!playing} onClose={() => setPlaying(null)} title={playing?.metadata?.title || playing?.title || ""} wide>
        {playUrl ? (
          <video
            key={playUrl}
            src={playUrl}
            controls
            autoPlay
            className={clsx("mx-auto max-h-[70vh] rounded-2xl bg-black", playing?.config.format === "16:9" ? "w-full" : "h-[70vh]")}
          />
        ) : (
          <p className="py-10 text-center text-ink-3">Le fichier vidéo est introuvable.</p>
        )}
      </Modal>
      {publishing && <PublishDialog project={publishing} open onClose={() => setPublishing(null)} onDone={() => void load()} />}
      {translating && <TranslateDialog video={translating} onClose={() => setTranslating(null)} />}
    </>
  );
}

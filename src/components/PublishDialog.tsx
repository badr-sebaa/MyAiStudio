// Fenêtre « Publier » : même vidéo, mêmes textes et hashtags sur tous les comptes choisis
// (modifiables par plateforme), date et heure de publication.

import clsx from "clsx";
import { CalendarClock, Send } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router";
import { api, errorText } from "../lib/api";
import { fromLocalInput, nowTs, parseHashtags, PLATFORM_LABEL, toLocalInput } from "../lib/format";
import type { AppSettings, Platform, PostInput, Project, SocialAccount } from "../lib/types";
import { PlatformIcon } from "./common";
import { Button, Field, Input, Modal, Notice, Select, Spinner, Textarea, Toggle, toast } from "./ui";

interface PlatformText {
  custom: boolean;
  title: string;
  caption: string;
  hashtags: string;
}

const PLATFORMS: Platform[] = ["youtube", "tiktok", "instagram"];

export interface YoutubeOptions {
  privacy: string;
  madeForKids: boolean;
  aiDisclosure: boolean;
  nativeSchedule: boolean;
}

export interface TiktokOptions {
  mode: string;
  privacy: string;
  disableComment: boolean;
  disableDuet: boolean;
  disableStitch: boolean;
  aiDisclosure: boolean;
}

export interface InstagramOptions {
  shareToFeed: boolean;
}

export function YoutubeOptionsEditor({ value: yt, onChange: setYt }: { value: YoutubeOptions; onChange: (v: YoutubeOptions) => void }) {
  return (
    <div className="grid gap-3 sm:grid-cols-2">
      <Field label="Visibilité">
        <Select
          value={yt.privacy}
          onChange={(e) => setYt({ ...yt, privacy: e.target.value })}
          options={[
            { value: "public", label: "Publique" },
            { value: "unlisted", label: "Non répertoriée" },
            { value: "private", label: "Privée" },
          ]}
        />
      </Field>
      <div className="grid gap-2 pt-1">
        <Toggle
          checked={yt.nativeSchedule}
          onChange={(nativeSchedule) => setYt({ ...yt, nativeSchedule })}
          label="Programmation par YouTube"
          hint="Envoi immédiat, mise en ligne à l'heure prévue même si l'app est fermée."
        />
        <Toggle checked={yt.aiDisclosure} onChange={(aiDisclosure) => setYt({ ...yt, aiDisclosure })} label="Contenu généré par IA" />
        <Toggle checked={yt.madeForKids} onChange={(madeForKids) => setYt({ ...yt, madeForKids })} label="Conçue pour les enfants" />
      </div>
    </div>
  );
}

export function TiktokOptionsEditor({ value: tt, onChange: setTt }: { value: TiktokOptions; onChange: (v: TiktokOptions) => void }) {
  return (
    <div className="grid gap-3 sm:grid-cols-2">
      <Field label="Mode">
        <Select
          value={tt.mode}
          onChange={(e) => setTt({ ...tt, mode: e.target.value })}
          options={[
            { value: "direct", label: "Publication directe" },
            { value: "inbox", label: "Brouillon dans l'app TikTok" },
          ]}
        />
      </Field>
      {tt.mode === "direct" && (
        <Field label="Qui peut voir" hint="Une app TikTok non auditée ne peut publier qu'en « Moi uniquement ».">
          <Select
            value={tt.privacy}
            onChange={(e) => setTt({ ...tt, privacy: e.target.value })}
            options={[
              { value: "PUBLIC_TO_EVERYONE", label: "Tout le monde" },
              { value: "FOLLOWER_OF_CREATOR", label: "Abonnés" },
              { value: "MUTUAL_FOLLOW_FRIENDS", label: "Amis" },
              { value: "SELF_ONLY", label: "Moi uniquement" },
            ]}
          />
        </Field>
      )}
      {tt.mode === "direct" && (
        <div className="grid gap-2 sm:col-span-2 sm:grid-cols-2">
          <Toggle checked={!tt.disableComment} onChange={(v) => setTt({ ...tt, disableComment: !v })} label="Autoriser les commentaires" />
          <Toggle checked={!tt.disableDuet} onChange={(v) => setTt({ ...tt, disableDuet: !v })} label="Autoriser les duos" />
          <Toggle checked={!tt.disableStitch} onChange={(v) => setTt({ ...tt, disableStitch: !v })} label="Autoriser les collages" />
          <Toggle checked={tt.aiDisclosure} onChange={(aiDisclosure) => setTt({ ...tt, aiDisclosure })} label="Contenu généré par IA" />
        </div>
      )}
    </div>
  );
}

export function InstagramOptionsEditor({ value, onChange }: { value: InstagramOptions; onChange: (v: InstagramOptions) => void }) {
  return <Toggle checked={value.shareToFeed} onChange={(shareToFeed) => onChange({ ...value, shareToFeed })} label="Afficher aussi le Reel dans le fil" />;
}

/** Relit les options enregistrées d'une publication (valeurs par défaut si absentes). */
export function readOptions(platform: Platform, o: Record<string, unknown>): YoutubeOptions | TiktokOptions | InstagramOptions {
  const bool = (v: unknown, d: boolean) => (typeof v === "boolean" ? v : typeof v === "number" ? v === 1 : d);
  const str = (v: unknown, d: string) => (typeof v === "string" && v ? v : d);
  if (platform === "youtube")
    return {
      privacy: str(o.privacy, "public"),
      madeForKids: bool(o.madeForKids, false),
      aiDisclosure: bool(o.aiDisclosure, true),
      nativeSchedule: typeof o.nativeScheduleWanted === "boolean" ? o.nativeScheduleWanted : bool(o.nativeSchedule, true),
    };
  if (platform === "tiktok")
    return {
      mode: str(o.mode, "direct"),
      privacy: str(o.privacy, "PUBLIC_TO_EVERYONE"),
      disableComment: bool(o.disableComment, false),
      disableDuet: bool(o.disableDuet, false),
      disableStitch: bool(o.disableStitch, false),
      aiDisclosure: bool(o.aiDisclosure, true),
    };
  return { shareToFeed: bool(o.shareToFeed, true) };
}

function defaultTime(): number {
  // Prochaine heure pleine + 1 h
  const d = new Date();
  d.setMinutes(0, 0, 0);
  d.setHours(d.getHours() + 2);
  return Math.floor(d.getTime() / 1000);
}

export default function PublishDialog({
  project,
  open,
  onClose,
  onDone,
}: {
  project: Project;
  open: boolean;
  onClose: () => void;
  onDone?: () => void;
}) {
  const [accounts, setAccounts] = useState<SocialAccount[] | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [title, setTitle] = useState("");
  const [caption, setCaption] = useState("");
  const [hashtags, setHashtags] = useState("");
  const [now, setNow] = useState(false);
  const [when, setWhen] = useState(defaultTime());
  const [per, setPer] = useState<Record<Platform, PlatformText>>({
    youtube: { custom: false, title: "", caption: "", hashtags: "" },
    tiktok: { custom: false, title: "", caption: "", hashtags: "" },
    instagram: { custom: false, title: "", caption: "", hashtags: "" },
  });
  const [yt, setYt] = useState<YoutubeOptions>({ privacy: "public", madeForKids: false, aiDisclosure: true, nativeSchedule: true });
  const [tt, setTt] = useState<TiktokOptions>({
    mode: "direct",
    privacy: "PUBLIC_TO_EVERYONE",
    disableComment: false,
    disableDuet: false,
    disableStitch: false,
    aiDisclosure: true,
  });
  const [ig, setIg] = useState<InstagramOptions>({ shareToFeed: true });
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    const meta = project.metadata;
    setTitle(meta?.title || project.title);
    setCaption(meta?.description ?? "");
    setHashtags((meta?.hashtags ?? []).join(" "));
    setWhen(defaultTime());
    setNow(false);
    Promise.all([api.listSocial(), api.getSettings()])
      .then(([a, s]) => {
        setAccounts(a);
        setSettings(s);
        setSelected(new Set(a.filter((x) => x.status !== "expired").map((x) => x.id)));
        setYt((v) => ({ ...v, privacy: s.publishing.youtubePrivacy, madeForKids: s.publishing.madeForKids, aiDisclosure: s.publishing.aiDisclosure }));
        setTt((v) => ({ ...v, mode: s.publishing.tiktokMode, aiDisclosure: s.publishing.aiDisclosure }));
        setIg({ shareToFeed: s.publishing.instagramShareToFeed });
      })
      .catch((e) => toast(errorText(e), "danger"));
  }, [open, project]);

  const chosen = useMemo(() => (accounts ?? []).filter((a) => selected.has(a.id)), [accounts, selected]);
  const platforms = useMemo(() => PLATFORMS.filter((p) => chosen.some((a) => a.platform === p)), [chosen]);
  const tagList = parseHashtags(hashtags);

  const toggle = (id: string) => {
    const s = new Set(selected);
    if (s.has(id)) s.delete(id);
    else s.add(id);
    setSelected(s);
  };

  const submit = async () => {
    if (!chosen.length) {
      toast("Choisis au moins un compte.", "warning");
      return;
    }
    const at = now ? 0 : when;
    if (!now && at < nowTs() - 60) {
      toast("La date choisie est déjà passée.", "warning");
      return;
    }
    const posts: PostInput[] = chosen.map((a) => {
      const o = per[a.platform];
      const t = o.custom ? o : { title, caption, hashtags };
      const options: Record<string, unknown> = a.platform === "youtube" ? { ...yt } : a.platform === "tiktok" ? { ...tt } : { ...ig };
      return { accountId: a.id, title: t.title, caption: t.caption, hashtags: parseHashtags(t.hashtags), options, scheduledAt: at };
    });
    setBusy(true);
    try {
      await api.schedulePosts(project.id, posts);
      toast(now ? "Publication lancée" : `${posts.length} publication(s) programmée(s)`, "success");
      onDone?.();
      onClose();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  const captionLen = (caption + (tagList.length ? `\n\n${tagList.join(" ")}` : "")).length;

  return (
    <Modal
      open={open}
      onClose={onClose}
      wide
      title={
        <span className="flex items-center gap-2">
          <Send className="size-4 text-accent" /> Publier « {project.title} »
        </span>
      }
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button variant="primary" loading={busy} onClick={submit} icon={now ? <Send className="size-4" /> : <CalendarClock className="size-4" />}>
            {now ? "Publier maintenant" : "Programmer"}
          </Button>
        </>
      }
    >
      {!accounts || !settings ? (
        <Spinner className="m-6 size-6" />
      ) : accounts.length === 0 ? (
        <Notice tone="warning" title="Aucun compte connecté">
          Connecte d'abord ton compte sur la page{" "}
          <Link to="/youtube" className="underline" onClick={onClose}>
            YouTube
          </Link>
          ,{" "}
          <Link to="/tiktok" className="underline" onClick={onClose}>
            TikTok
          </Link>{" "}
          ou{" "}
          <Link to="/instagram" className="underline" onClick={onClose}>
            Instagram
          </Link>
          .
        </Notice>
      ) : (
        <div className="grid gap-5">
          <div>
            <p className="mb-2 text-[13px] font-medium text-ink-2">Comptes</p>
            <div className="flex flex-wrap gap-2">
              {accounts.map((a) => (
                <button
                  key={a.id}
                  onClick={() => toggle(a.id)}
                  disabled={a.status === "expired"}
                  className={clsx(
                    "flex items-center gap-2 rounded-full border px-3.5 py-2 text-[13px] transition duration-200 active:scale-[0.97]",
                    selected.has(a.id)
                      ? "border-accent/50 bg-accent/12 text-ink shadow-[inset_0_1px_0_rgb(255_255_255/0.12)]"
                      : "border-line text-ink-3 hover:border-line-strong hover:text-ink",
                    a.status === "expired" && "cursor-not-allowed opacity-50",
                  )}
                  title={a.status === "expired" ? "Connexion expirée : reconnecte ce compte" : undefined}
                >
                  <PlatformIcon platform={a.platform} />
                  {a.displayName}
                  {a.status === "expired" && <span className="text-xs text-amber-300">expiré</span>}
                </button>
              ))}
            </div>
          </div>

          <div className="grid gap-4 md:grid-cols-[1.4fr_1fr]">
            <div className="grid gap-3">
              <Field label="Titre (YouTube)" hint={`${title.length}/100 caractères`}>
                <Input value={title} onChange={(e) => setTitle(e.target.value)} maxLength={100} />
              </Field>
              <Field label="Description / légende (identique partout)" hint={`${captionLen}/2200 caractères avec les hashtags (limite TikTok et Instagram)`}>
                <Textarea value={caption} onChange={(e) => setCaption(e.target.value)} className="min-h-28" />
              </Field>
              <Field label="Hashtags (identiques partout)" hint={`${tagList.length} hashtag(s) — YouTube en garde 15 au maximum, Instagram 30.`}>
                <Input value={hashtags} onChange={(e) => setHashtags(e.target.value)} placeholder="#histoire #culture #shorts" />
              </Field>
            </div>
            <div className="tile grid content-start gap-3 self-start rounded-2xl p-4">
              <Toggle checked={now} onChange={setNow} label="Publier tout de suite" />
              {!now && (
                <Field label="Date et heure de publication" hint="L'application doit être ouverte (ou réduite dans la barre des tâches) à cette heure-là, sauf YouTube qui programme lui-même.">
                  <Input type="datetime-local" value={toLocalInput(when)} onChange={(e) => setWhen(fromLocalInput(e.target.value))} />
                </Field>
              )}
            </div>
          </div>

          {platforms.length > 0 && (
            <div className="grid gap-3">
              <p className="text-[13px] font-medium text-ink-2">Options par plateforme</p>
              {platforms.map((p) => (
                <div key={p} className="tile rounded-2xl p-4">
                  <div className="mb-3 flex items-center justify-between">
                    <span className="flex items-center gap-2 font-medium">
                      <PlatformIcon platform={p} /> {PLATFORM_LABEL[p]}
                    </span>
                    <Toggle
                      checked={per[p].custom}
                      onChange={(custom) =>
                        setPer({ ...per, [p]: custom ? { custom, title, caption, hashtags } : { ...per[p], custom } })
                      }
                      label="Texte spécifique"
                    />
                  </div>
                  {per[p].custom && (
                    <div className="mb-3 grid gap-3">
                      {p === "youtube" && (
                        <Input value={per[p].title} onChange={(e) => setPer({ ...per, [p]: { ...per[p], title: e.target.value } })} placeholder="Titre" maxLength={100} />
                      )}
                      <Textarea value={per[p].caption} onChange={(e) => setPer({ ...per, [p]: { ...per[p], caption: e.target.value } })} className="min-h-20" />
                      <Input value={per[p].hashtags} onChange={(e) => setPer({ ...per, [p]: { ...per[p], hashtags: e.target.value } })} placeholder="#hashtags" />
                    </div>
                  )}
                  {p === "youtube" && <YoutubeOptionsEditor value={yt} onChange={setYt} />}
                  {p === "tiktok" && <TiktokOptionsEditor value={tt} onChange={setTt} />}
                  {p === "instagram" && <InstagramOptionsEditor value={ig} onChange={setIg} />}
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </Modal>
  );
}

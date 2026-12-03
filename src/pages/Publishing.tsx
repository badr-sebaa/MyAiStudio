import clsx from "clsx";
import { CalendarClock, ExternalLink, KeyRound, Pencil, Plug, RefreshCw, Save, Send, SlidersHorizontal, Trash2, Unplug, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router";
import { PlatformIcon, PostBadge, Thumb } from "../components/common";
import DevApps from "../components/DevApps";
import PublishDialog, {
  InstagramOptionsEditor,
  readOptions,
  TiktokOptionsEditor,
  YoutubeOptionsEditor,
  type InstagramOptions,
  type TiktokOptions,
  type YoutubeOptions,
} from "../components/PublishDialog";
import { Badge, Button, Card, CardHeader, confirmAction, Empty, Field, IconButton, Input, Modal, Notice, PageHeader, Progress, Select, Spinner, Tabs, Textarea, Toggle, toast } from "../components/ui";
import { api, errorText } from "../lib/api";
import { formatDay, formatTime, fromLocalInput, nowTs, parseHashtags, PLATFORM_LABEL, relative, toLocalInput } from "../lib/format";
import { useAsync, useEvent, useReloadOn } from "../lib/hooks";
import type { AppSettings, Platform, Post, PostFinished, PostProgress, Project, PublishingSettings, SocialAccount } from "../lib/types";

type TabId = "posts" | "accounts" | "apps" | "defaults";
type Filter = "upcoming" | "history" | "all";

const PLATFORMS: Platform[] = ["youtube", "tiktok", "instagram"];
const ACTIVE = new Set(["scheduled", "uploading", "processing"]);
/** À venir : pas encore en ligne (y compris une vidéo déjà programmée chez YouTube). */
const isUpcoming = (p: Post) => ACTIVE.has(p.status) || (p.status === "platform_scheduled" && p.scheduledAt > nowTs());
const EDITABLE = new Set(["scheduled", "failed", "cancelled"]);

const YT_CATEGORIES = [
  ["1", "Film et animation"],
  ["2", "Auto et moto"],
  ["10", "Musique"],
  ["15", "Animaux"],
  ["17", "Sport"],
  ["19", "Voyages et événements"],
  ["20", "Jeux vidéo"],
  ["22", "Vlogs et personnes"],
  ["23", "Humour"],
  ["24", "Divertissement"],
  ["25", "Actualités et politique"],
  ["26", "Conseils et style"],
  ["27", "Éducation"],
  ["28", "Science et technologie"],
  ["29", "Associations"],
] as const;

// ───────────────────────────── Publications ─────────────────────────────

function EditPostDialog({ post, onClose }: { post: Post | null; onClose: () => void }) {
  const [title, setTitle] = useState("");
  const [caption, setCaption] = useState("");
  const [hashtags, setHashtags] = useState("");
  const [now, setNow] = useState(false);
  const [when, setWhen] = useState(nowTs());
  const [options, setOptions] = useState<YoutubeOptions | TiktokOptions | InstagramOptions | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!post) return;
    setTitle(post.title);
    setCaption(post.caption);
    setHashtags(post.hashtags.join(" "));
    setNow(false);
    setWhen(Math.max(post.scheduledAt, nowTs() + 600));
    setOptions(readOptions(post.platform, post.options));
  }, [post]);

  if (!post || !options) return null;

  const submit = async () => {
    if (!now && when < nowTs() - 60) {
      toast("La date choisie est déjà passée.", "warning");
      return;
    }
    setBusy(true);
    try {
      await api.updatePost(post.id, {
        accountId: post.accountId,
        title,
        caption,
        hashtags: parseHashtags(hashtags),
        options: { ...post.options, ...options },
        scheduledAt: now ? 0 : when,
      });
      toast(now ? "Publication lancée" : "Publication reprogrammée", "success");
      onClose();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open
      onClose={onClose}
      wide
      title={
        <span className="flex items-center gap-2">
          <PlatformIcon platform={post.platform} /> Modifier la publication — {post.accountName}
        </span>
      }
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button variant="primary" loading={busy} onClick={submit} icon={now ? <Send className="size-4" /> : <CalendarClock className="size-4" />}>
            {now ? "Publier maintenant" : "Enregistrer"}
          </Button>
        </>
      }
    >
      <div className="grid gap-5 md:grid-cols-[1.4fr_1fr]">
        <div className="grid gap-3">
          {post.platform === "youtube" && (
            <Field label="Titre" hint={`${title.length}/100 caractères`}>
              <Input value={title} onChange={(e) => setTitle(e.target.value)} maxLength={100} />
            </Field>
          )}
          <Field label={post.platform === "youtube" ? "Description" : "Légende"}>
            <Textarea value={caption} onChange={(e) => setCaption(e.target.value)} className="min-h-28" />
          </Field>
          <Field label="Hashtags" hint={`${parseHashtags(hashtags).length} hashtag(s)`}>
            <Input value={hashtags} onChange={(e) => setHashtags(e.target.value)} />
          </Field>
        </div>
        <div className="grid content-start gap-3 rounded-xl border border-line bg-bg/50 p-4">
          <Toggle checked={now} onChange={setNow} label="Publier tout de suite" />
          {!now && (
            <Field label="Date et heure">
              <Input type="datetime-local" value={toLocalInput(when)} onChange={(e) => setWhen(fromLocalInput(e.target.value))} />
            </Field>
          )}
        </div>
      </div>
      <div className="mt-5 rounded-xl border border-line p-4">
        <p className="mb-3 text-[13px] font-medium text-ink-2">Options {PLATFORM_LABEL[post.platform]}</p>
        {post.platform === "youtube" && <YoutubeOptionsEditor value={options as YoutubeOptions} onChange={setOptions} />}
        {post.platform === "tiktok" && <TiktokOptionsEditor value={options as TiktokOptions} onChange={setOptions} />}
        {post.platform === "instagram" && <InstagramOptionsEditor value={options as InstagramOptions} onChange={setOptions} />}
      </div>
    </Modal>
  );
}

function PostRow({ post, progress, onEdit }: { post: Post; progress?: PostProgress; onEdit: () => void }) {
  const [busy, setBusy] = useState<string | null>(null);
  const run = async (what: string, fn: () => Promise<unknown>, ok?: string) => {
    setBusy(what);
    try {
      await fn();
      if (ok) toast(ok, "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };
  const failed = post.status === "failed";
  const late = post.status === "scheduled" && post.scheduledAt < nowTs() - 120;

  return (
    <div className="flex gap-4 px-5 py-4">
      <Link to={`/projects/${post.projectId}`} className="w-12 shrink-0">
        <Thumb path={post.thumbnailPath} />
      </Link>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className="font-mono text-[13px] text-ink">{formatTime(post.scheduledAt)}</span>
          <PlatformIcon platform={post.platform} />
          <span className="text-[13px] font-medium text-ink">{post.accountName}</span>
          <PostBadge status={post.status} />
          {late && <Badge tone="warning">en retard — part dès que possible</Badge>}
          {post.attempts > 1 && <span className="text-xs text-ink-3">tentative {post.attempts}</span>}
        </div>
        <p className="mt-1 truncate text-[13px] text-ink-2">
          <Link to={`/projects/${post.projectId}`} className="hover:text-ink hover:underline">
            {post.title || post.projectTitle}
          </Link>
          {post.caption && <span className="text-ink-3"> — {post.caption.split("\n")[0]}</span>}
        </p>
        {post.hashtags.length > 0 && <p className="truncate text-xs text-accent/80">{post.hashtags.join(" ")}</p>}
        {post.status === "uploading" && (
          <div className="mt-2 max-w-md">
            <Progress value={progress?.progress ?? 0.02} active />
            <p className="mt-1 text-xs text-ink-3">{progress?.message ?? "Préparation de l'envoi..."}</p>
          </div>
        )}
        {post.error && (
          <p className={clsx("mt-1 text-xs selectable", failed ? "text-red-300" : "text-amber-300/90")}>
            {failed ? "Erreur : " : post.status === "scheduled" ? "Nouvel essai prévu : " : "Note : "}
            {post.error}
          </p>
        )}
      </div>
      <div className="flex shrink-0 items-start gap-1">
        {post.externalUrl && (
          <Button size="sm" variant="ghost" onClick={() => api.openUrl(post.externalUrl!)} icon={<ExternalLink className="size-3.5" />}>
            Voir
          </Button>
        )}
        {EDITABLE.has(post.status) && (
          <Button
            size="sm"
            variant={failed ? "secondary" : "ghost"}
            loading={busy === "now"}
            onClick={() => run("now", () => api.publishPostNow(post.id), "Publication lancée")}
            icon={<Send className="size-3.5" />}
          >
            {failed ? "Réessayer" : "Publier maintenant"}
          </Button>
        )}
        {EDITABLE.has(post.status) && (
          <IconButton label="Modifier" onClick={onEdit}>
            <Pencil className="size-4" />
          </IconButton>
        )}
        {post.status === "scheduled" && (
          <IconButton label="Annuler la publication" onClick={() => run("cancel", () => api.cancelPost(post.id), "Publication annulée")}>
            <X className="size-4" />
          </IconButton>
        )}
        {post.status !== "uploading" && (
          <IconButton
            label="Supprimer de la liste"
            onClick={async () => {
              const msg = post.externalUrl
                ? "Retirer cette publication de la liste ? (la vidéo reste en ligne sur la plateforme)"
                : "Supprimer cette publication ?";
              if (await confirmAction(msg)) await run("delete", () => api.deletePost(post.id));
            }}
          >
            <Trash2 className="size-4" />
          </IconButton>
        )}
      </div>
    </div>
  );
}

function PostsPanel({ posts, onPublish }: { posts: Post[]; onPublish: () => void }) {
  const [filter, setFilter] = useState<Filter>("upcoming");
  const [platform, setPlatform] = useState<"all" | Platform>("all");
  const [progress, setProgress] = useState<Record<string, PostProgress>>({});
  const [editing, setEditing] = useState<Post | null>(null);

  useEvent<PostProgress>("post-progress", (p) => setProgress((prev) => ({ ...prev, [p.postId]: p })));
  useEvent<PostFinished>("post-finished", (p) =>
    setProgress((prev) => {
      const next = { ...prev };
      delete next[p.postId];
      return next;
    }),
  );

  const groups = useMemo(() => {
    const list = posts
      .filter((p) => (filter === "upcoming" ? isUpcoming(p) : filter === "history" ? !isUpcoming(p) : true))
      .filter((p) => platform === "all" || p.platform === platform)
      .sort((a, b) => (filter === "upcoming" ? a.scheduledAt - b.scheduledAt : b.scheduledAt - a.scheduledAt));
    const out: { day: string; posts: Post[] }[] = [];
    for (const p of list) {
      const day = formatDay(p.scheduledAt);
      const last = out[out.length - 1];
      if (last && last.day === day) last.posts.push(p);
      else out.push({ day, posts: [p] });
    }
    return out;
  }, [posts, filter, platform]);

  const counts = {
    upcoming: posts.filter(isUpcoming).length,
    history: posts.filter((p) => !isUpcoming(p)).length,
  };

  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <Tabs
          value={filter}
          onChange={setFilter}
          tabs={[
            { id: "upcoming", label: `À venir (${counts.upcoming})` },
            { id: "history", label: `Historique (${counts.history})` },
            { id: "all", label: "Tout" },
          ]}
        />
        <div className="segmented flex items-center gap-0.5 rounded-full p-1">
          {(["all", ...PLATFORMS] as const).map((p) => (
            <button
              key={p}
              onClick={() => setPlatform(p)}
              className={clsx(
                "flex h-7 items-center gap-1.5 rounded-full px-3 text-xs font-medium transition duration-200",
                platform === p ? "pill-active text-ink" : "text-ink-3 hover:text-ink",
              )}
            >
              {p === "all" ? "Toutes" : <PlatformIcon platform={p} className="size-3.5" />}
              {p !== "all" && PLATFORM_LABEL[p]}
            </button>
          ))}
        </div>
      </div>

      {groups.length === 0 ? (
        <Card>
          <Empty
            icon={<CalendarClock className="size-6" />}
            title={filter === "upcoming" ? "Aucune publication prévue" : "Rien pour l'instant"}
            action={
              <Button variant="primary" onClick={onPublish} icon={<Send className="size-4" />}>
                Publier une vidéo
              </Button>
            }
          >
            Programme une vidéo terminée sur YouTube, TikTok et Instagram en une fois, avec les mêmes textes et hashtags.
          </Empty>
        </Card>
      ) : (
        groups.map((g) => (
          <Card key={g.day}>
            <div className="border-b border-line px-5 py-2.5 text-[13px] font-semibold text-ink-2 first-letter:uppercase">{g.day}</div>
            <div className="divide-y divide-line">
              {g.posts.map((p) => (
                <PostRow key={p.id} post={p} progress={progress[p.id]} onEdit={() => setEditing(p)} />
              ))}
            </div>
          </Card>
        ))
      )}

      <EditPostDialog post={editing} onClose={() => setEditing(null)} />
    </div>
  );
}

// ───────────────────────────── Comptes ─────────────────────────────

const ACCOUNT_STATUS: Record<SocialAccount["status"], { label: string; tone: "success" | "warning" | "danger" }> = {
  ok: { label: "Connecté", tone: "success" },
  expired: { label: "À reconnecter", tone: "warning" },
  error: { label: "Erreur", tone: "danger" },
};

function Avatar({ account }: { account: SocialAccount }) {
  const [broken, setBroken] = useState(false);
  const url = typeof account.meta.avatar === "string" ? account.meta.avatar : null;
  if (!url || broken)
    return (
      <div className="flex size-10 shrink-0 items-center justify-center rounded-full bg-panel-2">
        <PlatformIcon platform={account.platform} className="size-5" />
      </div>
    );
  return <img src={url} alt="" onError={() => setBroken(true)} className="size-10 shrink-0 rounded-full border border-line object-cover" referrerPolicy="no-referrer" />;
}

function accountDetail(a: SocialAccount): string {
  const m = a.meta as Record<string, string | undefined>;
  if (a.platform === "youtube") return m.customUrl ? String(m.customUrl) : "Chaîne YouTube";
  if (a.platform === "tiktok") return m.username ? `@${m.username}` : "Compte TikTok";
  if (m.mode === "instagram") return "Connexion Instagram (jeton)";
  return m.pageName ? `Page Facebook : ${m.pageName}` : "Connexion via Facebook";
}

function AccountRow({ account, onReconnect, connecting }: { account: SocialAccount; onReconnect: () => void; connecting: boolean }) {
  const [busy, setBusy] = useState<string | null>(null);
  const st = ACCOUNT_STATUS[account.status] ?? ACCOUNT_STATUS.error;
  const check = async () => {
    setBusy("check");
    try {
      const a = await api.checkSocial(account.id);
      toast(a.status === "ok" ? `${a.displayName} : connexion valide` : `${a.displayName} : ${ACCOUNT_STATUS[a.status].label}`, a.status === "ok" ? "success" : "warning");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };
  const disconnect = async () => {
    if (!(await confirmAction(`Déconnecter « ${account.displayName} » ? Ses publications (programmées et historique) seront retirées de MyIAStudio.`))) return;
    setBusy("off");
    try {
      await api.disconnectSocial(account.id);
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };
  return (
    <div className="flex items-center gap-3 py-3">
      <Avatar account={account} />
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className="truncate font-medium text-ink">{account.displayName}</span>
          <Badge tone={st.tone}>{st.label}</Badge>
        </div>
        <p className="truncate text-xs text-ink-3">
          {accountDetail(account)}
          {account.tokenExpiresAt && account.platform === "instagram" ? ` · jeton renouvelé automatiquement (expire ${relative(account.tokenExpiresAt)})` : ""}
        </p>
      </div>
      {account.status !== "ok" && (
        <Button size="sm" variant="secondary" loading={connecting} onClick={onReconnect} icon={<Plug className="size-3.5" />}>
          Reconnecter
        </Button>
      )}
      <IconButton label="Vérifier la connexion" onClick={check} disabled={busy !== null}>
        <RefreshCw className={clsx("size-4", busy === "check" && "animate-spin")} />
      </IconButton>
      <IconButton label="Déconnecter" onClick={disconnect} disabled={busy !== null}>
        <Unplug className="size-4" />
      </IconButton>
    </div>
  );
}

function InstagramTokenDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (open) setToken("");
  }, [open]);
  const submit = async () => {
    setBusy(true);
    try {
      const list = await api.connectInstagramToken(token.trim());
      toast(`Connecté : ${list.map((a) => a.displayName).join(", ")}`, "success");
      onClose();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal
      open={open}
      onClose={onClose}
      title="Connecter Instagram avec un jeton"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button variant="primary" loading={busy} disabled={token.trim().length < 20} onClick={submit}>
            Connecter
          </Button>
        </>
      }
    >
      <div className="grid gap-4">
        <p className="text-[13px] text-ink-2">
          Alternative à la connexion Facebook : colle un jeton d'accès généré dans ton app Meta (produit « API Instagram » → « Générer des jetons
          d'accès » pour ton compte professionnel), ou un jeton de Page / d'utilisateur Facebook. Les jetons Instagram sont renouvelés automatiquement tous les quelques jours
          tant que l'application tourne régulièrement.
        </p>
        <Field label="Jeton d'accès">
          <Textarea value={token} onChange={(e) => setToken(e.target.value)} className="min-h-24 font-mono text-xs" placeholder="IGAA... ou EAA..." spellCheck={false} />
        </Field>
        <Notice tone="info">La connexion via Facebook reste la plus fiable pour publier des Reels.</Notice>
      </div>
    </Modal>
  );
}

function AccountsPanel({ accounts, settings, goApps }: { accounts: SocialAccount[]; settings: AppSettings; goApps: () => void }) {
  const [connecting, setConnecting] = useState<Platform | null>(null);
  const [tokenOpen, setTokenOpen] = useState(false);

  const ready: Record<Platform, boolean> = {
    youtube: !!settings.oauth.googleClientId,
    tiktok: !!settings.oauth.tiktokClientKey,
    instagram: !!settings.oauth.metaAppId,
  };

  const connect = async (p: Platform) => {
    setConnecting(p);
    try {
      const list = await api.connectSocial(p);
      toast(`Connecté : ${list.map((a) => a.displayName).join(", ")}`, "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setConnecting(null);
    }
  };

  const desc: Record<Platform, string> = {
    youtube: "Shorts et vidéos. Programmation gérée par YouTube : la vidéo part même si ton ordinateur est éteint.",
    tiktok: "Publication directe ou envoi en brouillon dans l'app TikTok.",
    instagram: "Reels sur un compte professionnel (Créateur ou Entreprise) relié à une Page Facebook.",
  };

  return (
    <div className="grid gap-4">
      {connecting && (
        <Notice tone="info" title="Connexion en cours...">
          Termine l'autorisation dans la fenêtre qui vient de s'ouvrir ({connecting === "instagram" ? "fenêtre Facebook" : "navigateur"}). Elle expire au
          bout de 5 minutes.
        </Notice>
      )}
      {PLATFORMS.map((p) => {
        const list = accounts.filter((a) => a.platform === p);
        return (
          <Card key={p}>
            <CardHeader
              icon={<PlatformIcon platform={p} className="size-5" />}
              title={PLATFORM_LABEL[p]}
              subtitle={desc[p]}
              actions={
                ready[p] ? (
                  <>
                    {p === "instagram" && (
                      <Button size="sm" variant="ghost" onClick={() => setTokenOpen(true)} icon={<KeyRound className="size-3.5" />}>
                        Avec un jeton
                      </Button>
                    )}
                    <Button size="sm" variant="primary" loading={connecting === p} disabled={connecting !== null && connecting !== p} onClick={() => connect(p)} icon={<Plug className="size-3.5" />}>
                      {p === "instagram" ? "Connecter via Facebook" : list.length ? "Ajouter un compte" : "Connecter"}
                    </Button>
                  </>
                ) : (
                  <Button size="sm" onClick={goApps} icon={<SlidersHorizontal className="size-3.5" />}>
                    Configurer l'application
                  </Button>
                )
              }
            />
            <div className="px-5">
              {list.length === 0 ? (
                <p className="py-4 text-[13px] text-ink-3">
                  {ready[p] ? "Aucun compte connecté." : `Renseigne d'abord ton application ${p === "youtube" ? "Google" : p === "tiktok" ? "TikTok" : "Meta"} (onglet « Applications développeur »).`}
                </p>
              ) : (
                <div className="divide-y divide-line">
                  {list.map((a) => (
                    <AccountRow key={a.id} account={a} connecting={connecting === p} onReconnect={() => connect(p)} />
                  ))}
                </div>
              )}
            </div>
          </Card>
        );
      })}
      <InstagramTokenDialog open={tokenOpen} onClose={() => setTokenOpen(false)} />
    </div>
  );
}

// ───────────────────────────── Valeurs par défaut ─────────────────────────────

function DefaultsPanel({ settings, onSaved }: { settings: AppSettings; onSaved: (s: AppSettings) => void }) {
  const [p, setP] = useState<PublishingSettings>(settings.publishing);
  const [busy, setBusy] = useState(false);
  useEffect(() => setP(settings.publishing), [settings.publishing]);
  const save = async () => {
    setBusy(true);
    try {
      onSaved(await api.saveSettings({ ...settings, publishing: p }));
      toast("Réglages de publication enregistrés", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card>
      <CardHeader
        title="Valeurs par défaut des publications"
        subtitle="Pré-remplies à chaque publication, toujours modifiables avant de valider."
        actions={
          <Button size="sm" variant="primary" loading={busy} onClick={save} icon={<Save className="size-3.5" />}>
            Enregistrer
          </Button>
        }
      />
      <div className="grid gap-6 p-5">
        <Field label="Hashtags ajoutés à chaque vidéo" hint="Ajoutés aux hashtags proposés par l'IA (ex. le nom de ta chaîne).">
          <Input value={p.defaultHashtags} onChange={(e) => setP({ ...p, defaultHashtags: e.target.value })} placeholder="#machaine #shorts" />
        </Field>
        <div className="grid gap-4 md:grid-cols-3">
          <Field label="YouTube : visibilité">
            <Select
              value={p.youtubePrivacy}
              onChange={(e) => setP({ ...p, youtubePrivacy: e.target.value })}
              options={[
                { value: "public", label: "Publique" },
                { value: "unlisted", label: "Non répertoriée" },
                { value: "private", label: "Privée" },
              ]}
            />
          </Field>
          <Field label="YouTube : catégorie">
            <Select value={p.youtubeCategoryId} onChange={(e) => setP({ ...p, youtubeCategoryId: e.target.value })} options={YT_CATEGORIES.map(([value, label]) => ({ value, label }))} />
          </Field>
          <Field label="TikTok : mode">
            <Select
              value={p.tiktokMode}
              onChange={(e) => setP({ ...p, tiktokMode: e.target.value })}
              options={[
                { value: "direct", label: "Publication directe" },
                { value: "inbox", label: "Brouillon dans l'app TikTok" },
              ]}
            />
          </Field>
        </div>
        <div className="grid gap-3 md:grid-cols-2">
          <Toggle checked={p.youtubeShortsTag} onChange={(youtubeShortsTag) => setP({ ...p, youtubeShortsTag })} label="Ajouter #Shorts sur YouTube" hint="Pour les vidéos verticales de 3 minutes ou moins." />
          <Toggle checked={p.aiDisclosure} onChange={(aiDisclosure) => setP({ ...p, aiDisclosure })} label="Signaler le contenu généré par IA" hint="Demandé par YouTube et TikTok pour les contenus réalistes." />
          <Toggle checked={p.madeForKids} onChange={(madeForKids) => setP({ ...p, madeForKids })} label="YouTube : conçue pour les enfants" />
          <Toggle checked={p.instagramShareToFeed} onChange={(instagramShareToFeed) => setP({ ...p, instagramShareToFeed })} label="Instagram : afficher aussi les Reels dans le fil" />
        </div>
        <Field label="Version de l'API Graph (Meta)" hint="À changer seulement si Meta annonce la fin de cette version." className="max-w-48">
          <Input value={p.graphApiVersion} onChange={(e) => setP({ ...p, graphApiVersion: e.target.value })} className="font-mono" />
        </Field>
      </div>
    </Card>
  );
}

// ───────────────────────────── Choix de la vidéo ─────────────────────────────

function ProjectPicker({ open, onClose, onPick }: { open: boolean; onClose: () => void; onPick: (p: Project) => void }) {
  const [list, setList] = useState<Project[] | null>(null);
  const [q, setQ] = useState("");
  useEffect(() => {
    if (!open) return;
    setList(null);
    setQ("");
    api
      .publishableProjects()
      .then(setList)
      .catch((e) => {
        toast(errorText(e), "danger");
        setList([]);
      });
  }, [open]);
  const shown = (list ?? []).filter((p) => !q || `${p.title} ${p.topic}`.toLowerCase().includes(q.toLowerCase()));
  return (
    <Modal open={open} onClose={onClose} wide title="Quelle vidéo publier ?">
      {!list ? (
        <Spinner className="m-6 size-6" />
      ) : list.length === 0 ? (
        <Empty icon={<Send className="size-6" />} title="Aucune vidéo terminée" action={<Link to="/new"><Button variant="primary">Créer une vidéo</Button></Link>}>
          Les vidéos apparaissent ici une fois le montage terminé.
        </Empty>
      ) : (
        <div className="grid gap-4">
          <Input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Rechercher..." autoFocus />
          <div className="grid grid-cols-3 gap-3 sm:grid-cols-4 lg:grid-cols-6">
            {shown.map((p) => (
              <button key={p.id} onClick={() => onPick(p)} className="group text-left">
                <Thumb path={p.thumbnailPath} format={p.config.format} className="transition group-hover:border-accent/60" />
                <p className="mt-1.5 line-clamp-2 text-xs text-ink-2 group-hover:text-ink">{p.title}</p>
              </button>
            ))}
          </div>
        </div>
      )}
    </Modal>
  );
}

// ───────────────────────────── Page ─────────────────────────────

export default function Publishing() {
  const accounts = useAsync(() => api.listSocial());
  const posts = useAsync(() => api.listPosts());
  const loaded = useAsync(() => api.getSettings());
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [tab, setTab] = useState<TabId | null>(null);
  const [picker, setPicker] = useState(false);
  const [project, setProject] = useState<Project | null>(null);

  useEffect(() => {
    if (loaded.data) setSettings(loaded.data);
  }, [loaded.data]);
  useReloadOn(["posts-changed", "post-finished"], () => void posts.reload());
  useReloadOn(["social-changed"], () => void accounts.reload());

  // Premier affichage : on guide vers la configuration si rien n'est connecté.
  useEffect(() => {
    if (tab || !accounts.data || !settings) return;
    const o = settings.oauth;
    if (accounts.data.length) setTab("posts");
    else setTab(o.googleClientId || o.tiktokClientKey || o.metaAppId ? "accounts" : "apps");
  }, [tab, accounts.data, settings]);

  if (accounts.error) return <Notice tone="danger">{accounts.error}</Notice>;
  if (!settings || !accounts.data || !posts.data || !tab) return <Spinner className="m-10 size-6" />;

  const expired = accounts.data.filter((a) => a.status !== "ok");

  return (
    <div>
      <PageHeader
        title="Publication"
        subtitle="Une vidéo, les mêmes textes et hashtags sur YouTube, TikTok et Instagram, publiée tout de suite ou programmée."
        actions={
          <Button variant="primary" onClick={() => setPicker(true)} icon={<Send className="size-4" />}>
            Publier une vidéo
          </Button>
        }
      />

      <div className="mb-5 flex flex-wrap items-center gap-3">
        <Tabs
          value={tab}
          onChange={setTab}
          tabs={[
            { id: "posts", label: "Calendrier" },
            { id: "accounts", label: `Comptes (${accounts.data.length})` },
            { id: "apps", label: "Applications développeur" },
            { id: "defaults", label: "Par défaut" },
          ]}
        />
        {expired.length > 0 && (
          <button onClick={() => setTab("accounts")} className="text-xs text-amber-300 hover:underline">
            {expired.length} compte(s) à reconnecter
          </button>
        )}
      </div>

      {tab === "posts" && (
        <div className="grid gap-4">
          <PostsPanel posts={posts.data} onPublish={() => setPicker(true)} />
          <Notice tone="info">
            TikTok et Instagram sont publiés par MyIAStudio à l'heure prévue : laisse l'application ouverte ou réduite dans la zone de notification. Si
            l'ordinateur était éteint, les publications en retard partent au prochain démarrage. YouTube, lui, programme la mise en ligne de son côté.
          </Notice>
        </div>
      )}
      {tab === "accounts" && <AccountsPanel accounts={accounts.data} settings={settings} goApps={() => setTab("apps")} />}
      {tab === "apps" && <DevApps settings={settings} onSaved={setSettings} />}
      {tab === "defaults" && <DefaultsPanel settings={settings} onSaved={setSettings} />}

      <ProjectPicker
        open={picker}
        onClose={() => setPicker(false)}
        onPick={(p) => {
          setPicker(false);
          setProject(p);
        }}
      />
      {project && <PublishDialog project={project} open onClose={() => setProject(null)} onDone={() => setTab("posts")} />}
    </div>
  );
}

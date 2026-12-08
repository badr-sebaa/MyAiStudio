// Page d'un réseau (YouTube, TikTok ou Instagram), en trois étapes :
// 1. les clés API de l'application développeur, 2. le compte connecté, 3. les publications.

import clsx from "clsx";
import {
  CalendarClock,
  Check,
  ChevronRight,
  ExternalLink,
  Film,
  KeyRound,
  LayoutGrid,
  Loader2,
  Pencil,
  Plug,
  RefreshCw,
  Send,
  Trash2,
  Unplug,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useNavigate } from "react-router";
import { PlatformIcon, PostBadge } from "../components/common";
import {
  InstagramOptionsEditor,
  readOptions,
  TiktokOptionsEditor,
  YoutubeOptionsEditor,
  type InstagramOptions,
  type TiktokOptions,
  type YoutubeOptions,
} from "../components/PublishDialog";
import { Badge, Button, confirmAction, CopyButton, Field, IconButton, Input, Modal, Notice, Progress, Select, Textarea, Toggle, toast } from "../components/ui";
import { api, errorText, fileUrl } from "../lib/api";
import { formatDate, fromLocalInput, nowTs, parseHashtags, PLATFORM_LABEL, relative, toLocalInput } from "../lib/format";
import { useEvent, useReloadOn } from "../lib/hooks";
import type { AppSettings, OAuthApps, Platform, Post, PostFinished, PostProgress, PublishingSettings, SecretInfo, SocialAccount } from "../lib/types";

export const TIKTOK_REDIRECT = "http://127.0.0.1:3455/callback/";
export const META_REDIRECT = "https://www.facebook.com/connect/login_success.html";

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

// ───────────────────────────── Guides ─────────────────────────────

function Ext({ href, children }: { href: string; children: ReactNode }) {
  return (
    <button type="button" onClick={() => api.openUrl(href)} className="inline-flex items-center gap-1 font-medium text-accent hover:underline">
      {children} <ExternalLink className="size-3" />
    </button>
  );
}

function CopyLine({ value }: { value: string }) {
  return (
    <div className="tile my-1 flex items-center gap-2 rounded-xl py-1 pr-1 pl-3">
      <code className="min-w-0 flex-1 truncate font-mono text-[12.5px] text-ink selectable">{value}</code>
      <CopyButton text={value} />
    </div>
  );
}

interface PlatformInfo {
  tagline: string;
  idField: keyof OAuthApps;
  idLabel: string;
  idPlaceholder: string;
  secret: string;
  secretLabel: string;
  keysHint: string;
  guide: ReactNode;
  warning: ReactNode;
  schedule: string;
}

const INFO: Record<Platform, PlatformInfo> = {
  youtube: {
    tagline: "Publie tes vidéos en Shorts ou en vidéos classiques sur ta chaîne.",
    idField: "googleClientId",
    idLabel: "ID client",
    idPlaceholder: "ex. 1234-abc.apps.googleusercontent.com",
    secret: "oauth:google_client_secret",
    secretLabel: "Code secret du client",
    keysHint: "Un projet Google Cloud gratuit, avec l'API YouTube Data v3.",
    guide: (
      <>
        <li>
          Ouvre la <Ext href="https://console.cloud.google.com/projectcreate">console Google Cloud</Ext> et crée un projet.
        </li>
        <li>
          Active l'<Ext href="https://console.cloud.google.com/apis/library/youtube.googleapis.com">API YouTube Data v3</Ext>.
        </li>
        <li>
          Écran de consentement OAuth (« Google Auth Platform ») : type <b>Externe</b>, puis ajoute ton adresse Gmail (et celles de tes amis) dans les
          utilisateurs test.
        </li>
        <li>
          <Ext href="https://console.cloud.google.com/apis/credentials">Identifiants</Ext> → Créer un ID client OAuth → type <b>Application de bureau</b>.
          Aucune adresse de redirection à saisir.
        </li>
        <li>Copie l'ID client et le code secret dans les champs ci-dessus.</li>
      </>
    ),
    warning: (
      <>
        Tant que l'application Google est « en test », la connexion expire au bout de 7 jours (il suffit de reconnecter le compte) et YouTube met les
        vidéos en <b>privé</b>. Pour publier en public automatiquement, demande l'audit gratuit « YouTube API Services » à Google.
      </>
    ),
    schedule: "YouTube programme la mise en ligne de son côté : la vidéo part à l'heure prévue même si ton ordinateur est éteint.",
  },
  tiktok: {
    tagline: "Publie directement sur ton compte, ou envoie la vidéo en brouillon dans l'app TikTok.",
    idField: "tiktokClientKey",
    idLabel: "Client key",
    idPlaceholder: "ex. aw1b2c3d4e5f",
    secret: "oauth:tiktok_client_secret",
    secretLabel: "Client secret",
    keysHint: "Une application gratuite sur TikTok for Developers.",
    guide: (
      <>
        <li>
          Sur <Ext href="https://developers.tiktok.com/apps">developers.tiktok.com</Ext>, crée une application (plateforme <b>Desktop</b>).
        </li>
        <li>
          Ajoute les produits <b>Login Kit</b> et <b>Content Posting API</b> (active « Direct Post »), avec les autorisations user.info.basic,
          video.upload et video.publish.
        </li>
        <li>
          Dans Login Kit, enregistre exactement cette adresse de redirection :
          <CopyLine value={TIKTOK_REDIRECT} />
        </li>
        <li>Ajoute ton compte TikTok (et ceux de tes amis) comme utilisateurs du mode Sandbox, ou soumets l'app à la validation.</li>
        <li>Copie la Client key et le Client secret dans les champs ci-dessus.</li>
      </>
    ),
    warning: (
      <>
        Tant que TikTok n'a pas validé ton application, les vidéos publiées sont visibles <b>par toi seul</b> (MyIAStudio passe automatiquement en
        « Moi uniquement » et te prévient). Le mode « Brouillon » envoie la vidéo dans ta boîte TikTok pour la publier à la main.
      </>
    ),
    schedule: "TikTok est publié par MyIAStudio à l'heure prévue : laisse l'application ouverte ou réduite dans la barre des tâches.",
  },
  instagram: {
    tagline: "Publie des Reels sur un compte professionnel relié à une Page Facebook.",
    idField: "metaAppId",
    idLabel: "ID de l'app",
    idPlaceholder: "ex. 123456789012345",
    secret: "oauth:meta_app_secret",
    secretLabel: "Clé secrète de l'app",
    keysHint: "Une application gratuite sur Meta for Developers.",
    guide: (
      <>
        <li>
          Ton compte Instagram doit être <b>professionnel</b> (Créateur ou Entreprise) et relié à une <b>Page Facebook</b>.
        </li>
        <li>
          Sur <Ext href="https://developers.facebook.com/apps/creation/">developers.facebook.com</Ext>, crée une app de type <b>Entreprise</b> avec le
          cas d'usage Instagram, puis ajoute le produit <b>Facebook Login</b>.
        </li>
        <li>
          Dans Facebook Login → Paramètres, ajoute cette adresse de redirection OAuth valide :
          <CopyLine value={META_REDIRECT} />
        </li>
        <li>En mode développement, ajoute-toi (et tes amis) dans Rôles de l'app → Testeurs.</li>
        <li>Copie l'ID de l'app et la clé secrète (Paramètres → Général) dans les champs ci-dessus.</li>
      </>
    ),
    warning: <>La connexion via Facebook est la plus fiable pour publier des Reels. La connexion avec un jeton reste possible en dépannage.</>,
    schedule: "Instagram est publié par MyIAStudio à l'heure prévue : laisse l'application ouverte ou réduite dans la barre des tâches.",
  },
};

// ───────────────────────────── Étapes ─────────────────────────────

function StepCard({
  n,
  done,
  title,
  subtitle,
  children,
}: {
  n: number;
  done: boolean;
  title: string;
  subtitle?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="glass rounded-[26px] p-5">
      <header className="mb-4 flex items-start gap-3">
        <span
          className={clsx(
            "flex size-8 shrink-0 items-center justify-center rounded-full text-[14px] font-semibold",
            done ? "bg-emerald-400/15 text-emerald-300 ring-1 ring-emerald-400/30" : "gradient-bg text-white shadow-[0_4px_14px_rgb(192_38_211/0.35)]",
          )}
        >
          {done ? <Check className="size-4" /> : n}
        </span>
        <div className="min-w-0 flex-1">
          <h2 className="font-display text-[18px] leading-8 font-semibold text-ink">{title}</h2>
          {subtitle && <p className="text-[13px] leading-snug text-ink-3">{subtitle}</p>}
        </div>
      </header>
      {children}
    </section>
  );
}

function KeysStep({
  platform,
  settings,
  secret,
  onSaved,
}: {
  platform: Platform;
  settings: AppSettings;
  secret: SecretInfo | undefined;
  onSaved: (s: AppSettings) => Promise<void>;
}) {
  const info = INFO[platform];
  const savedId = settings.oauth[info.idField];
  const complete = !!savedId && !!secret?.set;
  const [editing, setEditing] = useState(!complete);
  const [guide, setGuide] = useState(!complete);
  const [id, setId] = useState(savedId);
  const [value, setValue] = useState("");
  const [configId, setConfigId] = useState(settings.oauth.metaConfigId);
  const [busy, setBusy] = useState(false);

  const save = async () => {
    if (!id.trim()) return toast(`Renseigne « ${info.idLabel} ».`, "warning");
    if (!value.trim() && !secret?.set) return toast(`Renseigne « ${info.secretLabel} ».`, "warning");
    setBusy(true);
    try {
      if (value.trim()) await api.setSecret(info.secret, value.trim());
      const oauth: OAuthApps = { ...settings.oauth, [info.idField]: id.trim() };
      if (platform === "instagram") oauth.metaConfigId = configId.trim();
      const saved = await api.saveSettings({ ...settings, oauth });
      await onSaved(saved);
      setValue("");
      setEditing(false);
      setGuide(false);
      toast("Clés enregistrées ✔ Tu peux maintenant connecter ton compte.", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  return (
    <StepCard n={1} done={complete} title="Clés API" subtitle={info.keysHint}>
      {complete && !editing ? (
        <div className="tile flex items-center gap-3 rounded-2xl py-2.5 pr-2 pl-4">
          <span className="flex shrink-0 items-center gap-2 text-[14px] font-medium text-emerald-300">
            <KeyRound className="size-4" /> Clés enregistrées
          </span>
          <span className="min-w-0 flex-1 truncate font-mono text-[12.5px] text-ink-3" title={savedId}>
            {savedId}
          </span>
          <Button size="sm" variant="ghost" icon={<Pencil className="size-3.5" />} onClick={() => setEditing(true)}>
            Modifier
          </Button>
        </div>
      ) : (
        <div className="grid gap-3">
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label={info.idLabel}>
              <Input value={id} onChange={(e) => setId(e.target.value)} placeholder={info.idPlaceholder} spellCheck={false} autoComplete="off" />
            </Field>
            <Field
              label={
                <span className="flex items-center gap-2">
                  {info.secretLabel}
                  {secret?.set && <Badge tone="success">{secret.masked}</Badge>}
                </span>
              }
            >
              <Input
                type="password"
                value={value}
                onChange={(e) => setValue(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && void save()}
                placeholder={secret?.set ? "Laisser vide pour garder l'actuel" : "Colle le secret ici"}
                spellCheck={false}
                autoComplete="off"
              />
            </Field>
          </div>
          {platform === "instagram" && (
            <Field label="ID de configuration (facultatif)" hint="Seulement si ton app utilise « Facebook Login for Business ».">
              <Input value={configId} onChange={(e) => setConfigId(e.target.value)} spellCheck={false} autoComplete="off" />
            </Field>
          )}
          <div className="flex flex-wrap items-center gap-2">
            <Button variant="primary" loading={busy} onClick={save}>
              Enregistrer les clés
            </Button>
            {complete && (
              <Button variant="ghost" onClick={() => setEditing(false)}>
                Annuler
              </Button>
            )}
            <span className="text-xs text-ink-3">Stockées chiffrées sur ton ordinateur.</span>
          </div>
        </div>
      )}

      <button type="button" onClick={() => setGuide(!guide)} className="mt-4 flex items-center gap-1.5 text-[14px] font-medium text-ink-2 transition hover:text-ink">
        <ChevronRight className={clsx("size-4 transition-transform", guide && "rotate-90")} />
        Comment obtenir mes clés ? <span className="font-normal text-ink-3">(gratuit, environ 15 minutes, une seule fois)</span>
      </button>
      {guide && (
        <div className="mt-3 grid gap-3">
          <ol className="ml-5 list-decimal space-y-2 text-[14px] leading-relaxed text-ink-2 marker:font-semibold marker:text-ink-3">{info.guide}</ol>
          <Notice tone="warning">{info.warning}</Notice>
          <p className="text-xs leading-relaxed text-ink-3">
            Pourquoi ? MyIAStudio tourne uniquement sur ton ordinateur, sans serveur commun : chaque utilisateur publie avec sa propre application
            développeur. Tu peux la partager avec tes amis en les ajoutant comme testeurs.
          </p>
        </div>
      )}
    </StepCard>
  );
}

// ───────────────────────────── Compte ─────────────────────────────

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
      <div className="flex size-11 shrink-0 items-center justify-center rounded-full bg-white/8 ring-1 ring-white/10">
        <PlatformIcon platform={account.platform} className="size-5" />
      </div>
    );
  return <img src={url} alt="" onError={() => setBroken(true)} className="size-11 shrink-0 rounded-full object-cover ring-1 ring-white/15" referrerPolicy="no-referrer" />;
}

function accountDetail(a: SocialAccount): string {
  const m = a.meta as Record<string, string | undefined>;
  if (a.platform === "youtube") return m.customUrl ? String(m.customUrl) : "Chaîne YouTube";
  if (a.platform === "tiktok") return m.username ? `@${m.username}` : "Compte TikTok";
  if (m.mode === "instagram") return "Connecté avec un jeton";
  return m.pageName ? `Page Facebook : ${m.pageName}` : "Connecté via Facebook";
}

function AccountRow({ account, onReconnect, connecting }: { account: SocialAccount; onReconnect: () => void; connecting: boolean }) {
  const [busy, setBusy] = useState<string | null>(null);
  const st = ACCOUNT_STATUS[account.status] ?? ACCOUNT_STATUS.error;
  const check = async () => {
    setBusy("check");
    try {
      const a = await api.checkSocial(account.id);
      toast(a.status === "ok" ? `${a.displayName} : connexion valide ✔` : `${a.displayName} : ${ACCOUNT_STATUS[a.status].label}`, a.status === "ok" ? "success" : "warning");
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
    <div className="tile flex items-center gap-3 rounded-2xl px-3 py-2.5">
      <Avatar account={account} />
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className="truncate text-[15px] font-medium text-ink">{account.displayName}</span>
          <Badge tone={st.tone}>{st.label}</Badge>
        </div>
        <p className="truncate text-[13px] text-ink-3">{accountDetail(account)}</p>
      </div>
      {account.status !== "ok" && (
        <Button size="sm" loading={connecting} onClick={onReconnect} icon={<Plug className="size-3.5" />}>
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
        <p className="text-[14px] text-ink-2">
          Colle un jeton d'accès généré dans ton app Meta (produit « API Instagram » → « Générer des jetons d'accès »), ou un jeton de Page Facebook. Il est
          renouvelé automatiquement tant que l'application tourne régulièrement.
        </p>
        <Field label="Jeton d'accès">
          <Textarea value={token} onChange={(e) => setToken(e.target.value)} className="min-h-24 font-mono text-xs" placeholder="IGAA… ou EAA…" spellCheck={false} />
        </Field>
      </div>
    </Modal>
  );
}

function AccountStep({ platform, accounts, ready }: { platform: Platform; accounts: SocialAccount[]; ready: boolean }) {
  const [connecting, setConnecting] = useState(false);
  const [tokenOpen, setTokenOpen] = useState(false);
  const label = PLATFORM_LABEL[platform];

  const connect = async () => {
    setConnecting(true);
    try {
      const list = await api.connectSocial(platform);
      toast(`Connecté : ${list.map((a) => a.displayName).join(", ")}`, "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setConnecting(false);
    }
  };

  return (
    <StepCard
      n={2}
      done={accounts.some((a) => a.status === "ok")}
      title="Compte"
      subtitle={platform === "instagram" ? "Ton compte Instagram professionnel, via sa Page Facebook." : `Le compte ${label} sur lequel publier.`}
    >
      <div className="grid gap-2">
        {accounts.map((a) => (
          <AccountRow key={a.id} account={a} connecting={connecting} onReconnect={connect} />
        ))}
      </div>
      {connecting && (
        <div className="mt-3">
          <Notice tone="info" title="Connexion en cours…">
            Termine l'autorisation dans la fenêtre {platform === "instagram" ? "Facebook" : "du navigateur"} qui vient de s'ouvrir. Elle expire au bout de 5
            minutes.
          </Notice>
        </div>
      )}
      {!ready && <p className="text-[14px] text-ink-3">Enregistre d'abord tes clés API (étape 1) pour pouvoir connecter ton compte.</p>}
      <div className={clsx("flex flex-wrap items-center gap-2", (accounts.length > 0 || !ready) && "mt-3")}>
        <Button variant={accounts.length ? "secondary" : "primary"} disabled={!ready || connecting} loading={connecting} onClick={connect} icon={<Plug className="size-4" />}>
          {platform === "instagram" ? (accounts.length ? "Ajouter un compte via Facebook" : "Connecter via Facebook") : accounts.length ? "Ajouter un autre compte" : `Connecter mon compte ${label}`}
        </Button>
        {platform === "instagram" && (
          <Button variant="ghost" disabled={!ready} onClick={() => setTokenOpen(true)} icon={<KeyRound className="size-4" />}>
            Avec un jeton
          </Button>
        )}
      </div>
      {platform === "instagram" && <InstagramTokenDialog open={tokenOpen} onClose={() => setTokenOpen(false)} />}
    </StepCard>
  );
}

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
        <div className="tile grid content-start gap-3 rounded-2xl p-4">
          <Toggle checked={now} onChange={setNow} label="Publier tout de suite" />
          {!now && (
            <Field label="Date et heure">
              <Input type="datetime-local" value={toLocalInput(when)} onChange={(e) => setWhen(fromLocalInput(e.target.value))} />
            </Field>
          )}
        </div>
      </div>
      <div className="tile mt-5 rounded-2xl p-4">
        <p className="mb-3 text-[13px] font-medium text-ink-2">Options {PLATFORM_LABEL[post.platform]}</p>
        {post.platform === "youtube" && <YoutubeOptionsEditor value={options as YoutubeOptions} onChange={setOptions} />}
        {post.platform === "tiktok" && <TiktokOptionsEditor value={options as TiktokOptions} onChange={setOptions} />}
        {post.platform === "instagram" && <InstagramOptionsEditor value={options as InstagramOptions} onChange={setOptions} />}
      </div>
    </Modal>
  );
}

function PostThumb({ path }: { path: string | null }) {
  const url = fileUrl(path);
  return (
    <div className="flex size-14 shrink-0 items-center justify-center overflow-hidden rounded-xl bg-white/6 ring-1 ring-white/10">
      {url ? <img src={url} alt="" className="size-full object-cover" draggable={false} /> : <Film className="size-5 text-ink-3" />}
    </div>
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

  const textActions = !!post.externalUrl || EDITABLE.has(post.status);

  return (
    <div className="flex gap-3 px-1 py-3.5">
      <PostThumb path={post.thumbnailPath} />
      <div className="min-w-0 flex-1">
        <div className="flex items-start gap-2">
          <p className="min-w-0 flex-1 truncate text-[15px] font-medium text-ink">{post.title || post.projectTitle}</p>
          <div className="-my-1 flex shrink-0 items-center">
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
                label="Retirer de la liste"
                onClick={async () => {
                  const msg = post.externalUrl ? "Retirer cette publication de la liste ? (la vidéo reste en ligne)" : "Supprimer cette publication ?";
                  if (await confirmAction(msg)) await run("delete", () => api.deletePost(post.id));
                }}
              >
                <Trash2 className="size-4" />
              </IconButton>
            )}
          </div>
        </div>
        <div className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-ink-3">
          <PostBadge status={post.status} />
          <span className="text-ink-2">{formatDate(post.scheduledAt)}</span>
          {isUpcoming(post) && <span>({relative(post.scheduledAt)})</span>}
          {late && <Badge tone="warning">en retard : part dès que possible</Badge>}
        </div>
        <p className="mt-0.5 text-xs text-ink-3">sur {post.accountName}</p>
        {post.status === "uploading" && (
          <div className="mt-2 max-w-md">
            <Progress value={progress?.progress ?? 0.02} active />
            <p className="mt-1 text-xs text-ink-3">{progress?.message ?? "Préparation de l'envoi…"}</p>
          </div>
        )}
        {post.error && (
          <p className={clsx("mt-1 text-[13px] selectable", failed ? "text-red-300" : "text-amber-300/90")}>
            {failed ? "Erreur : " : post.status === "scheduled" ? "Nouvel essai prévu : " : "Note : "}
            {post.error}
          </p>
        )}
        {textActions && (
          <div className="mt-2 flex flex-wrap gap-2">
            {EDITABLE.has(post.status) && (
              <Button
                size="sm"
                variant={failed ? "primary" : "secondary"}
                loading={busy === "now"}
                onClick={() => run("now", () => api.publishPostNow(post.id), "Publication lancée")}
                icon={<Send className="size-3.5" />}
              >
                {failed ? "Réessayer" : "Publier maintenant"}
              </Button>
            )}
            {post.externalUrl && (
              <Button size="sm" variant="ghost" onClick={() => api.openUrl(post.externalUrl!)} icon={<ExternalLink className="size-3.5" />}>
                Voir la vidéo
              </Button>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

function PostsStep({ platform, posts, hasAccount }: { platform: Platform; posts: Post[]; hasAccount: boolean }) {
  const navigate = useNavigate();
  const [filter, setFilter] = useState<"upcoming" | "history">("upcoming");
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

  const mine = useMemo(() => posts.filter((p) => p.platform === platform), [posts, platform]);
  const upcoming = mine.filter(isUpcoming).sort((a, b) => a.scheduledAt - b.scheduledAt);
  const history = mine.filter((p) => !isUpcoming(p)).sort((a, b) => b.scheduledAt - a.scheduledAt);
  const list = filter === "upcoming" ? upcoming : history;

  return (
    <StepCard
      n={3}
      done={false}
      title="Publications"
      subtitle={INFO[platform].schedule}
    >
      <div className="segmented mb-2 inline-flex rounded-full p-1">
        {(
          [
            ["upcoming", `À venir (${upcoming.length})`],
            ["history", `Historique (${history.length})`],
          ] as const
        ).map(([id, label]) => (
          <button
            key={id}
            type="button"
            onClick={() => setFilter(id)}
            className={clsx("rounded-full px-3 py-1.5 text-[13px] font-medium transition", filter === id ? "pill-active text-ink" : "text-ink-3 hover:text-ink")}
          >
            {label}
          </button>
        ))}
      </div>
      {list.length === 0 ? (
        <div className="tile flex flex-col items-center gap-3 rounded-2xl px-6 py-9 text-center">
          <CalendarClock className="size-7 text-ink-3" />
          <div>
            <p className="font-medium text-ink">{filter === "upcoming" ? "Aucune publication prévue" : "Aucune publication pour l'instant"}</p>
            <p className="mt-1 text-[14px] text-ink-3">
              {hasAccount ? "Publie ou programme une vidéo approuvée depuis le Dashboard." : "Connecte ton compte, puis publie tes vidéos approuvées depuis le Dashboard."}
            </p>
          </div>
          <Button onClick={() => navigate("/dashboard")} icon={<LayoutGrid className="size-4" />}>
            Ouvrir le Dashboard
          </Button>
        </div>
      ) : (
        <div className="divide-y divide-line">
          {list.map((p) => (
            <PostRow key={p.id} post={p} progress={progress[p.id]} onEdit={() => setEditing(p)} />
          ))}
        </div>
      )}
      <EditPostDialog post={editing} onClose={() => setEditing(null)} />
    </StepCard>
  );
}

// ───────────────────────────── Options par défaut ─────────────────────────────

function DefaultsBlock({ platform, settings, onChange }: { platform: Platform; settings: AppSettings; onChange: (p: PublishingSettings) => void }) {
  const [open, setOpen] = useState(false);
  const p = settings.publishing;
  return (
    <section className="glass rounded-[26px]">
      <button type="button" onClick={() => setOpen(!open)} className="flex w-full items-center gap-3 px-5 py-4 text-left">
        <ChevronRight className={clsx("size-5 shrink-0 text-ink-3 transition-transform", open && "rotate-90")} />
        <span className="min-w-0">
          <span className="block font-display text-[16px] font-semibold">Options par défaut</span>
          <span className="block text-[13px] text-ink-3">Pré-remplies à chaque publication, modifiables avant d'envoyer.</span>
        </span>
      </button>
      {open && (
        <div className="grid gap-4 border-t border-line px-5 py-5">
          {platform === "youtube" && (
            <>
              <div className="grid gap-3 sm:grid-cols-2">
                <Field label="Visibilité">
                  <Select
                    value={p.youtubePrivacy}
                    onChange={(e) => onChange({ ...p, youtubePrivacy: e.target.value })}
                    options={[
                      { value: "public", label: "Publique" },
                      { value: "unlisted", label: "Non répertoriée" },
                      { value: "private", label: "Privée" },
                    ]}
                  />
                </Field>
                <Field label="Catégorie">
                  <Select value={p.youtubeCategoryId} onChange={(e) => onChange({ ...p, youtubeCategoryId: e.target.value })} options={YT_CATEGORIES.map(([value, label]) => ({ value, label }))} />
                </Field>
              </div>
              <div className="grid gap-3 sm:grid-cols-2">
                <Toggle checked={p.youtubeShortsTag} onChange={(youtubeShortsTag) => onChange({ ...p, youtubeShortsTag })} label="Ajouter #Shorts" hint="Pour les vidéos verticales de 3 minutes ou moins." />
                <Toggle checked={p.aiDisclosure} onChange={(aiDisclosure) => onChange({ ...p, aiDisclosure })} label="Signaler le contenu généré par IA" />
                <Toggle checked={p.madeForKids} onChange={(madeForKids) => onChange({ ...p, madeForKids })} label="Conçue pour les enfants" />
              </div>
            </>
          )}
          {platform === "tiktok" && (
            <div className="grid gap-3 sm:grid-cols-2">
              <Field label="Mode">
                <Select
                  value={p.tiktokMode}
                  onChange={(e) => onChange({ ...p, tiktokMode: e.target.value })}
                  options={[
                    { value: "direct", label: "Publication directe" },
                    { value: "inbox", label: "Brouillon dans l'app TikTok" },
                  ]}
                />
              </Field>
              <div className="pt-6">
                <Toggle checked={p.aiDisclosure} onChange={(aiDisclosure) => onChange({ ...p, aiDisclosure })} label="Signaler le contenu généré par IA" />
              </div>
            </div>
          )}
          {platform === "instagram" && (
            <div className="grid gap-3 sm:grid-cols-2">
              <Toggle checked={p.instagramShareToFeed} onChange={(instagramShareToFeed) => onChange({ ...p, instagramShareToFeed })} label="Afficher aussi les Reels dans le fil" />
              <Field label="Version de l'API Graph" hint="À changer seulement si Meta annonce la fin de cette version.">
                <Input value={p.graphApiVersion} onChange={(e) => onChange({ ...p, graphApiVersion: e.target.value })} className="max-w-40 font-mono" />
              </Field>
            </div>
          )}
        </div>
      )}
    </section>
  );
}

// ───────────────────────────── Page ─────────────────────────────

export default function PlatformPage({ platform }: { platform: Platform }) {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [secrets, setSecrets] = useState<SecretInfo[] | null>(null);
  const [accounts, setAccounts] = useState<SocialAccount[] | null>(null);
  const [posts, setPosts] = useState<Post[]>([]);
  const [error, setError] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  // Dernière version des réglages : l'enregistrement différé ne doit pas écraser des clés enregistrées entre-temps.
  const latest = useRef<AppSettings | null>(null);
  useEffect(() => {
    latest.current = settings;
  }, [settings]);

  const loadSecrets = useCallback(() => api.listSecrets().then(setSecrets), []);
  const loadAccounts = useCallback(() => api.listSocial().then(setAccounts), []);
  const loadPosts = useCallback(() => api.listPosts().then(setPosts), []);

  useEffect(() => {
    Promise.all([api.getSettings().then(setSettings), loadSecrets(), loadAccounts(), loadPosts()]).catch((e) => setError(errorText(e)));
  }, [loadSecrets, loadAccounts, loadPosts]);
  useReloadOn(["posts-changed", "post-finished"], () => void loadPosts().catch(() => {}));
  useReloadOn(["social-changed"], () => void loadAccounts().catch(() => {}));

  // Options par défaut : enregistrement automatique (et à la sortie de la page).
  useEffect(
    () => () => {
      if (timer.current && latest.current) {
        clearTimeout(timer.current);
        void api.saveSettings(latest.current);
      }
    },
    [],
  );
  const changeDefaults = (publishing: PublishingSettings) => {
    if (!settings) return;
    const next = { ...settings, publishing };
    setSettings(next);
    latest.current = next;
    clearTimeout(timer.current);
    timer.current = setTimeout(() => {
      timer.current = undefined;
      if (latest.current) api.saveSettings(latest.current).catch((e) => toast(errorText(e), "danger"));
    }, 450);
  };

  if (error) return <Notice tone="danger">{error}</Notice>;
  if (!settings || !secrets || !accounts) {
    return (
      <div className="flex justify-center py-24">
        <Loader2 className="size-6 animate-spin text-ink-3" />
      </div>
    );
  }

  const info = INFO[platform];
  const secret = secrets.find((s) => s.name === info.secret);
  const ready = !!settings.oauth[info.idField] && !!secret?.set;
  const mine = accounts.filter((a) => a.platform === platform);
  const ok = mine.filter((a) => a.status === "ok");

  const status = ok.length
    ? { tone: "ok", text: `Connecté : ${ok.map((a) => a.displayName).join(", ")}` }
    : mine.length
      ? { tone: "warn", text: "Compte à reconnecter" }
      : ready
        ? { tone: "idle", text: "Compte pas encore connecté" }
        : { tone: "idle", text: "Clés API à renseigner" };

  return (
    <>
      <div className="mb-6 flex flex-wrap items-center gap-4">
        <div className="glass flex size-14 items-center justify-center rounded-[18px]">
          <PlatformIcon platform={platform} className="size-8" />
        </div>
        <div className="min-w-0 flex-1">
          <h1 className="font-display text-[30px] leading-tight font-semibold tracking-[-0.02em]">{PLATFORM_LABEL[platform]}</h1>
          <p className="mt-0.5 text-ink-2">{info.tagline}</p>
        </div>
        <span
          className={clsx(
            "flex items-center gap-2 rounded-full border px-3.5 py-1.5 text-[14px]",
            status.tone === "ok" && "border-emerald-400/30 bg-emerald-400/10 text-emerald-200",
            status.tone === "warn" && "border-amber-400/30 bg-amber-400/10 text-amber-200",
            status.tone === "idle" && "border-line-strong bg-white/5 text-ink-2",
          )}
        >
          <span
            className={clsx(
              "size-2 rounded-full",
              status.tone === "ok" ? "bg-ok shadow-[0_0_8px_var(--color-ok)]" : status.tone === "warn" ? "bg-warn" : "bg-ink-3",
            )}
          />
          {status.text}
        </span>
      </div>

      <div className="grid items-start gap-5 xl:grid-cols-2">
        <div className="grid min-w-0 gap-5">
          <KeysStep
            key={platform}
            platform={platform}
            settings={settings}
            secret={secret}
            onSaved={async (s) => {
              setSettings(s);
              await loadSecrets();
            }}
          />
          <AccountStep platform={platform} accounts={mine} ready={ready} />
        </div>
        <div className="grid min-w-0 gap-5">
          <PostsStep platform={platform} posts={posts} hasAccount={ok.length > 0} />
          <DefaultsBlock platform={platform} settings={settings} onChange={changeDefaults} />
        </div>
      </div>
    </>
  );
}


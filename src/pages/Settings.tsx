// Paramètres : pour chaque étape (voix, vidéo, sous-titres, script), le choix de l'IA et du
// modèle ; la clé API n'apparaît que si l'IA choisie en a besoin. Enregistrement automatique.

import clsx from "clsx";
import {
  ArrowLeft,
  Captions,
  Check,
  ChevronRight,
  ExternalLink,
  Film,
  FolderOpen,
  KeyRound,
  Loader2,
  Mic,
  PenLine,
  Play,
  Plus,
  ShieldCheck,
  Square,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { useNavigate } from "react-router";
import { Badge, Button, confirmAction, Field, IconButton, Input, Select, Slider, Textarea, Toggle, toast } from "../components/ui";
import { useVsCatalog, VS_DEFAULT_LABEL, VsFields, VsMore, VsStatusLine, VsTools } from "../components/VoiceStudio";
import { api, errorText, getAutostart, isTauri, pickFiles, pickFolder, setAutostart } from "../lib/api";
import { costOption, DEFAULT_TEXT_MODELS, DEFAULT_VISUAL_MODELS, FORMAT_SHORT, LANGUAGES, number, TEXT_PROVIDERS, VISUAL_PROVIDERS } from "../lib/format";
import type { AppInfo, AppSettings, ElevenAccount, ModelInfo, PromptTemplate, SecretInfo, VoiceInfo } from "../lib/types";

// ───────────────────────────── Catalogue ─────────────────────────────

const KEY_INFO: Record<string, { label: string; url: string }> = {
  anthropic: { label: "Anthropic (Claude)", url: "https://console.anthropic.com/settings/keys" },
  openai: { label: "OpenAI", url: "https://platform.openai.com/api-keys" },
  gemini: { label: "Google Gemini", url: "https://aistudio.google.com/apikey" },
  fal: { label: "fal.ai", url: "https://fal.ai/dashboard/keys" },
  pexels: { label: "Pexels", url: "https://www.pexels.com/api/" },
};

/** Modèles proposés tant que la liste du fournisseur n'est pas disponible (clé absente...). */
const FALLBACK: Record<string, ModelInfo[]> = {
  "anthropic:text": [
    { id: "claude-sonnet-5-5", name: "Claude Sonnet 5.5" },
    { id: "claude-opus-5-5", name: "Claude Opus 5.5" },
    { id: "claude-haiku-5-5", name: "Claude Haiku 5.5" },
  ],
  "openai:text": [
    { id: "gpt-5", name: "GPT-5" },
    { id: "gpt-5-mini", name: "GPT-5 mini" },
  ],
  "gemini:text": [
    { id: "gemini-flash-latest", name: "Gemini Flash" },
    { id: "gemini-pro-latest", name: "Gemini Pro" },
  ],
  "elevenlabs:voice": [
    { id: "eleven_multilingual_v2", name: "Eleven Multilingual v2" },
    { id: "eleven_v3", name: "Eleven v3" },
    { id: "eleven_flash_v2_5", name: "Eleven Flash v2.5" },
    { id: "eleven_turbo_v2_5", name: "Eleven Turbo v2.5" },
  ],
  "openai:voice": [
    { id: "gpt-4o-mini-tts", name: "GPT-4o mini TTS (expressif)" },
    { id: "tts-1-hd", name: "TTS-1 HD" },
    { id: "tts-1", name: "TTS-1 (rapide)" },
  ],
  "gemini_image:image": [
    { id: "gemini-2.5-flash-image", name: "Nano Banana (Gemini 2.5 Flash Image)" },
    { id: "imagen-4.0-generate-001", name: "Imagen 4" },
  ],
  "openai_image:image": [{ id: "gpt-image-1", name: "GPT Image 1" }],
  "veo:video": [
    { id: "veo-3.0-fast-generate-001", name: "Veo 3 Fast" },
    { id: "veo-3.0-generate-001", name: "Veo 3" },
  ],
};

const OPENAI_VOICES = ["alloy", "ash", "coral", "echo", "fable", "nova", "onyx", "sage", "shimmer", "ballad", "verse", "marin", "cedar"];
const OPENAI_BASIC_VOICES = OPENAI_VOICES.slice(0, 9);

// Scribe est inclus dans les forfaits ElevenLabs, mais sa consommation ne peut pas être vérifiée à l'avance.
const SUBTITLE_SOURCES = [
  { id: "alignment", label: "Synchronisés sur la voix (gratuit)", model: null, paid: false },
  { id: "whisper", label: "OpenAI Whisper", model: "whisper-1", paid: true },
  { id: "scribe", label: "ElevenLabs Scribe", model: "scribe_v1", paid: true },
  { id: "voicestudio", label: "VoiceStudio (gratuit, sur ton ordinateur)", model: "Transcription locale", paid: false },
  { id: "none", label: "Pas de sous-titres", model: null, paid: false },
];

const modelCache = new Map<string, Promise<ModelInfo[]>>();

function useModelList(provider: string, kind: string, enabled = true) {
  const [list, setList] = useState<ModelInfo[] | null>(null);
  useEffect(() => {
    if (!enabled || !provider) return;
    const key = `${provider}:${kind}`;
    let p = modelCache.get(key);
    if (!p) {
      p = api.listModels(provider, kind);
      modelCache.set(key, p);
      p.catch(() => modelCache.delete(key));
    }
    let alive = true;
    setList(null);
    p.then((m) => alive && setList(m)).catch(() => alive && setList([]));
    return () => {
      alive = false;
    };
  }, [provider, kind, enabled]);
  return list;
}

// ───────────────────────────── Champs ─────────────────────────────

/** Liste des modèles du fournisseur (ou suggestions), plus « Autre modèle… » pour saisir un identifiant. */
function ModelSelect({ provider, kind, value, onChange }: { provider: string; kind: string; value: string; onChange: (v: string) => void }) {
  const live = useModelList(provider, kind);
  const [custom, setCustom] = useState(false);
  const base = live && live.length ? live : (FALLBACK[`${provider}:${kind}`] ?? []);
  const options = base.some((m) => m.id === value) || !value ? base : [{ id: value, name: value }, ...base];
  if (custom || (!options.length && live !== null)) {
    return (
      <div className="flex gap-2">
        <Input value={value} onChange={(e) => onChange(e.target.value)} placeholder="identifiant du modèle" className="font-mono text-[13px]" spellCheck={false} />
        {options.length > 0 && (
          <Button variant="ghost" onClick={() => setCustom(false)}>
            Liste
          </Button>
        )}
      </div>
    );
  }
  return (
    <Select
      value={value}
      onChange={(e) => (e.target.value === "__custom" ? setCustom(true) : onChange(e.target.value))}
      options={[
        ...(live === null && !options.length ? [{ value: "", label: "Chargement…" }] : []),
        ...options.map((m) => ({ value: m.id, label: m.name && m.name !== m.id ? `${m.name}` : m.id })),
        { value: "__custom", label: "Autre modèle…" },
      ]}
    />
  );
}

function KeyLine({ name, info, onChanged }: { name: string; info: SecretInfo | undefined; onChanged: () => void }) {
  const meta = KEY_INFO[name];
  const [editing, setEditing] = useState(false);
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);
  const set = !!info?.set;

  const save = async () => {
    setBusy(true);
    try {
      await api.setSecret(name, value.trim());
      setValue("");
      setEditing(false);
      modelCache.clear();
      onChanged();
      const r = await api.testProvider(name).catch((e) => `⚠ ${errorText(e)}`);
      toast(r.startsWith("⚠") ? `Clé ${meta.label} enregistrée, mais le test a échoué : ${r.slice(2)}` : `Clé ${meta.label} enregistrée ✔`, r.startsWith("⚠") ? "warning" : "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  if (set && !editing) {
    return (
      <div className="flex flex-wrap items-center gap-2 text-[14px] text-ink-2">
        <KeyRound className="size-4 text-emerald-300" />
        Clé {meta.label}
        <Badge tone="success">
          <Check className="size-3" /> {info?.masked}
        </Badge>
        <Button size="sm" variant="ghost" onClick={() => setEditing(true)}>
          Changer
        </Button>
      </div>
    );
  }
  return (
    <div className={clsx("rounded-2xl p-3", set ? "tile" : "border border-amber-400/25 bg-amber-400/[0.07]")}>
      <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
        <span className="flex items-center gap-2 text-[14px] font-medium text-ink">
          <KeyRound className={clsx("size-4", set ? "text-ink-3" : "text-amber-300")} />
          {set ? `Nouvelle clé ${meta.label}` : `Clé ${meta.label} nécessaire`}
        </span>
        <button type="button" onClick={() => api.openUrl(meta.url)} className="inline-flex items-center gap-1 text-[13px] text-accent hover:underline">
          Obtenir une clé <ExternalLink className="size-3.5" />
        </button>
      </div>
      <div className="flex gap-2">
        <Input
          type="password"
          value={value}
          onChange={(e) => setValue(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && value.trim() && void save()}
          placeholder="Colle ta clé API ici"
          autoComplete="off"
          spellCheck={false}
        />
        <Button variant="primary" disabled={!value.trim()} loading={busy} onClick={save}>
          Enregistrer
        </Button>
        {set && (
          <Button variant="ghost" onClick={() => setEditing(false)}>
            Annuler
          </Button>
        )}
      </div>
      <p className="mt-1.5 text-xs text-ink-3">Stockée chiffrée sur ton ordinateur, jamais envoyée ailleurs qu'au service concerné.</p>
    </div>
  );
}

const ELEVEN_STATUS: Record<ElevenAccount["status"], { label: string; tone: "success" | "warning" | "danger" | "neutral" }> = {
  ok: { label: "actif", tone: "success" },
  unknown: { label: "non vérifié", tone: "neutral" },
  exhausted: { label: "crédits épuisés", tone: "warning" },
  blocked: { label: "bloqué", tone: "danger" },
  invalid: { label: "clé invalide", tone: "danger" },
  error: { label: "erreur", tone: "danger" },
};

/** Clés ElevenLabs : plusieurs comptes, bascule automatique quand l'un n'a plus de crédits. */
function ElevenKeys({ accounts, onChanged }: { accounts: ElevenAccount[]; onChanged: () => void }) {
  const [open, setOpen] = useState(false);
  const [adding, setAdding] = useState(accounts.length === 0);
  const [label, setLabel] = useState("");
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (accounts.length === 0) setAdding(true);
  }, [accounts.length]);

  const add = async () => {
    setBusy(true);
    try {
      await api.addEleven(label.trim() || `Compte ${accounts.length + 1}`, "", key.trim());
      setLabel("");
      setKey("");
      setAdding(false);
      modelCache.clear();
      onChanged();
      toast("Clé ElevenLabs ajoutée ✔", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  // Clés déjà présentes : une ligne résumée, la liste s'ouvre avec « Gérer ».
  if (accounts.length > 0 && !open) {
    const usable = accounts.filter((a) => a.status === "ok" || a.status === "unknown").length;
    const credits = accounts.reduce((n, a) => n + Math.max(0, a.characterLimit - a.characterCount), 0);
    return (
      <div className="flex flex-wrap items-center gap-2 text-[14px] text-ink-2">
        <KeyRound className={clsx("size-4", usable ? "text-emerald-300" : "text-amber-300")} />
        Clés ElevenLabs
        <Badge tone={usable ? "success" : "warning"}>
          {usable ? <Check className="size-3" /> : null}
          {accounts.length} compte{accounts.length > 1 ? "s" : ""} · {number(credits)} crédits
        </Badge>
        <Button size="sm" variant="ghost" onClick={() => setOpen(true)}>
          Gérer
        </Button>
      </div>
    );
  }

  return (
    <div className={clsx("rounded-2xl p-3", accounts.length ? "tile" : "border border-amber-400/25 bg-amber-400/[0.07]")}>
      <div className="mb-1 flex flex-wrap items-center justify-between gap-2">
        <span className="flex items-center gap-2 text-[14px] font-medium text-ink">
          <KeyRound className={clsx("size-4", accounts.length ? "text-emerald-300" : "text-amber-300")} />
          {accounts.length ? `Clés ElevenLabs (${accounts.length})` : "Clé ElevenLabs nécessaire"}
        </span>
        <span className="flex items-center gap-3">
          <button type="button" onClick={() => api.openUrl("https://elevenlabs.io/app/settings/api-keys")} className="inline-flex items-center gap-1 text-[13px] text-accent hover:underline">
            Obtenir une clé <ExternalLink className="size-3.5" />
          </button>
          {accounts.length > 0 && (
            <Button size="sm" variant="ghost" onClick={() => setOpen(false)}>
              Replier
            </Button>
          )}
        </span>
      </div>
      <p className="mb-2 text-xs text-ink-3">Ajoute plusieurs comptes : quand l'un n'a plus de crédits, le suivant prend le relais automatiquement.</p>
      {accounts.length > 0 && (
        <ul className="mb-2 grid gap-1">
          {accounts.map((a) => {
            const st = ELEVEN_STATUS[a.status] ?? ELEVEN_STATUS.unknown;
            const left = Math.max(0, a.characterLimit - a.characterCount);
            return (
              <li key={a.id} className="flex items-center gap-3 rounded-xl px-2 py-1.5 hover:bg-white/5">
                <span className="min-w-0 flex-1 truncate text-[14px] text-ink">{a.label}</span>
                {a.characterLimit > 0 && <span className="text-[13px] text-ink-3">{number(left)} crédits</span>}
                <Badge tone={st.tone}>{st.label}</Badge>
                <IconButton
                  label={`Supprimer ${a.label}`}
                  onClick={async () => {
                    if (!(await confirmAction(`Supprimer la clé « ${a.label} » ?`))) return;
                    try {
                      await api.deleteEleven(a.id);
                      onChanged();
                    } catch (e) {
                      toast(errorText(e), "danger");
                    }
                  }}
                >
                  <Trash2 className="size-4" />
                </IconButton>
              </li>
            );
          })}
        </ul>
      )}
      {adding ? (
        <div className="grid gap-2 sm:grid-cols-[160px_1fr_auto]">
          <Input value={label} onChange={(e) => setLabel(e.target.value)} placeholder={`Compte ${accounts.length + 1}`} />
          <Input type="password" value={key} onChange={(e) => setKey(e.target.value)} placeholder="Clé API ElevenLabs" autoComplete="off" spellCheck={false} />
          <div className="flex gap-2">
            <Button variant="primary" disabled={!key.trim()} loading={busy} onClick={add}>
              Ajouter
            </Button>
            {accounts.length > 0 && (
              <Button variant="ghost" onClick={() => setAdding(false)}>
                Annuler
              </Button>
            )}
          </div>
        </div>
      ) : (
        <Button size="sm" variant="ghost" icon={<Plus className="size-4" />} onClick={() => setAdding(true)}>
          Ajouter un compte de secours
        </Button>
      )}
    </div>
  );
}

/** Choix de la voix ElevenLabs avec écoute de l'extrait. */
function ElevenVoiceSelect({ value, name, onChange }: { value: string; name: string; onChange: (id: string, name: string) => void }) {
  const [voices, setVoices] = useState<VoiceInfo[] | null>(null);
  const [playing, setPlaying] = useState(false);
  const audio = useRef<HTMLAudioElement | null>(null);
  useEffect(() => {
    api.listVoices().then(setVoices).catch(() => setVoices([]));
    return () => audio.current?.pause();
  }, []);
  const list = voices ?? [];
  const current = list.find((v) => v.voiceId === value);
  // Voix enregistrée mais absente de la liste (clé manquante, hors ligne…) : on garde son nom.
  const options = current || !value ? list : [{ voiceId: value, name: name || value, category: "", description: "", previewUrl: null, labels: {} }, ...list];
  return (
    <div className="flex gap-2">
      <Select
        value={value}
        onChange={(e) => {
          const v = options.find((x) => x.voiceId === e.target.value);
          onChange(e.target.value, v?.name ?? "");
        }}
        options={voices === null ? [{ value, label: "Chargement…" }] : options.map((v) => ({ value: v.voiceId, label: v.name }))}
      />
      <IconButton
        label={playing ? "Arrêter" : "Écouter la voix"}
        className="size-10 shrink-0 border border-line"
        disabled={!current?.previewUrl}
        onClick={() => {
          if (playing) {
            audio.current?.pause();
            setPlaying(false);
            return;
          }
          if (!current?.previewUrl) return;
          audio.current?.pause();
          const a = new Audio(current.previewUrl);
          a.onended = () => setPlaying(false);
          audio.current = a;
          void a.play().then(() => setPlaying(true)).catch(() => setPlaying(false));
        }}
      >
        {playing ? <Square className="size-3.5" /> : <Play className="size-4" />}
      </IconButton>
    </div>
  );
}

// ───────────────────────────── Lignes ─────────────────────────────

function Row({ icon, title, hint, children }: { icon: ReactNode; title: string; hint: string; children: ReactNode }) {
  return (
    <div className="grid gap-4 px-6 py-6 lg:grid-cols-[230px_minmax(0,1fr)]">
      <div className="flex items-start gap-3">
        <div className="flex size-10 shrink-0 items-center justify-center rounded-full bg-accent/14 text-accent shadow-[inset_0_1px_0_rgb(255_255_255/0.12)] [&_svg]:size-5">{icon}</div>
        <div>
          <h3 className="font-display text-[17px] font-semibold text-ink">{title}</h3>
          <p className="mt-0.5 text-[13px] leading-snug text-ink-3">{hint}</p>
        </div>
      </div>
      <div className="grid min-w-0 gap-3">{children}</div>
    </div>
  );
}

/** Mode gratuit : MyIAStudio n'utilise que des services gratuits ou inclus dans un forfait. */
function FreeMode({ on, onChange }: { on: boolean; onChange: (on: boolean) => void }) {
  const [why, setWhy] = useState(false);
  return (
    <div className="glass mb-5 grid gap-4 rounded-[28px] px-6 py-5 lg:grid-cols-[230px_minmax(0,1fr)]">
      <div className="flex items-start gap-3">
        <div
          className={clsx(
            "flex size-10 shrink-0 items-center justify-center rounded-full shadow-[inset_0_1px_0_rgb(255_255_255/0.12)] [&_svg]:size-5",
            on ? "bg-emerald-400/14 text-emerald-300" : "bg-amber-400/14 text-amber-300",
          )}
        >
          <ShieldCheck />
        </div>
        <div>
          <h3 className="font-display text-[17px] font-semibold text-ink">Mode gratuit</h3>
          <p className="mt-0.5 text-[13px] leading-snug text-ink-3">Rien n'est payé à l'usage.</p>
        </div>
      </div>
      <div className="grid min-w-0 gap-3">
        <Toggle
          checked={on}
          onChange={onChange}
          label="Seulement ce qui est gratuit ou inclus dans mes forfaits"
          hint={on ? "Claude, GPT, OpenAI, Veo, fal.ai et les images IA ne sont jamais appelés." : undefined}
        />
        {on ? (
          <ul className="grid list-disc gap-1 pl-5 text-[13px] text-ink-2 sm:pl-[68px]">
            <li>Script : Gemini, gratuit avec une clé Google AI Studio sans facturation.</li>
            <li>Voix : VoiceStudio (gratuit) ou ElevenLabs, sans jamais dépasser les crédits de ton forfait.</li>
            <li>Vidéo : Pexels ou tes propres vidéos et images.</li>
            <li>Sous-titres : synchronisés sur la voix.</li>
          </ul>
        ) : (
          <p className="text-[13px] text-amber-200 sm:pl-[52px]">Mode gratuit coupé : les options marquées « payant » sont facturées à l'usage par leur fournisseur.</p>
        )}
        <div className="sm:pl-[52px]">
          <button type="button" onClick={() => setWhy(!why)} className="inline-flex items-center gap-1 text-[13px] text-ink-3 transition hover:text-ink">
            <ChevronRight className={clsx("size-3.5 transition-transform", why && "rotate-90")} />
            Et mon abonnement Claude Pro ?
          </button>
          {why && (
            <div className="mt-2 grid gap-2 text-[13px] leading-relaxed text-ink-2">
              <p>
                Il marche sur claude.ai, l'appli Claude et Claude Code, mais Anthropic ne permet pas à une autre application de s'en servir. Une clé API Claude est
                facturée à part, en crédits d'API, même avec Pro : c'est pour ça que Claude est coupé ici.
              </p>
              <p>Pour profiter quand même de Claude : écris ton script sur claude.ai, puis colle-le dans le chat du Studio. Il est gardé mot pour mot.</p>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function Collapsible({ title, children }: { title: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="glass mt-5 rounded-[28px]">
      <button type="button" onClick={() => setOpen(!open)} className="flex w-full items-center gap-2 px-6 py-4 text-left">
        <ChevronRight className={clsx("size-5 text-ink-3 transition-transform", open && "rotate-90")} />
        <span className="font-display text-[16px] font-semibold">{title}</span>
        <span className="text-[13px] text-ink-3">format par défaut, sous-titres, musique, dossier, instructions de l'IA…</span>
      </button>
      {open && <div className="divide-y divide-line border-t border-line">{children}</div>}
    </div>
  );
}

function MoreBlock({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="grid gap-4 px-6 py-5 lg:grid-cols-[230px_minmax(0,1fr)]">
      <h4 className="font-medium text-ink">{title}</h4>
      <div className="grid min-w-0 gap-3">{children}</div>
    </div>
  );
}

function ChatPrompt() {
  const [prompt, setPrompt] = useState<PromptTemplate | null>(null);
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);
  const load = () =>
    api
      .listPrompts()
      .then((l) => {
        const p = l.find((x) => x.kind === "chat") ?? null;
        setPrompt(p);
        setValue(p?.content ?? "");
      })
      .catch(() => {});
  useEffect(() => {
    void load();
  }, []);
  if (!prompt) return null;
  return (
    <>
      <p className="text-[13px] text-ink-3">
        Consignes données à l'IA du Studio. Variables disponibles : {prompt.variables.map((v) => `{{${v}}}`).join(", ")}.
      </p>
      <Textarea value={value} onChange={(e) => setValue(e.target.value)} className="min-h-72 font-mono text-[12.5px]" spellCheck={false} />
      <div className="flex gap-2">
        <Button
          variant="primary"
          size="sm"
          loading={busy}
          disabled={value === prompt.content}
          onClick={async () => {
            setBusy(true);
            try {
              await api.savePrompt("chat", value);
              await load();
              toast("Instructions enregistrées ✔", "success");
            } catch (e) {
              toast(errorText(e), "danger");
            } finally {
              setBusy(false);
            }
          }}
        >
          Enregistrer
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={prompt.isDefault}
          onClick={async () => {
            if (!(await confirmAction("Revenir aux instructions d'origine ?"))) return;
            await api.resetPrompt("chat").catch((e) => toast(errorText(e), "danger"));
            await load();
          }}
        >
          Rétablir l'original
        </Button>
      </div>
    </>
  );
}

// ───────────────────────────── Page ─────────────────────────────

export default function Settings() {
  const navigate = useNavigate();
  const [s, setS] = useState<AppSettings | null>(null);
  const [secrets, setSecrets] = useState<SecretInfo[]>([]);
  const [eleven, setEleven] = useState<ElevenAccount[]>([]);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [autostart, setAuto] = useState(false);
  const [saving, setSaving] = useState<"idle" | "saving" | "saved">("idle");
  const [ffBusy, setFfBusy] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const latest = useRef<AppSettings | null>(null);
  const vsCat = useVsCatalog(s?.voice.provider === "voicestudio");

  const loadKeys = useCallback(() => {
    api.listSecrets().then(setSecrets).catch(() => {});
    api.listEleven().then(setEleven).catch(() => {});
  }, []);

  useEffect(() => {
    api.getSettings().then(setS).catch((e) => toast(errorText(e), "danger"));
    api.appInfo().then(setInfo).catch(() => {});
    getAutostart().then(setAuto).catch(() => {});
    loadKeys();
  }, [loadKeys]);

  // Enregistre en attente si on quitte la page avant la fin du délai.
  useEffect(
    () => () => {
      if (timer.current && latest.current) {
        clearTimeout(timer.current);
        void api.saveSettings(latest.current);
      }
    },
    [],
  );

  const update = (next: AppSettings) => {
    setS(next);
    latest.current = next;
    setSaving("saving");
    clearTimeout(timer.current);
    timer.current = setTimeout(async () => {
      timer.current = undefined;
      try {
        await api.saveSettings(next);
        setSaving("saved");
      } catch (e) {
        setSaving("idle");
        toast(errorText(e), "danger");
      }
    }, 450);
  };

  if (!s) {
    return (
      <div className="flex justify-center py-24">
        <Loader2 className="size-6 animate-spin text-ink-3" />
      </div>
    );
  }

  const secret = (name: string) => secrets.find((x) => x.name === name);
  const keyFor = (name: string | null | undefined) => (name ? <KeyLine key={name} name={name} info={secret(name)} onChanged={loadKeys} /> : null);
  const v = s.voice;
  const vis = s.visuals;
  const visualNeeds = VISUAL_PROVIDERS.find((p) => p.id === vis.provider)?.needs;
  const subSource = s.subtitles.enabled ? s.subtitles.source : "none";
  const subModel = SUBTITLE_SOURCES.find((x) => x.id === subSource)?.model;
  const visualKind = vis.provider === "veo" ? "video" : "image";
  const visualHasModel = !["pexels", "local"].includes(vis.provider);
  const free = s.freeOnly;

  // Enregistré tout de suite : en mode gratuit, Rust remplace les choix payants et renvoie les réglages.
  const setFree = async (on: boolean) => {
    if (
      !on &&
      !(await confirmAction(
        "Couper le mode gratuit ? Claude, GPT, Veo, fal.ai et les images IA pourront être choisis, et seront facturés à l'usage par leur fournisseur.",
      ))
    )
      return;
    clearTimeout(timer.current);
    timer.current = undefined;
    const before = latest.current ?? s;
    try {
      const saved = await api.saveSettings({ ...before, freeOnly: on });
      setS(saved);
      latest.current = saved;
      setSaving("saved");
      const changed = (["script", "visuals", "voice", "subtitles"] as const).some((k) => JSON.stringify(before[k]) !== JSON.stringify(saved[k]));
      if (on) toast(changed ? "Mode gratuit activé : les choix payants sont remplacés par des options gratuites." : "Mode gratuit activé.", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  return (
    <>
      <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
          <button type="button" onClick={() => navigate("/")} className="mb-2 inline-flex items-center gap-1.5 text-[14px] text-ink-3 transition hover:text-ink">
            <ArrowLeft className="size-4" /> Retour au Studio
          </button>
          <h1 className="font-display text-[30px] leading-tight font-semibold tracking-[-0.02em]">Paramètres</h1>
          <p className="mt-1 text-ink-2">Choisis l'IA et le modèle de chaque étape. Une clé API n'est demandée que si l'IA choisie en a besoin.</p>
        </div>
        <span className={clsx("flex items-center gap-1.5 text-[13px]", saving === "saved" ? "text-emerald-300" : "text-ink-3")}>
          {saving === "saving" ? <Loader2 className="size-3.5 animate-spin" /> : saving === "saved" ? <Check className="size-3.5" /> : null}
          {saving === "saving" ? "Enregistrement…" : saving === "saved" ? "Enregistré" : "Enregistrement automatique"}
        </span>
      </div>

      <FreeMode on={free} onChange={(on) => void setFree(on)} />

      <div className="glass divide-y divide-line rounded-[28px]">
        {/* Voix */}
        <Row icon={<Mic />} title="Voix" hint="Lit le script de la vidéo (voix off).">
          <div className="grid gap-3 md:grid-cols-3">
            <Field label="IA">
              <Select
                value={v.provider}
                onChange={(e) =>
                  update({
                    ...s,
                    voice:
                      e.target.value === "openai"
                        ? { ...v, provider: "openai", modelId: "gpt-4o-mini-tts", voiceId: "coral", voiceName: "coral", speed: 1.05 }
                        : e.target.value === "voicestudio"
                          ? { ...v, provider: "voicestudio", modelId: "", voiceId: "default", voiceName: VS_DEFAULT_LABEL, speed: 1 }
                          : { ...v, provider: "elevenlabs", modelId: "eleven_multilingual_v2", voiceId: "JBFqnCBsd6RMkjVDRZzb", voiceName: "George", speed: 1.05 },
                  })
                }
                options={[
                  { value: "elevenlabs", label: free ? "ElevenLabs · forfait" : "ElevenLabs" },
                  costOption("openai", "OpenAI", true, free),
                  { value: "voicestudio", label: "VoiceStudio (gratuit)" },
                ]}
              />
            </Field>
            {v.provider === "voicestudio" ? (
              <VsFields voice={v} catalog={vsCat.catalog} onChange={(voice) => update({ ...s, voice })} />
            ) : (
              <>
                <Field label="Modèle">
                  <ModelSelect
                    key={v.provider}
                    provider={v.provider}
                    kind="voice"
                    value={v.modelId}
                    onChange={(modelId) => {
                      // Les modèles tts-1 n'ont que les 9 voix d'origine.
                      const keep = v.provider !== "openai" || !modelId.startsWith("tts-1") || OPENAI_BASIC_VOICES.includes(v.voiceId);
                      update({ ...s, voice: { ...v, modelId, ...(keep ? {} : { voiceId: "alloy", voiceName: "alloy" }) } });
                    }}
                  />
                </Field>
                <Field label="Voix">
                  {v.provider === "openai" ? (
                    <Select
                      value={v.voiceId}
                      onChange={(e) => update({ ...s, voice: { ...v, voiceId: e.target.value, voiceName: e.target.value } })}
                      options={(v.modelId.startsWith("tts-1") ? OPENAI_BASIC_VOICES : OPENAI_VOICES).map((x) => ({ value: x, label: x.charAt(0).toUpperCase() + x.slice(1) }))}
                    />
                  ) : (
                    <ElevenVoiceSelect value={v.voiceId} name={v.voiceName} onChange={(voiceId, voiceName) => update({ ...s, voice: { ...v, voiceId, voiceName } })} />
                  )}
                </Field>
              </>
            )}
          </div>
          {v.provider === "voicestudio" ? (
            <>
              <VsStatusLine catalog={vsCat.catalog} loading={vsCat.loading} onReload={vsCat.reload} />
              <VsTools catalog={vsCat.catalog} voice={v} onVoice={(voice) => update({ ...s, voice })} onCreated={vsCat.remember} onReload={vsCat.reload} />
              <VsMore
                voice={v}
                vs={s.voicestudio}
                keyInfo={secret("voicestudio")}
                onVoice={(voice) => update({ ...s, voice })}
                onVs={(voicestudio) => {
                  const next = { ...s, voicestudio };
                  update(next);
                  // Nouvelle adresse ou démarrage automatique : enregistrés tout de suite pour revérifier VoiceStudio.
                  if (voicestudio.url !== s.voicestudio.url || voicestudio.autoStart !== s.voicestudio.autoStart) void api.saveSettings(next).then(vsCat.reload, () => {});
                }}
                onKeyChanged={() => {
                  loadKeys();
                  vsCat.reload();
                }}
                fallback={
                  <div className="grid gap-3 sm:pl-[52px]">
                    <Field label="Voix de secours">
                      <ElevenVoiceSelect
                        value={s.voicestudio.fallbackVoiceId}
                        name={s.voicestudio.fallbackVoiceName}
                        onChange={(fallbackVoiceId, fallbackVoiceName) => update({ ...s, voicestudio: { ...s.voicestudio, fallbackVoiceId, fallbackVoiceName } })}
                      />
                    </Field>
                    <ElevenKeys accounts={eleven} onChanged={loadKeys} />
                  </div>
                }
              />
            </>
          ) : v.provider === "openai" ? (
            keyFor("openai")
          ) : (
            <ElevenKeys accounts={eleven} onChanged={loadKeys} />
          )}
        </Row>

        {/* Vidéo */}
        <Row icon={<Film />} title="Vidéo" hint="Crée les images ou les séquences de chaque scène.">
          <div className="grid gap-3 md:grid-cols-2">
            <Field label="IA">
              <Select
                value={vis.provider}
                onChange={(e) => update({ ...s, visuals: { ...vis, provider: e.target.value, model: DEFAULT_VISUAL_MODELS[e.target.value] ?? "" } })}
                options={VISUAL_PROVIDERS.map((p) => costOption(p.id, p.label, p.paid, free))}
              />
            </Field>
            {visualHasModel ? (
              <Field label="Modèle">
                <ModelSelect key={vis.provider} provider={vis.provider} kind={visualKind} value={vis.model} onChange={(model) => update({ ...s, visuals: { ...vis, model } })} />
              </Field>
            ) : vis.provider === "local" ? (
              <Field label="Dossier de tes vidéos et images">
                <div className="flex gap-2">
                  <Input value={vis.localFolder} readOnly placeholder="Aucun dossier choisi" />
                  <Button
                    onClick={async () => {
                      const f = await pickFolder();
                      if (f) update({ ...s, visuals: { ...vis, localFolder: f } });
                    }}
                  >
                    Choisir
                  </Button>
                </div>
              </Field>
            ) : (
              <Field label="Modèle">
                <Select value="" disabled options={[{ value: "", label: "Recherche automatique par mots-clés" }]} />
              </Field>
            )}
          </div>
          {keyFor(visualNeeds)}
          <p className="text-[13px] text-ink-3">Claude n'apparaît pas ici : il écrit le script, mais ne fabrique ni images ni vidéos.</p>
        </Row>

        {/* Sous-titres */}
        <Row icon={<Captions />} title="Sous-titres" hint="Texte affiché mot à mot pendant la voix off.">
          <div className="grid gap-3 md:grid-cols-2">
            <Field label="IA">
              <Select
                value={subSource}
                onChange={(e) =>
                  update({
                    ...s,
                    subtitles: e.target.value === "none" ? { ...s.subtitles, enabled: false } : { ...s.subtitles, enabled: true, source: e.target.value },
                  })
                }
                options={SUBTITLE_SOURCES.map((x) => costOption(x.id, x.label, x.paid, free))}
              />
            </Field>
            <Field label="Modèle">
              <Select value={subModel ?? ""} disabled options={[{ value: subModel ?? "", label: subModel ?? (subSource === "none" ? "—" : "Aucun : minutage de la voix") }]} />
            </Field>
          </div>
          {subSource === "whisper" && keyFor("openai")}
          {subSource === "scribe" && v.provider !== "elevenlabs" && <ElevenKeys accounts={eleven} onChanged={loadKeys} />}
          {subSource === "voicestudio" && (
            <p className="text-[13px] text-ink-3">VoiceStudio doit être lancé au moment de générer, avec un modèle de transcription installé (bibliothèque de VoiceStudio).</p>
          )}
          {subSource === "alignment" && v.provider === "openai" && (
            <p className="text-[13px] text-ink-3">Avec une voix OpenAI, le minutage des mots est retrouvé par Whisper (même clé OpenAI).</p>
          )}
        </Row>

        {/* Script */}
        <Row icon={<PenLine />} title="Script et idée de vidéo" hint="L'IA du chat : idée, script, titre, description et hashtags.">
          <div className="grid gap-3 md:grid-cols-2">
            <Field label="IA">
              <Select
                value={s.script.provider}
                onChange={(e) => {
                  const ref = { provider: e.target.value, model: DEFAULT_TEXT_MODELS[e.target.value] ?? "" };
                  update({ ...s, script: ref, metadata: ref });
                }}
                options={TEXT_PROVIDERS.map((p) => costOption(p.id, p.label, p.paid, free))}
              />
            </Field>
            <Field label="Modèle">
              <ModelSelect
                key={s.script.provider}
                provider={s.script.provider}
                kind="text"
                value={s.script.model}
                onChange={(model) => update({ ...s, script: { ...s.script, model }, metadata: { ...s.script, model } })}
              />
            </Field>
          </div>
          {keyFor(s.script.provider)}
          {s.script.provider === "gemini" && (
            <p className="text-[13px] text-ink-3">
              Gemini est gratuit avec une clé créée sur Google AI Studio, dans un projet sans facturation : au-delà du quota gratuit, Google refuse la demande au lieu de
              la facturer.
            </p>
          )}
        </Row>
      </div>

      <Collapsible title="Plus de réglages">
        <MoreBlock title="Vidéo par défaut">
          <p className="text-[13px] text-ink-3">Utilisé pour les nouvelles vidéos ; l'IA s'adapte si tu demandes autre chose dans le chat.</p>
          <div className="grid gap-3 sm:grid-cols-3">
            <Field label="Format">
              <Select
                value={s.format}
                onChange={(e) => update({ ...s, format: e.target.value })}
                options={Object.entries(FORMAT_SHORT).map(([value, label]) => ({ value, label }))}
              />
            </Field>
            <Field label="Durée (secondes)">
              <Input type="number" min={10} max={600} value={s.durationSec} onChange={(e) => update({ ...s, durationSec: Math.max(10, Math.min(600, Number(e.target.value) || 45)) })} />
            </Field>
            <Field label="Langue de la voix">
              <Select value={s.language} onChange={(e) => update({ ...s, language: e.target.value })} options={LANGUAGES.map((l) => ({ value: l, label: l.charAt(0).toUpperCase() + l.slice(1) }))} />
            </Field>
          </div>
        </MoreBlock>

        <MoreBlock title="Style des sous-titres">
          <div className="grid gap-3 sm:grid-cols-3">
            <Field label="Position">
              <Select
                value={s.subtitles.position}
                onChange={(e) => update({ ...s, subtitles: { ...s.subtitles, position: e.target.value } })}
                options={[
                  { value: "bottom", label: "En bas" },
                  { value: "middle", label: "Au milieu" },
                  { value: "top", label: "En haut" },
                ]}
              />
            </Field>
            <div className="grid content-end gap-2 sm:col-span-2 sm:grid-cols-2">
              <Toggle checked={s.subtitles.karaoke} onChange={(karaoke) => update({ ...s, subtitles: { ...s.subtitles, karaoke } })} label="Mot prononcé surligné" />
              <Toggle checked={s.subtitles.uppercase} onChange={(uppercase) => update({ ...s, subtitles: { ...s.subtitles, uppercase } })} label="En majuscules" />
            </div>
          </div>
        </MoreBlock>

        <MoreBlock title="Musique de fond">
          <div className="flex flex-wrap gap-2">
            <Input value={s.musicPath} readOnly placeholder="Pas de musique" className="min-w-0 flex-1" />
            <Button
              onClick={async () => {
                const f = await pickFiles({ filters: [{ name: "Audio", extensions: ["mp3", "wav", "m4a", "aac", "ogg", "flac"] }] });
                if (f[0]) update({ ...s, musicPath: f[0] });
              }}
            >
              Fichier
            </Button>
            <Button
              onClick={async () => {
                const f = await pickFolder();
                if (f) update({ ...s, musicPath: f });
              }}
            >
              Dossier (au hasard)
            </Button>
            {s.musicPath && (
              <Button variant="ghost" onClick={() => update({ ...s, musicPath: "" })}>
                Retirer
              </Button>
            )}
          </div>
          {s.musicPath && (
            <Field label="Volume de la musique">
              <Slider value={s.musicVolume} min={0} max={0.5} step={0.01} onChange={(musicVolume) => update({ ...s, musicVolume })} format={(x) => `${Math.round(x * 100)} %`} />
            </Field>
          )}
        </MoreBlock>

        <MoreBlock title="Hashtags ajoutés à chaque vidéo">
          <Input value={s.publishing.defaultHashtags} onChange={(e) => update({ ...s, publishing: { ...s.publishing, defaultHashtags: e.target.value } })} placeholder="#shorts #tamarque" />
        </MoreBlock>

        {vis.provider === "fal" && (
          <MoreBlock title="Gabarit fal.ai">
            <Textarea value={vis.falInputTemplate} onChange={(e) => update({ ...s, visuals: { ...vis, falInputTemplate: e.target.value } })} className="min-h-20 font-mono text-[12.5px]" spellCheck={false} />
            <p className="text-xs text-ink-3">Corps JSON envoyé au modèle, avec {"{{prompt}}"}, {"{{aspect_ratio}}"}, {"{{duration}}"} et {"{{negative_prompt}}"}.</p>
          </MoreBlock>
        )}

        <MoreBlock title="Dossier des vidéos">
          <div className="flex flex-wrap gap-2">
            <Input value={s.outputDir || info?.outputDir || ""} readOnly className="min-w-0 flex-1" />
            <Button
              onClick={async () => {
                const f = await pickFolder();
                if (f) update({ ...s, outputDir: f });
              }}
            >
              Changer
            </Button>
            {isTauri && info && (
              <Button variant="ghost" icon={<FolderOpen className="size-4" />} onClick={() => api.revealPath(s.outputDir || info.outputDir).catch((e) => toast(errorText(e), "danger"))}>
                Ouvrir
              </Button>
            )}
          </div>
        </MoreBlock>

        <MoreBlock title="FFmpeg (montage)">
          {info?.ffmpeg ? (
            <p className="flex items-center gap-2 text-[14px] text-ink-2">
              <Check className="size-4 text-emerald-300" /> {info.ffmpeg.version.split(" ").slice(0, 3).join(" ")} — {info.ffmpeg.source}
            </p>
          ) : (
            <div className="flex flex-wrap items-center gap-3">
              <p className="text-[14px] text-amber-200">FFmpeg introuvable : il est nécessaire pour monter les vidéos.</p>
              <Button
                variant="primary"
                loading={ffBusy}
                onClick={async () => {
                  setFfBusy(true);
                  try {
                    await api.downloadFfmpeg();
                    setInfo(await api.appInfo());
                    toast("FFmpeg installé ✔", "success");
                  } catch (e) {
                    toast(errorText(e), "danger");
                  } finally {
                    setFfBusy(false);
                  }
                }}
              >
                Télécharger
              </Button>
            </div>
          )}
        </MoreBlock>

        <MoreBlock title="Application">
          <div className="grid gap-3 sm:grid-cols-2">
            <Toggle
              checked={autostart}
              onChange={async (on) => {
                try {
                  await setAutostart(on);
                  setAuto(on);
                } catch (e) {
                  toast(errorText(e), "danger");
                }
              }}
              label="Lancer au démarrage de l'ordinateur"
              hint="Pour que les publications programmées partent à l'heure."
            />
            <Toggle
              checked={s.minimizeToTray}
              onChange={(minimizeToTray) => update({ ...s, minimizeToTray })}
              label="Garder ouverte dans la barre des tâches"
              hint="Fermer la fenêtre ne quitte pas l'application."
            />
          </div>
          {info && <p className="text-xs text-ink-3">MyIAStudio {info.version} · clés stockées dans : {info.vaultStorage}</p>}
        </MoreBlock>

        <MoreBlock title="Instructions de l'IA">
          <ChatPrompt />
        </MoreBlock>
      </Collapsible>
    </>
  );
}

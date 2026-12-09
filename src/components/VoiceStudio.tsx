// VoiceStudio : voix gratuites qui tournent sur l'ordinateur (application à part, voicestudio.sh).
// Moteur et voix, état de l'application, écoute, clonage, création de voix, voix prêtes à
// l'emploi et gestion des voix enregistrées.

import clsx from "clsx";
import {
  AlertTriangle,
  AppWindow,
  BookOpen,
  ChevronRight,
  Download,
  Drama,
  Globe,
  GraduationCap,
  Library,
  Loader2,
  Megaphone,
  MessagesSquare,
  Mic,
  Pencil,
  Play,
  RefreshCw,
  Search,
  Settings2,
  Smartphone,
  Sparkles,
  Square,
  Trash2,
  Tv,
  Upload,
  X,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { api, errorText, pickFiles } from "../lib/api";
import { useEvent } from "../lib/hooks";
import type { SecretInfo, VoiceSettings, VoiceStudioSettings, VsArchetype, VsArchetypePage, VsCatalog, VsEngine, VsInstall, VsVoice } from "../lib/types";
import { Badge, Button, confirmAction, Field, IconButton, Input, Modal, Notice, Progress, Select, Slider, Textarea, Toggle, toast } from "./ui";

export const VS_DOWNLOAD = "https://voicestudio.sh/fr/";
/** Avancement de l'installation de VoiceStudio, envoyé par le moteur. */
const INSTALL_EVENT = "voicestudio-install";
const DEFAULT_URL = "http://127.0.0.1:3900";
export const VS_DEFAULT_LABEL = "Voix par défaut";

export const AUDIO_VIDEO = ["wav", "mp3", "m4a", "aac", "ogg", "flac", "webm", "mp4", "mov", "m4v", "mkv"];

export const GENDERS = [
  { value: "female", label: "Femme" },
  { value: "male", label: "Homme" },
];
export const AGES = [
  { value: "child", label: "Enfant" },
  { value: "teenager", label: "Ado" },
  { value: "young adult", label: "Jeune adulte" },
  { value: "middle-aged", label: "Adulte" },
  { value: "elderly", label: "Senior" },
];
export const PITCHES = [
  { value: "very low pitch", label: "Très grave" },
  { value: "low pitch", label: "Grave" },
  { value: "moderate pitch", label: "Moyenne" },
  { value: "high pitch", label: "Aiguë" },
  { value: "very high pitch", label: "Très aiguë" },
];
export const ACCENTS = [
  { value: "", label: "Aucun accent particulier" },
  { value: "american accent", label: "Américain" },
  { value: "british accent", label: "Britannique" },
  { value: "australian accent", label: "Australien" },
  { value: "canadian accent", label: "Canadien" },
  { value: "indian accent", label: "Indien" },
  { value: "chinese accent", label: "Chinois" },
  { value: "korean accent", label: "Coréen" },
  { value: "japanese accent", label: "Japonais" },
  { value: "portuguese accent", label: "Portugais" },
  { value: "russian accent", label: "Russe" },
];
export const USE_CASES: Record<string, { label: string; icon: ReactNode }> = {
  narration: { label: "Narration", icon: <BookOpen /> },
  conversational: { label: "Conversation", icon: <MessagesSquare /> },
  characters: { label: "Personnages", icon: <Drama /> },
  social: { label: "Réseaux sociaux", icon: <Smartphone /> },
  entertainment: { label: "Divertissement", icon: <Tv /> },
  advertisement: { label: "Publicité", icon: <Megaphone /> },
  informative: { label: "Éducatif", icon: <GraduationCap /> },
};
export const LANGUAGE_FR: Record<string, string> = {
  English: "anglais",
  French: "français",
  Spanish: "espagnol",
  German: "allemand",
  Italian: "italien",
  Portuguese: "portugais",
  Russian: "russe",
  Hindi: "hindi",
  Japanese: "japonais",
  Korean: "coréen",
  Chinese: "chinois",
};

export const labelOf = (list: { value: string; label: string }[], v: string | null | undefined) => list.find((x) => x.value === v)?.label;

// ───────────────────────────── État et catalogue ─────────────────────────────

/** Catalogue VoiceStudio (état, moteurs, voix). Revérifie tout seul tant que l'application n'est pas prête. */
export function useVsCatalog(enabled: boolean) {
  const [catalog, setCatalog] = useState<VsCatalog | null>(null);
  const [loading, setLoading] = useState(false);
  const fetchCatalog = useCallback(async (silent: boolean) => {
    if (!silent) setLoading(true);
    try {
      setCatalog(await api.vsCatalog());
    } catch (e) {
      setCatalog({
        status: {
          state: "error",
          url: "",
          version: null,
          engine: null,
          device: null,
          message: errorText(e),
          app: null,
        },
        engines: [],
        voices: [],
      });
    } finally {
      if (!silent) setLoading(false);
    }
  }, []);
  const reload = useCallback(() => void fetchCatalog(false), [fetchCatalog]);
  useEffect(() => {
    if (enabled) void fetchCatalog(false);
  }, [enabled, fetchCatalog]);
  const state = catalog?.status.state;
  useEffect(() => {
    if (!enabled || !state || state === "ready") return;
    // VoiceStudio en train de démarrer, de se configurer, ou pas encore ouvert : on revérifie régulièrement, sans bruit.
    const t = setTimeout(() => void fetchCatalog(true), state === "starting" || state === "setup" ? 3000 : 8000);
    return () => clearTimeout(t);
  }, [enabled, state, catalog, fetchCatalog]);
  /** Ajoute tout de suite une voix qui vient d'être créée (avant la prochaine actualisation). */
  const remember = useCallback((v: VsVoice) => {
    setCatalog((c) => (c && !c.voices.some((x) => x.id === v.id) ? { ...c, voices: [...c.voices, v] } : c));
  }, []);
  return { catalog, loading, reload, remember };
}

/** Type d'un extrait audio, d'après ses premiers octets. */
export function audioType(buf: ArrayBuffer) {
  const b = new Uint8Array(buf.slice(0, 4));
  const tag = String.fromCharCode(...b);
  if (tag === "RIFF") return "audio/wav";
  if (tag === "OggS") return "audio/ogg";
  if (tag === "fLaC") return "audio/flac";
  return "audio/mpeg";
}

/** Lecture d'extraits : un seul à la fois, audio fabriqué à la demande et lu depuis la mémoire
 *  (sous Linux, le lecteur de WebKitGTK ne sait pas ouvrir les fichiers locaux). */
export function usePlayer() {
  const audio = useRef<HTMLAudioElement | null>(null);
  const objectUrl = useRef<string | null>(null);
  const token = useRef(0);
  const [current, setCurrent] = useState<{
    key: string;
    state: "loading" | "playing";
  } | null>(null);
  const release = useCallback(() => {
    audio.current?.pause();
    audio.current = null;
    if (objectUrl.current) URL.revokeObjectURL(objectUrl.current);
    objectUrl.current = null;
  }, []);
  // Fenêtre fermée : un extrait encore en chargement ne démarre pas.
  useEffect(
    () => () => {
      token.current += 1;
      release();
    },
    [release],
  );
  const stop = useCallback(() => {
    token.current += 1;
    release();
    setCurrent(null);
  }, [release]);
  const toggle = useCallback(
    async (key: string, load: () => Promise<ArrayBuffer | null>) => {
      if (current?.key === key) {
        stop();
        return;
      }
      stop();
      const mine = token.current;
      setCurrent({ key, state: "loading" });
      try {
        const buf = await load();
        if (token.current !== mine) return;
        if (!buf?.byteLength) throw new Error("L'écoute fonctionne dans l'application MyIAStudio.");
        const url = URL.createObjectURL(new Blob([buf], { type: audioType(buf) }));
        objectUrl.current = url;
        const a = new Audio(url);
        audio.current = a;
        a.onended = () => {
          if (token.current !== mine) return;
          release();
          setCurrent(null);
        };
        await a.play();
        if (token.current === mine) setCurrent({ key, state: "playing" });
      } catch (e) {
        if (token.current !== mine) return;
        setCurrent(null);
        toast(errorText(e), "danger");
      }
    },
    [current, stop, release],
  );
  return { current, toggle };
}

export function PlayIcon({ state }: { state: "loading" | "playing" | undefined }) {
  if (state === "loading") return <Loader2 className="size-4 animate-spin" />;
  if (state === "playing") return <Square className="size-3.5" />;
  return <Play className="size-4" />;
}

/** Nom court d'un moteur : « VoxCPM2 (30 langs, …) » → « VoxCPM2 ». */
export function shortName(e: Pick<VsEngine, "id" | "name">) {
  const base = e.name.replace(/\s*\(.*$/, "").trim();
  // Le moteur principal s'affiche « VoiceStudio (k2-fsa/OmniVoice, …) » : on garde le nom du modèle.
  if (!base || base === "VoiceStudio") return e.name.match(/\/([^,)]+)/)?.[1]?.trim() || e.id;
  return base;
}

function engineLabel(e: VsEngine) {
  const can = [e.cloning && "clonage", e.design && "création"].filter(Boolean).join(", ");
  return can ? `${shortName(e)} · ${can}` : shortName(e);
}

/** Où tournent les voix, en mots simples. */
export function deviceLabel(device: string | null) {
  if (!device) return null;
  if (device.startsWith("cuda")) return "sur la carte graphique";
  if (device === "mps") return "sur la puce Apple";
  if (device === "cpu") return "sur le processeur";
  return `sur ${device}`;
}

/** Champs « Moteur » et « Voix » (avec écoute d'un essai). */
export function VsFields({ voice, catalog, onChange }: { voice: VoiceSettings; catalog: VsCatalog | null; onChange: (v: VoiceSettings) => void }) {
  const player = usePlayer();
  const ready = catalog?.status.state === "ready";
  const engines = catalog?.engines ?? [];
  const activeId = catalog?.status.engine ?? null;
  const active = engines.find((e) => e.id === activeId);
  const chosen = engines.find((e) => e.id === voice.modelId);
  const engineOptions = [
    {
      value: "",
      label: active ? `Moteur actif : ${shortName(active)}` : activeId ? `Moteur actif : ${activeId}` : "Moteur actif de VoiceStudio",
    },
    ...engines.filter((e) => e.available || e.id === voice.modelId).map((e) => ({ value: e.id, label: engineLabel(e) })),
  ];
  if (voice.modelId && !engineOptions.some((o) => o.value === voice.modelId)) engineOptions.push({ value: voice.modelId, label: voice.modelId });
  const presets = (chosen ?? active)?.presets ?? [];
  const voices = catalog?.voices ?? [];
  const options = [
    { value: "default", label: VS_DEFAULT_LABEL },
    ...voices.map((x) => ({
      value: x.id,
      label: `${x.name} · ${x.kind === "design" ? "créée" : "clonée"}`,
    })),
    ...presets.map((p) => ({ value: p, label: `${p} · voix du moteur` })),
  ];
  const current = voice.voiceId || "default";
  if (!options.some((o) => o.value === current)) {
    options.splice(1, 0, {
      value: current,
      label: `${voice.voiceName || current}${ready ? " (introuvable)" : ""}`,
    });
  }
  const profile = voices.find((x) => x.id === current);
  const cantClone = !!profile && !!chosen && !chosen.cloning;
  const play = player.current?.key === "try" ? player.current.state : undefined;

  return (
    <>
      <Field label="Moteur">
        <Select
          value={voice.modelId}
          onChange={(e) => {
            const next = engines.find((x) => x.id === e.target.value) ?? (e.target.value ? undefined : active);
            // Une voix intégrée à l'ancien moteur n'existe pas dans le nouveau.
            const keep = !presets.includes(current) || !!next?.presets.includes(current);
            onChange({
              ...voice,
              modelId: e.target.value,
              ...(keep ? {} : { voiceId: "default", voiceName: VS_DEFAULT_LABEL }),
            });
          }}
          options={engineOptions}
        />
      </Field>
      <Field label="Voix">
        <div className="flex gap-2">
          <Select
            value={current}
            onChange={(e) =>
              onChange({
                ...voice,
                voiceId: e.target.value,
                voiceName: options.find((o) => o.value === e.target.value)?.label.split(" · ")[0] ?? e.target.value,
              })
            }
            options={options}
          />
          <IconButton
            label={play === "playing" ? "Arrêter" : "Écouter un essai de la voix"}
            className="size-10 shrink-0 border border-line"
            disabled={!ready}
            onClick={() => void player.toggle("try", () => api.vsTry({ ...voice, voiceId: current }))}
          >
            <PlayIcon state={play} />
          </IconButton>
        </div>
      </Field>
      {cantClone && (
        <div className="md:col-span-3">
          <Notice tone="warning">
            Le moteur {chosen ? shortName(chosen) : ""} ne sait pas reproduire une voix enregistrée. Choisis « Moteur actif » ou un moteur avec clonage.
          </Notice>
        </div>
      )}
    </>
  );
}

/** Taille en mégaoctets, pour l'avancement d'un téléchargement. */
const megabytes = (n: number) => `${Math.round(n / 1e6).toLocaleString("fr-FR")} Mo`;

const isRunning = (i: VsInstall | null) => i?.stage === "download" || i?.stage === "install";

/** Installation de VoiceStudio par MyIAStudio : avancement, lancement et annulation. `onChange` : installation lancée ou terminée. */
export function useVsInstall(onChange: () => void) {
  const [install, setInstall] = useState<VsInstall | null>(null);
  const [busy, setBusy] = useState(false);
  /** Installation terminée à l'instant : le catalogue n'a peut-être pas encore vu l'application. */
  const [justInstalled, setJustInstalled] = useState(false);
  const changed = useRef(onChange);
  changed.current = onChange;
  const last = useRef<VsInstall | null>(null);
  // Change à chaque information sûre (événement, lancement) : une relecture partie avant est ignorée.
  const generation = useRef(0);
  const apply = useCallback((next: VsInstall | null) => {
    const was = last.current;
    last.current = next;
    setInstall(next);
    if (!isRunning(was) || !next || isRunning(next)) return;
    if (next.stage === "done") {
      toast(next.message ?? "VoiceStudio est installé.", "success");
      setJustInstalled(true);
    }
    changed.current();
  }, []);
  const refresh = useCallback(async () => {
    const g = generation.current;
    const next = await api.vsInstallState().catch(() => undefined);
    if (next !== undefined && g === generation.current) apply(next);
  }, [apply]);
  useEffect(() => void refresh(), [refresh]);
  useEvent<VsInstall>(INSTALL_EVENT, (next) => {
    generation.current++;
    apply(next);
  });
  const running = isRunning(install);
  useEffect(() => {
    if (!running) return;
    // Filet de sécurité (et aperçu dans le navigateur, sans événements) : on relit l'avancement.
    const t = setInterval(() => void refresh(), 1000);
    return () => clearInterval(t);
  }, [running, refresh]);
  useEffect(() => {
    if (!justInstalled) return;
    const t = setTimeout(() => setJustInstalled(false), 15000);
    return () => clearTimeout(t);
  }, [justInstalled]);
  const start = async () => {
    setBusy(true);
    try {
      generation.current++;
      apply(await api.vsInstall());
      changed.current();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };
  const cancel = () => void api.vsInstallCancel().catch((e) => toast(errorText(e), "danger"));
  return { install, running, busy, justInstalled, start, cancel };
}

function StatusBox({ warn, icon, title, children, actions }: { warn?: boolean; icon: ReactNode; title: string; children?: ReactNode; actions?: ReactNode }) {
  return (
    <div className={clsx("rounded-2xl p-3", warn ? "border border-amber-400/25 bg-amber-400/[0.07]" : "tile")}>
      <p className="flex items-center gap-2 text-[14px] font-medium text-ink">
        {icon}
        {title}
      </p>
      {children && <div className="mt-1 text-[13px] leading-relaxed text-ink-2">{children}</div>}
      {actions && <div className="mt-2.5 flex flex-wrap gap-2">{actions}</div>}
    </div>
  );
}

/** État de VoiceStudio : prêt, installation, configuration à terminer, démarrage, pas lancé… avec les boutons utiles. */
export function VsStatusLine({ catalog, loading, onReload }: { catalog: VsCatalog | null; loading: boolean; onReload: () => void }) {
  const inst = useVsInstall(onReload);
  const [opening, setOpening] = useState<"window" | "background" | null>(null);
  if (!catalog) {
    return (
      <p className="flex items-center gap-2 text-[14px] text-ink-3">
        <Loader2 className="size-4 animate-spin" /> Recherche de VoiceStudio sur cet ordinateur…
      </p>
    );
  }
  const st = catalog.status;
  if (st.state === "ready") {
    const engine = catalog.engines.find((e) => e.id === st.engine);
    const details = [st.engine && `moteur ${engine ? shortName(engine) : st.engine}`, deviceLabel(st.device)].filter(Boolean).join(" ");
    return (
      <div className="flex flex-wrap items-center gap-2 text-[14px] text-ink-2">
        <span className="size-2 rounded-full bg-emerald-400 shadow-[0_0_8px_rgb(52_211_153/0.8)]" />
        VoiceStudio {st.version} prêt
        {details && <span className="text-ink-3">— {details}</span>}
        <Badge tone="success">gratuit</Badge>
        <Button size="sm" variant="ghost" loading={loading} onClick={onReload} icon={<RefreshCw className="size-3.5" />}>
          Actualiser
        </Button>
      </div>
    );
  }
  const app = st.app;
  const i = inst.install;
  const launch = async (how: "window" | "background") => {
    setOpening(how);
    try {
      await (how === "window" ? api.vsOpenApp() : api.vsStartApp());
      onReload();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setOpening(null);
    }
  };
  const retry = (
    <Button size="sm" variant="ghost" loading={loading} onClick={onReload} icon={<RefreshCw className="size-3.5" />}>
      Réessayer
    </Button>
  );
  const openButton = (primary?: boolean) => (
    <Button
      size="sm"
      variant={primary ? "primary" : "ghost"}
      loading={opening === "window"}
      onClick={() => void launch("window")}
      icon={<AppWindow className="size-3.5" />}
    >
      Ouvrir VoiceStudio
    </Button>
  );
  const startButton = (primary?: boolean) => (
    <Button
      size="sm"
      variant={primary ? "primary" : "ghost"}
      loading={opening === "background"}
      onClick={() => void launch("background")}
      icon={<Play className="size-3.5" />}
    >
      Démarrer VoiceStudio
    </Button>
  );

  if (i && inst.running) {
    const downloading = i.stage === "download";
    const progress = downloading
      ? i.total
        ? `Téléchargement : ${megabytes(i.received)} sur ${megabytes(i.total)}`
        : "Recherche de la dernière version…"
      : "Installation sur ton ordinateur…";
    return (
      <StatusBox
        icon={<Loader2 className="size-4 animate-spin text-accent" />}
        title={`Installation de VoiceStudio${i.version ? ` ${i.version}` : ""}…`}
        actions={
          downloading && (
            <Button size="sm" variant="ghost" onClick={inst.cancel} icon={<X className="size-3.5" />}>
              Annuler
            </Button>
          )
        }
      >
        <p>{progress}</p>
        <div className="mt-2">
          <Progress value={downloading ? (i.total ? i.received / i.total : 0) : 1} active />
        </div>
      </StatusBox>
    );
  }
  if (app && !app.installed && inst.justInstalled) {
    return (
      <StatusBox icon={<Loader2 className="size-4 animate-spin text-accent" />} title="VoiceStudio est installé">
        {i?.message}
      </StatusBox>
    );
  }
  if (app?.unsupported) {
    return (
      <StatusBox warn icon={<AlertTriangle className="size-4 text-amber-300" />} title="VoiceStudio ne peut pas fonctionner sur cet ordinateur">
        {app.unsupported}
      </StatusBox>
    );
  }
  if (app && !app.installed) {
    const failed = i?.stage === "error" ? i.message : null;
    return (
      <StatusBox
        icon={<Download className="size-4 text-accent" />}
        title="VoiceStudio n'est pas encore installé"
        actions={
          <>
            <Button size="sm" variant="primary" loading={inst.busy} onClick={() => void inst.start()} icon={<Download className="size-3.5" />}>
              {failed ? "Réessayer l'installation" : "Installer VoiceStudio"}
            </Button>
            <Button size="sm" variant="ghost" onClick={() => void api.openUrl(VS_DOWNLOAD)} icon={<Globe className="size-3.5" />}>
              Site de VoiceStudio
            </Button>
          </>
        }
      >
        <p>
          Il est gratuit. MyIAStudio télécharge la dernière version officielle, vérifie le fichier et l'installe pour toi. Ensuite, VoiceStudio démarre tout seul quand tu
          en as besoin.
        </p>
        {failed && <p className="mt-1.5 text-red-300">L'installation n'a pas abouti : {failed}</p>}
      </StatusBox>
    );
  }
  if (st.state === "setup") {
    return (
      <StatusBox
        warn
        icon={<Settings2 className="size-4 text-amber-300" />}
        title="Termine la configuration de VoiceStudio"
        actions={
          <>
            {openButton(true)}
            {retry}
          </>
        }
      >
        {st.message}
      </StatusBox>
    );
  }
  if (st.state === "starting") {
    return (
      <StatusBox
        warn
        icon={<Loader2 className="size-4 animate-spin text-amber-300" />}
        title="VoiceStudio démarre…"
        actions={
          <>
            {retry}
            {app?.installed && openButton()}
          </>
        }
      >
        {st.message}
      </StatusBox>
    );
  }
  if (app && st.state === "offline") {
    // Démarrage automatique coupé : on propose de le démarrer ; sinon il n'a pas réussi tout seul, sa fenêtre dira pourquoi.
    const manual = !app.autoStart;
    return (
      <StatusBox
        warn
        icon={<AlertTriangle className="size-4 text-amber-300" />}
        title="VoiceStudio n'est pas lancé"
        actions={
          <>
            {manual ? startButton(true) : openButton(true)}
            {manual ? openButton() : startButton()}
            {retry}
          </>
        }
      >
        {st.message}
        {manual && " Pour ne plus y penser, active « Démarrer VoiceStudio tout seul » dans « Paramètres → Voix → Plus de réglages »."}
      </StatusBox>
    );
  }
  // Erreur, ou VoiceStudio sur un autre ordinateur qui ne répond pas.
  return (
    <StatusBox
      warn
      icon={<AlertTriangle className="size-4 text-amber-300" />}
      title={st.state === "offline" ? "VoiceStudio ne répond pas" : "VoiceStudio ne répond pas correctement"}
      actions={
        <>
          {retry}
          {app?.installed && openButton()}
        </>
      }
    >
      {st.state === "offline" && !app
        ? `Aucune réponse à l'adresse ${st.url}. Vérifie que VoiceStudio est lancé sur l'autre ordinateur, avec l'accès à distance activé.`
        : st.message}
    </StatusBox>
  );
}

type DialogKind = "clone" | "design" | "library" | "manage";

/** Boutons d'action (cloner, créer, voix prêtes à l'emploi, gérer) et leurs fenêtres. */
export function VsTools({
  catalog,
  voice,
  onVoice,
  onCreated,
  onReload,
}: {
  catalog: VsCatalog | null;
  voice: VoiceSettings;
  onVoice: (v: VoiceSettings) => void;
  /** Nouvelle voix (clonée, créée, ajoutée) : affichée tout de suite dans la liste. */
  onCreated: (v: VsVoice) => void;
  onReload: () => void;
}) {
  const [dialog, setDialog] = useState<DialogKind | null>(null);
  const ready = catalog?.status.state === "ready";
  const voices = catalog?.voices ?? [];
  const close = useCallback(() => setDialog(null), []);
  const select = (v: VsVoice) => {
    onCreated(v);
    onVoice({ ...voice, voiceId: v.id, voiceName: v.name });
    onReload();
  };
  return (
    <>
      <div className="flex flex-wrap gap-2">
        <Button size="sm" disabled={!ready} onClick={() => setDialog("clone")} icon={<Mic className="size-3.5" />}>
          Cloner une voix
        </Button>
        <Button size="sm" disabled={!ready} onClick={() => setDialog("design")} icon={<Sparkles className="size-3.5" />}>
          Créer une voix
        </Button>
        <Button size="sm" disabled={!ready} onClick={() => setDialog("library")} icon={<Library className="size-3.5" />}>
          Voix prêtes à l'emploi
        </Button>
        <Button size="sm" variant="ghost" disabled={!ready || voices.length === 0} onClick={() => setDialog("manage")} icon={<Settings2 className="size-3.5" />}>
          Gérer mes voix{voices.length ? ` (${voices.length})` : ""}
        </Button>
      </div>
      {dialog === "clone" && <CloneDialog onClose={close} onCreated={select} />}
      {dialog === "design" && <DesignDialog engines={catalog?.engines ?? []} onClose={close} onCreated={select} />}
      {dialog === "library" && <LibraryDialog onClose={close} onCreated={select} />}
      {dialog === "manage" && (
        <ManageDialog
          voices={voices}
          voice={voice}
          onClose={close}
          onChanged={onReload}
          onSelectedGone={() => onVoice({ ...voice, voiceId: "default", voiceName: VS_DEFAULT_LABEL })}
          onRenamedSelected={(name) => onVoice({ ...voice, voiceName: name })}
        />
      )}
    </>
  );
}

// ───────────────────────────── Fenêtres ─────────────────────────────

export interface CloneDraft {
  file: string;
  name: string;
  transcript: string;
  consent: boolean;
}

export const EMPTY_CLONE: CloneDraft = { file: "", name: "", transcript: "", consent: false };

export const canClone = (d: CloneDraft) => !!d.file && !!d.name.trim() && d.consent;

/** Champs du clonage : enregistrement, nom, texte dit, accord de la personne. */
export function CloneFields({ draft, onChange }: { draft: CloneDraft; onChange: (d: CloneDraft) => void }) {
  const fileName = draft.file.split(/[\\/]/).pop() ?? "";
  const choose = async () => {
    const [p] = await pickFiles({
      filters: [{ name: "Audio ou vidéo", extensions: AUDIO_VIDEO }],
    });
    if (!p) return;
    const base = (p.split(/[\\/]/).pop() ?? "").replace(/\.[^.]+$/, "").slice(0, 40);
    onChange({ ...draft, file: p, name: draft.name.trim() ? draft.name : base });
  };
  return (
    <>
      <Field label="Enregistrement">
        <div className="flex gap-2">
          <Input value={fileName} readOnly placeholder="Aucun fichier choisi" />
          <Button onClick={choose} icon={<Upload className="size-4" />}>
            Choisir
          </Button>
        </div>
      </Field>
      <Field label="Nom de la voix">
        <Input value={draft.name} onChange={(e) => onChange({ ...draft, name: e.target.value })} placeholder="Ex. Ma voix" maxLength={60} />
      </Field>
      <Field label="Ce qui est dit dans l'enregistrement (facultatif)" hint="Laisse vide : VoiceStudio l'écrit tout seul si un modèle de transcription est installé.">
        <Textarea value={draft.transcript} onChange={(e) => onChange({ ...draft, transcript: e.target.value })} rows={3} placeholder="Texte exact de l'enregistrement" />
      </Field>
      <Toggle
        checked={draft.consent}
        onChange={(consent) => onChange({ ...draft, consent })}
        label="C'est ma voix, ou j'ai l'accord de la personne"
        hint="Cloner la voix de quelqu'un sans son accord est interdit."
      />
    </>
  );
}

function CloneDialog({ onClose, onCreated }: { onClose: () => void; onCreated: (v: VsVoice) => void }) {
  const [draft, setDraft] = useState(EMPTY_CLONE);
  const [busy, setBusy] = useState(false);
  const save = async () => {
    setBusy(true);
    try {
      const v = await api.vsClone(draft.name.trim(), draft.file, draft.transcript.trim());
      toast(`Voix « ${v.name} » clonée et choisie ✔`, "success");
      onCreated(v);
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
      title="Cloner une voix"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button variant="primary" loading={busy} disabled={!canClone(draft)} onClick={save}>
            Cloner la voix
          </Button>
        </>
      }
    >
      <div className="grid gap-4">
        <CloneIntro />
        <CloneFields draft={draft} onChange={setDraft} />
      </div>
    </Modal>
  );
}

export function CloneIntro() {
  return (
    <p className="text-[14px] leading-relaxed text-ink-2">
      VoiceStudio imite la voix d'un enregistrement. Le mieux : <strong className="text-ink">10 à 30 secondes</strong>, une seule personne qui parle, sans musique. Une
      vidéo marche aussi.
    </p>
  );
}

export interface DesignDraft {
  name: string;
  gender: string;
  age: string;
  pitch: string;
  whisper: boolean;
  accent: string;
}

export const EMPTY_DESIGN: DesignDraft = { name: "", gender: "female", age: "young adult", pitch: "moderate pitch", whisper: false, accent: "" };

/** Description envoyée au moteur (mêmes mots que VoiceStudio). */
export const designInstruct = (d: DesignDraft) => [d.gender, d.age, d.pitch, d.whisper && "whisper", d.accent].filter(Boolean).join(", ");

/** Nom proposé pour une voix décrite : « Femme jeune adulte ». */
export const designSuggestedName = (d: DesignDraft) => [labelOf(GENDERS, d.gender), labelOf(AGES, d.age)?.toLowerCase()].filter(Boolean).join(" ");

/** Un moteur installé sait-il créer une voix par description ? */
export const canDesignWith = (engines: VsEngine[]) => engines.length === 0 || engines.some((e) => e.design && e.available);

/** Champs de la création de voix : nom, genre, âge, hauteur, accent, chuchotement. */
export function DesignFields({ draft, onChange }: { draft: DesignDraft; onChange: (d: DesignDraft) => void }) {
  const suggested = designSuggestedName(draft);
  return (
    <>
      <Field label="Nom de la voix">
        <Input
          value={draft.name}
          onChange={(e) => onChange({ ...draft, name: e.target.value })}
          placeholder={suggested ? `Ex. ${suggested}` : "Ex. Narratrice"}
          maxLength={60}
        />
      </Field>
      <div className="grid gap-3 sm:grid-cols-3">
        <Field label="Genre">
          <Select value={draft.gender} onChange={(e) => onChange({ ...draft, gender: e.target.value })} options={GENDERS} />
        </Field>
        <Field label="Âge">
          <Select value={draft.age} onChange={(e) => onChange({ ...draft, age: e.target.value })} options={AGES} />
        </Field>
        <Field label="Hauteur">
          <Select value={draft.pitch} onChange={(e) => onChange({ ...draft, pitch: e.target.value })} options={PITCHES} />
        </Field>
      </div>
      <Field label="Accent" hint="Un accent s'entend surtout quand la voix parle anglais.">
        <Select value={draft.accent} onChange={(e) => onChange({ ...draft, accent: e.target.value })} options={ACCENTS} />
      </Field>
      <Toggle checked={draft.whisper} onChange={(whisper) => onChange({ ...draft, whisper })} label="Voix chuchotée" />
    </>
  );
}

function DesignDialog({ engines, onClose, onCreated }: { engines: VsEngine[]; onClose: () => void; onCreated: (v: VsVoice) => void }) {
  const [draft, setDraft] = useState(EMPTY_DESIGN);
  const [busy, setBusy] = useState(false);
  const canDesign = canDesignWith(engines);
  const save = async () => {
    setBusy(true);
    try {
      const { name, ...choice } = draft;
      const v = await api.vsDesign(name.trim(), choice);
      toast(`Voix « ${v.name} » créée et choisie ✔`, "success");
      onCreated(v);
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
      title="Créer une voix"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button variant="primary" loading={busy} disabled={!draft.name.trim()} onClick={save}>
            Créer la voix
          </Button>
        </>
      }
    >
      <div className="grid gap-4">
        <p className="text-[14px] leading-relaxed text-ink-2">Décris la voix : VoiceStudio la fabrique, sans enregistrement.</p>
        {!canDesign && <NoDesignEngine />}
        <DesignFields draft={draft} onChange={setDraft} />
        <p className="text-xs leading-relaxed text-ink-3">Pour une voix française très naturelle, le clonage donne en général un meilleur résultat.</p>
      </div>
    </Modal>
  );
}

export function NoDesignEngine() {
  return <Notice tone="warning">Aucun moteur de création de voix n'est installé dans VoiceStudio. Installe OmniVoice depuis la bibliothèque de VoiceStudio.</Notice>;
}

function LibraryDialog({ onClose, onCreated }: { onClose: () => void; onCreated: (v: VsVoice) => void }) {
  return (
    <Modal open onClose={onClose} wide title="Voix prêtes à l'emploi">
      <Gallery
        onAdded={(v) => {
          toast(`Voix « ${v.name} » ajoutée à tes voix et choisie ✔`, "success");
          onCreated(v);
          onClose();
        }}
      />
    </Modal>
  );
}

/** Voix prêtes à l'emploi de VoiceStudio : recherche, filtres, écoute, ajout aux voix. */
export function Gallery({ onAdded }: { onAdded: (v: VsVoice) => void }) {
  const [q, setQ] = useState("");
  const [gender, setGender] = useState("");
  const [age, setAge] = useState("");
  const [all, setAll] = useState(false);
  const [page, setPage] = useState<VsArchetypePage | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [using, setUsing] = useState<string | null>(null);
  const player = usePlayer();

  const load = useCallback(
    async (offset: number) => {
      setLoading(true);
      try {
        const r = await api.vsArchetypes({
          q,
          gender,
          age,
          featured: !all && !q.trim(),
          offset,
        });
        setPage((prev) => (offset > 0 && prev ? { total: r.total, items: [...prev.items, ...r.items] } : r));
        setError(null);
      } catch (e) {
        setError(errorText(e));
      } finally {
        setLoading(false);
      }
    },
    [q, gender, age, all],
  );
  useEffect(() => {
    const t = setTimeout(() => void load(0), q ? 300 : 0);
    return () => clearTimeout(t);
  }, [load, q]);

  const use = async (a: VsArchetype) => {
    setUsing(a.id);
    try {
      onAdded(await api.vsUseArchetype(a.id, a.name));
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setUsing(null);
    }
  };

  const items = page?.items ?? [];
  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-end gap-2">
        <div className="relative min-w-52 flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-ink-3" />
          <Input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Rechercher (en anglais : narrator, calm, british…)" className="pl-9" />
        </div>
        <div className="w-40">
          <Select value={gender} onChange={(e) => setGender(e.target.value)} options={[{ value: "", label: "Tous les genres" }, ...GENDERS]} />
        </div>
        <div className="w-40">
          <Select value={age} onChange={(e) => setAge(e.target.value)} options={[{ value: "", label: "Tous les âges" }, ...AGES]} />
        </div>
        <Toggle checked={all} onChange={setAll} label="Toutes les voix" />
      </div>
      {error && <Notice tone="danger">{error}</Notice>}
      {!error && page && items.length === 0 && <p className="py-8 text-center text-[14px] text-ink-3">Aucune voix ne correspond.</p>}
      <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
        {items.map((a) => {
          const uc = USE_CASES[a.useCase];
          const facets = [labelOf(GENDERS, a.gender), labelOf(AGES, a.age), a.whisper && "chuchotée"].filter(Boolean).join(" · ");
          const play = player.current?.key === a.id ? player.current.state : undefined;
          return (
            <div key={a.id} className="tile flex flex-col gap-2 rounded-2xl p-3">
              <div className="flex items-start gap-2.5">
                <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-accent/14 text-accent [&_svg]:size-4">{uc?.icon ?? <Mic />}</span>
                <div className="min-w-0">
                  <p className="truncate text-[14px] font-medium text-ink" title={a.name}>
                    {a.name}
                  </p>
                  <p className="truncate text-xs text-ink-3">{[uc?.label, facets].filter(Boolean).join(" — ")}</p>
                </div>
              </div>
              <div className="mt-auto flex items-center gap-1.5">
                <IconButton
                  label={play === "playing" ? "Arrêter" : "Écouter"}
                  className="size-8 border border-line"
                  onClick={() => void player.toggle(a.id, () => api.vsArchetypePreview(a.id))}
                >
                  <PlayIcon state={play} />
                </IconButton>
                {a.language && <span className="text-xs text-ink-3">extrait en {LANGUAGE_FR[a.language] ?? a.language}</span>}
                <Button size="sm" variant="primary" className="ml-auto" loading={using === a.id} disabled={!!using} onClick={() => void use(a)}>
                  Ajouter
                </Button>
              </div>
            </div>
          );
        })}
      </div>
      {loading && !items.length && (
        <div className="flex justify-center py-8">
          <Loader2 className="size-5 animate-spin text-ink-3" />
        </div>
      )}
      {page && items.length < page.total && (
        <div className="flex justify-center">
          <Button size="sm" loading={loading} onClick={() => void load(items.length)}>
            Afficher plus ({page.total - items.length})
          </Button>
        </div>
      )}
      <p className="text-xs leading-relaxed text-ink-3">
        Ces voix sont créées par description (moteur OmniVoice) et parlent toutes les langues de tes vidéos. Le premier extrait peut prendre quelques secondes.
      </p>
    </div>
  );
}

function ManageDialog({
  voices,
  voice,
  onClose,
  onChanged,
  onSelectedGone,
  onRenamedSelected,
}: {
  voices: VsVoice[];
  voice: VoiceSettings;
  onClose: () => void;
  onChanged: () => void;
  onSelectedGone: () => void;
  onRenamedSelected: (name: string) => void;
}) {
  const [editing, setEditing] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const player = usePlayer();

  const rename = async (v: VsVoice) => {
    const n = name.trim();
    if (!n || n === v.name) return setEditing(null);
    setBusy(v.id);
    try {
      await api.vsRename(v.id, n);
      if (voice.voiceId === v.id) onRenamedSelected(n);
      setEditing(null);
      onChanged();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };
  const remove = async (v: VsVoice) => {
    if (!(await confirmAction(`Supprimer la voix « ${v.name} » de VoiceStudio ? Les vidéos déjà faites gardent leur voix.`))) return;
    setBusy(v.id);
    try {
      await api.vsDelete(v.id);
      if (voice.voiceId === v.id) onSelectedGone();
      toast(`Voix « ${v.name} » supprimée`, "success");
      onChanged();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };

  return (
    <Modal open onClose={onClose} title="Mes voix VoiceStudio">
      <div className="grid gap-2">
        {voices.length === 0 && <p className="py-6 text-center text-[14px] text-ink-3">Aucune voix enregistrée.</p>}
        {voices.map((v) => {
          const play = player.current?.key === v.id ? player.current.state : undefined;
          return (
            <div key={v.id} className={clsx("tile flex items-center gap-2.5 rounded-2xl p-2.5", voice.voiceId === v.id && "ring-1 ring-accent/50")}>
              <IconButton
                label={play === "playing" ? "Arrêter" : "Écouter un essai"}
                className="size-9 shrink-0 border border-line"
                onClick={() => void player.toggle(v.id, () => api.vsTry({ ...voice, voiceId: v.id }))}
              >
                <PlayIcon state={play} />
              </IconButton>
              <div className="min-w-0 flex-1">
                {editing === v.id ? (
                  <Input
                    autoFocus
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") void rename(v);
                      if (e.key === "Escape") setEditing(null);
                    }}
                    onBlur={() => void rename(v)}
                    maxLength={60}
                    className="h-9"
                  />
                ) : (
                  <>
                    <p className="flex items-center gap-2 truncate text-[14px] font-medium text-ink">
                      {v.name}
                      <Badge tone={v.kind === "design" ? "info" : "neutral"}>{v.kind === "design" ? "créée" : "clonée"}</Badge>
                      {voice.voiceId === v.id && <Badge tone="success">choisie</Badge>}
                    </p>
                    {v.description && <p className="truncate text-xs text-ink-3">{v.description}</p>}
                  </>
                )}
              </div>
              {busy === v.id ? (
                <Loader2 className="size-4 animate-spin text-ink-3" />
              ) : (
                <>
                  <IconButton
                    label="Renommer"
                    onClick={() => {
                      setName(v.name);
                      setEditing(v.id);
                    }}
                  >
                    <Pencil className="size-4" />
                  </IconButton>
                  <IconButton label="Supprimer" className="hover:text-red-300" onClick={() => void remove(v)}>
                    <Trash2 className="size-4" />
                  </IconButton>
                </>
              )}
            </div>
          );
        })}
      </div>
    </Modal>
  );
}

// ───────────────────────────── Plus de réglages ─────────────────────────────

/** Vitesse, démarrage automatique, voix de secours, adresse et clé d'accès (VoiceStudio sur un autre ordinateur). */
export function VsMore({
  voice,
  vs,
  keyInfo,
  onVoice,
  onVs,
  onKeyChanged,
  fallback,
}: {
  voice: VoiceSettings;
  vs: VoiceStudioSettings;
  keyInfo: SecretInfo | undefined;
  onVoice: (v: VoiceSettings) => void;
  onVs: (v: VoiceStudioSettings) => void;
  onKeyChanged: () => void;
  /** Choix de la voix ElevenLabs de secours (et comptes), fourni par la page. */
  fallback: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [url, setUrl] = useState(vs.url);
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => setUrl(vs.url), [vs.url]);
  const remote = !/^(https?:\/\/)?(127\.0\.0\.1|localhost|\[::1\])(:\d+)?\/?$/i.test(url.trim() || DEFAULT_URL);
  const saveKey = async () => {
    setBusy(true);
    try {
      const value = key.trim();
      await api.setSecret("voicestudio", value);
      setKey("");
      onKeyChanged();
      if (!value) {
        toast("Clé d'accès VoiceStudio retirée", "success");
        return;
      }
      // Vérifie tout de suite que ce VoiceStudio accepte la clé.
      const r = await api.testProvider("voicestudio").catch((e) => `⚠ ${errorText(e)}`);
      if (r.startsWith("⚠")) toast(`Clé d'accès enregistrée, mais VoiceStudio ne répond pas : ${r.slice(2)}`, "warning");
      else toast(`Clé d'accès enregistrée — ${r}`, "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };
  return (
    <div>
      <button type="button" onClick={() => setOpen(!open)} className="inline-flex items-center gap-1 text-[13px] text-ink-3 transition hover:text-ink">
        <ChevronRight className={clsx("size-4 transition-transform", open && "rotate-90")} />
        Plus de réglages
      </button>
      {open && (
        <div className="tile mt-2 grid gap-5 rounded-2xl p-4">
          <Field label="Vitesse de la voix">
            <Slider value={voice.speed} min={0.7} max={1.3} step={0.05} format={(x) => `×${x.toFixed(2)}`} onChange={(speed) => onVoice({ ...voice, speed })} />
          </Field>
          {!remote && (
            <Toggle
              checked={vs.autoStart}
              onChange={(autoStart) => onVs({ ...vs, autoStart })}
              label="Démarrer VoiceStudio tout seul"
              hint="Quand MyIAStudio a besoin d'une voix, il lance VoiceStudio en arrière-plan, sans fenêtre. VoiceStudio s'arrête de lui-même après 10 minutes sans travail."
            />
          )}
          <div className="grid gap-3">
            <Toggle
              checked={vs.fallback}
              onChange={(f) => onVs({ ...vs, fallback: f })}
              label="Voix de secours ElevenLabs"
              hint="Si VoiceStudio n'est pas lancé au moment de générer, une voix ElevenLabs prend le relais pour toute la vidéo (il faut un compte ElevenLabs)."
            />
            {vs.fallback && fallback}
          </div>
          <Field label="Adresse de VoiceStudio" hint="À changer seulement si VoiceStudio tourne sur un autre ordinateur.">
            <Input
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              onBlur={() => url.trim() !== vs.url && onVs({ ...vs, url: url.trim() || DEFAULT_URL })}
              placeholder={DEFAULT_URL}
              spellCheck={false}
            />
          </Field>
          {(remote || keyInfo?.set) && (
            <Field
              label="Clé d'accès de ce VoiceStudio"
              hint={keyInfo?.set ? `Enregistrée (${keyInfo.masked}). Laisse vide puis enregistre pour la retirer.` : "Elle se crée dans VoiceStudio (accès à distance)."}
            >
              <div className="flex gap-2">
                <Input type="password" value={key} onChange={(e) => setKey(e.target.value)} placeholder="Clé d'accès" autoComplete="off" spellCheck={false} />
                <Button loading={busy} disabled={!key.trim() && !keyInfo?.set} onClick={saveKey}>
                  Enregistrer
                </Button>
              </div>
            </Field>
          )}
        </div>
      )}
    </div>
  );
}

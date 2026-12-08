// Voix : celles enregistrées dans VoiceStudio, le clonage, la conception par description et la galerie
// de voix prêtes à l'emploi.

import clsx from "clsx";
import { AudioLines, Check, Dices, Film, FileAudio, Library, Loader2, Mic, Pencil, Sparkles, Trash2, Users } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useNavigate } from "react-router";
import { Badge, Button, confirmAction, Field, IconButton, Input, Select, Textarea, toast } from "../../components/ui";
import {
  canClone,
  canDesignWith,
  CloneFields,
  DesignFields,
  designInstruct,
  designSuggestedName,
  EMPTY_CLONE,
  EMPTY_DESIGN,
  Gallery,
  NoDesignEngine,
  VS_DEFAULT_LABEL,
  type CloneDraft,
  type DesignDraft,
} from "../../components/VoiceStudio";
import { api, errorText } from "../../lib/api";
import type { AppSettings, VoiceSettings, VsTake, VsVoice } from "../../lib/types";
import { usePlayback, type Track } from "./player";
import { languageLabel, languageOptions, Panel, PlayPauseIcon, SectionHeader, setDraft, useAlive, useDraft, useVs } from "./shared";
import { EMPTY_SPEAK, SPEAK_DRAFT, type SpeakDraft } from "./Speak";

const BASE = "/voicestudio";

const kindLabel = (v: VsVoice) => (v.kind === "design" ? "conçue" : "clonée");

/** Voix utilisée pour les vidéos (Paramètres → Voix) : lecture et changement. */
function useVideoVoice() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  useEffect(() => {
    api
      .getSettings()
      .then(setSettings)
      .catch(() => {});
  }, []);
  const current = settings?.voice.provider === "voicestudio" ? settings.voice.voiceId : null;
  const use = useCallback(
    async (v: VsVoice) => {
      try {
        const s = settings ?? (await api.getSettings());
        const was = s.voice.provider === "voicestudio";
        const voice: VoiceSettings = {
          ...s.voice,
          provider: "voicestudio",
          voiceId: v.id,
          voiceName: v.name,
          modelId: was ? s.voice.modelId : "",
          speed: was ? s.voice.speed : 1,
        };
        setSettings(await api.saveSettings({ ...s, voice }));
        toast(`« ${v.name} » sera la voix de tes prochaines vidéos ✔`, "success");
      } catch (e) {
        toast(errorText(e), "danger");
      }
    },
    [settings],
  );
  return { current, use, settings };
}

/** Essai d'une voix enregistrée (phrase courte dans la langue des vidéos). */
function tryTrack(v: VsVoice, settings: AppSettings | null): Track {
  const base: VoiceSettings = settings?.voice ?? {
    provider: "voicestudio",
    voiceId: v.id,
    voiceName: v.name,
    modelId: "",
    stability: 0.5,
    similarityBoost: 0.75,
    style: 0,
    speed: 1,
    speakerBoost: true,
  };
  const keepEngine = base.provider === "voicestudio";
  return {
    key: `try:${v.id}`,
    title: v.name,
    meta: `Essai · voix ${kindLabel(v)}`,
    load: () => api.vsTry({ ...base, provider: "voicestudio", voiceId: v.id, voiceName: v.name, modelId: keepEngine ? base.modelId : "", speed: 1 }),
  };
}

function originalTrack(v: VsVoice): Track {
  return { key: `original:${v.id}`, title: v.name, meta: "Enregistrement d'origine", load: () => api.vsVoiceAudio(v.id) };
}

/** Ouvre « Parler » avec cette voix. */
function useSpeakWith() {
  const navigate = useNavigate();
  return (v: VsVoice) => {
    setDraft<SpeakDraft>(SPEAK_DRAFT, (d) => ({ ...(d ?? EMPTY_SPEAK), voice: `profile:${v.id}` }));
    navigate(`${BASE}/parler`);
  };
}

// ───────────────────────────── Mes voix ─────────────────────────────

export function MyVoices() {
  const { voices, reload } = useVs();
  const player = usePlayback();
  const navigate = useNavigate();
  const video = useVideoVoice();
  const speakWith = useSpeakWith();
  const [editing, setEditing] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [filter, setFilter] = useState("");

  const rename = async (v: VsVoice) => {
    const n = name.trim();
    setEditing(null);
    if (!n || n === v.name) return;
    setBusy(v.id);
    try {
      await api.vsRename(v.id, n);
      if (video.current === v.id && video.settings) {
        await api.saveSettings({ ...video.settings, voice: { ...video.settings.voice, voiceName: n } });
      }
      reload();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };
  const remove = async (v: VsVoice) => {
    const forVideos = video.current === v.id ? " Tes vidéos reprendront la voix par défaut de VoiceStudio." : "";
    if (!(await confirmAction(`Supprimer la voix « ${v.name} » de VoiceStudio ?${forVideos}`))) return;
    setBusy(v.id);
    try {
      await api.vsDelete(v.id);
      if (video.current === v.id && video.settings) {
        await api.saveSettings({ ...video.settings, voice: { ...video.settings.voice, voiceId: "default", voiceName: VS_DEFAULT_LABEL } });
      }
      toast(`Voix « ${v.name} » supprimée`, "success");
      reload();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };

  const q = filter.trim().toLowerCase();
  const shown = voices.filter((v) => !q || v.name.toLowerCase().includes(q) || v.description.toLowerCase().includes(q));

  return (
    <>
      <SectionHeader
        icon={<Users />}
        title="Mes voix"
        subtitle="Les voix enregistrées dans VoiceStudio : clonées d'après un enregistrement, conçues d'après une description ou ajoutées depuis la galerie."
        actions={
          <>
            <Button size="sm" onClick={() => navigate(`${BASE}/cloner`)} icon={<Mic className="size-3.5" />}>
              Cloner
            </Button>
            <Button size="sm" onClick={() => navigate(`${BASE}/concevoir`)} icon={<Sparkles className="size-3.5" />}>
              Concevoir
            </Button>
            <Button size="sm" onClick={() => navigate(`${BASE}/galerie`)} icon={<Library className="size-3.5" />}>
              Galerie
            </Button>
          </>
        }
      />

      {voices.length === 0 ? (
        <Panel>
          <div className="flex flex-col items-center gap-4 py-8 text-center">
            <p className="max-w-md text-[15px] leading-relaxed text-ink-2">
              Aucune voix pour l'instant. Commence par en cloner une, en concevoir une, ou en choisir une dans la galerie.
            </p>
            <div className="grid w-full max-w-2xl gap-3 sm:grid-cols-3">
              <StartCard icon={<Mic />} title="Cloner" text="Ta voix, d'après 10 à 30 secondes d'enregistrement." onClick={() => navigate(`${BASE}/cloner`)} />
              <StartCard icon={<Sparkles />} title="Concevoir" text="Une voix nouvelle, d'après une description." onClick={() => navigate(`${BASE}/concevoir`)} />
              <StartCard icon={<Library />} title="Galerie" text="Des centaines de voix prêtes à l'emploi." onClick={() => navigate(`${BASE}/galerie`)} />
            </div>
          </div>
        </Panel>
      ) : (
        <>
          {voices.length > 6 && (
            <div className="mb-4 w-72">
              <Input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Chercher une voix" />
            </div>
          )}
          <div className="grid gap-3 sm:grid-cols-2">
            {shown.map((v) => {
              const tryStatus = player.statusOf(`try:${v.id}`);
              const origStatus = player.statusOf(`original:${v.id}`);
              const lang = languageLabel(v.language);
              const forVideos = video.current === v.id;
              return (
                <div key={v.id} className={clsx("tile flex flex-col gap-3 rounded-3xl p-4", forVideos && "ring-1 ring-accent/45")}>
                  <div className="flex items-start gap-3">
                    <span
                      className={clsx(
                        "flex size-11 shrink-0 items-center justify-center rounded-2xl font-display text-[17px] font-semibold text-white",
                        v.kind === "design" ? "bg-gradient-to-br from-sky-400/80 to-violet-500/80" : "gradient-bg",
                      )}
                    >
                      {v.name.trim().charAt(0).toUpperCase() || "?"}
                    </span>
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
                        <p className="truncate text-[15px] font-semibold text-ink" title={v.name}>
                          {v.name}
                        </p>
                      )}
                      <div className="mt-1 flex flex-wrap items-center gap-1.5">
                        <Badge tone={v.kind === "design" ? "info" : "neutral"}>{kindLabel(v)}</Badge>
                        {lang && <Badge>{lang}</Badge>}
                        {forVideos && <Badge tone="success">voix des vidéos</Badge>}
                      </div>
                    </div>
                    {busy === v.id ? (
                      <Loader2 className="mt-1 size-4 animate-spin text-ink-3" />
                    ) : (
                      <div className="flex shrink-0">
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
                      </div>
                    )}
                  </div>
                  {v.description && <p className="line-clamp-2 text-xs leading-relaxed text-ink-3">{v.description}</p>}
                  <div className="mt-auto flex flex-wrap items-center gap-1.5">
                    <Button size="sm" variant="primary" onClick={() => player.toggle(tryTrack(v, video.settings))} icon={<PlayPauseIcon state={tryStatus} />}>
                      Essai
                    </Button>
                    {v.kind !== "design" && (
                      <IconButton label="Écouter l'enregistrement d'origine" className="border border-line" onClick={() => player.toggle(originalTrack(v))}>
                        {origStatus ? <PlayPauseIcon state={origStatus} /> : <FileAudio className="size-4" />}
                      </IconButton>
                    )}
                    <Button size="sm" variant="ghost" onClick={() => speakWith(v)} icon={<AudioLines className="size-3.5" />}>
                      Parler
                    </Button>
                    {!forVideos && (
                      <Button size="sm" variant="ghost" onClick={() => void video.use(v)} icon={<Film className="size-3.5" />}>
                        Pour mes vidéos
                      </Button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
          {shown.length === 0 && <p className="py-8 text-center text-[14px] text-ink-3">Aucune voix ne correspond.</p>}
        </>
      )}
    </>
  );
}

function StartCard({ icon, title, text, onClick }: { icon: ReactNode; title: string; text: string; onClick: () => void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="tile flex flex-col items-start gap-2 rounded-2xl p-4 text-left transition hover:bg-white/8 [&>span>svg]:size-[18px]"
    >
      <span className="flex size-9 items-center justify-center rounded-xl bg-accent/15 text-accent">{icon}</span>
      <span className="text-[14px] font-semibold text-ink">{title}</span>
      <span className="text-xs leading-relaxed text-ink-3">{text}</span>
    </button>
  );
}

/** Voix tout juste créée : essai, lecture d'un texte, choix pour les vidéos. */
function CreatedCard({ voice, onAgain, againLabel }: { voice: VsVoice; onAgain: () => void; againLabel: string }) {
  const player = usePlayback();
  const video = useVideoVoice();
  const speakWith = useSpeakWith();
  const status = player.statusOf(`try:${voice.id}`);
  return (
    <div className="animate-pop rounded-3xl border border-emerald-400/25 bg-emerald-400/[0.07] p-4">
      <p className="flex items-center gap-2 text-[15px] font-semibold text-ink">
        <Check className="size-4 text-emerald-300" /> Voix « {voice.name} » prête
      </p>
      <p className="mt-1 text-[13px] text-ink-2">Elle est rangée dans « Mes voix » et marche partout : Parler, Livre audio, Doublage, et tes vidéos.</p>
      <div className="mt-3 flex flex-wrap gap-2">
        <Button size="sm" variant="primary" onClick={() => player.toggle(tryTrack(voice, video.settings))} icon={<PlayPauseIcon state={status} />}>
          Écouter un essai
        </Button>
        <Button size="sm" onClick={() => speakWith(voice)} icon={<AudioLines className="size-3.5" />}>
          Parler avec cette voix
        </Button>
        {video.current !== voice.id && (
          <Button size="sm" onClick={() => void video.use(voice)} icon={<Film className="size-3.5" />}>
            Pour mes vidéos
          </Button>
        )}
        <Button size="sm" variant="ghost" onClick={onAgain}>
          {againLabel}
        </Button>
      </div>
    </div>
  );
}

// ───────────────────────────── Cloner ─────────────────────────────

export function Clone() {
  const { remember, reload } = useVs();
  const navigate = useNavigate();
  const [draft, setCloneDraft] = useDraft<CloneDraft>("clone", EMPTY_CLONE);
  const [busy, setBusy] = useState(false);
  const [created, setCreated] = useState<VsVoice | null>(null);

  const save = async () => {
    setBusy(true);
    try {
      const v = await api.vsClone(draft.name.trim(), draft.file, draft.transcript.trim());
      remember(v);
      reload();
      setCreated(v);
      setCloneDraft(EMPTY_CLONE);
      toast(`Voix « ${v.name} » clonée ✔`, "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <SectionHeader
        icon={<Mic />}
        title="Cloner une voix"
        subtitle="VoiceStudio imite la voix d'un enregistrement. Le clone parle ensuite toutes les langues du moteur, avec le timbre de la personne."
      />
      <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_300px]">
        <div className="grid content-start gap-4">
          {created && <CreatedCard voice={created} onAgain={() => setCreated(null)} againLabel="Cloner une autre voix" />}
          <Panel>
            <div className="grid gap-4">
              <CloneFields draft={draft} onChange={setCloneDraft} />
              <div className="flex justify-end">
                <Button variant="primary" loading={busy} disabled={!canClone(draft)} onClick={() => void save()} icon={<Mic className="size-4" />}>
                  {busy ? "Clonage en cours…" : "Cloner la voix"}
                </Button>
              </div>
            </div>
          </Panel>
        </div>
        <Panel title="Pour un clone réussi" className="self-start">
          <ul className="grid gap-2.5 text-[13px] leading-relaxed text-ink-2">
            <Tip>
              <strong className="text-ink">10 à 30 secondes</strong> de parole claire suffisent.
            </Tip>
            <Tip>Une seule personne qui parle, sans musique ni écho.</Tip>
            <Tip>Le ton de l'enregistrement se retrouve dans le clone : parle comme dans tes vidéos.</Tip>
            <Tip>Écrire ce qui est dit améliore un peu la ressemblance.</Tip>
            <Tip>
              Musique ou bruit derrière la voix ?{" "}
              <button type="button" className="text-accent underline-offset-2 hover:underline" onClick={() => navigate(`${BASE}/nettoyer`)}>
                Nettoie d'abord le son
              </button>
              .
            </Tip>
          </ul>
        </Panel>
      </div>
    </>
  );
}

function Tip({ children }: { children: ReactNode }) {
  return (
    <li className="flex gap-2">
      <Check className="mt-0.5 size-4 shrink-0 text-accent" />
      <span>{children}</span>
    </li>
  );
}

// ───────────────────────────── Concevoir ─────────────────────────────

interface DesignPlan extends DesignDraft {
  sample: string;
  language: string;
}

const DESIGN_SAMPLE = "Bonjour ! Voici à quoi ressemble ma voix. J'espère qu'elle vous plaira.";
const EMPTY_PLAN: DesignPlan = { ...EMPTY_DESIGN, sample: DESIGN_SAMPLE, language: "fr" };
const VERSIONS = 3;

interface Version {
  seed: number;
  take: VsTake | null;
  error: string | null;
}

const randomSeed = () => Math.floor(Math.random() * 2_000_000_000);

export function Design() {
  const { engines, active, remember, reload } = useVs();
  const player = usePlayback();
  const [plan, setPlan] = useDraft<DesignPlan>("design", EMPTY_PLAN);
  const [versions, setVersions] = useDraft<Version[]>("design-versions", []);
  const [saving, setSaving] = useState<number | null>(null);
  const alive = useAlive();
  // Versions en préparation (le travail continue si on change de page entre-temps).
  const trying = versions.some((v) => !v.take && !v.error);
  const [created, setCreated] = useState<VsVoice | null>(null);
  const canDesign = canDesignWith(engines);
  // Le moteur actif ne sait pas concevoir de voix : on prend le premier qui sait.
  const engine = active?.design ? "" : (engines.find((e) => e.design && e.available)?.id ?? "");
  const instruct = designInstruct(plan);
  const name = plan.name.trim() || designSuggestedName(plan) || "Ma voix";

  const trackOf = (v: Version, i: number): Track | null =>
    v.take && {
      key: `design:${v.seed}`,
      title: `${name} — version ${i + 1}`,
      meta: instruct,
      load: () => api.vsMedia(v.take?.audioPath ?? ""),
      download: { path: v.take.audioPath, name: `${name} (version ${i + 1})` },
    };

  const listen = async () => {
    setCreated(null);
    const seeds = Array.from({ length: VERSIONS }, randomSeed);
    setVersions(seeds.map((seed) => ({ seed, take: null, error: null })));
    // VoiceStudio fabrique une version à la fois : on les demande l'une après l'autre.
    for (let i = 0; i < seeds.length; i++) {
      try {
        const take = await api.vsSpeak({
          text: plan.sample.trim() || DESIGN_SAMPLE,
          voiceKind: "default",
          voiceId: "",
          engine,
          language: plan.language,
          speed: 1,
          seed: seeds[i],
          instruct,
        });
        const v: Version = { seed: seeds[i], take, error: null };
        setVersions((list) => list.map((x) => (x.seed === seeds[i] ? v : x)));
        if (i === 0 && alive.current) {
          const t = trackOf(v, 0);
          if (t) player.play(t);
        }
      } catch (e) {
        const error = errorText(e);
        setVersions((list) => list.map((x) => (x.seed === seeds[i] ? { ...x, error } : x)));
        if (i === 0) {
          toast(error, "danger");
          setVersions([]);
          break;
        }
      }
    }
  };

  const keep = async (v: Version, i: number) => {
    setSaving(i);
    try {
      const choice = { gender: plan.gender, age: plan.age, pitch: plan.pitch, whisper: plan.whisper, accent: plan.accent, seed: v.seed };
      const voice = await api.vsDesign(name, choice);
      remember(voice);
      reload();
      setCreated(voice);
      setVersions([]);
      setPlan((p) => ({ ...p, name: "" }));
      toast(`Voix « ${voice.name} » gardée ✔`, "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setSaving(null);
    }
  };

  return (
    <>
      <SectionHeader
        icon={<Sparkles />}
        title="Concevoir une voix"
        subtitle="Décris la voix : VoiceStudio en fabrique plusieurs versions. Écoute-les et garde celle qui te plaît, sans aucun enregistrement."
      />
      {!canDesign && (
        <div className="mb-5">
          <NoDesignEngine />
        </div>
      )}
      <div className="grid gap-5 xl:grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)]">
        <Panel title="Description">
          <div className="grid gap-4">
            <DesignFields draft={plan} onChange={(d) => setPlan((p) => ({ ...p, ...d }))} />
            <Field label="Phrase d'essai">
              <Textarea value={plan.sample} onChange={(e) => setPlan((p) => ({ ...p, sample: e.target.value }))} rows={2} maxLength={400} />
            </Field>
            <Field label="Langue de l'essai">
              <Select value={plan.language} onChange={(e) => setPlan((p) => ({ ...p, language: e.target.value }))} options={languageOptions("Détection automatique")} />
            </Field>
            <Button variant="primary" loading={trying} disabled={!canDesign || !instruct} onClick={() => void listen()} icon={<Dices className="size-4" />}>
              {versions.length ? `Écouter ${VERSIONS} nouvelles versions` : `Écouter ${VERSIONS} versions`}
            </Button>
          </div>
        </Panel>
        <div className="grid content-start gap-4">
          {created && <CreatedCard voice={created} onAgain={() => setCreated(null)} againLabel="Concevoir une autre voix" />}
          <Panel title="Versions">
            {versions.length === 0 ? (
              <p className="py-6 text-center text-[13px] leading-relaxed text-ink-3">
                Choisis le genre, l'âge et la hauteur,
                <br />
                puis écoute les versions proposées.
              </p>
            ) : (
              <div className="grid gap-2.5">
                {versions.map((v, i) => {
                  const track = trackOf(v, i);
                  const status = track ? player.statusOf(track.key) : undefined;
                  return (
                    <div key={v.seed} className={clsx("tile flex items-center gap-3 rounded-2xl p-3", status && "ring-1 ring-accent/40")}>
                      <IconButton
                        label={status === "playing" ? "Pause" : "Écouter"}
                        className="size-10 shrink-0 border border-line"
                        disabled={!track}
                        onClick={() => track && player.toggle(track)}
                      >
                        {v.take ? <PlayPauseIcon state={status} /> : v.error ? <span className="text-red-300">!</span> : <Loader2 className="size-4 animate-spin" />}
                      </IconButton>
                      <div className="min-w-0 flex-1">
                        <p className="text-[14px] font-medium text-ink">Version {i + 1}</p>
                        <p className="truncate text-xs text-ink-3">{v.error ? v.error : v.take ? "Prête" : "En préparation…"}</p>
                      </div>
                      <Button size="sm" variant="primary" disabled={!v.take || saving !== null} loading={saving === i} onClick={() => void keep(v, i)}>
                        Garder cette voix
                      </Button>
                    </div>
                  );
                })}
              </div>
            )}
          </Panel>
          <p className="px-1 text-xs leading-relaxed text-ink-3">
            La voix gardée sonne comme la version choisie. Pour une voix française très naturelle, le clonage d'un enregistrement donne en général un meilleur résultat.
          </p>
        </div>
      </div>
    </>
  );
}

// ───────────────────────────── Galerie ─────────────────────────────

export function GalleryPage() {
  const { remember, reload } = useVs();
  const navigate = useNavigate();
  return (
    <>
      <SectionHeader
        icon={<Library />}
        title="Galerie de voix"
        subtitle="Des centaines de voix prêtes à l'emploi. Écoute un extrait, puis ajoute celles qui te plaisent à tes voix."
        actions={
          <Button size="sm" onClick={() => navigate(`${BASE}/mes-voix`)} icon={<Users className="size-3.5" />}>
            Mes voix
          </Button>
        }
      />
      <Panel>
        <Gallery
          onAdded={(v) => {
            remember(v);
            reload();
            toast(`Voix « ${v.name} » ajoutée à tes voix ✔`, "success");
          }}
        />
      </Panel>
    </>
  );
}

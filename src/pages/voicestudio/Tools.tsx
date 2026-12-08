// Outils de VoiceStudio : changeur de voix, effets sonores, nettoyage d'un enregistrement et
// comparaison de deux voix sur le même texte.

import clsx from "clsx";
import { Eraser, Mic, RefreshCw, Repeat2, Scale, Sparkles, Waves } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useNavigate } from "react-router";
import { Button, Field, IconButton, Notice, Select, Slider, Spinner, Textarea, Toggle, toast } from "../../components/ui";
import { api, errorText } from "../../lib/api";
import { duration as fmtDuration } from "../../lib/format";
import type { VsOutput, VsSfxStatus, VsTake } from "../../lib/types";
import { usePlayback, type Track } from "./player";
import { takeTrack } from "./Speak";
import {
  engineOptions,
  exportMedia,
  FilePick,
  languageOptions,
  MEDIA_FILES,
  OutputCard,
  Panel,
  parseVoice,
  PlayPauseIcon,
  SectionHeader,
  useAlive,
  useDraft,
  useVs,
  voiceName,
  voiceOptions,
  type ToolResult,
} from "./shared";

const BASE = "/voicestudio";
const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;
const stem = (p: string) => fileName(p).replace(/\.[^.]+$/, "");

function outputTrack(r: ToolResult): Track {
  return {
    key: r.key,
    title: r.title,
    meta: r.output.duration ? fmtDuration(r.output.duration) : undefined,
    load: () => api.vsMedia(r.output.audioPath),
    download: { path: r.output.audioPath, name: r.title },
  };
}

/** Résultats d'un outil, gardés d'une page à l'autre ; le plus récent d'abord. */
function useResults(key: string) {
  const [results, setResults] = useDraft<ToolResult[]>(`${key}-results`, []);
  const [busy, setBusy] = useDraft(`${key}-busy`, false);
  const player = usePlayback();
  const alive = useAlive();
  /** Lance l'outil ; le résultat s'ajoute à la liste et s'écoute tout de suite. */
  const run = async (title: string, work: () => Promise<VsOutput>) => {
    setBusy(true);
    try {
      const output = await work();
      const r: ToolResult = { key: `${key}:${output.audioPath}:${Date.now()}`, title, output, at: Math.floor(Date.now() / 1000) };
      setResults((list) => [r, ...list].slice(0, 20));
      if (alive.current) player.play(outputTrack(r));
      return true;
    } catch (e) {
      toast(errorText(e), "danger");
      return false;
    } finally {
      setBusy(false);
    }
  };
  const list = results.length ? (
    <div className="mt-6 grid gap-2.5">
      <h2 className="px-1 font-display text-[15px] font-semibold">Résultats</h2>
      {results.map((r) => (
        <OutputCard
          key={r.key}
          result={r}
          status={player.statusOf(r.key)}
          onPlay={() => player.toggle(outputTrack(r))}
          onRemove={() => setResults((l) => l.filter((x) => x.key !== r.key))}
        />
      ))}
    </div>
  ) : null;
  return { busy, run, list };
}

/** Pas encore de voix enregistrée : comment en avoir une. */
function NeedVoice() {
  const navigate = useNavigate();
  return (
    <Notice tone="info" title="Il faut d'abord une voix enregistrée">
      <p>Clone ta voix, conçois-en une, ou ajoute-en une depuis la galerie : elle apparaîtra ici.</p>
      <div className="mt-2.5 flex flex-wrap gap-2">
        <Button size="sm" onClick={() => navigate(`${BASE}/cloner`)} icon={<Mic className="size-3.5" />}>
          Cloner une voix
        </Button>
        <Button size="sm" variant="ghost" onClick={() => navigate(`${BASE}/galerie`)}>
          Ouvrir la galerie
        </Button>
      </div>
    </Notice>
  );
}

// ───────────────────────────── Changeur de voix ─────────────────────────────

/** Formats acceptés par le changeur (les vidéos reviennent avec la nouvelle voix). */
const CONVERT_FILES = ["wav", "mp3", "m4a", "aac", "ogg", "flac", "mp4", "mov", "m4v", "mkv"];
const CONVERT_VIDEOS = ["mp4", "mov", "m4v", "mkv"];

export function Changer() {
  const { voices } = useVs();
  const [draft, setChangerDraft] = useDraft("changer", { path: "", voice: "", keepDelivery: false });
  const { busy, run, list } = useResults("changer");
  const voice = voices.some((v) => v.id === draft.voice) ? draft.voice : (voices[0]?.id ?? "");
  const isVideo = CONVERT_VIDEOS.includes(draft.path.split(".").pop()?.toLowerCase() ?? "");

  return (
    <>
      <SectionHeader
        icon={<Repeat2 />}
        title="Changeur de voix"
        subtitle="Les mêmes paroles, redites avec une autre voix. Marche aussi avec une vidéo : elle revient avec la nouvelle voix."
      />
      {voices.length === 0 ? (
        <NeedVoice />
      ) : (
        <Panel>
          <div className="grid gap-4 md:grid-cols-2">
            <Field label="Enregistrement ou vidéo">
              <FilePick value={draft.path} onChange={(path) => setChangerDraft({ ...draft, path })} extensions={CONVERT_FILES} kind="Enregistrement ou vidéo" />
            </Field>
            <Field label="Nouvelle voix">
              <Select
                value={voice}
                onChange={(e) => setChangerDraft({ ...draft, voice: e.target.value })}
                options={voices.map((v) => ({ value: v.id, label: v.name }))}
              />
            </Field>
          </div>
          <div className="mt-4 flex flex-wrap items-center justify-between gap-4">
            <Toggle
              checked={isVideo || draft.keepDelivery}
              disabled={isVideo}
              onChange={(keepDelivery) => setChangerDraft({ ...draft, keepDelivery })}
              label="Garder la façon de parler"
              hint={
                isVideo
                  ? "Toujours gardée pour une vidéo, pour rester calée sur l'image (demande le moteur CosyVoice dans VoiceStudio)."
                  : draft.keepDelivery
                    ? "Rythme et intonation d'origine, seul le timbre change (demande le moteur CosyVoice dans VoiceStudio)."
                    : "La nouvelle voix relit le texte, à la même durée."
              }
            />
            <Button
              variant="primary"
              loading={busy}
              disabled={!draft.path || !voice}
              onClick={() => void run(`${stem(draft.path)} → ${voiceName(voices, voice)}`, () => api.vsConvert(draft.path, voice, isVideo || draft.keepDelivery))}
              icon={<Repeat2 className="size-4" />}
            >
              {busy ? "Changement en cours…" : "Changer la voix"}
            </Button>
          </div>
        </Panel>
      )}
      {list}
    </>
  );
}

// ───────────────────────────── Effets sonores ─────────────────────────────

const SFX_EXAMPLES = ["rain on a window", "footsteps on gravel", "cinematic whoosh", "crowd applause", "door creaking open", "birds in a forest at dawn"];

function sfxBlocked(s: VsSfxStatus): string | null {
  if (s.available) return null;
  if (s.reasonCode === "old_version") return "Ta version de VoiceStudio ne fabrique pas encore d'effets sonores : mets-la à jour.";
  if (!s.supported || s.reasonCode === "host_unsupported") return "Les effets sonores demandent une carte graphique NVIDIA : cet ordinateur ne peut pas les fabriquer.";
  const size = s.downloadBytes ? ` (environ ${Math.max(1, Math.round(s.downloadBytes / 1e9))} Go à télécharger)` : "";
  return `Le modèle d'effets sonores n'est pas installé dans VoiceStudio${size}. Installe-le depuis VoiceStudio, puis clique sur « Revérifier ».`;
}

export function Effects() {
  const [status, setStatus] = useState<VsSfxStatus | null>(null);
  const [checking, setChecking] = useState(false);
  const [draft, setSfxDraft] = useDraft<{ prompt: string; seconds: number | null }>("sfx", { prompt: "", seconds: null });
  const { busy, run, list } = useResults("sfx");

  const check = useCallback(async () => {
    setChecking(true);
    try {
      setStatus(await api.vsSfxStatus());
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setChecking(false);
    }
  }, []);
  useEffect(() => void check(), [check]);

  const blocked = status && sfxBlocked(status);
  const seconds = draft.seconds ?? status?.defaultSeconds ?? 10;
  return (
    <>
      <SectionHeader
        icon={<Waves />}
        title="Effets sonores"
        subtitle="Décris un bruitage ou une ambiance : VoiceStudio le fabrique. Pour tes vidéos, tes podcasts ou tes livres audio."
      />
      {!status ? (
        <Spinner className="size-5" />
      ) : (
        <>
          {blocked && (
            <div className="mb-5">
              <Notice tone="warning" title="Effets sonores indisponibles">
                <p>{blocked}</p>
                <Button size="sm" className="mt-2.5" loading={checking} onClick={() => void check()} icon={<RefreshCw className="size-3.5" />}>
                  Revérifier
                </Button>
              </Notice>
            </div>
          )}
          <Panel className={clsx(blocked && "pointer-events-none opacity-55")}>
            <Field label="Description du son" hint="En anglais, c'est le plus fidèle.">
              <Textarea
                value={draft.prompt}
                onChange={(e) => setSfxDraft({ ...draft, prompt: e.target.value })}
                rows={3}
                maxLength={500}
                placeholder="Ex. rain on a tin roof, distant thunder"
              />
            </Field>
            <div className="mt-2.5 flex flex-wrap gap-2">
              {SFX_EXAMPLES.map((ex) => (
                <button
                  key={ex}
                  type="button"
                  onClick={() => setSfxDraft({ ...draft, prompt: ex })}
                  className="rounded-full border border-line bg-white/5 px-3 py-1 text-xs text-ink-2 transition hover:bg-white/10 hover:text-ink"
                >
                  {ex}
                </button>
              ))}
            </div>
            <div className="mt-4 flex flex-wrap items-end justify-between gap-4">
              <Field label="Durée" className="w-72">
                <Slider
                  value={seconds}
                  onChange={(v) => setSfxDraft({ ...draft, seconds: v })}
                  min={status.minSeconds}
                  max={status.maxSeconds}
                  step={1}
                  format={(v) => `${v} s`}
                />
              </Field>
              <Button
                variant="primary"
                loading={busy}
                disabled={!!blocked || !draft.prompt.trim()}
                onClick={() => void run(draft.prompt.trim(), () => api.vsSfx(draft.prompt, seconds, null))}
                icon={<Sparkles className="size-4" />}
              >
                {busy ? "Fabrication…" : "Fabriquer le son"}
              </Button>
            </div>
          </Panel>
        </>
      )}
      {list}
    </>
  );
}

// ───────────────────────────── Nettoyer un son ─────────────────────────────

export function Clean() {
  const [path, setPath] = useDraft("clean", "");
  const { busy, run, list } = useResults("clean");
  return (
    <>
      <SectionHeader
        icon={<Eraser />}
        title="Nettoyer un son"
        subtitle="Garde la voix, retire la musique et le bruit de fond. Idéal avant de cloner une voix, ou pour un enregistrement fait dehors."
      />
      <Panel>
        <div className="flex flex-wrap items-end gap-4">
          <Field label="Enregistrement ou vidéo" className="min-w-72 flex-1">
            <FilePick value={path} onChange={setPath} extensions={MEDIA_FILES} kind="Enregistrement ou vidéo" />
          </Field>
          <Button
            variant="primary"
            loading={busy}
            disabled={!path}
            onClick={() => void run(`${stem(path)} (voix seule)`, () => api.vsClean(path))}
            icon={<Eraser className="size-4" />}
          >
            {busy ? "Nettoyage…" : "Nettoyer"}
          </Button>
        </div>
        <p className="mt-3 text-xs leading-relaxed text-ink-3">
          Pour cloner la voix nettoyée : enregistre le résultat, puis choisis ce fichier dans « Cloner une voix ».
        </p>
      </Panel>
      {list}
    </>
  );
}

// ───────────────────────────── Comparer deux voix ─────────────────────────────

interface Side {
  voice: string;
  engine: string;
}

interface CompareDraft {
  text: string;
  language: string;
  a: Side;
  b: Side;
}

const COMPARE_TEXT = "Bonjour ! Je vais vous raconter une petite histoire. Écoutez bien, car la fin va vous surprendre.";

export function Compare() {
  const { voices, engines, active, catalog } = useVs();
  const player = usePlayback();
  const alive = useAlive();
  const [draft, setCompareDraft] = useDraft<CompareDraft>("compare", {
    text: COMPARE_TEXT,
    language: "fr",
    a: { voice: "default", engine: "" },
    b: { voice: voices[0] ? `profile:${voices[0].id}` : "default", engine: "" },
  });
  const [takes, setTakes] = useDraft<{ a: VsTake | null; b: VsTake | null }>("compare-takes", { a: null, b: null });
  const [busy, setBusy] = useDraft<"a" | "b" | null>("compare-busy", null);

  const engineOf = (s: Side) => (s.engine ? engines.find((e) => e.id === s.engine) : active);

  const compare = async () => {
    setTakes({ a: null, b: null });
    for (const side of ["a", "b"] as const) {
      setBusy(side);
      try {
        const s = draft[side];
        const take = await api.vsSpeak({ text: draft.text, ...parseVoice(s.voice), engine: s.engine, language: draft.language, speed: 1, seed: null, instruct: "" });
        setTakes((t) => ({ ...t, [side]: take }));
        if (side === "a" && alive.current) player.play(takeTrack(take, voices));
      } catch (e) {
        toast(errorText(e), "danger");
        break;
      }
    }
    setBusy(null);
  };

  const sideLabel = (s: Side) => {
    const { voiceKind, voiceId } = parseVoice(s.voice);
    const v = voiceKind === "profile" ? voiceName(voices, voiceId) : voiceKind === "preset" ? voiceId : "Voix par défaut";
    const e = engineOf(s);
    return e ? `${v} · ${e.name.replace(/\s*\(.*$/, "")}` : v;
  };

  return (
    <>
      <SectionHeader
        icon={<Scale />}
        title="Comparer deux voix"
        subtitle="Le même texte dit par deux voix, ou par deux moteurs. Écoute l'un puis l'autre pour garder le meilleur."
      />
      <Panel>
        <div className="grid gap-4">
          <div className="grid gap-4 md:grid-cols-[minmax(0,1fr)_220px]">
            <Field label="Texte">
              <Textarea value={draft.text} onChange={(e) => setCompareDraft({ ...draft, text: e.target.value })} rows={3} maxLength={2000} />
            </Field>
            <Field label="Langue">
              <Select
                value={draft.language}
                onChange={(e) => setCompareDraft({ ...draft, language: e.target.value })}
                options={languageOptions("Détection automatique")}
              />
            </Field>
          </div>
          <div className="grid gap-4 md:grid-cols-2">
            {(["a", "b"] as const).map((side) => {
              const s = draft[side];
              const take = takes[side];
              const track = take ? { ...takeTrack(take, voices), title: `${side.toUpperCase()} — ${sideLabel(s)}` } : null;
              const status = track ? player.statusOf(track.key) : undefined;
              return (
                <div key={side} className="tile grid gap-3 rounded-2xl p-4">
                  <p className="flex items-center gap-2 text-[14px] font-semibold text-ink">
                    <span className="flex size-6 items-center justify-center rounded-full bg-accent/20 text-xs text-accent">{side.toUpperCase()}</span>
                    Version {side.toUpperCase()}
                  </p>
                  <Field label="Voix">
                    <Select
                      value={s.voice}
                      onChange={(e) => setCompareDraft({ ...draft, [side]: { ...s, voice: e.target.value } })}
                      options={voiceOptions(voices, engineOf(s))}
                    />
                  </Field>
                  <Field label="Moteur">
                    <Select
                      value={s.engine}
                      onChange={(e) =>
                        setCompareDraft({ ...draft, [side]: { ...s, engine: e.target.value, voice: s.voice.startsWith("preset:") ? "default" : s.voice } })
                      }
                      options={engineOptions(engines, active, catalog?.status.engine ?? null)}
                    />
                  </Field>
                  <div className="flex items-center gap-2.5">
                    <IconButton
                      label={status === "playing" ? "Pause" : "Écouter"}
                      className="size-10 border border-line"
                      disabled={!track}
                      onClick={() => track && player.toggle(track)}
                    >
                      {busy === side ? <Spinner /> : <PlayPauseIcon state={status} />}
                    </IconButton>
                    <span className="min-w-0 flex-1 truncate text-xs text-ink-3">
                      {busy === side ? "En préparation…" : take ? `Prête${take.duration ? ` · ${fmtDuration(take.duration)}` : ""}` : "Pas encore écoutée"}
                    </span>
                    {take && (
                      <Button size="sm" variant="ghost" onClick={() => void exportMedia(take.audioPath, `Version ${side.toUpperCase()}`)}>
                        Enregistrer
                      </Button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
          <div className="flex justify-end">
            <Button variant="primary" loading={!!busy} disabled={!draft.text.trim()} onClick={() => void compare()} icon={<Scale className="size-4" />}>
              Comparer
            </Button>
          </div>
        </div>
      </Panel>
    </>
  );
}

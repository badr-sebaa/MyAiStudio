// Parler : un texte lu par une voix (page principale de VoiceStudio). Chaque lecture est rangée dans
// l'historique de VoiceStudio : écoute, favoris, reprise du texte, enregistrement du fichier.

import clsx from "clsx";
import { AudioLines, CornerUpLeft, Download, RefreshCw, Search, Star, Trash2, Wand2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Button, confirmAction, Field, IconButton, Input, Notice, Select, Slider, Spinner, Textarea, toast } from "../../components/ui";
import { api, errorText } from "../../lib/api";
import { duration as fmtDuration, relative } from "../../lib/format";
import type { VsTake, VsVoice } from "../../lib/types";
import { usePlayback, type Track } from "./player";
import {
  engineOptions,
  exportMedia,
  languageLabel,
  languageOptions,
  Panel,
  parseVoice,
  PlayPauseIcon,
  SectionHeader,
  useAlive,
  useDraft,
  useVs,
  voiceName,
  voiceOptions,
} from "./shared";

export const SPEAK_DRAFT = "speak";

export interface SpeakDraft {
  text: string;
  /** « default », « profile:<id> » ou « preset:<nom> ». */
  voice: string;
  engine: string;
  language: string;
  speed: number;
}

export const EMPTY_SPEAK: SpeakDraft = { text: "", voice: "default", engine: "", language: "", speed: 1 };

const MAX_CHARS = 20000;

const EXAMPLES = [
  "Bonjour et bienvenue ! Aujourd'hui, je vous montre trois astuces toutes simples pour gagner du temps chaque matin.",
  "Il était une fois, dans un village au bord de la mer, une petite fille qui collectionnait les coquillages.",
  "Dernière chance : l'offre se termine ce soir à minuit. Ne la ratez pas !",
];

const MODES: Record<string, string> = { design: "Voix décrite", convert: "Changeur de voix", sfx: "Effet sonore", clean: "Nettoyage" };

const speedLabel = (v: number) => `${v.toFixed(2).replace(".", ",")} ×`;

/** Voix d'une prise, en mots simples. */
function takeVoice(t: VsTake, voices: VsVoice[]) {
  if (MODES[t.mode]) return MODES[t.mode];
  return voiceName(voices, t.profileId);
}

function short(text: string, n: number) {
  const t = text.replace(/\s+/g, " ").trim();
  return t.length > n ? `${t.slice(0, n - 1)}…` : t;
}

export function takeTrack(t: VsTake, voices: VsVoice[]): Track {
  return {
    key: `take:${t.id}`,
    title: short(t.text, 70) || "Lecture",
    meta: [takeVoice(t, voices), t.duration ? fmtDuration(t.duration) : null].filter(Boolean).join(" · "),
    load: () => api.vsMedia(t.audioPath),
    download: { path: t.audioPath, name: short(t.text, 40) || "VoiceStudio" },
  };
}

export default function Speak() {
  const { voices, engines, active, catalog } = useVs();
  const player = usePlayback();
  const [draft, setDraft] = useDraft<SpeakDraft>(SPEAK_DRAFT, EMPTY_SPEAK);
  const [busy, setBusy] = useDraft("speak-busy", false);
  const alive = useAlive();

  const engine = draft.engine ? engines.find((e) => e.id === draft.engine) : active;
  const { voiceKind, voiceId } = parseVoice(draft.voice);

  // Voix supprimée, ou voix intégrée à un autre moteur : retour à la voix par défaut.
  useEffect(() => {
    const gone = (voiceKind === "profile" && !voices.some((v) => v.id === voiceId)) || (voiceKind === "preset" && !!engine && !engine.presets.includes(voiceId));
    if (gone) setDraft((d) => ({ ...d, voice: "default" }));
  }, [voiceKind, voiceId, voices, engine, setDraft]);

  const set = (patch: Partial<SpeakDraft>) => setDraft((d) => ({ ...d, ...patch }));
  const chars = draft.text.length;
  const tooLong = chars > MAX_CHARS;

  const history = useHistory();

  const generate = async () => {
    if (!draft.text.trim() || busy || tooLong) return;
    setBusy(true);
    try {
      const take = await api.vsSpeak({
        text: draft.text,
        voiceKind,
        voiceId,
        engine: draft.engine,
        language: draft.language,
        speed: draft.speed,
        seed: null,
        instruct: "",
      });
      history.add(take);
      if (alive.current) player.play(takeTrack(take, voices));
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <SectionHeader
        icon={<AudioLines />}
        title="Parler"
        subtitle="Écris un texte, choisis une voix : VoiceStudio le lit. Tout ce que tu fais lire est gardé dans l'historique, en bas de la page."
      />

      <Panel>
        <Textarea
          value={draft.text}
          onChange={(e) => set({ text: e.target.value })}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
              e.preventDefault();
              void generate();
            }
          }}
          placeholder="Écris ici le texte à faire lire…"
          rows={7}
          className="min-h-44 text-[15px]"
        />
        {!draft.text && (
          <div className="mt-2.5 flex flex-wrap gap-2">
            {EXAMPLES.map((ex) => (
              <button
                key={ex}
                type="button"
                onClick={() => set({ text: ex })}
                className="max-w-[300px] truncate rounded-full border border-line bg-white/5 px-3 py-1 text-xs text-ink-2 transition hover:bg-white/10 hover:text-ink"
              >
                {ex}
              </button>
            ))}
          </div>
        )}
        <div className="mt-5 grid gap-4">
          <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)_minmax(0,1fr)]">
            <Field
              className="sm:col-span-2 xl:col-span-1"
              label="Voix"
              hint={
                voiceKind === "profile" && engine && !engine.cloning
                  ? `${engine.name.replace(/\s*\(.*$/, "")} ne sait pas imiter une voix enregistrée : choisis un autre moteur.`
                  : undefined
              }
            >
              <Select value={draft.voice} onChange={(e) => set({ voice: e.target.value })} options={voiceOptions(voices, engine)} />
            </Field>
            <Field label="Langue">
              <Select value={draft.language} onChange={(e) => set({ language: e.target.value })} options={languageOptions("Détection automatique")} />
            </Field>
            <Field label="Moteur">
              <Select
                value={draft.engine}
                onChange={(e) => {
                  const next = e.target.value ? engines.find((x) => x.id === e.target.value) : active;
                  const keep = voiceKind !== "preset" || !!next?.presets.includes(voiceId);
                  set({ engine: e.target.value, voice: keep ? draft.voice : "default" });
                }}
                options={engineOptions(engines, active, catalog?.status.engine ?? null)}
              />
            </Field>
          </div>
          <div className="flex flex-wrap items-end gap-x-6 gap-y-3">
            <Field label="Vitesse" className="w-64">
              <Slider value={draft.speed} onChange={(speed) => set({ speed })} min={0.5} max={2} step={0.05} format={speedLabel} />
            </Field>
            <span className={clsx("pb-2 text-xs tabular-nums", tooLong ? "text-red-300" : "text-ink-3")}>
              {chars.toLocaleString("fr-FR")} / {MAX_CHARS.toLocaleString("fr-FR")} caractères
              {tooLong && " — pour un long texte, utilise « Livre audio »"}
            </span>
            <div className="ml-auto flex items-center gap-2">
              {draft.text && (
                <Button variant="ghost" onClick={() => set({ text: "" })} disabled={busy}>
                  Effacer
                </Button>
              )}
              <Button variant="primary" loading={busy} disabled={!draft.text.trim() || tooLong} onClick={() => void generate()} icon={<Wand2 className="size-4" />}>
                {busy ? "Lecture en préparation…" : "Faire lire"}
              </Button>
            </div>
          </div>
        </div>
      </Panel>

      <History history={history} onReuse={(t) => set({ text: t.text })} />
    </>
  );
}

// ───────────────────────────── Historique ─────────────────────────────

function useHistory() {
  const [takes, setTakes] = useDraft<VsTake[] | null>("speak-history", null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const load = useCallback(async () => {
    setLoading(true);
    try {
      setTakes(await api.vsHistory());
      setError(null);
    } catch (e) {
      setError(errorText(e));
      setTakes((t) => t ?? []);
    } finally {
      setLoading(false);
    }
  }, [setTakes]);
  useEffect(() => void load(), [load]);
  const add = useCallback((take: VsTake) => setTakes((list) => [take, ...(list ?? []).filter((t) => t.id !== take.id)]), [setTakes]);
  return { takes, error, loading, load, add, setTakes };
}

type HistoryState = ReturnType<typeof useHistory>;

function History({ history, onReuse }: { history: HistoryState; onReuse: (t: VsTake) => void }) {
  const { voices } = useVs();
  const player = usePlayback();
  const { takes, error, loading, load, setTakes } = history;
  const [starredOnly, setStarredOnly] = useState(false);
  const [query, setQuery] = useState("");

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (takes ?? []).filter((t) => (!starredOnly || t.starred) && (!q || t.text.toLowerCase().includes(q)));
  }, [takes, starredOnly, query]);

  const star = async (t: VsTake) => {
    const starred = !t.starred;
    setTakes((list) => list?.map((x) => (x.id === t.id ? { ...x, starred } : x)) ?? null);
    try {
      await api.vsHistoryStar(t.id, starred);
    } catch (e) {
      setTakes((list) => list?.map((x) => (x.id === t.id ? { ...x, starred: !starred } : x)) ?? null);
      toast(errorText(e), "danger");
    }
  };
  const remove = async (t: VsTake) => {
    try {
      await api.vsHistoryDelete(t.id);
      setTakes((list) => list?.filter((x) => x.id !== t.id) ?? null);
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };
  const clear = async () => {
    if (!(await confirmAction("Effacer tout l'historique de VoiceStudio, favoris compris ? Les fichiers audio sont supprimés."))) return;
    try {
      await api.vsHistoryClear();
      player.close();
      setTakes([]);
      toast("Historique effacé", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  const count = takes?.length ?? 0;
  return (
    <Panel
      className="mt-6"
      title={<span className="flex items-center gap-2">Historique {count > 0 && <span className="text-[13px] font-normal text-ink-3">{count}</span>}</span>}
      actions={
        <div className="flex items-center gap-2">
          <div className="segmented flex rounded-full p-0.5 text-[13px]">
            {[
              { v: false, label: "Tout" },
              { v: true, label: "Favoris" },
            ].map((o) => (
              <button
                key={o.label}
                type="button"
                onClick={() => setStarredOnly(o.v)}
                className={clsx("h-7 rounded-full px-3 font-medium transition", starredOnly === o.v ? "pill-active text-ink" : "text-ink-3 hover:text-ink")}
              >
                {o.label}
              </button>
            ))}
          </div>
          <div className="relative w-52">
            <Search className="pointer-events-none absolute top-1/2 left-3 size-3.5 -translate-y-1/2 text-ink-3" />
            <Input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Chercher un texte" className="h-8 pl-8 text-[13px]" />
          </div>
          <IconButton label="Actualiser" onClick={() => void load()} disabled={loading}>
            <RefreshCw className={clsx("size-4", loading && "animate-spin")} />
          </IconButton>
          <IconButton label="Tout effacer" onClick={() => void clear()} disabled={!count} className="hover:text-red-300">
            <Trash2 className="size-4" />
          </IconButton>
        </div>
      }
    >
      {error && <Notice tone="danger">{error}</Notice>}
      {takes === null ? (
        <div className="flex justify-center py-8">
          <Spinner className="size-5" />
        </div>
      ) : shown.length === 0 ? (
        <p className="py-8 text-center text-[14px] text-ink-3">
          {count === 0 ? "Rien pour l'instant : ce que tu fais lire apparaît ici." : starredOnly ? "Aucun favori." : "Aucune lecture ne correspond."}
        </p>
      ) : (
        <ul className="-mx-2 grid">
          {shown.map((t) => {
            const status = player.statusOf(`take:${t.id}`);
            const lang = languageLabel(t.language);
            return (
              <li key={t.id} className={clsx("group flex items-center gap-3 rounded-2xl px-2 py-2.5 transition hover:bg-white/5", status && "bg-white/5")}>
                <IconButton
                  label={status === "playing" ? "Pause" : "Écouter"}
                  className="size-10 shrink-0 border border-line"
                  onClick={() => player.toggle(takeTrack(t, voices))}
                >
                  <PlayPauseIcon state={status} />
                </IconButton>
                <div className="min-w-0 flex-1">
                  <p className="line-clamp-2 text-[14px] leading-snug text-ink" title={t.text}>
                    {t.text || <span className="text-ink-3">(sans texte)</span>}
                  </p>
                  <p className="mt-0.5 truncate text-xs text-ink-3">
                    {[takeVoice(t, voices), lang, t.duration ? fmtDuration(t.duration) : null, t.createdAt ? relative(t.createdAt) : null].filter(Boolean).join(" · ")}
                  </p>
                </div>
                <div className="flex shrink-0 items-center gap-0.5">
                  <IconButton
                    label={t.starred ? "Retirer des favoris" : "Ajouter aux favoris"}
                    onClick={() => void star(t)}
                    className={clsx(t.starred && "text-amber-300 hover:text-amber-200")}
                  >
                    <Star className={clsx("size-4", t.starred && "fill-current")} />
                  </IconButton>
                  <span className="flex items-center gap-0.5 opacity-0 transition group-focus-within:opacity-100 group-hover:opacity-100">
                    {t.text && (
                      <IconButton label="Reprendre ce texte" onClick={() => onReuse(t)}>
                        <CornerUpLeft className="size-4" />
                      </IconButton>
                    )}
                    <IconButton label="Enregistrer le fichier" onClick={() => void exportMedia(t.audioPath, short(t.text, 40) || "VoiceStudio")}>
                      <Download className="size-4" />
                    </IconButton>
                    <IconButton label="Supprimer" onClick={() => void remove(t)} className="hover:text-red-300">
                      <Trash2 className="size-4" />
                    </IconButton>
                  </span>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </Panel>
  );
}

// Doublage : une vidéo (ou un enregistrement) redite dans une autre langue, avec la voix d'origine de
// chaque personne. Le fichier doublé est rangé dans « VoiceStudio/Doublages ».

import clsx from "clsx";
import { ArrowRight, Clapperboard, Rocket } from "lucide-react";
import { useEffect, useState } from "react";
import { Button, Field, Select, Toggle, toast } from "../../components/ui";
import { api, errorText } from "../../lib/api";
import type { VsDubRequest } from "../../lib/types";
import { FilePick, JobList, languageLabel, languageOptions, MEDIA_FILES, Panel, SectionHeader, useDraft, useVs, VS_LANGUAGES } from "./shared";

interface DubDraft {
  path: string;
  source: string;
  target: string;
  /** « original » (voix de chaque personne) ou l'identifiant d'une voix enregistrée. */
  voice: string;
  translator: VsDubRequest["translator"];
  keepBackground: boolean;
  speakers: number;
}

const EMPTY_DUB: DubDraft = { path: "", source: "", target: "en", voice: "original", translator: "ai", keepBackground: true, speakers: 0 };

const TRANSLATORS = [
  { value: "ai" as const, label: "IA de MyIAStudio", hint: "L'IA de tes scripts traduit en gardant des phrases aussi longues que l'original." },
  { value: "voicestudio" as const, label: "VoiceStudio", hint: "Traduction faite par VoiceStudio, sur ton ordinateur." },
];

/** Fournisseurs d'IA capables de traduire (ceux de « Script et idée de vidéo »). */
const AI_KEYS = ["anthropic", "openai", "gemini"];

const STEPS = ["Séparation de la voix et du fond", "Transcription des répliques", "Traduction", "Lecture avec les voix", "Montage du fichier final"];

export default function Dub() {
  const { voices, jobs, reloadJobs } = useVs();
  const [draft, setDubDraft] = useDraft<DubDraft>("dub", EMPTY_DUB);
  const [starting, setStarting] = useState(false);
  /** Une clé d'IA est enregistrée (null : pas encore vérifié). Sans clé, VoiceStudio traduit. */
  const [aiReady, setAiReady] = useState<boolean | null>(null);
  const set = (patch: Partial<DubDraft>) => setDubDraft((d) => ({ ...d, ...patch }));
  const same = !!draft.source && draft.source === draft.target;
  const translator = aiReady === false ? "voicestudio" : draft.translator;

  useEffect(() => {
    api
      .listSecrets()
      .then((secrets) => setAiReady(secrets.some((s) => s.set && AI_KEYS.includes(s.name))))
      .catch(() => setAiReady(null));
  }, []);

  useEffect(() => {
    if (draft.voice !== "original" && !voices.some((v) => v.id === draft.voice)) setDubDraft((d) => ({ ...d, voice: "original" }));
  }, [draft.voice, voices, setDubDraft]);

  const start = async () => {
    setStarting(true);
    try {
      await api.vsDubStart({
        path: draft.path,
        target: draft.target,
        source: draft.source,
        voiceId: draft.voice === "original" ? "" : draft.voice,
        translator,
        keepBackground: draft.keepBackground,
        speakers: draft.speakers,
      });
      reloadJobs();
      toast("Doublage lancé : tu peux continuer à utiliser MyIAStudio pendant ce temps.", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setStarting(false);
    }
  };

  return (
    <>
      <SectionHeader
        icon={<Clapperboard />}
        title="Doublage"
        subtitle="Une vidéo redite dans une autre langue, avec la voix de chaque personne. Le décor sonore (musique, bruits) est gardé."
      />
      <div className="grid gap-5 xl:grid-cols-[minmax(0,1fr)_300px]">
        <Panel>
          <div className="grid gap-4">
            <Field label="Vidéo ou enregistrement">
              <FilePick
                value={draft.path}
                onChange={(path) => set({ path })}
                extensions={MEDIA_FILES}
                kind="Vidéo ou enregistrement"
                placeholder="Aucune vidéo choisie"
              />
            </Field>
            <div className="grid items-end gap-3 sm:grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)]">
              <Field label="Langue parlée">
                <Select value={draft.source} onChange={(e) => set({ source: e.target.value })} options={languageOptions("Détection automatique")} />
              </Field>
              <ArrowRight className="mb-3 hidden size-4 text-ink-3 sm:block" />
              <Field label="Langue du doublage">
                <Select value={draft.target} onChange={(e) => set({ target: e.target.value })} options={VS_LANGUAGES.map((l) => ({ value: l.code, label: l.label }))} />
              </Field>
            </div>
            {same && <p className="-mt-2 text-xs text-amber-200/90">Même langue : les répliques seront relues sans traduction (pratique pour changer de voix).</p>}
            <Field
              label="Voix"
              hint={
                draft.voice === "original" ? "Chaque personne garde son timbre de voix, dans la nouvelle langue." : "Toutes les répliques sont dites avec cette voix."
              }
            >
              <Select
                value={draft.voice}
                onChange={(e) => set({ voice: e.target.value })}
                options={[{ value: "original", label: "Voix d'origine de chaque personne" }, ...voices.map((v) => ({ value: v.id, label: v.name }))]}
              />
            </Field>
            <Field
              label="Traduction"
              hint={
                aiReady === false
                  ? "Aucune clé d'IA dans les Paramètres : VoiceStudio traduit, sur ton ordinateur."
                  : TRANSLATORS.find((t) => t.value === translator)?.hint
              }
            >
              <div className="segmented grid grid-cols-2 rounded-xl p-1 text-[13px]">
                {TRANSLATORS.map((t) => (
                  <button
                    key={t.value}
                    type="button"
                    disabled={same || (t.value === "ai" && aiReady === false)}
                    onClick={() => set({ translator: t.value })}
                    className={clsx(
                      "h-8 rounded-lg font-medium transition disabled:opacity-50",
                      translator === t.value ? "pill-active text-ink" : "text-ink-3 hover:text-ink",
                    )}
                  >
                    {t.label}
                  </button>
                ))}
              </div>
            </Field>
            <div className="grid gap-4 sm:grid-cols-[minmax(0,1fr)_200px] sm:items-start">
              <Toggle
                checked={draft.keepBackground}
                onChange={(keepBackground) => set({ keepBackground })}
                label="Garder la musique et les bruits"
                hint="Seules les voix sont remplacées."
              />
              <Field label="Personnes qui parlent">
                <Select
                  value={String(draft.speakers)}
                  onChange={(e) => set({ speakers: Number(e.target.value) })}
                  options={[
                    { value: "0", label: "Automatique" },
                    ...[1, 2, 3, 4, 5, 6].map((n) => ({ value: String(n), label: n === 1 ? "1 personne" : `${n} personnes` })),
                  ]}
                />
              </Field>
            </div>
            <div className="flex justify-end">
              <Button variant="primary" loading={starting} disabled={!draft.path || !draft.target} onClick={() => void start()} icon={<Rocket className="size-4" />}>
                Lancer le doublage
              </Button>
            </div>
          </div>
        </Panel>
        <Panel title="Comment ça marche" className="self-start">
          <ol className="grid gap-3">
            {STEPS.map((s, i) => (
              <li key={s} className="flex items-center gap-3 text-[13px] text-ink-2">
                <span className="flex size-6 shrink-0 items-center justify-center rounded-full bg-accent/15 text-xs font-semibold text-accent">{i + 1}</span>
                {s}
              </li>
            ))}
          </ol>
          <p className="mt-4 text-xs leading-relaxed text-ink-3">
            Tout se fait sur ton ordinateur. Compte quelques minutes par minute de vidéo (bien moins avec une carte graphique). Le fichier arrive dans «
            VoiceStudio/Doublages »{draft.target ? `, nommé « … (${draft.target.toUpperCase()}) »` : ""}.
          </p>
          {draft.source && draft.target && !same && (
            <p className="mt-2 text-xs text-ink-3">
              {languageLabel(draft.source)} → {languageLabel(draft.target)}
            </p>
          )}
        </Panel>
      </div>
      <JobList jobs={jobs} kind="dub" empty="Les doublages s'affichent ici, avec chaque étape en direct." onChanged={reloadJobs} />
    </>
  );
}

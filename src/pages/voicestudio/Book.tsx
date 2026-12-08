// Livre audio : un long texte (ou un livre importé) lu chapitre par chapitre par VoiceStudio, rangé en
// M4B (avec chapitres) ou en MP3 dans le dossier « VoiceStudio/Livres audio ».

import clsx from "clsx";
import { BookOpen, FileUp, Rocket } from "lucide-react";
import { useEffect, useState } from "react";
import { Button, Field, Input, Select, Spinner, Textarea, Toggle, toast } from "../../components/ui";
import { api, errorText, pickFiles } from "../../lib/api";
import type { VsBookPlan } from "../../lib/types";
import { JobList, languageOptions, Panel, parseVoice, SectionHeader, useDraft, useVs, voiceOptions } from "./shared";

interface BookDraft {
  title: string;
  author: string;
  text: string;
  /** « default » ou « profile:<id> ». */
  voice: string;
  language: string;
  format: "m4b" | "mp3";
  master: boolean;
}

const EMPTY_BOOK: BookDraft = { title: "", author: "", text: "", voice: "default", language: "fr", format: "m4b", master: true };

/** Environ 900 caractères par minute d'écoute (débit d'une lecture posée). */
function listening(chars: number) {
  const min = Math.max(1, Math.round(chars / 900));
  if (min < 60) return `${min} min`;
  return `${Math.floor(min / 60)} h ${String(min % 60).padStart(2, "0")}`;
}

const FORMATS = [
  { value: "m4b" as const, label: "M4B", hint: "Livre audio avec chapitres (Apple Livres, applis de livres audio)." },
  { value: "mp3" as const, label: "MP3", hint: "Un seul fichier, lisible partout." },
];

export default function Book() {
  const { voices, jobs, reloadJobs } = useVs();
  const [draft, setBookDraft] = useDraft<BookDraft>("book", EMPTY_BOOK);
  const [plan, setPlan] = useState<VsBookPlan | null>(null);
  const [planning, setPlanning] = useState(false);
  const [importing, setImporting] = useState(false);
  const [starting, setStarting] = useState(false);
  const set = (patch: Partial<BookDraft>) => setBookDraft((d) => ({ ...d, ...patch }));
  const running = jobs.some((j) => j.kind === "book" && j.status === "running");

  // Voix supprimée entre-temps : retour à la voix par défaut.
  const { voiceId } = parseVoice(draft.voice);
  useEffect(() => {
    if (voiceId && !voices.some((v) => v.id === voiceId)) setBookDraft((d) => ({ ...d, voice: "default" }));
  }, [voiceId, voices, setBookDraft]);

  // Aperçu des chapitres (sans rien fabriquer), un instant après la dernière frappe.
  useEffect(() => {
    if (!draft.text.trim()) {
      setPlan(null);
      return;
    }
    let cancelled = false;
    setPlanning(true);
    const t = setTimeout(() => {
      api
        .vsBookPlan(draft.text)
        .then((p) => !cancelled && setPlan(p))
        .catch(() => !cancelled && setPlan(null))
        .finally(() => !cancelled && setPlanning(false));
    }, 700);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [draft.text]);

  const importFile = async () => {
    const [path] = await pickFiles({ filters: [{ name: "Livre (EPUB, PDF, texte)", extensions: ["epub", "pdf", "txt", "md"] }] });
    if (!path) return;
    setImporting(true);
    try {
      const book = await api.vsBookImport(path);
      const name = (path.split(/[\\/]/).pop() ?? "").replace(/\.[^.]+$/, "");
      setBookDraft((d) => ({ ...d, text: book.text, title: d.title.trim() ? d.title : name }));
      toast(book.chapters > 1 ? `${book.chapters} chapitres trouvés ✔` : "Texte importé ✔", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setImporting(false);
    }
  };

  const start = async () => {
    setStarting(true);
    try {
      await api.vsBookStart({
        title: draft.title.trim(),
        author: draft.author.trim(),
        text: draft.text,
        voiceId,
        language: draft.language,
        format: draft.format,
        master: draft.master,
      });
      reloadJobs();
      toast("Livre audio lancé : tu peux continuer à utiliser MyIAStudio pendant ce temps.", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setStarting(false);
    }
  };

  const chapters = plan?.chapters ?? [];
  return (
    <>
      <SectionHeader
        icon={<BookOpen />}
        title="Livre audio"
        subtitle="Colle un texte ou importe un livre (EPUB, PDF, TXT) : VoiceStudio le lit chapitre par chapitre et fabrique le livre audio, prêt à écouter."
      />
      <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_310px]">
        <Panel
          className="self-start"
          title="Texte"
          actions={
            <Button size="sm" loading={importing} onClick={() => void importFile()} icon={<FileUp className="size-3.5" />}>
              Importer un livre
            </Button>
          }
        >
          <div className="grid gap-3">
            <div className="grid gap-3 sm:grid-cols-2">
              <Field label="Titre">
                <Input value={draft.title} onChange={(e) => set({ title: e.target.value })} placeholder="Ex. Mon premier roman" maxLength={120} />
              </Field>
              <Field label="Auteur (facultatif)">
                <Input value={draft.author} onChange={(e) => set({ author: e.target.value })} placeholder="Ex. Camille Martin" maxLength={120} />
              </Field>
            </div>
            <Field label="Texte du livre" hint="Une ligne qui commence par « # » ouvre un nouveau chapitre (ex. « # Chapitre 1 »).">
              <Textarea
                value={draft.text}
                onChange={(e) => set({ text: e.target.value })}
                rows={16}
                placeholder={"# Chapitre 1\nIl était une fois…\n\n# Chapitre 2\n…"}
                className="min-h-80 font-[450] text-[14px]"
              />
            </Field>
          </div>
        </Panel>

        <div className="grid content-start gap-4">
          <Panel title="Réglages">
            <div className="grid gap-4">
              <Field label="Voix">
                <Select value={draft.voice} onChange={(e) => set({ voice: e.target.value })} options={voiceOptions(voices, undefined, { presets: false })} />
              </Field>
              <Field label="Langue du livre">
                <Select value={draft.language} onChange={(e) => set({ language: e.target.value })} options={languageOptions("Détection automatique")} />
              </Field>
              <Field label="Format" hint={FORMATS.find((f) => f.value === draft.format)?.hint}>
                <div className="segmented grid grid-cols-2 rounded-xl p-1 text-[13px]">
                  {FORMATS.map((f) => (
                    <button
                      key={f.value}
                      type="button"
                      onClick={() => set({ format: f.value })}
                      className={clsx("h-8 rounded-lg font-medium transition", draft.format === f.value ? "pill-active text-ink" : "text-ink-3 hover:text-ink")}
                    >
                      {f.label}
                    </button>
                  ))}
                </div>
              </Field>
              <Toggle
                checked={draft.master}
                onChange={(master) => set({ master })}
                label="Son aux normes des livres audio"
                hint="Volume régulier, comme demandé par Audible et les autres plateformes."
              />
            </div>
          </Panel>

          <Panel title="Aperçu">
            {!draft.text.trim() ? (
              <p className="text-[13px] text-ink-3">Le nombre de chapitres et la durée d'écoute s'affichent ici.</p>
            ) : planning && !plan ? (
              <Spinner />
            ) : plan ? (
              <div className="grid gap-3">
                <div className="grid grid-cols-2 gap-2 text-center">
                  <Stat value={String(Math.max(1, chapters.length))} label={chapters.length > 1 ? "chapitres" : "chapitre"} />
                  <Stat value={`≈ ${listening(plan.chars)}`} label="d'écoute" />
                </div>
                {chapters.length > 1 && (
                  <ol className="grid max-h-56 gap-1 overflow-y-auto pr-1 text-[13px]">
                    {chapters.map((c, i) => (
                      <li key={i} className="flex items-baseline gap-2 text-ink-2">
                        <span className="w-5 shrink-0 text-right text-xs text-ink-3 tabular-nums">{i + 1}</span>
                        <span className="min-w-0 flex-1 truncate">{c.title || `Chapitre ${i + 1}`}</span>
                        <span className="shrink-0 text-xs text-ink-3">{listening(c.chars)}</span>
                      </li>
                    ))}
                  </ol>
                )}
              </div>
            ) : (
              <p className="text-[13px] text-ink-3">Aperçu indisponible pour l'instant.</p>
            )}
          </Panel>

          <Button
            variant="primary"
            loading={starting}
            disabled={!draft.text.trim() || running}
            onClick={() => void start()}
            icon={<Rocket className="size-4" />}
            className="w-full"
          >
            Fabriquer le livre audio
          </Button>
          {running && <p className="-mt-2 text-center text-xs text-ink-3">Un livre audio est déjà en cours de fabrication.</p>}
        </div>
      </div>

      <JobList
        jobs={jobs}
        kind="book"
        empty="Les livres audio fabriqués s'affichent ici, avec leur avancement. Ils sont rangés dans « VoiceStudio/Livres audio »."
        onChanged={reloadJobs}
      />
    </>
  );
}

function Stat({ value, label }: { value: string; label: string }) {
  return (
    <div className="rounded-2xl bg-white/5 px-2 py-2.5">
      <p className="font-display text-[18px] font-semibold text-ink tabular-nums">{value}</p>
      <p className="text-xs text-ink-3">{label}</p>
    </div>
  );
}

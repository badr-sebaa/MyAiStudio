// Transcrire : le texte d'une vidéo ou d'un enregistrement, minuté, avec les personnes qui parlent en
// option. Copie, ou enregistrement en texte (.txt) et en sous-titres (.srt, .vtt).

import clsx from "clsx";
import { Captions, FileText, ScrollText } from "lucide-react";
import { useMemo } from "react";
import { Badge, Button, CopyButton, Field, Notice, Select, Toggle, toast } from "../../components/ui";
import { api, errorText, pickSavePath } from "../../lib/api";
import { duration as fmtDuration } from "../../lib/format";
import type { VsFileTranscript, VsTranscriptLine } from "../../lib/types";
import { FilePick, languageLabel, languageOptions, MEDIA_FILES, Panel, SectionHeader, useDraft } from "./shared";

interface TranscribeDraft {
  path: string;
  language: string;
  speakers: boolean;
}

const EMPTY_TRANSCRIBE: TranscribeDraft = { path: "", language: "", speakers: false };

interface Result {
  name: string;
  transcript: VsFileTranscript;
}

const pad = (n: number, w = 2) => String(n).padStart(w, "0");

function stamp(t: number, sep: "," | ".") {
  const ms = Math.max(0, Math.round(t * 1000));
  return `${pad(Math.floor(ms / 3_600_000))}:${pad(Math.floor(ms / 60_000) % 60)}:${pad(Math.floor(ms / 1000) % 60)}${sep}${pad(ms % 1000, 3)}`;
}

function clock(t: number) {
  const s = Math.max(0, Math.floor(t));
  return s >= 3600 ? `${Math.floor(s / 3600)}:${pad(Math.floor(s / 60) % 60)}:${pad(s % 60)}` : `${Math.floor(s / 60)}:${pad(s % 60)}`;
}

/** « SPEAKER_00 », « Speaker 1 »… → « Personne 1 », dans l'ordre d'apparition. */
function speakerNames(lines: VsTranscriptLine[]) {
  const names = new Map<string, string>();
  for (const l of lines) if (l.speaker && !names.has(l.speaker)) names.set(l.speaker, `Personne ${names.size + 1}`);
  return names;
}

function toText(t: VsFileTranscript, names: Map<string, string>) {
  if (names.size < 2) return t.text.trim();
  const out: string[] = [];
  let who = "";
  for (const l of t.lines) {
    const name = (l.speaker && names.get(l.speaker)) || "";
    if (name && name !== who) {
      out.push(`${out.length ? "\n" : ""}${name} :`);
      who = name;
    }
    out.push(l.text);
  }
  return out.join("\n");
}

function toSubtitles(lines: VsTranscriptLine[], names: Map<string, string>, vtt: boolean) {
  const who = (l: VsTranscriptLine) => (names.size > 1 && l.speaker ? `${names.get(l.speaker)} : ` : "");
  const cues = lines.map((l, i) => {
    const time = `${stamp(l.start, vtt ? "." : ",")} --> ${stamp(Math.max(l.end, l.start + 0.5), vtt ? "." : ",")}`;
    return vtt ? `${time}\n${who(l)}${l.text}` : `${i + 1}\n${time}\n${who(l)}${l.text}`;
  });
  return `${vtt ? "WEBVTT\n\n" : ""}${cues.join("\n\n")}\n`;
}

const SPEAKER_TONES = ["text-violet-300", "text-sky-300", "text-emerald-300", "text-amber-300", "text-rose-300", "text-cyan-300"];

export default function Transcribe() {
  const [draft, setTranscribeDraft] = useDraft<TranscribeDraft>("transcribe", EMPTY_TRANSCRIBE);
  const [result, setResult] = useDraft<Result | null>("transcribe-result", null);
  const [busy, setBusy] = useDraft("transcribe-busy", false);
  const set = (patch: Partial<TranscribeDraft>) => setTranscribeDraft((d) => ({ ...d, ...patch }));

  const run = async () => {
    setBusy(true);
    try {
      const transcript = await api.vsTranscribeFile(draft.path, { language: draft.language, speakers: draft.speakers });
      const name = (draft.path.split(/[\\/]/).pop() ?? "Transcription").replace(/\.[^.]+$/, "");
      setResult({ name, transcript });
      if (!transcript.text.trim()) toast("Aucune parole trouvée dans ce fichier.", "warning");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  const t = result?.transcript;
  const names = useMemo(() => speakerNames(t?.lines ?? []), [t]);
  const fullText = useMemo(() => (t ? toText(t, names) : ""), [t, names]);

  const save = async (ext: "txt" | "srt" | "vtt") => {
    if (!t || !result) return;
    const dest = await pickSavePath({ defaultPath: `${result.name}.${ext}`, filters: [{ name: ext === "txt" ? "Texte" : "Sous-titres", extensions: [ext] }] });
    if (!dest) return;
    try {
      await api.vsSaveText(dest, ext === "txt" ? fullText : toSubtitles(t.lines, names, ext === "vtt"));
      toast("Fichier enregistré ✔", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  return (
    <>
      <SectionHeader
        icon={<FileText />}
        title="Transcrire"
        subtitle="Le texte d'une vidéo ou d'un enregistrement, avec le minutage de chaque phrase. Pratique pour des sous-titres, un article ou une description."
      />
      <Panel>
        <div className="grid gap-4 md:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)] md:items-start">
          <Field label="Vidéo ou enregistrement">
            <FilePick value={draft.path} onChange={(path) => set({ path })} extensions={MEDIA_FILES} kind="Vidéo ou enregistrement" />
          </Field>
          <Field label="Langue parlée">
            <Select value={draft.language} onChange={(e) => set({ language: e.target.value })} options={languageOptions("Détection automatique")} />
          </Field>
        </div>
        <div className="mt-4 flex flex-wrap items-center justify-between gap-4">
          <Toggle
            checked={draft.speakers}
            onChange={(speakers) => set({ speakers })}
            label="Distinguer les personnes qui parlent"
            hint="Utile pour une interview ou un podcast (un peu plus long)."
          />
          <Button variant="primary" loading={busy} disabled={!draft.path} onClick={() => void run()} icon={<ScrollText className="size-4" />}>
            {busy ? "Transcription en cours…" : "Transcrire"}
          </Button>
        </div>
      </Panel>

      {t && result && (
        <Panel
          className="mt-6"
          title={
            <span className="flex flex-wrap items-center gap-2">
              {result.name}
              {languageLabel(t.language) && <Badge>{languageLabel(t.language)}</Badge>}
              {t.duration != null && <Badge>{fmtDuration(t.duration)}</Badge>}
              {names.size > 1 && <Badge tone="info">{names.size} personnes</Badge>}
            </span>
          }
          actions={
            <div className="flex flex-wrap gap-1.5">
              <CopyButton text={fullText} label="Copier le texte" />
              <Button size="sm" onClick={() => void save("txt")} icon={<FileText className="size-3.5" />}>
                .txt
              </Button>
              <Button size="sm" onClick={() => void save("srt")} disabled={!t.lines.length} icon={<Captions className="size-3.5" />}>
                .srt
              </Button>
              <Button size="sm" onClick={() => void save("vtt")} disabled={!t.lines.length} icon={<Captions className="size-3.5" />}>
                .vtt
              </Button>
            </div>
          }
        >
          {t.warning && (
            <div className="mb-4">
              <Notice tone="warning">{t.warning}</Notice>
            </div>
          )}
          {t.lines.length ? (
            <ol className="grid max-h-[560px] gap-0.5 overflow-y-auto pr-1">
              {t.lines.map((l, i) => {
                const name = l.speaker ? names.get(l.speaker) : undefined;
                const tone = name ? SPEAKER_TONES[(Number(name.split(" ")[1]) - 1) % SPEAKER_TONES.length] : "";
                return (
                  <li key={i} className="grid grid-cols-[64px_minmax(0,1fr)] gap-3 rounded-xl px-2 py-1.5 text-[14px] leading-relaxed hover:bg-white/4">
                    <span className="pt-0.5 font-mono text-xs text-ink-3">{clock(l.start)}</span>
                    <p className="selectable text-ink-2">
                      {name && names.size > 1 && <span className={clsx("mr-2 text-xs font-semibold", tone)}>{name}</span>}
                      {l.text}
                    </p>
                  </li>
                );
              })}
            </ol>
          ) : (
            <p className="selectable text-[14px] leading-relaxed whitespace-pre-wrap text-ink-2">{fullText || "Aucune parole trouvée."}</p>
          )}
        </Panel>
      )}
    </>
  );
}

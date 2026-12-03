import { RotateCcw, Save } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Badge, Button, Card, CardHeader, confirmAction, Notice, PageHeader, Spinner, Tabs, Textarea, toast } from "../components/ui";
import { api, errorText } from "../lib/api";
import { useAsync } from "../lib/hooks";

const INFO: Record<string, { label: string; desc: string }> = {
  script: {
    label: "Création du script",
    desc: "Le cœur du style de tes vidéos : structure, ton, hook, rythme, format de réponse. Le modèle doit répondre avec le JSON décrit en bas du prompt.",
  },
  analysis: {
    label: "Analyse des références",
    desc: "Comment l'IA étudie tes vidéos d'exemple pour en tirer un guide de style.",
  },
  metadata: {
    label: "Titre & hashtags",
    desc: "Génère titre, description et hashtags optimisés pour YouTube Shorts, TikTok et Instagram.",
  },
};

const VAR_HELP: Record<string, string> = {
  language: "langue de la vidéo",
  duration: "durée visée (s)",
  word_budget: "nombre de mots visé",
  format: "format (vertical, horizontal...)",
  style: "style choisi + guide d'analyse + consignes du style",
  instructions: "consignes saisies pour la vidéo",
  topic: "sujet de la vidéo",
  style_name: "nom du style",
  style_description: "description du style",
  script: "texte complet du script",
};

export default function Prompts() {
  const { data, error, reload } = useAsync(() => api.listPrompts());
  const [kind, setKind] = useState("script");
  const [text, setText] = useState("");
  const [saving, setSaving] = useState(false);
  const area = useRef<HTMLTextAreaElement>(null);
  const current = data?.find((p) => p.kind === kind);

  useEffect(() => {
    if (current) setText(current.content);
  }, [current]);

  if (error) return <Notice tone="danger">{error}</Notice>;
  if (!data || !current) return <Spinner className="m-10 size-6" />;

  const dirty = text !== current.content;

  const insert = (v: string) => {
    const el = area.current;
    const token = `{{${v}}}`;
    if (!el) return setText(text + token);
    const s = el.selectionStart;
    const e = el.selectionEnd;
    setText(text.slice(0, s) + token + text.slice(e));
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(s + token.length, s + token.length);
    });
  };

  const save = async () => {
    setSaving(true);
    try {
      await api.savePrompt(kind, text);
      await reload();
      toast("Prompt enregistré : il s'applique aux prochaines générations.", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setSaving(false);
    }
  };

  const reset = async () => {
    if (!(await confirmAction("Revenir au prompt d'origine ? Tes modifications seront perdues."))) return;
    try {
      await api.resetPrompt(kind);
      await reload();
      toast("Prompt d'origine restauré", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  return (
    <div>
      <PageHeader
        title="Prompts"
        subtitle="Modifie les instructions données à l'IA pour changer de style, de ton ou de structure. Les variables entre {{ }} sont remplacées automatiquement."
      />
      <div className="mb-4">
        <Tabs
          value={kind}
          onChange={(k) => {
            if (dirty && !window.confirm("Modifications non enregistrées. Continuer ?")) return;
            setKind(k);
          }}
          tabs={data.map((p) => ({ id: p.kind, label: INFO[p.kind]?.label ?? p.kind }))}
        />
      </div>
      <Card>
        <CardHeader
          title={
            <span className="flex items-center gap-2">
              {INFO[kind]?.label}
              {current.isDefault ? <Badge>Original</Badge> : <Badge tone="info">Personnalisé</Badge>}
            </span>
          }
          subtitle={INFO[kind]?.desc}
          actions={
            <>
              <Button size="sm" variant="ghost" onClick={reset} disabled={current.isDefault} icon={<RotateCcw className="size-3.5" />}>
                Original
              </Button>
              <Button size="sm" variant="primary" onClick={save} loading={saving} disabled={!dirty} icon={<Save className="size-3.5" />}>
                Enregistrer
              </Button>
            </>
          }
        />
        <div className="grid gap-4 p-5 xl:grid-cols-[1fr_260px]">
          <Textarea ref={area} value={text} onChange={(e) => setText(e.target.value)} spellCheck={false} className="min-h-[60vh] font-mono text-[13px] leading-relaxed" />
          <div className="flex flex-col gap-2">
            <p className="text-[13px] font-medium text-ink-2">Variables disponibles</p>
            {current.variables.map((v) => (
              <button key={v} onClick={() => insert(v)} className="rounded-xl border border-line bg-bg/60 px-3 py-2 text-left transition hover:border-accent/50 hover:bg-white/5">
                <code className="text-xs text-accent">{`{{${v}}}`}</code>
                <span className="block text-xs text-ink-3">{VAR_HELP[v] ?? ""}</span>
              </button>
            ))}
            {kind === "script" && (
              <Notice tone="warning">
                Garde la partie « Format de réponse » : MyIAStudio attend un JSON avec <code>title</code>, <code>description</code>, <code>hashtags</code> et{" "}
                <code>scenes</code> (narration, visual_prompt, search_query, on_screen_text).
              </Notice>
            )}
          </div>
        </div>
      </Card>
    </div>
  );
}

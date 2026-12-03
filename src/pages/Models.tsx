import { CheckCircle2, ExternalLink, KeyRound, Save, ShieldCheck, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { Link } from "react-router";
import { TextModelPicker, VisualEditor } from "../components/pickers";
import { Badge, Button, Card, CardHeader, confirmAction, Field, IconButton, Input, Notice, PageHeader, Select, Spinner, toast } from "../components/ui";
import { api, errorText } from "../lib/api";
import { useAsync } from "../lib/hooks";
import type { AppSettings, SecretInfo } from "../lib/types";

const PROVIDERS: { name: string; url: string; what: string }[] = [
  { name: "anthropic", url: "https://console.anthropic.com/settings/keys", what: "Scripts et analyses (Claude)." },
  { name: "openai", url: "https://platform.openai.com/api-keys", what: "Scripts (GPT), images IA, transcription Whisper." },
  { name: "gemini", url: "https://aistudio.google.com/apikey", what: "Scripts, analyse vidéo native, images (Imagen / Nano Banana), vidéo Veo. Offre gratuite disponible." },
  { name: "fal", url: "https://fal.ai/dashboard/keys", what: "Vidéos IA (Kling, Hailuo, Seedance, Wan...) et images Flux, paiement à l'usage." },
  { name: "pexels", url: "https://www.pexels.com/api/", what: "Vidéos réelles libres de droits, gratuit." },
];

function KeyRow({ info, onChanged }: { info: SecretInfo; onChanged: () => void }) {
  const p = PROVIDERS.find((x) => x.name === info.name);
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [result, setResult] = useState<string | null>(null);

  const run = async (what: string, fn: () => Promise<unknown>) => {
    setBusy(what);
    try {
      await fn();
    } catch (e) {
      setResult(null);
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="grid gap-3 px-5 py-4 lg:grid-cols-[260px_1fr]">
      <div>
        <div className="flex items-center gap-2">
          <span className="font-medium text-ink">{info.label}</span>
          {info.set ? <Badge tone="success">{info.masked}</Badge> : <Badge>non configurée</Badge>}
        </div>
        <p className="mt-1 text-xs text-ink-3">{p?.what}</p>
        {p && (
          <button onClick={() => api.openUrl(p.url)} className="mt-1 inline-flex items-center gap-1 text-xs text-accent hover:underline">
            Obtenir une clé <ExternalLink className="size-3" />
          </button>
        )}
      </div>
      <div className="flex flex-col gap-2">
        <div className="flex gap-2">
          <Input type="password" value={value} onChange={(e) => setValue(e.target.value)} placeholder={info.set ? "Remplacer la clé..." : "Colle ta clé API ici"} autoComplete="off" spellCheck={false} />
          <Button
            disabled={!value.trim()}
            loading={busy === "save"}
            onClick={() =>
              run("save", async () => {
                await api.setSecret(info.name, value.trim());
                setValue("");
                onChanged();
                toast("Clé enregistrée (chiffrée sur ton ordinateur)", "success");
                setResult(await api.testProvider(info.name).catch((e) => `⚠ ${errorText(e)}`));
              })
            }
          >
            Enregistrer
          </Button>
          <Button variant="ghost" disabled={!info.set} loading={busy === "test"} onClick={() => run("test", async () => setResult(await api.testProvider(info.name)))}>
            Tester
          </Button>
          <IconButton
            label="Supprimer la clé"
            disabled={!info.set}
            className="h-10 w-10"
            onClick={async () => {
              if (!(await confirmAction(`Supprimer la clé ${info.label} ?`))) return;
              await run("del", async () => {
                await api.deleteSecret(info.name);
                setResult(null);
                onChanged();
              });
            }}
          >
            <Trash2 className="size-4" />
          </IconButton>
        </div>
        {result && (
          <p className={result.startsWith("⚠") ? "text-xs text-amber-300" : "flex items-center gap-1 text-xs text-emerald-300"}>
            {!result.startsWith("⚠") && <CheckCircle2 className="size-3.5" />} {result}
          </p>
        )}
      </div>
    </div>
  );
}

export default function Models() {
  const secrets = useAsync(() => api.listSecrets());
  const loaded = useAsync(() => api.getSettings());
  const configured = useAsync(() => api.configuredProviders());
  const [s, setS] = useState<AppSettings | null>(null);
  const [saving, setSaving] = useState(false);
  useEffect(() => {
    if (loaded.data) setS(loaded.data);
  }, [loaded.data]);

  const refresh = () => {
    void secrets.reload();
    void configured.reload();
  };

  const save = async () => {
    if (!s) return;
    setSaving(true);
    try {
      setS(await api.saveSettings(s));
      toast("Modèles enregistrés : ils seront utilisés pour les prochaines vidéos.", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setSaving(false);
    }
  };

  const keys = (secrets.data ?? []).filter((x) => !x.name.startsWith("oauth:"));

  return (
    <div>
      <PageHeader title="Modèles IA & clés" subtitle="Relie Claude, GPT et/ou Gemini, puis choisis quel modèle s'occupe de chaque tâche." />

      <Card className="mb-6">
        <CardHeader icon={<KeyRound className="size-5" />} title="Clés API" subtitle="Stockées chiffrées (AES-256) sur ton ordinateur et envoyées uniquement au fournisseur concerné." />
        <div className="px-5 pt-4">
          <Notice>
            Un abonnement ChatGPT Plus, Claude Pro ou Gemini Advanced ne fonctionne pas ici : il faut une <b>clé API</b> (facturée à l'usage, quelques centimes par vidéo pour le texte). Gemini propose une offre gratuite limitée.
          </Notice>
        </div>
        {secrets.loading && !secrets.data ? (
          <Spinner className="m-6" />
        ) : (
          <div className="divide-y divide-line">
            {keys.map((k) => (
              <KeyRow key={k.name} info={k} onChanged={refresh} />
            ))}
          </div>
        )}
        <div className="flex items-center gap-2 border-t border-line px-5 py-3 text-xs text-ink-3">
          <ShieldCheck className="size-4" /> Les voix ElevenLabs se configurent dans <Link to="/voices" className="text-accent hover:underline">Voix ElevenLabs</Link> ; les réseaux sociaux dans <Link to="/publishing" className="text-accent hover:underline">Publication</Link>.
        </div>
      </Card>

      {s && (
        <Card>
          <CardHeader
            title="Modèle utilisé pour chaque tâche"
            subtitle="Valeurs par défaut des nouvelles vidéos (modifiables par style, à la création et par projet)."
            actions={
              <Button variant="primary" size="sm" loading={saving} onClick={save} icon={<Save className="size-3.5" />}>
                Enregistrer
              </Button>
            }
          />
          <div className="grid gap-6 p-5">
            <TextModelPicker label="Écriture du script" hint="Le plus important pour la qualité." value={s.script} onChange={(script) => setS({ ...s, script })} configured={configured.data} />
            <TextModelPicker label="Analyse des références" hint="Gemini « regarde » les vidéos directement." value={s.analysis} onChange={(analysis) => setS({ ...s, analysis })} configured={configured.data} />
            <TextModelPicker label="Titre, description & hashtags" hint="Un modèle rapide suffit." value={s.metadata} onChange={(metadata) => setS({ ...s, metadata })} configured={configured.data} />
            <Field label="Transcription des vidéos de référence (quand le modèle d'analyse n'est pas Gemini)" className="max-w-md">
              <Select
                value={s.transcription}
                onChange={(e) => setS({ ...s, transcription: e.target.value })}
                options={[
                  { value: "openai", label: "OpenAI Whisper" },
                  { value: "elevenlabs", label: "ElevenLabs Scribe" },
                  { value: "gemini", label: "Gemini" },
                  { value: "none", label: "Aucune" },
                ]}
              />
            </Field>
            <div className="border-t border-line pt-5">
              <h4 className="mb-3 text-[13px] font-semibold text-ink">Visuels</h4>
              <VisualEditor value={s.visuals} onChange={(visuals) => setS({ ...s, visuals })} configured={configured.data} />
            </div>
          </div>
        </Card>
      )}
    </div>
  );
}

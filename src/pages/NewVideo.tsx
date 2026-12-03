import { Clapperboard, Image as ImageIcon, Mic, Palette, PenLine, Rocket, Wand2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Link, useNavigate } from "react-router";
import { TextModelPicker, VisualEditor, VoiceEditor } from "../components/pickers";
import { Button, Card, CardHeader, Field, Input, Notice, PageHeader, Select, Slider, Spinner, Textarea, Toggle, toast } from "../components/ui";
import { api, errorText } from "../lib/api";
import { FORMATS, LANGUAGES, number } from "../lib/format";
import { useAsync } from "../lib/hooks";
import type { AppSettings, ModelRef, Style, VisualSettings, VoiceSettings } from "../lib/types";

export default function NewVideo() {
  const navigate = useNavigate();
  const settings = useAsync(() => api.getSettings());
  const styles = useAsync(() => api.listStyles());
  const configured = useAsync(() => api.configuredProviders());

  const [styleId, setStyleId] = useState<string>("");
  const [topics, setTopics] = useState("");
  const [instructions, setInstructions] = useState("");
  const [count, setCount] = useState(1);
  const [language, setLanguage] = useState("français");
  const [format, setFormat] = useState("9:16");
  const [durationSec, setDurationSec] = useState(45);
  const [script, setScript] = useState<ModelRef | null>(null);
  const [visuals, setVisuals] = useState<VisualSettings | null>(null);
  const [voice, setVoice] = useState<VoiceSettings | null>(null);
  const [review, setReview] = useState(true);
  const [start, setStart] = useState(true);
  const [busy, setBusy] = useState(false);

  const style: Style | undefined = styles.data?.find((s) => s.id === styleId);

  // Valeurs de départ : réglages globaux, puis surcharges du style choisi.
  useEffect(() => {
    const s: AppSettings | undefined = settings.data;
    if (!s) return;
    const o = style?.overrides ?? {};
    setLanguage(o.language || s.language);
    setFormat(o.format || s.format);
    setDurationSec(o.durationSec ?? s.durationSec);
    setScript(o.script ?? s.script);
    setVisuals(o.visuals ?? s.visuals);
    setVoice(o.voice ?? s.voice);
    setReview(s.reviewScript);
  }, [settings.data, style]);

  const topicList = useMemo(() => topics.split("\n").map((t) => t.trim()).filter(Boolean), [topics]);
  const total = topicList.length * count;
  const estChars = Math.round(total * durationSec * 15);

  if (settings.error) return <Notice tone="danger">{settings.error}</Notice>;
  if (!settings.data || !script || !visuals || !voice) return <Spinner className="m-10 size-6" />;

  const submit = async () => {
    if (!topicList.length) {
      toast("Écris au moins un sujet.", "warning");
      return;
    }
    setBusy(true);
    try {
      const ids = await api.createProjects({
        styleId: styleId || null,
        topics: topicList,
        instructions,
        count,
        reviewScript: review,
        overrides: { language, format, durationSec, script, visuals, voice },
        start,
      });
      toast(ids.length > 1 ? `${ids.length} vidéos créées` : "Vidéo créée", "success");
      navigate(ids.length === 1 ? `/projects/${ids[0]}` : "/projects");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div>
      <PageHeader
        title="Nouvelle vidéo"
        subtitle="Donne un ou plusieurs sujets : l'IA écrit le script, génère la voix, les visuels, les sous-titres et monte la vidéo dans le style choisi."
      />

      <div className="grid gap-6">
        <Card>
          <CardHeader icon={<Palette className="size-5" />} title="1. Style à reproduire" subtitle="Un style regroupe des vidéos d'exemple analysées par l'IA, des consignes et des réglages." />
          <div className="grid gap-4 p-5 md:grid-cols-[minmax(260px,380px)_1fr]">
            <Field label="Style">
              <Select
                value={styleId}
                onChange={(e) => setStyleId(e.target.value)}
                options={[{ value: "", label: "Aucun — style dynamique par défaut" }, ...(styles.data ?? []).map((s) => ({ value: s.id, label: s.name }))]}
              />
            </Field>
            <div className="text-[13px] text-ink-2">
              {style ? (
                <div className="rounded-xl border border-line bg-bg/60 p-3">
                  <p className="font-medium text-ink">{style.name}</p>
                  {style.description && <p className="mt-0.5">{style.description}</p>}
                  <p className="mt-1 text-xs text-ink-3">
                    {style.references.length} référence(s) ·{" "}
                    {style.analysis ? "analyse IA prête ✔" : <span className="text-amber-300">pas encore analysé — lance l'analyse dans « Styles » pour un meilleur résultat</span>}
                  </p>
                </div>
              ) : (
                <p className="pt-7 text-ink-3">
                  Astuce : crée un style à partir de vidéos que tu aimes dans{" "}
                  <Link to="/styles" className="text-accent hover:underline">
                    Styles & références
                  </Link>{" "}
                  pour obtenir des vidéos « comme celle-ci ».
                </p>
              )}
            </div>
          </div>
        </Card>

        <Card>
          <CardHeader icon={<PenLine className="size-5" />} title="2. Sujets" subtitle="Un sujet par ligne = une vidéo par ligne. Parfait pour préparer une série d'un coup." />
          <div className="grid gap-4 p-5 lg:grid-cols-[1.3fr_1fr]">
            <Field label="Sujet(s) / thème(s)">
              <Textarea
                value={topics}
                onChange={(e) => setTopics(e.target.value)}
                placeholder={"Le mystère des pyramides de Gizeh\nPourquoi le ciel est bleu ?\n5 faits fous sur les pieuvres"}
                className="min-h-36"
                autoFocus
              />
            </Field>
            <div className="grid gap-4">
              <Field label="Consignes pour ces vidéos (optionnel)" hint="Angle, ton, public, appel à l'action, éléments à citer...">
                <Textarea value={instructions} onChange={(e) => setInstructions(e.target.value)} placeholder="Ton mystérieux, termine par une question pour faire réagir en commentaire." className="min-h-20" />
              </Field>
              <Field label="Variantes par sujet" hint="Plusieurs versions différentes (hook, angle) du même sujet.">
                <Slider value={count} onChange={setCount} min={1} max={10} step={1} format={(v) => `${v}×`} />
              </Field>
            </div>
          </div>
        </Card>

        <Card>
          <CardHeader icon={<Clapperboard className="size-5" />} title="3. Format" />
          <div className="grid gap-4 p-5 md:grid-cols-3">
            <Field label="Langue de la vidéo">
              <Input list="langs" value={language} onChange={(e) => setLanguage(e.target.value)} />
              <datalist id="langs">
                {LANGUAGES.map((l) => (
                  <option key={l} value={l} />
                ))}
              </datalist>
            </Field>
            <Field label="Format">
              <Select value={format} onChange={(e) => setFormat(e.target.value)} options={FORMATS.map((f) => ({ value: f.id, label: f.label }))} />
            </Field>
            <Field label="Durée visée">
              <Slider value={durationSec} onChange={setDurationSec} min={15} max={180} step={5} format={(v) => `${v} s`} />
            </Field>
          </div>
        </Card>

        <Card>
          <CardHeader icon={<Wand2 className="size-5" />} title="4. Modèles pour chaque étape" subtitle="Chaque partie peut utiliser une IA différente. Les valeurs par défaut viennent des réglages et du style." />
          <div className="grid gap-6 p-5">
            <div>
              <h4 className="mb-3 flex items-center gap-2 text-[13px] font-semibold text-ink"><PenLine className="size-4 text-accent" /> Script</h4>
              <TextModelPicker label="IA du script" value={script} onChange={setScript} configured={configured.data} />
            </div>
            <div className="border-t border-line pt-5">
              <h4 className="mb-3 flex items-center gap-2 text-[13px] font-semibold text-ink"><ImageIcon className="size-4 text-accent" /> Visuels</h4>
              <VisualEditor value={visuals} onChange={setVisuals} configured={configured.data} compact />
            </div>
            <div className="border-t border-line pt-5">
              <h4 className="mb-3 flex items-center gap-2 text-[13px] font-semibold text-ink"><Mic className="size-4 text-accent" /> Voix (ElevenLabs)</h4>
              <VoiceEditor value={voice} onChange={setVoice} compact />
            </div>
          </div>
        </Card>

        <Card>
          <CardHeader icon={<Rocket className="size-5" />} title="5. Lancement" />
          <div className="grid gap-4 p-5 md:grid-cols-2">
            <Toggle checked={review} onChange={setReview} label="Relire le script avant la suite" hint="La génération s'arrête après le script : tu peux le modifier puis valider." />
            <Toggle checked={start} onChange={setStart} label="Lancer la génération maintenant" hint="Sinon, les projets sont créés en brouillon." />
          </div>
        </Card>
      </div>

      {/* Barre d'action flottante : reste visible en bas de l'écran pendant le défilement. */}
      <div className="sticky bottom-4 z-20 mt-6">
        <div className="glass glass-float mx-auto flex max-w-3xl items-center justify-between gap-4 rounded-full py-2 pr-2 pl-6">
          <p className="text-[13px] text-ink-2">
            {total === 0 ? (
              "Ajoute au moins un sujet."
            ) : (
              <>
                <b className="text-ink">{total}</b> vidéo{total > 1 ? "s" : ""} · ≈ {number(estChars)} caractères de voix
              </>
            )}
          </p>
          <Button variant="primary" loading={busy} disabled={!total} onClick={submit} icon={<Rocket className="size-4" />}>
            {start ? "Créer et générer" : "Créer en brouillon"}
          </Button>
        </div>
      </div>
    </div>
  );
}

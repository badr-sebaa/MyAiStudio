// Sélecteurs de modèles et éditeurs de réglages (visuels, voix, sous-titres),
// réutilisés dans les Réglages, l'assistant « Nouvelle vidéo » et les Styles.

import clsx from "clsx";
import { Pause, Play, RefreshCw } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, errorText, pickFolder } from "../lib/api";
import { DEFAULT_TEXT_MODELS, DEFAULT_VISUAL_MODELS, TEXT_PROVIDERS, VISUAL_PROVIDERS } from "../lib/format";
import type { ModelInfo, ModelRef, SubtitleSettings, VisualSettings, VoiceInfo, VoiceSettings } from "../lib/types";
import { Button, Field, IconButton, Input, Select, Slider, Textarea, Toggle } from "./ui";

const modelCache = new Map<string, Promise<ModelInfo[]>>();

function useModels(provider: string, kind: string, enabled = true) {
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const key = `${provider}:${kind}`;
  const load = (force = false) => {
    if (!enabled || !provider) return;
    if (force) modelCache.delete(key);
    let p = modelCache.get(key);
    if (!p) {
      p = api.listModels(provider, kind);
      modelCache.set(key, p);
      p.catch(() => modelCache.delete(key));
    }
    setLoading(true);
    p.then((m) => {
      setModels(m);
      setError(null);
    })
      .catch((e) => setError(errorText(e)))
      .finally(() => setLoading(false));
  };
  useEffect(() => {
    setModels([]);
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, enabled]);
  return { models, error, loading, reload: () => load(true) };
}

/** Champ texte libre + suggestions de modèles (la liste vient de l'API du fournisseur). */
function ModelInput({
  value,
  onChange,
  provider,
  kind,
  placeholder,
}: {
  value: string;
  onChange: (v: string) => void;
  provider: string;
  kind: string;
  placeholder?: string;
}) {
  const { models, error, loading, reload } = useModels(provider, kind);
  const listId = `models-${provider}-${kind}`;
  return (
    <div className="flex flex-col gap-1">
      <div className="flex gap-2">
        <Input list={listId} value={value} placeholder={placeholder} onChange={(e) => onChange(e.target.value)} className="font-mono text-[13px]" />
        <IconButton label="Actualiser la liste des modèles" onClick={reload} className="h-10 w-10 border border-line">
          <RefreshCw className={clsx("size-4", loading && "animate-spin")} />
        </IconButton>
      </div>
      <datalist id={listId}>
        {models.map((m) => (
          <option key={m.id} value={m.id}>
            {m.name}
          </option>
        ))}
      </datalist>
      {error ? (
        <span className="text-xs text-amber-300/80">Liste indisponible : {error}</span>
      ) : models.length > 0 ? (
        <span className="text-xs text-ink-3">{models.length} modèles disponibles — tape pour filtrer.</span>
      ) : null}
    </div>
  );
}

export function TextModelPicker({
  value,
  onChange,
  configured,
  label,
  hint,
}: {
  value: ModelRef;
  onChange: (v: ModelRef) => void;
  configured?: string[];
  label: string;
  hint?: string;
}) {
  return (
    <div className="grid gap-3 sm:grid-cols-[220px_1fr]">
      <Field label={label} hint={hint}>
        <Select
          value={value.provider}
          onChange={(e) => onChange({ provider: e.target.value, model: DEFAULT_TEXT_MODELS[e.target.value] ?? "" })}
          options={TEXT_PROVIDERS.map((p) => ({
            value: p.id,
            label: configured && !configured.includes(p.id) ? `${p.label} — clé manquante` : p.label,
          }))}
        />
      </Field>
      <Field label="Modèle">
        <ModelInput value={value.model} onChange={(model) => onChange({ ...value, model })} provider={value.provider} kind="text" />
      </Field>
    </div>
  );
}

export function VisualEditor({
  value,
  onChange,
  configured,
  compact,
}: {
  value: VisualSettings;
  onChange: (v: VisualSettings) => void;
  configured?: string[];
  compact?: boolean;
}) {
  const set = (patch: Partial<VisualSettings>) => onChange({ ...value, ...patch });
  const p = value.provider;
  const isImage = p === "gemini_image" || p === "openai_image" || (p === "fal" && value.model.includes("flux"));
  return (
    <div className="grid gap-4">
      <div className="grid gap-3 sm:grid-cols-[minmax(220px,320px)_1fr]">
        <Field label="Source des visuels">
          <Select
            value={p}
            onChange={(e) => set({ provider: e.target.value, model: DEFAULT_VISUAL_MODELS[e.target.value] ?? "" })}
            options={VISUAL_PROVIDERS.map((v) => ({
              value: v.id,
              label: v.needs && configured && !configured.includes(v.needs) ? `${v.label} — clé manquante` : v.label,
            }))}
          />
        </Field>
        {(p === "gemini_image" || p === "openai_image" || p === "veo" || p === "fal") && (
          <Field label="Modèle">
            <ModelInput value={value.model} onChange={(model) => set({ model })} provider={p} kind={p === "veo" ? "video" : "image"} />
          </Field>
        )}
        {p === "local" && (
          <Field label="Dossier de vidéos / images" hint="Les fichiers sont choisis selon les mots-clés de chaque scène (nom du fichier), sinon dans l'ordre.">
            <div className="flex gap-2">
              <Input value={value.localFolder} onChange={(e) => set({ localFolder: e.target.value })} placeholder="Choisis un dossier..." />
              <Button
                onClick={async () => {
                  const f = await pickFolder();
                  if (f) set({ localFolder: f });
                }}
              >
                Parcourir
              </Button>
            </div>
          </Field>
        )}
        {p === "pexels" && (
          <p className="self-end pb-2 text-[13px] text-ink-3">
            Vidéos réelles gratuites trouvées avec les mots-clés de chaque scène. Clé gratuite sur pexels.com/api.
          </p>
        )}
      </div>

      {p === "veo" && (
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Résolution Veo">
            <Select
              value={value.veoResolution}
              onChange={(e) => set({ veoResolution: e.target.value })}
              options={[
                { value: "720p", label: "720p (plus rapide, moins cher)" },
                { value: "1080p", label: "1080p" },
              ]}
            />
          </Field>
          <p className="self-end pb-2 text-xs text-ink-3">Veo génère des plans de 4 à 8 s ; un plan est ralenti ou bouclé si la scène est plus longue.</p>
        </div>
      )}
      {p === "openai_image" && (
        <Field label="Qualité des images">
          <Select
            value={value.imageQuality}
            onChange={(e) => set({ imageQuality: e.target.value })}
            options={[
              { value: "low", label: "Basse (économique)" },
              { value: "medium", label: "Moyenne" },
              { value: "high", label: "Haute" },
            ]}
          />
        </Field>
      )}
      {p === "fal" && !compact && (
        <div className="grid gap-3 sm:grid-cols-[1fr_200px]">
          <Field
            label="Gabarit JSON envoyé à fal.ai"
            hint="Variables : {{prompt}}, {{aspect_ratio}}, {{duration}}, {{negative_prompt}}. Adapte-le aux paramètres du modèle choisi (voir sa page sur fal.ai)."
          >
            <Textarea value={value.falInputTemplate} onChange={(e) => set({ falInputTemplate: e.target.value })} className="min-h-20 font-mono text-xs" />
          </Field>
          <Field label="Durées acceptées (s)" hint="Ex. 5,10">
            <Input value={value.falDurations} onChange={(e) => set({ falDurations: e.target.value })} />
          </Field>
        </div>
      )}
      {p !== "pexels" && p !== "local" && !compact && (
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Direction artistique commune" hint="Ajoutée à chaque prompt visuel (en anglais de préférence).">
            <Textarea value={value.styleSuffix} onChange={(e) => set({ styleSuffix: e.target.value })} className="min-h-16" />
          </Field>
          <Field label="À éviter (prompt négatif)">
            <Textarea value={value.negativePrompt} onChange={(e) => set({ negativePrompt: e.target.value })} className="min-h-16" />
          </Field>
        </div>
      )}
      {(isImage || p === "local" || p === "pexels") && (
        <Toggle
          checked={value.motion}
          onChange={(motion) => set({ motion })}
          label="Animer les images fixes"
          hint="Zoom et panoramique lents (effet Ken Burns) pour donner du mouvement."
        />
      )}
    </div>
  );
}

// ───────────────────────────── Voix ─────────────────────────────

let voicesPromise: Promise<VoiceInfo[]> | null = null;

export function VoiceEditor({ value, onChange, compact }: { value: VoiceSettings; onChange: (v: VoiceSettings) => void; compact?: boolean }) {
  const set = (patch: Partial<VoiceSettings>) => onChange({ ...value, ...patch });
  const [voices, setVoices] = useState<VoiceInfo[]>([]);
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [playing, setPlaying] = useState<string | null>(null);
  const audio = useRef<HTMLAudioElement | null>(null);

  const load = (force = false) => {
    if (force || !voicesPromise) {
      voicesPromise = api.listVoices();
      voicesPromise.catch(() => (voicesPromise = null));
    }
    voicesPromise
      .then((v) => {
        setVoices(v);
        setError(null);
      })
      .catch((e) => setError(errorText(e)));
    api.listVoiceModels().then(setModels).catch(() => {});
  };
  useEffect(() => {
    load();
    return () => audio.current?.pause();
  }, []);

  const current = voices.find((v) => v.voiceId === value.voiceId);
  const preview = (v: VoiceInfo | undefined) => {
    if (!v?.previewUrl) return;
    if (playing === v.voiceId) {
      audio.current?.pause();
      setPlaying(null);
      return;
    }
    audio.current?.pause();
    audio.current = new Audio(v.previewUrl);
    audio.current.onended = () => setPlaying(null);
    void audio.current.play();
    setPlaying(v.voiceId);
  };

  const voiceOptions = voices.length
    ? voices.map((v) => ({ value: v.voiceId, label: `${v.name}${v.category === "premade" ? "" : ` (${v.category})`}` }))
    : [{ value: value.voiceId, label: value.voiceName || value.voiceId }];
  if (voices.length && !current) voiceOptions.unshift({ value: value.voiceId, label: value.voiceName || value.voiceId });

  return (
    <div className="grid gap-4">
      <div className="grid gap-3 sm:grid-cols-[1fr_1fr]">
        <Field label="Voix" hint={error ? `Liste indisponible : ${error}` : current?.description || undefined}>
          <div className="flex gap-2">
            <Select
              value={value.voiceId}
              onChange={(e) => {
                const v = voices.find((x) => x.voiceId === e.target.value);
                set({ voiceId: e.target.value, voiceName: v?.name ?? value.voiceName });
              }}
              options={voiceOptions}
            />
            <IconButton label="Écouter un extrait" onClick={() => preview(current)} disabled={!current?.previewUrl} className="h-10 w-10 border border-line">
              {playing === value.voiceId ? <Pause className="size-4" /> : <Play className="size-4" />}
            </IconButton>
            <IconButton label="Actualiser les voix" onClick={() => load(true)} className="h-10 w-10 border border-line">
              <RefreshCw className="size-4" />
            </IconButton>
          </div>
        </Field>
        <Field label="Modèle ElevenLabs">
          <Select
            value={value.modelId}
            onChange={(e) => set({ modelId: e.target.value })}
            options={(models.length ? models : [{ id: value.modelId, name: value.modelId }]).map((m) => ({ value: m.id, label: m.name }))}
          />
        </Field>
      </div>
      <Field label="Identifiant de voix (voix clonée ou de la bibliothèque)" hint="Colle l'ID d'une voix de ta bibliothèque ElevenLabs si elle n'apparaît pas dans la liste.">
        <Input value={value.voiceId} onChange={(e) => set({ voiceId: e.target.value.trim() })} className="font-mono text-[13px]" />
      </Field>
      {!compact && (
        <div className="grid gap-x-6 gap-y-3 sm:grid-cols-2">
          <Field label="Stabilité" hint="Bas = plus expressif, haut = plus régulier.">
            <Slider value={value.stability} onChange={(stability) => set({ stability })} min={0} max={1} step={0.05} format={(v) => v.toFixed(2)} />
          </Field>
          <Field label="Similarité">
            <Slider value={value.similarityBoost} onChange={(similarityBoost) => set({ similarityBoost })} min={0} max={1} step={0.05} format={(v) => v.toFixed(2)} />
          </Field>
          <Field label="Style / exagération">
            <Slider value={value.style} onChange={(style) => set({ style })} min={0} max={1} step={0.05} format={(v) => v.toFixed(2)} />
          </Field>
          <Field label="Vitesse">
            <Slider value={value.speed} onChange={(speed) => set({ speed })} min={0.7} max={1.2} step={0.01} format={(v) => `×${v.toFixed(2)}`} />
          </Field>
          <Toggle checked={value.speakerBoost} onChange={(speakerBoost) => set({ speakerBoost })} label="Renforcer la ressemblance (speaker boost)" />
        </div>
      )}
    </div>
  );
}

// ───────────────────────────── Sous-titres ─────────────────────────────

const FONTS = ["Poppins ExtraBold", "Anton"];

export function SubtitleEditor({ value, onChange }: { value: SubtitleSettings; onChange: (v: SubtitleSettings) => void }) {
  const set = (patch: Partial<SubtitleSettings>) => onChange({ ...value, ...patch });
  return (
    <div className="grid gap-6 lg:grid-cols-[1fr_220px]">
      <div className="grid gap-4">
        <Toggle checked={value.enabled} onChange={(enabled) => set({ enabled })} label="Sous-titres incrustés" hint="Gravés dans la vidéo, synchronisés mot à mot sur la voix." />
        <div className="grid gap-3 sm:grid-cols-3">
          <Field label="Synchronisation">
            <Select
              value={value.source}
              onChange={(e) => set({ source: e.target.value })}
              options={[
                { value: "alignment", label: "Horodatage ElevenLabs (gratuit, parfait)" },
                { value: "whisper", label: "Transcription OpenAI Whisper" },
                { value: "scribe", label: "Transcription ElevenLabs Scribe" },
              ]}
            />
          </Field>
          <Field label="Police">
            <Select value={value.font} onChange={(e) => set({ font: e.target.value })} options={FONTS.map((f) => ({ value: f, label: f }))} />
          </Field>
          <Field label="Position">
            <Select
              value={value.position}
              onChange={(e) => set({ position: e.target.value })}
              options={[
                { value: "bottom", label: "Bas" },
                { value: "middle", label: "Milieu" },
                { value: "top", label: "Haut" },
              ]}
            />
          </Field>
        </div>
        <div className="grid gap-x-6 gap-y-3 sm:grid-cols-2">
          <Field label="Taille">
            <Slider value={value.fontSize} onChange={(fontSize) => set({ fontSize })} min={40} max={140} step={2} format={(v) => `${v} px`} />
          </Field>
          <Field label="Marge verticale">
            <Slider value={value.marginPercent} onChange={(marginPercent) => set({ marginPercent })} min={2} max={45} step={1} format={(v) => `${v} %`} />
          </Field>
          <Field label="Mots maximum par sous-titre">
            <Slider value={value.maxWords} onChange={(maxWords) => set({ maxWords })} min={1} max={8} step={1} />
          </Field>
          <Field label="Contour">
            <Slider value={value.outline} onChange={(outline) => set({ outline })} min={0} max={12} step={0.5} />
          </Field>
        </div>
        <div className="grid gap-3 sm:grid-cols-3">
          {(
            [
              ["primaryColor", "Couleur du texte"],
              ["highlightColor", "Mot prononcé"],
              ["outlineColor", "Contour"],
            ] as const
          ).map(([k, label]) => (
            <Field key={k} label={label}>
              <div className="flex items-center gap-2">
                <input type="color" value={value[k]} onChange={(e) => set({ [k]: e.target.value.toUpperCase() } as Partial<SubtitleSettings>)} className="h-10 w-12 cursor-pointer rounded-xl border border-line bg-bg" />
                <Input value={value[k]} onChange={(e) => set({ [k]: e.target.value } as Partial<SubtitleSettings>)} className="font-mono text-[13px]" />
              </div>
            </Field>
          ))}
        </div>
        <div className="grid gap-3 sm:grid-cols-3">
          <Toggle checked={value.uppercase} onChange={(uppercase) => set({ uppercase })} label="MAJUSCULES" />
          <Toggle checked={value.karaoke} onChange={(karaoke) => set({ karaoke })} label="Surligner le mot prononcé" />
          <Toggle checked={value.showOnScreenText} onChange={(showOnScreenText) => set({ showOnScreenText })} label="Texte d'accroche en haut" />
        </div>
      </div>
      <SubtitlePreview s={value} />
    </div>
  );
}

function SubtitlePreview({ s }: { s: SubtitleSettings }) {
  const words = ["CE", "SECRET", "CHANGE", "TOUT"].slice(0, Math.max(1, Math.min(4, s.maxWords)));
  const scale = 220 / 1080;
  const top = s.position === "top" ? `${s.marginPercent}%` : s.position === "middle" ? "50%" : undefined;
  const bottom = s.position === "bottom" ? `${s.marginPercent}%` : undefined;
  const font = s.font.startsWith("Anton") ? "Impact, 'Anton', sans-serif" : "'Poppins', 'Arial Black', sans-serif";
  const shadow = Array.from({ length: 8 }, (_, i) => {
    const a = (i / 8) * Math.PI * 2;
    const o = Math.max(0.5, s.outline * scale);
    return `${(Math.cos(a) * o).toFixed(1)}px ${(Math.sin(a) * o).toFixed(1)}px 0 ${s.outlineColor}`;
  }).join(", ");
  return (
    <div className="flex flex-col gap-2">
      <span className="text-[13px] font-medium text-ink-2">Aperçu</span>
      <div className="relative aspect-[9/16] w-[220px] overflow-hidden rounded-2xl border border-line bg-gradient-to-b from-sky-900 via-indigo-950 to-black">
        {s.showOnScreenText && (
          <div className="absolute inset-x-0 top-[7%] text-center text-[13px] font-black text-white" style={{ fontFamily: font, textShadow: shadow }}>
            SANS ROUE ?!
          </div>
        )}
        {s.enabled && (
          <div
            className="absolute inset-x-2 text-center leading-tight font-black"
            style={{
              top,
              bottom,
              transform: s.position === "middle" ? "translateY(-50%)" : undefined,
              fontFamily: font,
              fontSize: `${s.fontSize * scale}px`,
              textShadow: shadow,
            }}
          >
            {words.map((w, i) => (
              <span key={i} style={{ color: s.karaoke && i === 1 ? s.highlightColor : s.primaryColor }}>
                {(s.uppercase ? w : w.charAt(0) + w.slice(1).toLowerCase()) + " "}
              </span>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

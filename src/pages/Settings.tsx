import { CheckCircle2, Download, Folder, FolderOpen, Music, RefreshCw, Save, TriangleAlert, X } from "lucide-react";
import { useEffect, useState } from "react";
import { SubtitleEditor } from "../components/pickers";
import { Badge, Button, Card, CardHeader, Field, IconButton, Input, Notice, PageHeader, Select, Slider, Spinner, Toggle, toast } from "../components/ui";
import { api, errorText, getAutostart, isTauri, pickFiles, pickFolder, setAutostart } from "../lib/api";
import { FORMATS, LANGUAGES } from "../lib/format";
import { useAsync } from "../lib/hooks";
import type { AppSettings, FfmpegInfo } from "../lib/types";

const OS_LABEL: Record<string, string> = { windows: "Windows", macos: "macOS", linux: "Linux" };

function FfmpegCard({ s, set }: { s: AppSettings; set: (patch: Partial<AppSettings>) => void }) {
  const info = useAsync(() => api.appInfo());
  const [ff, setFf] = useState<FfmpegInfo | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    if (!info.data) return;
    setFf(info.data.ffmpeg);
    setErr(info.data.ffmpegError);
  }, [info.data]);

  const run = async (what: string, fn: () => Promise<FfmpegInfo>) => {
    setBusy(what);
    try {
      const f = await fn();
      setFf(f);
      setErr(null);
      toast(`FFmpeg ${f.version} prêt`, "success");
    } catch (e) {
      setErr(errorText(e));
      setFf(null);
    } finally {
      setBusy(null);
    }
  };

  return (
    <Card>
      <CardHeader title="FFmpeg (montage vidéo)" subtitle="Assemble les scènes, la voix, la musique et grave les sous-titres." />
      <div className="grid gap-4 p-5">
        {info.loading && !info.data ? (
          <Spinner />
        ) : ff ? (
          <div className="flex items-start gap-3 rounded-xl border border-emerald-500/30 bg-emerald-500/5 p-4">
            <CheckCircle2 className="mt-0.5 size-5 text-emerald-300" />
            <div className="min-w-0 text-[13px]">
              <p className="font-medium text-ink">
                FFmpeg {ff.version} <span className="font-normal text-ink-3">— {ff.source}</span>
              </p>
              <p className="truncate font-mono text-xs text-ink-3 selectable">{ff.path}</p>
              {!ff.hasAss && <p className="mt-1 text-xs text-amber-300">Cette version ne sait pas graver les sous-titres (filtre « ass » absent) : utilise le téléchargement automatique.</p>}
            </div>
          </div>
        ) : (
          <div className="flex items-start gap-3 rounded-xl border border-amber-500/30 bg-amber-500/5 p-4">
            <TriangleAlert className="mt-0.5 size-5 text-amber-300" />
            <p className="text-[13px] text-ink-2">{err ?? "FFmpeg introuvable."}</p>
          </div>
        )}
        <div className="flex flex-wrap gap-2">
          <Button loading={busy === "dl"} onClick={() => run("dl", api.downloadFfmpeg)} icon={<Download className="size-4" />} disabled={busy !== null}>
            Télécharger automatiquement
          </Button>
          <Button variant="ghost" loading={busy === "detect"} onClick={() => run("detect", api.detectFfmpeg)} icon={<RefreshCw className="size-4" />} disabled={busy !== null}>
            Détecter à nouveau
          </Button>
        </div>
        <Field label="Chemin personnalisé (facultatif)" hint="Laisse vide : MyIAStudio utilise la version intégrée, téléchargée ou installée sur le système. Clique sur « Enregistrer » puis « Détecter à nouveau » après un changement.">
          <div className="flex gap-2">
            <Input value={s.ffmpegPath} onChange={(e) => set({ ffmpegPath: e.target.value })} placeholder="ex. C:\ffmpeg\bin\ffmpeg.exe" className="font-mono text-[13px]" />
            {isTauri && (
              <Button
                onClick={async () => {
                  const [p] = await pickFiles({});
                  if (p) set({ ffmpegPath: p });
                }}
              >
                Parcourir
              </Button>
            )}
          </div>
        </Field>
      </div>
    </Card>
  );
}

export default function Settings() {
  const loaded = useAsync(() => api.getSettings());
  const info = useAsync(() => api.appInfo());
  const [s, setS] = useState<AppSettings | null>(null);
  const [saving, setSaving] = useState(false);
  const [autostart, setAuto] = useState(false);
  const [langCustom, setLangCustom] = useState(false);

  useEffect(() => {
    if (!loaded.data) return;
    setS(loaded.data);
    setLangCustom(!LANGUAGES.includes(loaded.data.language));
  }, [loaded.data]);
  useEffect(() => {
    getAutostart().then(setAuto).catch(() => {});
  }, []);

  if (loaded.error) return <Notice tone="danger">{loaded.error}</Notice>;
  if (!s) return <Spinner className="m-10 size-6" />;

  const set = (patch: Partial<AppSettings>) => setS({ ...s, ...patch });
  const dirty = JSON.stringify(s) !== JSON.stringify(loaded.data);

  const save = async () => {
    setSaving(true);
    try {
      const saved = await api.saveSettings(s);
      loaded.setData(saved);
      setS(saved);
      void info.reload();
      toast("Réglages enregistrés", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setSaving(false);
    }
  };

  const toggleAutostart = async (v: boolean) => {
    try {
      await setAutostart(v);
      setAuto(v);
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  return (
    <div>
      <PageHeader title="Réglages" subtitle="Valeurs par défaut des nouvelles vidéos et fonctionnement de l'application." />

      <div className="grid gap-6">
        <Card>
          <CardHeader icon={<Folder className="size-5" />} title="Dossier des vidéos" subtitle="Chaque vidéo a son propre sous-dossier (script, voix, visuels, vidéo finale)." />
          <div className="grid gap-3 p-5">
            <div className="flex gap-2">
              <Input value={s.outputDir} onChange={(e) => set({ outputDir: e.target.value })} placeholder={info.data?.outputDir ?? "Dossier Vidéos/MyIAStudio"} className="font-mono text-[13px]" />
              {isTauri && (
                <Button
                  onClick={async () => {
                    const d = await pickFolder();
                    if (d) set({ outputDir: d });
                  }}
                  icon={<FolderOpen className="size-4" />}
                >
                  Choisir
                </Button>
              )}
              <Button variant="ghost" disabled={!info.data} onClick={() => info.data && api.openPath(info.data.outputDir)}>
                Ouvrir
              </Button>
            </div>
            <p className="text-xs text-ink-3">Laisse vide pour utiliser le dossier par défaut : {info.data?.outputDir ?? "…"}</p>
          </div>
        </Card>

        <Card>
          <CardHeader title="Vidéo par défaut" subtitle="Modifiable pour chaque style et à chaque création." />
          <div className="grid gap-5 p-5 md:grid-cols-2 xl:grid-cols-4">
            <Field label="Format">
              <Select value={s.format} onChange={(e) => set({ format: e.target.value })} options={FORMATS.map((f) => ({ value: f.id, label: f.label }))} />
            </Field>
            <Field label="Langue de la voix et du texte">
              {langCustom ? (
                <div className="flex gap-1">
                  <Input value={s.language} onChange={(e) => set({ language: e.target.value })} placeholder="ex. créole haïtien" />
                  <IconButton label="Revenir à la liste" className="h-10 w-10" onClick={() => (setLangCustom(false), set({ language: LANGUAGES[0] }))}>
                    <X className="size-4" />
                  </IconButton>
                </div>
              ) : (
                <Select
                  value={s.language}
                  onChange={(e) => (e.target.value === "__other" ? (setLangCustom(true), set({ language: "" })) : set({ language: e.target.value }))}
                  options={[...LANGUAGES.map((l) => ({ value: l, label: l[0].toUpperCase() + l.slice(1) })), { value: "__other", label: "Autre…" }]}
                />
              )}
            </Field>
            <Field label={`Durée visée : ${s.durationSec} s`}>
              <Slider value={s.durationSec} min={15} max={180} step={5} onChange={(durationSec) => set({ durationSec })} format={(v) => `${v} s`} />
            </Field>
            <Field label="Images par seconde">
              <Select
                value={String(s.fps)}
                onChange={(e) => set({ fps: Number(e.target.value) })}
                options={[24, 25, 30, 60].map((v) => ({ value: String(v), label: `${v} i/s` }))}
              />
            </Field>
          </div>
          <div className="grid gap-3 border-t border-line p-5">
            <Toggle
              checked={s.reviewScript}
              onChange={(reviewScript) => set({ reviewScript })}
              label="Valider le script avant de générer la voix et les visuels"
              hint="Recommandé : tu relis et corriges le script, puis tu lances la suite. Désactive pour une création 100 % automatique."
            />
          </div>
        </Card>

        <Card>
          <CardHeader title="Sous-titres par défaut" />
          <div className="p-5">
            <SubtitleEditor value={s.subtitles} onChange={(subtitles) => set({ subtitles })} />
          </div>
        </Card>

        <Card>
          <CardHeader icon={<Music className="size-5" />} title="Musique de fond" subtitle="Un fichier audio (ou un dossier pour en tirer un au hasard) mixé sous la voix." />
          <div className="grid gap-4 p-5 md:grid-cols-[1fr_260px]">
            <Field label="Fichier ou dossier de musiques">
              <div className="flex gap-2">
                <Input value={s.musicPath} onChange={(e) => set({ musicPath: e.target.value })} placeholder="Aucune musique" className="font-mono text-[13px]" />
                {isTauri && (
                  <>
                    <Button
                      onClick={async () => {
                        const [p] = await pickFiles({ filters: [{ name: "Audio", extensions: ["mp3", "wav", "m4a", "aac", "ogg", "flac"] }] });
                        if (p) set({ musicPath: p });
                      }}
                    >
                      Fichier
                    </Button>
                    <Button
                      onClick={async () => {
                        const d = await pickFolder();
                        if (d) set({ musicPath: d });
                      }}
                    >
                      Dossier
                    </Button>
                  </>
                )}
              </div>
            </Field>
            <Field label="Volume de la musique">
              <Slider value={s.musicVolume} min={0} max={0.5} step={0.01} onChange={(musicVolume) => set({ musicVolume })} format={(v) => `${Math.round(v * 100)} %`} />
            </Field>
          </div>
          <p className="px-5 pb-4 text-xs text-ink-3">Utilise uniquement des musiques libres de droits, sinon les plateformes peuvent bloquer ou démonétiser la vidéo.</p>
        </Card>

        <FfmpegCard s={s} set={set} />

        <Card>
          <CardHeader title="Performances" subtitle="Plus de parallélisme = plus rapide, mais plus de requêtes simultanées vers les API (risque de limite de débit)." />
          <div className="grid gap-5 p-5 md:grid-cols-2">
            <Field label={`Vidéos générées en même temps : ${s.maxParallelProjects}`} hint="Les autres attendent dans la file.">
              <Slider value={s.maxParallelProjects} min={1} max={4} step={1} onChange={(maxParallelProjects) => set({ maxParallelProjects })} />
            </Field>
            <Field label={`Scènes générées en parallèle : ${s.sceneConcurrency}`} hint="Voix et visuels d'une même vidéo.">
              <Slider value={s.sceneConcurrency} min={1} max={6} step={1} onChange={(sceneConcurrency) => set({ sceneConcurrency })} />
            </Field>
          </div>
        </Card>

        <Card>
          <CardHeader title="Application" />
          <div className="grid gap-4 p-5">
            <Toggle
              checked={s.minimizeToTray}
              onChange={(minimizeToTray) => set({ minimizeToTray })}
              label="Fermer la fenêtre = réduire dans la zone de notification"
              hint="Les publications programmées continuent. Pour quitter vraiment : clic droit sur l'icône → Quitter."
            />
            <Toggle
              checked={autostart}
              onChange={toggleAutostart}
              disabled={!isTauri}
              label="Lancer MyIAStudio au démarrage de l'ordinateur (réduit)"
              hint="Pratique pour que les publications TikTok et Instagram partent à l'heure même après un redémarrage."
            />
          </div>
          {info.data && (
            <div className="grid gap-2 border-t border-line p-5 text-[13px] sm:grid-cols-2">
              <p className="text-ink-3">
                Version <span className="text-ink">{info.data.version}</span> · {OS_LABEL[info.data.os] ?? info.data.os}
              </p>
              <p className="text-ink-3">
                Clés API stockées dans : <Badge tone="success">{info.data.vaultStorage}</Badge>
              </p>
              <p className="flex min-w-0 items-center gap-2 text-ink-3 sm:col-span-2">
                Données de l'application :
                <button className="truncate font-mono text-xs text-accent hover:underline" onClick={() => api.revealPath(info.data!.dataDir)}>
                  {info.data.dataDir}
                </button>
              </p>
            </div>
          )}
        </Card>
      </div>

      {/* Barre d'enregistrement flottante, toujours visible en bas à droite. */}
      <div className="pointer-events-none sticky bottom-4 z-30 mt-6 flex justify-end">
        <div className="glass glass-float pointer-events-auto flex items-center gap-3 rounded-full py-2 pr-2 pl-5">
          <span className="text-[13px] text-ink-3">{dirty ? "Modifications non enregistrées" : "Tout est enregistré"}</span>
          <Button variant="primary" loading={saving} disabled={!dirty} onClick={save} icon={<Save className="size-4" />}>
            Enregistrer
          </Button>
        </div>
      </div>
    </div>
  );
}

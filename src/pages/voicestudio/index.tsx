// Onglet VoiceStudio : l'application de voix gratuite, utilisable seule, sans passer par une vidéo.
// Même organisation que l'application VoiceStudio : barre latérale, une page par usage, lecteur en bas.

import clsx from "clsx";
import { AudioLines, BookOpen, Clapperboard, Eraser, FileText, FolderOpen, Library, Mic, Repeat2, Scale, Sparkles, Users, Waves } from "lucide-react";
import { useMemo, type ReactNode } from "react";
import { Navigate, NavLink, Route, Routes, useLocation, useNavigate } from "react-router";
import { Button, Progress } from "../../components/ui";
import { shortName, useVsCatalog, VsStatusLine } from "../../components/VoiceStudio";
import type { VsEngine, VsStatus } from "../../lib/types";
import Book from "./Book";
import Dub from "./Dub";
import { PlayerBar, PlayerProvider } from "./player";
import { openFolder, useVs, useVsJobs, VsContext, type VsCtx } from "./shared";
import Speak from "./Speak";
import { Changer, Clean, Compare, Effects } from "./Tools";
import Transcribe from "./Transcribe";
import { Clone, Design, GalleryPage, MyVoices } from "./Voices";

const BASE = "/voicestudio";

const SECTIONS: { group: string; items: { path: string; label: string; icon: ReactNode }[] }[] = [
  {
    group: "Créer",
    items: [
      { path: "parler", label: "Parler", icon: <AudioLines /> },
      { path: "livre-audio", label: "Livre audio", icon: <BookOpen /> },
      { path: "doublage", label: "Doublage", icon: <Clapperboard /> },
    ],
  },
  {
    group: "Voix",
    items: [
      { path: "mes-voix", label: "Mes voix", icon: <Users /> },
      { path: "cloner", label: "Cloner une voix", icon: <Mic /> },
      { path: "concevoir", label: "Concevoir une voix", icon: <Sparkles /> },
      { path: "galerie", label: "Galerie de voix", icon: <Library /> },
    ],
  },
  {
    group: "Outils",
    items: [
      { path: "transcrire", label: "Transcrire", icon: <FileText /> },
      { path: "changeur", label: "Changeur de voix", icon: <Repeat2 /> },
      { path: "effets", label: "Effets sonores", icon: <Waves /> },
      { path: "nettoyer", label: "Nettoyer un son", icon: <Eraser /> },
      { path: "comparer", label: "Comparer deux voix", icon: <Scale /> },
    ],
  },
];

export default function VoiceStudioPage() {
  const { catalog, loading, reload, remember } = useVsCatalog(true);
  const { jobs, reload: reloadJobs } = useVsJobs();
  const ready = catalog?.status.state === "ready";
  const ctx = useMemo<VsCtx>(() => {
    const engines = catalog?.engines ?? [];
    return {
      catalog,
      ready,
      loading,
      reload,
      remember,
      voices: catalog?.voices ?? [],
      engines,
      active: engines.find((e) => e.id === catalog?.status.engine),
      jobs,
      reloadJobs: () => void reloadJobs(),
    };
  }, [catalog, ready, loading, reload, remember, jobs, reloadJobs]);
  const location = useLocation();

  return (
    <VsContext.Provider value={ctx}>
      <PlayerProvider>
        <div className="glass grid h-full grid-cols-[236px_minmax(0,1fr)] overflow-hidden rounded-[30px]">
          <Sidebar />
          <section className="flex min-h-0 flex-col">
            {/* Clé par page : chaque page s'ouvre en haut, avec un court fondu. */}
            <div key={location.pathname} className="min-h-0 flex-1 overflow-y-auto">
              <div className="animate-page mx-auto max-w-[1040px] px-8 pt-7 pb-10">
                {ready ? (
                  <Routes>
                    <Route index element={<Navigate to={`${BASE}/parler`} replace />} />
                    <Route path="parler" element={<Speak />} />
                    <Route path="livre-audio" element={<Book />} />
                    <Route path="doublage" element={<Dub />} />
                    <Route path="mes-voix" element={<MyVoices />} />
                    <Route path="cloner" element={<Clone />} />
                    <Route path="concevoir" element={<Design />} />
                    <Route path="galerie" element={<GalleryPage />} />
                    <Route path="transcrire" element={<Transcribe />} />
                    <Route path="changeur" element={<Changer />} />
                    <Route path="effets" element={<Effects />} />
                    <Route path="nettoyer" element={<Clean />} />
                    <Route path="comparer" element={<Compare />} />
                    <Route path="*" element={<Navigate to={`${BASE}/parler`} replace />} />
                  </Routes>
                ) : (
                  <Gate />
                )}
              </div>
            </div>
            <PlayerBar />
          </section>
        </div>
      </PlayerProvider>
    </VsContext.Provider>
  );
}

/** État en quelques mots, sous le nom de VoiceStudio. */
function statusLabel(st: VsStatus | undefined, active: VsEngine | undefined) {
  if (!st) return "Recherche…";
  if (st.state === "ready") return [st.version && `v${st.version}`, active ? shortName(active) : st.engine].filter(Boolean).join(" · ") || "Prêt";
  if (st.app?.installing) return "Installation…";
  if (st.state === "starting") return "Démarre…";
  if (st.state === "setup") return "À configurer";
  if (st.state === "error") return "Ne répond pas";
  if (st.app?.unsupported) return "Pas disponible ici";
  if (st.app && !st.app.installed) return "Pas installé";
  return "Pas lancé";
}

function Sidebar() {
  const { catalog, voices, active, jobs } = useVs();
  const navigate = useNavigate();
  const st = catalog?.status;
  const running = jobs.filter((j) => j.status === "running");
  const statusText = statusLabel(st, active);
  return (
    <aside className="flex min-h-0 flex-col border-r border-line bg-black/10">
      <div className="flex items-center gap-3 px-4 pt-4 pb-3">
        <span className="gradient-bg flex size-10 shrink-0 items-center justify-center rounded-[14px] text-white shadow-[0_10px_24px_-10px_rgb(192_38_211/0.8)]">
          <AudioLines className="size-5" />
        </span>
        <div className="min-w-0">
          <p className="font-display text-[16px] font-semibold tracking-tight">VoiceStudio</p>
          <p className="flex items-center gap-1.5 truncate text-xs text-ink-3" title={st?.message ?? undefined}>
            <span
              className={clsx(
                "size-1.5 shrink-0 rounded-full",
                st?.state === "ready"
                  ? "bg-emerald-400 shadow-[0_0_6px_rgb(52_211_153/0.9)]"
                  : st?.state === "starting" || st?.state === "setup"
                    ? "bg-amber-300"
                    : "bg-ink-3",
              )}
            />
            <span className="truncate">{statusText}</span>
          </p>
        </div>
      </div>
      <nav className="min-h-0 flex-1 overflow-y-auto px-2.5 pb-3" aria-label="Sections de VoiceStudio">
        {SECTIONS.map((g) => (
          <div key={g.group} className="mt-3">
            <p className="px-3 pb-1 text-[11px] font-semibold tracking-[0.08em] text-ink-3 uppercase">{g.group}</p>
            {g.items.map((item) => (
              <NavLink
                key={item.path}
                to={`${BASE}/${item.path}`}
                className={({ isActive }) =>
                  clsx(
                    "flex h-9 items-center gap-2.5 rounded-xl px-3 text-[14px] font-medium transition duration-200 [&>svg]:size-4 [&>svg]:shrink-0",
                    isActive ? "pill-active text-ink" : "text-ink-2 hover:bg-white/6 hover:text-ink",
                  )
                }
              >
                {item.icon}
                <span className="min-w-0 flex-1 truncate">{item.label}</span>
                {item.path === "mes-voix" && voices.length > 0 && <span className="text-xs text-ink-3 tabular-nums">{voices.length}</span>}
              </NavLink>
            ))}
          </div>
        ))}
      </nav>
      <div className="grid gap-2 border-t border-line p-3">
        {running.map((j) => (
          <button
            key={j.id}
            type="button"
            onClick={() => navigate(`${BASE}/${j.kind === "book" ? "livre-audio" : "doublage"}`)}
            className="tile grid gap-1.5 rounded-xl px-3 py-2 text-left transition hover:bg-white/8"
            title={`${j.title} — ${j.stage}`}
          >
            <span className="flex items-center gap-2 text-xs text-ink-2">
              {j.kind === "book" ? <BookOpen className="size-3.5 shrink-0" /> : <Clapperboard className="size-3.5 shrink-0" />}
              <span className="min-w-0 flex-1 truncate">{j.title}</span>
              {j.progress != null && <span className="text-ink-3 tabular-nums">{Math.round(j.progress * 100)} %</span>}
            </span>
            <Progress value={j.progress ?? 0.04} active={j.progress == null} />
          </button>
        ))}
        <Button size="sm" variant="ghost" className="w-full justify-start" onClick={() => void openFolder()} icon={<FolderOpen className="size-4" />}>
          Dossier des fichiers
        </Button>
      </div>
    </aside>
  );
}

/** VoiceStudio pas encore prêt : ce qu'il faut faire, et ce que l'onglet permet. */
function Gate() {
  const { catalog, loading, reload } = useVs();
  return (
    <div className="mx-auto flex max-w-xl flex-col items-center gap-6 py-12 text-center">
      <span className="gradient-bg flex size-16 items-center justify-center rounded-[22px] text-white shadow-[0_16px_40px_-14px_rgb(192_38_211/0.9)]">
        <AudioLines className="size-8" />
      </span>
      <div>
        <h1 className="font-display text-[26px] font-semibold tracking-tight">VoiceStudio</h1>
        <p className="mt-2 text-[15px] leading-relaxed text-ink-2">
          Une application gratuite qui fabrique les voix sur ton ordinateur. MyIAStudio la pilote pour toi : lire un texte, cloner une voix, faire un livre audio, doubler
          une vidéo dans une autre langue, transcrire…
        </p>
      </div>
      <div className="w-full text-left">
        <VsStatusLine catalog={catalog} loading={loading} onReload={reload} />
      </div>
      <div className="grid w-full grid-cols-3 gap-2 text-left">
        {SECTIONS.flatMap((g) => g.items)
          .slice(0, 6)
          .map((item) => (
            <div
              key={item.path}
              className="tile flex items-center gap-2 rounded-2xl px-3 py-2.5 text-[13px] text-ink-2 [&>svg]:size-4 [&>svg]:shrink-0 [&>svg]:text-accent"
            >
              {item.icon}
              <span className="truncate">{item.label}</span>
            </div>
          ))}
      </div>
    </div>
  );
}

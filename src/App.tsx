import clsx from "clsx";
import { AudioLines, LayoutGrid, MessageSquareText } from "lucide-react";
import type { ReactNode } from "react";
import { HashRouter, Navigate, NavLink, Route, Routes, useLocation } from "react-router";
import { PlatformIcon } from "./components/common";
import { Toaster, toast } from "./components/ui";
import { isTauri } from "./lib/api";
import { useEvent } from "./lib/hooks";
import type { LogEvent, PostFinished, VsJob } from "./lib/types";
import Dashboard from "./pages/Dashboard";
import PlatformPage from "./pages/Platform";
import Settings from "./pages/Settings";
import Studio from "./pages/Studio";
import VoiceStudioPage from "./pages/voicestudio";

const NAV: { to: string; label: string; icon: ReactNode }[] = [
  { to: "/", label: "Studio", icon: <MessageSquareText className="size-[18px]" /> },
  { to: "/dashboard", label: "Dashboard", icon: <LayoutGrid className="size-[18px]" /> },
  { to: "/youtube", label: "YouTube", icon: <PlatformIcon platform="youtube" className="size-[18px]" /> },
  { to: "/tiktok", label: "TikTok", icon: <PlatformIcon platform="tiktok" className="size-[18px]" /> },
  { to: "/instagram", label: "Instagram", icon: <PlatformIcon platform="instagram" className="size-[18px]" /> },
  { to: "/voicestudio", label: "VoiceStudio", icon: <AudioLines className="size-[18px]" /> },
];

/** Fond aurore animé, sous toute l'interface. */
function Aurora() {
  return (
    <div className="aurora" aria-hidden="true">
      <i />
      <i />
      <i />
      <i />
      <i />
    </div>
  );
}

function TopBar() {
  return (
    <header className="relative z-20 grid h-[72px] shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-4 px-5">
      <div className="flex items-center gap-2.5">
        <img src="/logo.svg" alt="" className="size-9 drop-shadow-[0_6px_14px_rgb(192_38_211/0.45)]" draggable={false} />
        {/* Fenêtre étroite : le logo seul, pour laisser la place aux onglets. */}
        <span className="font-display text-[17px] font-semibold tracking-tight max-[1240px]:hidden">
          MyIA<span className="gradient-text">Studio</span>
        </span>
      </div>
      <nav className="glass flex items-center gap-1 rounded-full p-1.5" aria-label="Navigation">
        {NAV.map(({ to, label, icon }) => (
          <NavLink
            key={to}
            to={to}
            end={to === "/"}
            className={({ isActive }) =>
              clsx(
                "flex h-10 items-center gap-2 rounded-full px-4 text-[15px] font-medium transition duration-200",
                isActive ? "pill-active text-ink" : "text-ink-2 hover:bg-white/6 hover:text-ink",
              )
            }
          >
            {icon}
            {label}
          </NavLink>
        ))}
      </nav>
      <div className="flex justify-end">
        {!isTauri && (
          <span className="rounded-full border border-amber-400/25 bg-amber-400/10 px-3 py-1 text-xs text-amber-200 max-[1240px]:hidden">
            Aperçu navigateur : données de démonstration
          </span>
        )}
      </div>
    </header>
  );
}

/** Page courante, avec une courte entrée en fondu à chaque navigation. */
function Pages() {
  const location = useLocation();
  // Pages pleine hauteur (avec leur propre défilement) : le Studio et l'onglet VoiceStudio.
  const section = location.pathname.split("/")[1] ?? "";
  const full = section === "" || section === "voicestudio";
  return (
    <main className={clsx("min-h-0 flex-1", full ? "overflow-hidden" : "overflow-y-auto")}>
      {/* Clé par section : changer de page dans VoiceStudio ne recharge pas tout l'onglet. */}
      <div key={section} className={clsx("animate-page", full ? "h-full px-4 pb-4" : "mx-auto max-w-[1180px] px-6 pt-3 pb-12")}>
        <Routes location={location}>
          <Route path="/" element={<Studio />} />
          <Route path="/dashboard" element={<Dashboard />} />
          <Route path="/youtube" element={<PlatformPage platform="youtube" />} />
          <Route path="/tiktok" element={<PlatformPage platform="tiktok" />} />
          <Route path="/instagram" element={<PlatformPage platform="instagram" />} />
          <Route path="/voicestudio/*" element={<VoiceStudioPage />} />
          <Route path="/parametres" element={<Settings />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Routes>
      </div>
    </main>
  );
}

function GlobalNotifications() {
  useEvent<PostFinished>("post-finished", (e) => {
    if (e.status === "failed") toast(`Publication échouée : ${e.message ?? ""}`, "danger");
    else if (e.status === "scheduled") toast(e.message ?? "Nouvel essai programmé", "warning");
    else toast(e.message ?? "Vidéo publiée ✔", e.message ? "warning" : "success");
  });
  // Livre audio ou doublage terminé (même si l'onglet VoiceStudio n'est pas affiché).
  useEvent<VsJob>("voicestudio-job", (j) => {
    if (j.status === "done") toast(`${j.kind === "book" ? "Livre audio prêt" : "Doublage prêt"} : ${j.title} ✔`, "success");
    else if (j.status === "error") toast(`${j.kind === "book" ? "Livre audio" : "Doublage"} : ${j.error ?? "échec"}`, "danger");
  });
  useEvent<LogEvent>("project-log", (e) => {
    if (e.level === "success") toast(e.message, "success");
    else if (e.level === "error") toast(e.message, "danger");
  });
  return null;
}

export default function App() {
  return (
    <HashRouter>
      <Aurora />
      <div className="relative z-10 flex h-full flex-col">
        <TopBar />
        <Pages />
      </div>
      <GlobalNotifications />
      <Toaster />
    </HashRouter>
  );
}

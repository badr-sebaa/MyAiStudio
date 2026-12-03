import clsx from "clsx";
import {
  CalendarClock,
  Clapperboard,
  Cpu,
  FileText,
  LayoutDashboard,
  Mic,
  Palette,
  Plus,
  Settings as SettingsIcon,
} from "lucide-react";
import { HashRouter, NavLink, Route, Routes, useLocation } from "react-router";
import { Toaster, toast } from "./components/ui";
import { isTauri } from "./lib/api";
import { useEvent } from "./lib/hooks";
import type { LogEvent, PostFinished } from "./lib/types";
import Dashboard from "./pages/Dashboard";
import Models from "./pages/Models";
import NewVideo from "./pages/NewVideo";
import ProjectDetail from "./pages/ProjectDetail";
import Projects from "./pages/Projects";
import Prompts from "./pages/Prompts";
import Publishing from "./pages/Publishing";
import Settings from "./pages/Settings";
import Styles from "./pages/Styles";
import Voices from "./pages/Voices";

const NAV = [
  { to: "/", label: "Tableau de bord", icon: LayoutDashboard },
  { to: "/projects", label: "Projets", icon: Clapperboard },
  { to: "/publishing", label: "Publication", icon: CalendarClock },
  { to: "/styles", label: "Styles & références", icon: Palette },
  { to: "/prompts", label: "Prompts", icon: FileText },
  { to: "/models", label: "Modèles IA & clés", icon: Cpu },
  { to: "/voices", label: "Voix ElevenLabs", icon: Mic },
  { to: "/settings", label: "Réglages", icon: SettingsIcon },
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

function Sidebar() {
  return (
    <aside className="glass m-3 mr-0 flex w-60 shrink-0 flex-col rounded-[26px]">
      <div className="flex items-center gap-3 px-5 pt-5 pb-5">
        <img src="/logo.svg" alt="" className="size-9 drop-shadow-[0_6px_14px_rgb(192_38_211/0.45)]" draggable={false} />
        <div>
          <div className="font-display text-[15px] font-semibold tracking-tight">
            MyIA<span className="gradient-text">Studio</span>
          </div>
          <div className="text-[11px] text-ink-3">Création vidéo IA</div>
        </div>
      </div>
      <div className="px-3">
        <NavLink
          to="/new"
          className={({ isActive }) =>
            clsx(
              "btn-tinted glow flex h-10 items-center justify-center gap-2 rounded-full font-semibold transition duration-200 ease-spring active:scale-[0.97]",
              isActive && "ring-2 ring-white/25",
            )
          }
        >
          <Plus className="size-4" />
          Nouvelle vidéo
        </NavLink>
      </div>
      <nav className="mt-4 flex flex-1 flex-col gap-1 px-3">
        {NAV.map(({ to, label, icon: Icon }) => (
          <NavLink
            key={to}
            to={to}
            end={to === "/"}
            className={({ isActive }) =>
              clsx(
                "glow flex h-9 items-center gap-3 rounded-full px-3 text-[13px] font-medium transition duration-200",
                isActive ? "pill-active text-ink" : "text-ink-2 hover:bg-white/6 hover:text-ink",
              )
            }
          >
            {({ isActive }) => (
              <>
                <Icon className={clsx("size-4 shrink-0 transition-colors", isActive && "text-accent")} />
                {label}
              </>
            )}
          </NavLink>
        ))}
      </nav>
      {!isTauri && (
        <div className="m-3 rounded-2xl border border-amber-400/25 bg-amber-400/10 px-3 py-2 text-[11px] text-amber-200">
          Aperçu navigateur : données de démonstration.
        </div>
      )}
    </aside>
  );
}

/** Contenu de la page courante, avec une courte entrée en fondu à chaque navigation. */
function Pages() {
  const location = useLocation();
  return (
    <div key={location.pathname} className="mx-auto max-w-[1400px] animate-page px-8 py-7">
      <Routes location={location}>
        <Route path="/" element={<Dashboard />} />
        <Route path="/new" element={<NewVideo />} />
        <Route path="/projects" element={<Projects />} />
        <Route path="/projects/:id" element={<ProjectDetail />} />
        <Route path="/publishing" element={<Publishing />} />
        <Route path="/styles" element={<Styles />} />
        <Route path="/prompts" element={<Prompts />} />
        <Route path="/models" element={<Models />} />
        <Route path="/voices" element={<Voices />} />
        <Route path="/settings" element={<Settings />} />
      </Routes>
    </div>
  );
}

function GlobalNotifications() {
  useEvent<PostFinished>("post-finished", (e) => {
    if (e.status === "failed") toast(`Publication échouée : ${e.message ?? ""}`, "danger");
    else if (e.status === "scheduled") toast(e.message ?? "Nouvel essai programmé", "warning");
    else toast(e.message ?? "Vidéo publiée ✔", e.message ? "warning" : "success");
  });
  useEvent<LogEvent>("project-log", (e) => {
    if (e.level === "success") toast(e.message, "success");
  });
  return null;
}

export default function App() {
  return (
    <HashRouter>
      <Aurora />
      <div className="relative z-10 flex h-full">
        <Sidebar />
        <main className="min-w-0 flex-1 overflow-y-auto">
          <Pages />
        </main>
      </div>
      <GlobalNotifications />
      <Toaster />
    </HashRouter>
  );
}

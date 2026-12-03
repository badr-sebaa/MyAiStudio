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
import { HashRouter, NavLink, Route, Routes } from "react-router";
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

function Sidebar() {
  return (
    <aside className="flex w-60 shrink-0 flex-col border-r border-line bg-panel/60">
      <div className="flex items-center gap-3 px-5 pt-5 pb-6">
        <img src="/logo.svg" alt="" className="size-9" draggable={false} />
        <div>
          <div className="text-[15px] font-bold tracking-tight">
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
              "gradient-bg flex h-10 items-center justify-center gap-2 rounded-xl font-semibold text-white shadow-lg shadow-fuchsia-900/30 transition hover:brightness-110",
              isActive && "ring-2 ring-fuchsia-300/40",
            )
          }
        >
          <Plus className="size-4" />
          Nouvelle vidéo
        </NavLink>
      </div>
      <nav className="mt-5 flex flex-1 flex-col gap-0.5 px-3">
        {NAV.map(({ to, label, icon: Icon }) => (
          <NavLink
            key={to}
            to={to}
            end={to === "/"}
            className={({ isActive }) =>
              clsx(
                "flex h-9 items-center gap-3 rounded-lg px-3 text-[13px] font-medium transition",
                isActive ? "bg-panel-2 text-ink" : "text-ink-2 hover:bg-panel-2/60 hover:text-ink",
              )
            }
          >
            <Icon className="size-4 shrink-0" />
            {label}
          </NavLink>
        ))}
      </nav>
      {!isTauri && (
        <div className="m-3 rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-200">
          Aperçu navigateur : données de démonstration.
        </div>
      )}
    </aside>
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
      <div className="flex h-full">
        <Sidebar />
        <main className="min-w-0 flex-1 overflow-y-auto">
          <div className="mx-auto max-w-[1400px] px-8 py-7">
            <Routes>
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
        </main>
      </div>
      <GlobalNotifications />
      <Toaster />
    </HashRouter>
  );
}

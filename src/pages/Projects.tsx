import { Clapperboard, Play, Plus, Search, Square } from "lucide-react";
import { useMemo, useState } from "react";
import { Link, useNavigate } from "react-router";
import { ProjectBadge, StepTrack, Thumb } from "../components/common";
import { Button, Card, Empty, IconButton, Input, Notice, PageHeader, Progress, Spinner, Tabs, toast } from "../components/ui";
import { api, errorText } from "../lib/api";
import { duration, overallProgress, relative } from "../lib/format";
import { useAsync, useReloadOn } from "../lib/hooks";
import type { ProjectSummary } from "../lib/types";

type Filter = "all" | "active" | "review" | "done" | "error";

const match: Record<Filter, (p: ProjectSummary) => boolean> = {
  all: () => true,
  active: (p) => p.running || p.status === "queued" || p.status === "running" || p.status === "draft",
  review: (p) => p.status === "review",
  done: (p) => p.status === "done",
  error: (p) => p.status === "error" || p.status === "cancelled",
};

export default function Projects() {
  const navigate = useNavigate();
  const { data, error, reload } = useAsync(() => api.listProjects());
  useReloadOn(["projects-changed", "project-updated"], reload);
  const [filter, setFilter] = useState<Filter>("all");
  const [q, setQ] = useState("");

  const list = useMemo(
    () => (data ?? []).filter((p) => match[filter](p) && (!q || `${p.title} ${p.topic}`.toLowerCase().includes(q.toLowerCase()))),
    [data, filter, q],
  );
  const counts = useMemo(() => {
    const c: Record<Filter, number> = { all: 0, active: 0, review: 0, done: 0, error: 0 };
    for (const p of data ?? []) for (const f of Object.keys(match) as Filter[]) if (match[f](p)) c[f]++;
    return c;
  }, [data]);

  const act = async (fn: () => Promise<unknown>) => {
    try {
      await fn();
      void reload();
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  return (
    <div>
      <PageHeader
        title="Projets"
        subtitle="Toutes tes vidéos, en cours de génération ou terminées."
        actions={
          <Button variant="primary" icon={<Plus className="size-4" />} onClick={() => navigate("/new")}>
            Nouvelle vidéo
          </Button>
        }
      />
      <div className="mb-5 flex flex-wrap items-center justify-between gap-3">
        <Tabs
          value={filter}
          onChange={setFilter}
          tabs={[
            { id: "all", label: `Toutes (${counts.all})` },
            { id: "active", label: `En cours (${counts.active})` },
            { id: "review", label: `À valider (${counts.review})` },
            { id: "done", label: `Terminées (${counts.done})` },
            { id: "error", label: `Erreurs (${counts.error})` },
          ]}
        />
        <div className="relative w-72">
          <Search className="pointer-events-none absolute top-3 left-3.5 size-4 text-ink-3" />
          <Input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Rechercher..." className="rounded-full pl-10" />
        </div>
      </div>

      {error && <Notice tone="danger">{error}</Notice>}
      {!data && !error && <Spinner className="m-10 size-6" />}
      {data && list.length === 0 && (
        <Card>
          <Empty icon={<Clapperboard className="size-5" />} title={data.length ? "Aucun projet dans ce filtre" : "Aucun projet"}>
            {data.length ? "Change de filtre ou de recherche." : "Crée ta première vidéo avec le bouton « Nouvelle vidéo »."}
          </Empty>
        </Card>
      )}

      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4">
        {list.map((p) => {
          const progress = overallProgress(p.steps);
          const busy = p.running || p.status === "queued";
          return (
            <Card key={p.id} className="group flex flex-col overflow-hidden transition hover:border-line-strong">
              <Link to={`/projects/${p.id}`} className="flex gap-4 p-4">
                <Thumb path={p.thumbnailPath} format={p.config.format} className="w-20 shrink-0" bust={p.updatedAt} />
                <div className="flex min-w-0 flex-1 flex-col gap-1.5">
                  <p className="line-clamp-2 font-semibold leading-snug text-ink">{p.title}</p>
                  <p className="truncate text-xs text-ink-3">
                    {p.styleName ?? "Sans style"} · {p.config.format} · {p.duration ? duration(p.duration) : `${p.config.durationSec} s`}
                  </p>
                  <div className="mt-auto flex items-center gap-2">
                    <ProjectBadge status={p.status} />
                  </div>
                </div>
              </Link>
              <div className="mt-auto border-t border-line px-4 py-3">
                {busy ? (
                  <div className="flex items-center gap-3">
                    <Progress value={progress} active />
                    <span className="w-10 text-right font-mono text-xs text-ink-2">{Math.round(progress * 100)}%</span>
                    <IconButton label="Annuler" onClick={() => act(() => api.cancelProject(p.id))}>
                      <Square className="size-3.5" />
                    </IconButton>
                  </div>
                ) : (
                  <div className="flex items-center justify-between gap-2">
                    <StepTrack steps={p.steps} compact />
                    <div className="flex items-center gap-1">
                      <span className="text-xs text-ink-3">{relative(p.createdAt)}</span>
                      {(p.status === "draft" || p.status === "error" || p.status === "cancelled") && (
                        <IconButton label={p.status === "draft" ? "Lancer" : "Reprendre"} onClick={() => act(() => api.startProject(p.id))}>
                          <Play className="size-3.5" />
                        </IconButton>
                      )}
                    </div>
                  </div>
                )}
              </div>
            </Card>
          );
        })}
      </div>
    </div>
  );
}

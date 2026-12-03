import { ArrowRight, CalendarClock, CheckCircle2, Circle, Clapperboard, ExternalLink, Mic, Plus, Sparkles, TriangleAlert } from "lucide-react";
import { Link, useNavigate } from "react-router";
import { PlatformIcon, PostBadge, ProjectBadge, Stat, Thumb } from "../components/common";
import { Button, Card, CardHeader, Empty, Notice, PageHeader, Spinner } from "../components/ui";
import { api } from "../lib/api";
import { duration, formatDate, number, relative } from "../lib/format";
import { useAsync, useReloadOn } from "../lib/hooks";

export default function Dashboard() {
  const navigate = useNavigate();
  const { data, error, reload } = useAsync(() => api.dashboard());
  useReloadOn(["projects-changed", "project-updated", "posts-changed", "eleven-updated", "social-changed"], reload);

  if (error) return <Notice tone="danger" title="Impossible de charger le tableau de bord">{error}</Notice>;
  if (!data) return <Spinner className="m-10 size-6" />;

  const hasLlm = data.providers.some((p) => ["anthropic", "openai", "gemini"].includes(p));
  const checklist = [
    { ok: hasLlm, label: "Ajouter une clé Claude, GPT ou Gemini", to: "/models" },
    { ok: data.elevenTotal > 0, label: "Ajouter un compte ElevenLabs (voix)", to: "/voices" },
    { ok: data.ffmpegOk, label: "Installer FFmpeg (montage) — 1 clic", to: "/settings" },
    { ok: data.socialAccounts > 0, label: "Connecter YouTube, TikTok ou Instagram", to: "/publishing" },
  ];
  const setupDone = checklist.every((c) => c.ok);
  const voiceMinutes = Math.floor(data.elevenRemaining / 900);

  return (
    <div>
      <PageHeader
        title="Tableau de bord"
        subtitle="Ta chaîne de production vidéo IA : du sujet à la publication, en automatique."
        actions={
          <Button variant="primary" icon={<Plus className="size-4" />} onClick={() => navigate("/new")}>
            Nouvelle vidéo
          </Button>
        }
      />

      {!setupDone && (
        <Card className="mb-6 overflow-hidden">
          <div className="grid gap-0 md:grid-cols-[1fr_1.4fr]">
            <div className="gradient-bg relative p-6 text-white">
              <Sparkles className="mb-3 size-6" />
              <h2 className="text-lg font-bold">Bienvenue dans MyIAStudio</h2>
              <p className="mt-1 text-sm text-white/85">
                Quatre étapes pour générer et publier ta première vidéo. Tout reste sur ton ordinateur : tes clés sont chiffrées localement.
              </p>
            </div>
            <div className="flex flex-col divide-y divide-line">
              {checklist.map((c) => (
                <Link key={c.label} to={c.to} className="flex items-center gap-3 px-5 py-3 transition hover:bg-panel-2">
                  {c.ok ? <CheckCircle2 className="size-5 text-ok" /> : <Circle className="size-5 text-ink-3" />}
                  <span className={c.ok ? "text-ink-3 line-through" : "text-ink"}>{c.label}</span>
                  {!c.ok && <ArrowRight className="ml-auto size-4 text-ink-3" />}
                </Link>
              ))}
            </div>
          </div>
        </Card>
      )}

      <div className="mb-6 grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <Stat
          label="Vidéos"
          value={number(data.projectsDone)}
          hint={`${data.projectsTotal} projets · ${data.projectsRunning} en cours`}
          icon={<Clapperboard className="size-4" />}
        />
        <Stat
          label="Scripts à valider"
          value={number(data.projectsReview)}
          hint={data.projectsError ? `${data.projectsError} projet(s) en erreur` : "Aucune erreur"}
          icon={data.projectsError ? <TriangleAlert className="size-4" /> : <CheckCircle2 className="size-4" />}
          tone={data.projectsError ? "text-amber-300" : undefined}
        />
        <Stat
          label="Publications programmées"
          value={number(data.postsScheduled)}
          hint={`${data.postsPublished} publiées · ${data.postsFailed} en échec`}
          icon={<CalendarClock className="size-4" />}
        />
        <Stat
          label="Crédits voix restants"
          value={number(data.elevenRemaining)}
          hint={`≈ ${voiceMinutes} min de voix · ${data.elevenUsable}/${data.elevenTotal} comptes actifs`}
          icon={<Mic className="size-4" />}
        />
      </div>

      <div className="grid gap-6 xl:grid-cols-[1.5fr_1fr]">
        <Card>
          <CardHeader
            title="Projets récents"
            actions={
              <Link to="/projects" className="text-[13px] text-ink-2 hover:text-ink">
                Tout voir →
              </Link>
            }
          />
          {data.recentProjects.length === 0 ? (
            <Empty icon={<Clapperboard className="size-5" />} title="Aucune vidéo pour l'instant" action={<Button variant="primary" onClick={() => navigate("/new")}>Créer ma première vidéo</Button>}>
              Donne un sujet, choisis un style de référence, et l'IA s'occupe du script, de la voix, des visuels et du montage.
            </Empty>
          ) : (
            <div className="divide-y divide-line">
              {data.recentProjects.map((p) => (
                <Link key={p.id} to={`/projects/${p.id}`} className="flex items-center gap-4 px-5 py-3 transition hover:bg-panel-2/60">
                  <Thumb path={p.thumbnailPath} format={p.config.format} className="w-10 shrink-0" bust={p.updatedAt} />
                  <div className="min-w-0 flex-1">
                    <p className="truncate font-medium text-ink">{p.title}</p>
                    <p className="truncate text-xs text-ink-3">
                      {relative(p.createdAt)} · {p.config.format} · {p.duration ? duration(p.duration) : `${p.config.durationSec} s visées`}
                    </p>
                  </div>
                  <ProjectBadge status={p.status} />
                </Link>
              ))}
            </div>
          )}
        </Card>

        <div className="flex flex-col gap-6">
          <Card>
            <CardHeader
              title="Prochaines publications"
              actions={
                <Link to="/publishing" className="text-[13px] text-ink-2 hover:text-ink">
                  Calendrier →
                </Link>
              }
            />
            {data.upcomingPosts.length === 0 ? (
              <p className="px-5 py-6 text-[13px] text-ink-3">Rien de programmé. Ouvre une vidéo terminée et clique sur « Publier ».</p>
            ) : (
              <div className="divide-y divide-line">
                {data.upcomingPosts.map((p) => (
                  <div key={p.id} className="flex items-center gap-3 px-5 py-3">
                    <PlatformIcon platform={p.platform} />
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[13px] font-medium">{p.projectTitle}</p>
                      <p className="text-xs text-ink-3">
                        {p.accountName} · {formatDate(p.scheduledAt)}
                      </p>
                    </div>
                    <span className="text-xs text-ink-2">{relative(p.scheduledAt)}</span>
                  </div>
                ))}
              </div>
            )}
          </Card>
          <Card>
            <CardHeader title="Dernières publications" />
            {data.recentPosts.length === 0 ? (
              <p className="px-5 py-6 text-[13px] text-ink-3">Aucune publication ces 30 derniers jours.</p>
            ) : (
              <div className="divide-y divide-line">
                {data.recentPosts.map((p) => (
                  <div key={p.id} className="flex items-center gap-3 px-5 py-3">
                    <PlatformIcon platform={p.platform} />
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[13px] font-medium">{p.projectTitle}</p>
                      <p className="truncate text-xs text-ink-3" title={p.error ?? undefined}>
                        {p.status === "failed" ? p.error : `${p.accountName} · ${relative(p.updatedAt)}`}
                      </p>
                    </div>
                    {p.externalUrl ? (
                      <button onClick={() => api.openUrl(p.externalUrl!)} className="text-ink-3 hover:text-ink" title="Ouvrir">
                        <ExternalLink className="size-4" />
                      </button>
                    ) : (
                      <PostBadge status={p.status} />
                    )}
                  </div>
                ))}
              </div>
            )}
          </Card>
        </div>
      </div>
    </div>
  );
}

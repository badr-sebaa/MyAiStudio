// Éléments partagés : statuts, plateformes, vignettes, étapes.

import clsx from "clsx";
import { Check, Circle, Film, Loader2, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";
import { fileUrl } from "../lib/api";
import { POST_STATUS, PROJECT_STATUS, STEP_LABELS } from "../lib/format";
import type { Platform, PostStatus, ProjectStatus, Step } from "../lib/types";
import { Badge } from "./ui";

export function ProjectBadge({ status }: { status: ProjectStatus }) {
  const s = PROJECT_STATUS[status] ?? PROJECT_STATUS.draft;
  return (
    <Badge tone={s.tone}>
      {(status === "running" || status === "queued") && <Loader2 className="size-3 animate-spin" />}
      {s.label}
    </Badge>
  );
}

export function PostBadge({ status }: { status: PostStatus }) {
  const s = POST_STATUS[status] ?? POST_STATUS.scheduled;
  return (
    <Badge tone={s.tone}>
      {(status === "uploading" || status === "processing") && <Loader2 className="size-3 animate-spin" />}
      {s.label}
    </Badge>
  );
}

/** Pictogrammes simplifiés des plateformes. */
export function PlatformIcon({ platform, className }: { platform: Platform; className?: string }) {
  const cls = clsx("shrink-0", className ?? "size-4");
  if (platform === "youtube")
    return (
      <svg viewBox="0 0 24 24" className={clsx(cls, "text-red-500")} aria-label="YouTube" role="img">
        <rect x="2" y="5" width="20" height="14" rx="4" fill="currentColor" />
        <path d="M10 9l5 3-5 3z" fill="#fff" />
      </svg>
    );
  if (platform === "tiktok")
    return (
      <svg viewBox="0 0 24 24" className={clsx(cls, "text-ink")} aria-label="TikTok" role="img">
        <path
          d="M14 3h3a4 4 0 0 0 4 4v3a7 7 0 0 1-4-1.3V15a6 6 0 1 1-6-6v3a3 3 0 1 0 3 3V3z"
          fill="currentColor"
        />
      </svg>
    );
  return (
    <svg viewBox="0 0 24 24" className={clsx(cls, "text-pink-400")} aria-label="Instagram" role="img">
      <rect x="3" y="3" width="18" height="18" rx="5" fill="none" stroke="currentColor" strokeWidth="2" />
      <circle cx="12" cy="12" r="4" fill="none" stroke="currentColor" strokeWidth="2" />
      <circle cx="17.3" cy="6.7" r="1.2" fill="currentColor" />
    </svg>
  );
}

export function Thumb({
  path,
  format = "9:16",
  className,
  bust,
}: {
  path: string | null | undefined;
  format?: string;
  className?: string;
  bust?: number;
}) {
  const url = fileUrl(path, bust);
  const ratio = format === "16:9" ? "aspect-video" : format === "1:1" ? "aspect-square" : "aspect-[9/16]";
  return (
    <div className={clsx("relative overflow-hidden rounded-[14px] border border-white/10 bg-white/5", ratio, className)}>
      {url ? (
        <img src={url} alt="" className="size-full object-cover" draggable={false} />
      ) : (
        <div className="flex size-full items-center justify-center bg-gradient-to-br from-violet-900/40 via-fuchsia-900/20 to-rose-900/30">
          <Film className="size-6 text-ink-3" />
        </div>
      )}
    </div>
  );
}

export function StepTrack({ steps, compact }: { steps: Step[]; compact?: boolean }) {
  return (
    <div className={clsx("flex flex-wrap items-center", compact ? "gap-1" : "gap-2")}>
      {steps.map((s, i) => (
        <div key={s.step} className="flex items-center gap-1">
          <div
            title={`${STEP_LABELS[s.step]}${s.message ? ` — ${s.message}` : ""}`}
            className={clsx(
              "flex items-center gap-1.5 rounded-full border text-xs whitespace-nowrap",
              compact ? "size-6 justify-center" : "px-2.5 py-1",
              s.status === "done" && "border-emerald-500/30 bg-emerald-500/10 text-emerald-300",
              s.status === "running" && "border-fuchsia-500/40 bg-fuchsia-500/10 text-fuchsia-200",
              s.status === "error" && "border-red-500/40 bg-red-500/10 text-red-300",
              (s.status === "pending" || s.status === "skipped") && "border-line text-ink-3",
            )}
          >
            {s.status === "done" && <Check className="size-3" />}
            {s.status === "running" && <Loader2 className="size-3 animate-spin" />}
            {s.status === "error" && <TriangleAlert className="size-3" />}
            {(s.status === "pending" || s.status === "skipped") && <Circle className="size-2.5" />}
            {!compact && (
              <span>
                {STEP_LABELS[s.step]}
                {s.status === "running" && s.progress > 0 ? ` ${Math.round(s.progress * 100)} %` : ""}
              </span>
            )}
          </div>
          {!compact && i < steps.length - 1 && <div className="h-px w-3 bg-line-strong" />}
        </div>
      ))}
    </div>
  );
}

export function Stat({ label, value, hint, icon, tone }: { label: string; value: ReactNode; hint?: ReactNode; icon?: ReactNode; tone?: string }) {
  return (
    <div className="glass glow rounded-[22px] p-4">
      <div className="flex items-center justify-between text-[13px] text-ink-3">
        <span>{label}</span>
        {icon && (
          <span
            className={clsx(
              "flex size-8 items-center justify-center rounded-full bg-white/7 shadow-[inset_0_1px_0_rgb(255_255_255/0.12)]",
              tone ?? "text-ink-2",
            )}
          >
            {icon}
          </span>
        )}
      </div>
      <div className="mt-1 font-display text-[28px] leading-tight font-semibold tracking-[-0.02em] text-ink">{value}</div>
      {hint && <div className="mt-1 text-xs text-ink-3">{hint}</div>}
    </div>
  );
}

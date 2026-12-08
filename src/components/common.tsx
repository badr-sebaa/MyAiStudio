// Éléments partagés : statut de publication et pictogrammes des plateformes.

import clsx from "clsx";
import { Loader2 } from "lucide-react";
import { POST_STATUS } from "../lib/format";
import type { Platform, PostStatus } from "../lib/types";
import { Badge } from "./ui";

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

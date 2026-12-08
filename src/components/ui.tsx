// Composants d'interface réutilisables.

import clsx from "clsx";
import { Check, Copy, Loader2, X } from "lucide-react";
import { createPortal } from "react-dom";
import {
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type ButtonHTMLAttributes,
  type ComponentProps,
  type CSSProperties,
  type ReactNode,
  type SelectHTMLAttributes,
} from "react";
import { isTauri } from "../lib/api";
import type { Tone } from "../lib/format";

// Les matériaux (glass, btn-*, field, segmented...) sont définis dans index.css.

// ───────────────────────────── Boutons ─────────────────────────────

type Variant = "primary" | "secondary" | "ghost" | "danger";

const variants: Record<Variant, string> = {
  primary: "btn-tinted glow",
  secondary: "btn-glass glow text-ink",
  ghost: "text-ink-2 hover:bg-white/7 hover:text-ink",
  danger: "btn-danger",
};

export function Button({
  variant = "secondary",
  size = "md",
  loading,
  icon,
  className,
  children,
  disabled,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: Variant;
  size?: "sm" | "md";
  loading?: boolean;
  icon?: ReactNode;
}) {
  return (
    <button
      {...rest}
      disabled={disabled || loading}
      className={clsx(
        "inline-flex items-center justify-center gap-2 rounded-full font-medium whitespace-nowrap select-none",
        "transition duration-200 ease-spring active:scale-[0.97] disabled:active:scale-100",
        "disabled:cursor-not-allowed disabled:opacity-50",
        "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent",
        size === "sm" ? "h-8 px-3.5 text-[13px]" : "h-10 px-5",
        variants[variant],
        className,
      )}
    >
      {loading ? <Loader2 className="size-4 animate-spin" /> : icon}
      {children}
    </button>
  );
}

export function IconButton({
  label,
  className,
  children,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return (
    <button
      {...rest}
      title={label}
      aria-label={label}
      className={clsx(
        "inline-flex size-8 items-center justify-center rounded-full text-ink-2 transition hover:bg-white/8 hover:text-ink active:scale-95",
        "disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent",
        "focus-visible:outline-2 focus-visible:outline-accent",
        className,
      )}
    >
      {children}
    </button>
  );
}

// ───────────────────────────── Formulaires ─────────────────────────────

export function Field({
  label,
  hint,
  children,
  className,
}: {
  label: ReactNode;
  hint?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <label className={clsx("flex flex-col gap-1.5", className)}>
      <span className="text-[13px] font-medium text-ink-2">{label}</span>
      {children}
      {hint && <span className="text-xs leading-relaxed text-ink-3">{hint}</span>}
    </label>
  );
}

const inputBase = "field w-full rounded-xl px-3 text-ink placeholder:text-ink-3 disabled:opacity-60";

export function Input({ className, ...rest }: ComponentProps<"input">) {
  return <input {...rest} className={clsx(inputBase, "h-10", className)} />;
}

export function Textarea({ className, ...rest }: ComponentProps<"textarea">) {
  return <textarea {...rest} className={clsx(inputBase, "min-h-24 resize-y py-2 leading-relaxed", className)} />;
}

export function Select({
  className,
  options,
  ...rest
}: SelectHTMLAttributes<HTMLSelectElement> & { options: { value: string; label: string; disabled?: boolean }[] }) {
  return (
    <select {...rest} className={clsx(inputBase, "h-10 cursor-pointer pr-9", className)}>
      {options.map((o) => (
        <option key={o.value} value={o.value} disabled={o.disabled}>
          {o.label}
        </option>
      ))}
    </select>
  );
}

export function Toggle({
  checked,
  onChange,
  label,
  hint,
  disabled,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label?: ReactNode;
  hint?: ReactNode;
  disabled?: boolean;
}) {
  return (
    <label className={clsx("flex cursor-pointer items-start gap-3", disabled && "cursor-not-allowed opacity-60")}>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={clsx(
          "relative mt-0.5 h-6 w-[42px] shrink-0 rounded-full transition-shadow duration-300",
          "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent",
          checked ? "switch-on" : "switch-off",
        )}
      >
        <span
          className={clsx(
            "absolute top-0.5 left-0.5 size-5 rounded-full bg-white shadow-[0_2px_6px_rgb(0_0_0/0.45)] transition-transform duration-300 ease-spring",
            checked && "translate-x-[18px]",
          )}
        />
      </button>
      {(label || hint) && (
        <span className="flex flex-col">
          {label && <span className="text-[13px] font-medium text-ink">{label}</span>}
          {hint && <span className="text-xs text-ink-3">{hint}</span>}
        </span>
      )}
    </label>
  );
}

export function Slider({
  value,
  onChange,
  min,
  max,
  step,
  format,
}: {
  value: number;
  onChange: (v: number) => void;
  min: number;
  max: number;
  step: number;
  format?: (v: number) => string;
}) {
  const filled = max > min ? ((value - min) / (max - min)) * 100 : 0;
  return (
    <div className="flex items-center gap-3">
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="range w-full"
        style={{ "--p": `${Math.max(0, Math.min(100, filled))}%` } as CSSProperties}
      />
      <span className="w-14 text-right font-mono text-xs text-ink-2">{format ? format(value) : value}</span>
    </div>
  );
}

// ───────────────────────────── Indicateurs ─────────────────────────────

const tones: Record<Tone, string> = {
  neutral: "bg-line/60 text-ink-2 border-line-strong",
  info: "bg-sky-500/10 text-sky-300 border-sky-500/30",
  success: "bg-emerald-500/10 text-emerald-300 border-emerald-500/30",
  warning: "bg-amber-500/10 text-amber-300 border-amber-500/30",
  danger: "bg-red-500/10 text-red-300 border-red-500/30",
};

export function Badge({ tone = "neutral", children, className }: { tone?: Tone; children: ReactNode; className?: string }) {
  return (
    <span
      className={clsx(
        "inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs font-medium whitespace-nowrap",
        tones[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}

export function Progress({ value, active, tone = "accent" }: { value: number; active?: boolean; tone?: "accent" | "bad" | "ok" }) {
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/8 shadow-[inset_0_1px_2px_rgb(0_0_0/0.45)]">
      <div
        className={clsx(
          "h-full rounded-full transition-[width] duration-500",
          tone === "accent" && "gradient-bg shadow-[0_0_12px_rgb(217_70_239/0.55)]",
          tone === "bad" && "bg-bad",
          tone === "ok" && "bg-ok",
          active && "progress-active",
        )}
        style={{ width: `${Math.max(2, Math.min(100, value * 100))}%` }}
      />
    </div>
  );
}

export function Spinner({ className }: { className?: string }) {
  return <Loader2 className={clsx("size-4 animate-spin text-ink-3", className)} />;
}

export function Notice({ tone = "info", children, title }: { tone?: Tone; children: ReactNode; title?: string }) {
  return (
    <div className={clsx("rounded-2xl border px-4 py-3 text-[13px] leading-relaxed shadow-[inset_0_1px_0_rgb(255_255_255/0.06)]", tones[tone])}>
      {title && <p className="mb-0.5 font-semibold">{title}</p>}
      <div className="text-ink-2">{children}</div>
    </div>
  );
}

// ───────────────────────────── Fenêtres ─────────────────────────────

export function Modal({
  open,
  onClose,
  title,
  children,
  footer,
  wide,
}: {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  children: ReactNode;
  footer?: ReactNode;
  wide?: boolean;
}) {
  useEffect(() => {
    if (!open) return;
    const h = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [open, onClose]);
  if (!open) return null;
  // Rendue dans <body> : un panneau en verre (flou d'arrière-plan) retiendrait sinon la fenêtre à l'intérieur.
  return createPortal(
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4 backdrop-blur-[6px]" onMouseDown={onClose}>
      <div
        role="dialog"
        aria-modal="true"
        onMouseDown={(e) => e.stopPropagation()}
        className={clsx(
          "glass glass-float flex max-h-[92vh] w-full animate-pop flex-col overflow-hidden rounded-[28px]",
          wide ? "max-w-4xl" : "max-w-lg",
        )}
      >
        <div className="flex items-center justify-between border-b border-line px-6 py-4">
          <h2 className="font-display text-[17px] font-semibold">{title}</h2>
          <IconButton label="Fermer" onClick={onClose}>
            <X className="size-4" />
          </IconButton>
        </div>
        <div className="flex-1 overflow-y-auto px-6 py-5">{children}</div>
        {footer && <div className="flex justify-end gap-2 border-t border-line bg-black/10 px-6 py-3.5">{footer}</div>}
      </div>
    </div>,
    document.body,
  );
}

/** Menu déroulant : `trigger` reçoit l'état et la fonction d'ouverture, `children` la fonction de fermeture. */
export function Popover({
  trigger,
  children,
  align = "end",
  side = "bottom",
  className,
}: {
  trigger: (open: boolean, toggle: () => void) => ReactNode;
  children: (close: () => void) => ReactNode;
  align?: "start" | "end";
  side?: "top" | "bottom";
  className?: string;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
    };
  }, [open]);
  return (
    <div ref={ref} className="relative">
      {trigger(open, () => setOpen((v) => !v))}
      {open && (
        <div
          className={clsx(
            "glass-float absolute z-40 min-w-60 animate-pop rounded-2xl p-1.5",
            side === "top" ? "bottom-full mb-2" : "top-full mt-2",
            align === "end" ? "right-0" : "left-0",
            className,
          )}
        >
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  );
}

export function MenuItem({
  icon,
  children,
  onClick,
  danger,
  hint,
}: {
  icon?: ReactNode;
  children: ReactNode;
  onClick: () => void;
  danger?: boolean;
  hint?: ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={clsx(
        "flex w-full items-start gap-3 rounded-xl px-3 py-2.5 text-left transition hover:bg-white/8",
        danger ? "text-red-300" : "text-ink",
      )}
    >
      {icon && <span className="mt-0.5 shrink-0 [&_svg]:size-4">{icon}</span>}
      <span className="min-w-0">
        <span className="block text-[14px] font-medium">{children}</span>
        {hint && <span className="block text-xs text-ink-3">{hint}</span>}
      </span>
    </button>
  );
}

/** Bouton « Copier » avec confirmation visuelle. */
export function CopyButton({ text, label = "Copier" }: { text: string; label?: string }) {
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      onClick={() => {
        void navigator.clipboard?.writeText(text).then(() => {
          setDone(true);
          setTimeout(() => setDone(false), 1500);
        });
      }}
      className={clsx(
        "inline-flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs font-medium transition",
        done ? "bg-emerald-500/15 text-emerald-300" : "text-ink-3 hover:bg-white/8 hover:text-ink",
      )}
    >
      {done ? <Check className="size-3.5" /> : <Copy className="size-3.5" />}
      {done ? "Copié" : label}
    </button>
  );
}

// ───────────────────────────── Notifications ─────────────────────────────

type Toast = { id: number; tone: Tone; text: string };
let toasts: Toast[] = [];
let seq = 0;
const listeners = new Set<() => void>();
const emit = () => listeners.forEach((l) => l());

export function toast(text: string, tone: Tone = "success") {
  const id = ++seq;
  toasts = [...toasts, { id, tone, text }];
  emit();
  setTimeout(() => {
    toasts = toasts.filter((t) => t.id !== id);
    emit();
  }, tone === "danger" ? 9000 : 4500);
}

export function Toaster() {
  const list = useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => toasts,
  );
  return (
    <div className="pointer-events-none fixed right-4 bottom-4 z-[60] flex w-96 max-w-[calc(100vw-2rem)] flex-col gap-2">
      {list.map((t) => (
        <div
          key={t.id}
          className="glass glass-float pointer-events-auto flex animate-pop items-start gap-2.5 rounded-2xl px-4 py-3 text-[13px] leading-relaxed selectable"
        >
          <span
            className={clsx(
              "mt-[7px] size-2 shrink-0 rounded-full",
              t.tone === "danger"
                ? "bg-bad shadow-[0_0_10px_var(--color-bad)]"
                : t.tone === "warning"
                  ? "bg-warn shadow-[0_0_10px_var(--color-warn)]"
                  : t.tone === "info"
                    ? "bg-info shadow-[0_0_10px_var(--color-info)]"
                    : "bg-ok shadow-[0_0_10px_var(--color-ok)]",
            )}
          />
          <span className="min-w-0">{t.text}</span>
        </div>
      ))}
    </div>
  );
}

/** Demande de confirmation (boîte de dialogue native). */
export async function confirmAction(message: string, title = "MyIAStudio"): Promise<boolean> {
  if (isTauri) {
    const { confirm } = await import("@tauri-apps/plugin-dialog");
    return confirm(message, { title, kind: "warning", okLabel: "Confirmer", cancelLabel: "Annuler" });
  }
  return window.confirm(message);
}

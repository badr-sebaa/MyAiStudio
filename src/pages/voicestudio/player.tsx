// Lecteur de l'onglet VoiceStudio : une seule écoute à la fois, barre de lecture en bas de l'écran
// (comme dans l'application VoiceStudio). L'audio est lu depuis la mémoire : sous Linux, le lecteur de
// WebKitGTK ne sait pas ouvrir les fichiers locaux.

import { Download, X } from "lucide-react";
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { audioType } from "../../components/VoiceStudio";
import { IconButton, toast } from "../../components/ui";
import { errorText } from "../../lib/api";
import { exportMedia, PlayPauseIcon } from "./shared";

export interface Track {
  /** Identifiant unique (même clé = même son : un 2ᵉ clic met en pause). */
  key: string;
  title: string;
  meta?: string;
  load: () => Promise<ArrayBuffer | null>;
  /** Fichier de VoiceStudio à proposer à l'enregistrement. */
  download?: { path: string; name: string };
}

type Status = "loading" | "playing" | "paused";

interface PlayerState {
  track: Track | null;
  status: Status;
  time: number;
  duration: number;
}

interface Player {
  state: PlayerState;
  /** Lit (ou met en pause / reprend) ce son. */
  toggle: (track: Track) => void;
  play: (track: Track) => void;
  seek: (time: number) => void;
  close: () => void;
  /** État d'un son dans une liste : chargement, lecture, sinon rien. */
  statusOf: (key: string) => "loading" | "playing" | undefined;
}

const IDLE: PlayerState = { track: null, status: "paused", time: 0, duration: 0 };
const Ctx = createContext<Player | null>(null);

export function usePlayback(): Player {
  const p = useContext(Ctx);
  if (!p) throw new Error("usePlayback hors de PlayerProvider");
  return p;
}

export function PlayerProvider({ children }: { children: ReactNode }) {
  const audio = useRef<HTMLAudioElement | null>(null);
  const objectUrl = useRef<string | null>(null);
  const token = useRef(0);
  const [state, setState] = useState<PlayerState>(IDLE);
  const stateRef = useRef(state);
  stateRef.current = state;

  const release = useCallback(() => {
    if (audio.current) {
      audio.current.onended = audio.current.ontimeupdate = audio.current.onloadedmetadata = null;
      audio.current.pause();
    }
    audio.current = null;
    if (objectUrl.current) URL.revokeObjectURL(objectUrl.current);
    objectUrl.current = null;
  }, []);
  // En quittant l'onglet : arrêt du son, et un son encore en chargement ne démarrera pas.
  useEffect(
    () => () => {
      token.current += 1;
      release();
    },
    [release],
  );

  const play = useCallback(
    async (track: Track) => {
      token.current += 1;
      const mine = token.current;
      release();
      setState({ track, status: "loading", time: 0, duration: 0 });
      try {
        const buf = await track.load();
        if (token.current !== mine) return;
        if (!buf?.byteLength) throw new Error("L'écoute fonctionne dans l'application MyIAStudio.");
        const url = URL.createObjectURL(new Blob([buf], { type: audioType(buf) }));
        objectUrl.current = url;
        const a = new Audio(url);
        audio.current = a;
        const mineOnly = (f: () => void) => () => token.current === mine && f();
        a.ontimeupdate = mineOnly(() => setState((s) => ({ ...s, time: a.currentTime })));
        a.onloadedmetadata = mineOnly(() => setState((s) => ({ ...s, duration: Number.isFinite(a.duration) ? a.duration : s.duration })));
        a.onended = mineOnly(() => setState((s) => ({ ...s, status: "paused", time: 0 })));
        await a.play();
        if (token.current === mine) setState((s) => ({ ...s, status: "playing", duration: Number.isFinite(a.duration) ? a.duration : s.duration }));
      } catch (e) {
        if (token.current !== mine) return;
        release();
        setState(IDLE);
        toast(errorText(e), "danger");
      }
    },
    [release],
  );

  const toggle = useCallback(
    (track: Track) => {
      const s = stateRef.current;
      const a = audio.current;
      if (s.track?.key === track.key) {
        if (s.status === "loading") return;
        if (a && a.paused) {
          void a.play().then(() => setState((x) => ({ ...x, status: "playing" })));
          return;
        }
        if (a) {
          a.pause();
          setState((x) => ({ ...x, status: "paused" }));
          return;
        }
      }
      void play(track);
    },
    [play],
  );

  const seek = useCallback((time: number) => {
    if (!audio.current) return;
    audio.current.currentTime = time;
    setState((s) => ({ ...s, time }));
  }, []);

  const close = useCallback(() => {
    token.current += 1;
    release();
    setState(IDLE);
  }, [release]);

  const value = useMemo<Player>(
    () => ({
      state,
      toggle,
      play: (t) => void play(t),
      seek,
      close,
      statusOf: (key) => (state.track?.key !== key ? undefined : state.status === "loading" ? "loading" : state.status === "playing" ? "playing" : undefined),
    }),
    [state, toggle, play, seek, close],
  );
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

const clock = (t: number) => {
  const s = Math.max(0, Math.floor(t));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};

/** Barre de lecture, en bas de l'onglet (cachée quand rien n'a été écouté). */
export function PlayerBar() {
  const { state, toggle, seek, close } = usePlayback();
  const { track, status, time, duration } = state;
  if (!track) return null;
  const filled = duration > 0 ? (time / duration) * 100 : 0;
  return (
    <div className="flex shrink-0 animate-pop items-center gap-3 border-t border-line bg-black/15 px-5 py-3">
      <button
        type="button"
        onClick={() => toggle(track)}
        aria-label={status === "playing" ? "Pause" : "Lecture"}
        className="btn-tinted glow flex size-10 shrink-0 items-center justify-center rounded-full transition active:scale-95"
      >
        <PlayPauseIcon state={status === "paused" ? undefined : status} />
      </button>
      <div className="w-56 min-w-0 shrink-0">
        <p className="truncate text-[14px] font-medium text-ink" title={track.title}>
          {track.title}
        </p>
        {track.meta && <p className="truncate text-xs text-ink-3">{track.meta}</p>}
      </div>
      <span className="w-10 text-right font-mono text-xs text-ink-3">{clock(time)}</span>
      <input
        type="range"
        min={0}
        max={duration || 1}
        step={0.01}
        value={Math.min(time, duration || 1)}
        disabled={!duration}
        onChange={(e) => seek(Number(e.target.value))}
        className="range min-w-0 flex-1"
        style={{ "--p": `${Math.max(0, Math.min(100, filled))}%` } as CSSProperties}
        aria-label="Position de lecture"
      />
      <span className="w-10 font-mono text-xs text-ink-3">{duration ? clock(duration) : "–:––"}</span>
      {track.download && (
        <IconButton label="Enregistrer le fichier" onClick={() => track.download && void exportMedia(track.download.path, track.download.name)}>
          <Download className="size-4" />
        </IconButton>
      )}
      <IconButton label="Fermer le lecteur" onClick={close}>
        <X className="size-4" />
      </IconButton>
    </div>
  );
}

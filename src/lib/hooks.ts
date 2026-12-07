// Petits hooks utilitaires : écoute des événements du backend.

import { useEffect, useRef } from "react";
import { on } from "./api";

/** Abonnement à un événement émis par Rust (désabonnement automatique). */
export function useEvent<T>(event: string, handler: (payload: T) => void) {
  const ref = useRef(handler);
  ref.current = handler;
  useEffect(() => {
    let off: (() => void) | undefined;
    let cancelled = false;
    void on<T>(event, (p) => ref.current(p)).then((u) => {
      if (cancelled) u();
      else off = u;
    });
    return () => {
      cancelled = true;
      off?.();
    };
  }, [event]);
}

/** Recharge une donnée quand un des événements donnés arrive (regroupé sur 250 ms). */
export function useReloadOn(events: string[], reload: () => void) {
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const ref = useRef(reload);
  ref.current = reload;
  useEffect(() => {
    const offs: (() => void)[] = [];
    let cancelled = false;
    for (const ev of events) {
      void on(ev, () => {
        clearTimeout(timer.current);
        timer.current = setTimeout(() => ref.current(), 250);
      }).then((u) => (cancelled ? u() : offs.push(u)));
    }
    return () => {
      cancelled = true;
      clearTimeout(timer.current);
      offs.forEach((u) => u());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [events.join("|")]);
}

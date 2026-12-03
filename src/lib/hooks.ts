// Petits hooks utilitaires : chargement asynchrone et écoute des événements du backend.

import { useCallback, useEffect, useRef, useState, type DependencyList } from "react";
import { errorText, on } from "./api";

export function useAsync<T>(loader: () => Promise<T>, deps: DependencyList = []) {
  const [data, setData] = useState<T | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const loaderRef = useRef(loader);
  loaderRef.current = loader;

  const reload = useCallback(async () => {
    try {
      const v = await loaderRef.current();
      setData(v);
      setError(null);
      return v;
    } catch (e) {
      setError(errorText(e));
      return undefined;
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    setLoading(true);
    void reload();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);

  return { data, setData, error, loading, reload };
}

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

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./index.css";

// Pas de menu contextuel du navigateur dans l'application (sauf dans les champs de saisie).
window.addEventListener("contextmenu", (e) => {
  const t = e.target as HTMLElement;
  if (!t.closest("input, textarea, [contenteditable], .selectable")) e.preventDefault();
});

// Reflet du verre qui suit le pointeur sur les éléments « .glow » (au plus une fois par image).
let frame = 0;
let pointer: PointerEvent | null = null;
window.addEventListener(
  "pointermove",
  (e) => {
    pointer = e;
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      const ev = pointer;
      const el = ev && ev.target instanceof Element ? ev.target.closest<HTMLElement>(".glow") : null;
      if (!ev || !el) return;
      const r = el.getBoundingClientRect();
      el.style.setProperty("--mx", `${ev.clientX - r.left}px`);
      el.style.setProperty("--my", `${ev.clientY - r.top}px`);
    });
  },
  { passive: true },
);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

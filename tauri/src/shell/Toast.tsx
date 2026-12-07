import { useEffect, useRef, useState } from "react";
import { useUi } from "../state/ui";
import css from "./Shell.module.css";

/** A notice that floats at the bottom right: gone after a few seconds (longer with a file to open), held while the pointer is on it. */
export function Toast() {
  const message = useUi((s) => s.message);
  const say = useUi((s) => s.say);
  const [held, setHeld] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => {
    window.clearTimeout(timer.current);
    if (!message || !message.text || held) return;
    timer.current = window.setTimeout(() => say(""), message.action ? 12000 : message.error ? 8000 : 5000);
    return () => window.clearTimeout(timer.current);
  }, [message, held, say]);
  if (!message || !message.text) return null;
  return (
    <div className={`${css.toast} ${message.error ? css.toastError : ""}`} role="log" aria-live="polite" onPointerEnter={() => setHeld(true)} onPointerLeave={() => setHeld(false)}>
      <span className={css.toastDot} />
      <div>
        <div>{message.text}</div>
        {message.action && (
          <button type="button" className={css.link} onClick={() => { const a = message.action; say(""); a?.run(); }}>{message.action.label}</button>
        )}
      </div>
      <button type="button" className={css.toastClose} aria-label="×" onClick={() => say("")}>×</button>
    </div>
  );
}

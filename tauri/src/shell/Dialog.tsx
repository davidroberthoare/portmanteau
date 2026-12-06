import { useEffect, useRef, type ReactNode } from "react";
import css from "./Shell.module.css";

/** A modal dialog on the browser's own <dialog>: focus stays inside and Esc closes it. */
export function Dialog({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog ref={ref} className={css.dialog} aria-label={title} onClose={onClose} onCancel={onClose}>
      <h2 className={css.heading}>{title}</h2>
      {children}
    </dialog>
  );
}

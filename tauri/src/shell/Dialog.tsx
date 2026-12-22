import { useEffect, useRef, type ReactNode } from "react";
import { tr } from "../i18n";
import { useHelp, type HelpTopic } from "../state/help";
import css from "./Shell.module.css";

/** A modal dialog on the browser's own <dialog>: focus stays inside and Esc closes it. */
export function Dialog({ title, onClose, help, children }: { title: string; onClose: () => void; help?: HelpTopic; children: ReactNode }) {
  const show = useHelp((s) => s.show);
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog ref={ref} className={css.dialog} aria-label={title} onClose={onClose} onCancel={onClose}>
      <div className={css.dialogTop}>
        <h2 className={css.heading}>{title}</h2>
        {help && <button type="button" className={css.helpLink} onClick={() => show(help)}>{tr("How sharing works")}</button>}
      </div>
      {children}
    </dialog>
  );
}

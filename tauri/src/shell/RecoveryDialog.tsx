import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./Shell.module.css";

/** How often the safety copy is refreshed while the project has unsaved changes. */
const EVERY_MS = 120_000;

/**
 * After a run that did not end cleanly: offers the safety copy back. Also keeps the copy fresh
 * while the project is unsaved (the program side removes it when the project is saved).
 */
export function RecoveryDialog() {
  const ref = useRef<HTMLDialogElement>(null);
  const [offer, setOffer] = useState<{ title: string; saved: string; original: string | null } | null>(null);
  const say = useUi((s) => s.say);
  useEffect(() => {
    void api.recoveryInfo().then(setOffer, () => {});
    const timer = setInterval(() => void api.recoveryKeep().catch(() => {}), EVERY_MS);
    return () => clearInterval(timer);
  }, []);
  useEffect(() => {
    const d = ref.current;
    if (d && offer && !d.open) d.showModal();
  }, [offer]);
  const answer = (a: "restore" | "discard" | "later") => {
    ref.current?.close();
    setOffer(null);
    void api.recoveryAnswer(a).then(
      () => a === "restore" && say(tr("The unsaved changes are back. Save the project to keep them.")),
      (e: Error) => say(e.message, true),
    );
  };
  return (
    <dialog ref={ref} className={css.dialog} aria-label={tr("Unsaved work found")} onCancel={(e) => { e.preventDefault(); answer("later"); }}>
      {offer && (
        <>
          <h2 style={{ marginTop: 0 }}>{tr("Unsaved work found")}</h2>
          <p>{trf("Portmanteau did not close properly last time. A safety copy of “{title}” from {saved} was kept.", { title: offer.title, saved: offer.saved })}</p>
          {offer.original && <p className={css.menuHeading}>{offer.original}</p>}
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <button type="button" onClick={() => answer("restore")}>{tr("Bring it back")}</button>
            <button type="button" onClick={() => answer("discard")}>{tr("Discard it")}</button>
            <button type="button" onClick={() => answer("later")}>{tr("Decide later")}</button>
          </div>
        </>
      )}
    </dialog>
  );
}

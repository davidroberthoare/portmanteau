import { useState } from "react";
import { PROJECT_KINDS, type ProjectKind } from "../api";
import { tr } from "../i18n";
import { Dialog } from "./Dialog";
import css from "./Shell.module.css";

function kindLabel(k: ProjectKind): string {
  switch (k) {
    case "Novel": return tr("Novel");
    case "Film": return tr("Film");
    case "Television": return tr("Television");
    case "Theatre": return tr("Theatre");
    case "Mixed": return tr("Mixed");
  }
}

export function NewProjectDialog({ onCreate, onClose }: { onCreate: (title: string, kind: ProjectKind) => void; onClose: () => void }) {
  const [title, setTitle] = useState("");
  const [kind, setKind] = useState<ProjectKind>("Novel");
  return (
    <Dialog title={tr("New project")} onClose={onClose}>
      <form
        className={css.form}
        method="dialog"
        onSubmit={(e) => {
          e.preventDefault();
          onCreate(title, kind);
          onClose();
        }}
      >
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Title")}</span>
          <input autoFocus value={title} onChange={(e) => setTitle(e.target.value)} placeholder={tr("Untitled")} />
        </label>
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Kind")}</span>
          <select value={kind} onChange={(e) => setKind(e.target.value as ProjectKind)}>
            {PROJECT_KINDS.map((k) => (
              <option key={k} value={k}>{kindLabel(k)}</option>
            ))}
          </select>
        </label>
        <div className={css.buttons}>
          <button type="button" onClick={onClose}>{tr("Cancel")}</button>
          <button type="submit" className={css.primary}>{tr("Create")}</button>
        </div>
      </form>
    </Dialog>
  );
}

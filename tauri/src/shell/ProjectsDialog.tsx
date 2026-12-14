import { useEffect, useState } from "react";
import { transport } from "../api/transport";
import { confirm } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { Dialog } from "./Dialog";
import css from "./Shell.module.css";

type Row = { id: string; title: string; updated: number; current: boolean };

/** The projects kept in this browser (web version): open one, or remove one you no longer want. */
export function ProjectsDialog({ onClose, onOpen }: { onClose: () => void; onOpen: (id: string) => void }) {
  const [rows, setRows] = useState<Row[] | null>(null);
  const load = () => void transport().projects?.list().then(setRows);
  useEffect(load, []);
  const remove = async (row: Row) => {
    const sure = await confirm(trf("Remove “{title}” from this browser? This cannot be undone.", { title: row.title || tr("Untitled") }), tr("Remove"), tr("Cancel"), tr("Remove"));
    if (sure) void transport().projects?.remove(row.id).then(load);
  };
  return (
    <Dialog title={tr("Projects in this browser")} onClose={onClose}>
      {rows && rows.length === 0 && <p>{tr("No projects are kept here yet.")}</p>}
      <ul style={{ listStyle: "none", margin: 0, padding: 0, display: "flex", flexDirection: "column", gap: 6, minWidth: 360 }}>
        {rows?.map((row) => (
          <li key={row.id} style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <span style={{ flex: 1 }}>
              <strong>{row.title || tr("Untitled")}</strong>
              <span className={css.rowWords}> {new Date(row.updated).toLocaleString()}</span>
            </span>
            {row.current ? <span className={css.rowWords}>{tr("Open now")}</span> : (
              <>
                <button type="button" onClick={() => { onOpen(row.id); onClose(); }}>{tr("Open")}</button>
                <button type="button" onClick={() => void remove(row)}>{tr("Remove")}</button>
              </>
            )}
          </li>
        ))}
      </ul>
      <p className={css.rowWords}>{tr("Projects are kept in this browser only. Export a zip to keep a copy somewhere else.")}</p>
      <button type="button" onClick={onClose}>{tr("Close")}</button>
    </Dialog>
  );
}

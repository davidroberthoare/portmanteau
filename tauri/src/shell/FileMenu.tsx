import { useEffect, useRef, useState } from "react";
import { tr } from "../i18n";
import css from "./Shell.module.css";

export interface FileMenuProps {
  recent: string[];
  onNew: () => void;
  onOpen: () => void;
  onOpenRecent: (path: string) => void;
  onSave: () => void;
  onSaveAs: () => void;
  onImport: () => void;
  /** Absent in a copy someone sent: it is not passed on. */
  onShare?: () => void;
  onSentBack?: () => void;
  /** Present when something from this project is shared by link. */
  onLinks?: () => void;
  /** The desktop app only: in a browser a link is simply opened. */
  onOpenLink?: () => void;
  onOpenZip: () => void;
  onPackZip: () => void;
  onCheckpoint: () => void;
  onCompile: () => void;
  /** The projects kept in this browser (web version only). */
  onProjects?: () => void;
}

/** The last two parts of a path, e.g. "Portmanteau/book.portmanteau". */
function shortName(path: string): string {
  return path.replace(/[\\/]+$/, "").split(/[\\/]/).slice(-2).join("/");
}

export function FileMenu(p: FileMenuProps) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("pointerdown", away);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("pointerdown", away);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);
  const item = (label: string, run: () => void, hint?: string) => (
    <button role="menuitem" className={css.menuItem} onClick={() => { setOpen(false); run(); }}>
      <span>{label}</span>
      {hint && <span className={css.rowWords}>{hint}</span>}
    </button>
  );
  return (
    <div className={css.menuBox} ref={box}>
      <button className={css.menuButton} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>{tr("File")}</button>
      {open && (
        <div role="menu" className={css.menu}>
          {item(tr("New project…"), p.onNew, "Ctrl+N")}
          {item(tr("Open project…"), p.onOpen, "Ctrl+O")}
          {p.onProjects && item(tr("Projects in this browser…"), p.onProjects)}
          {p.recent.length > 0 && <div className={css.menuHeading}>{tr("Open recent")}</div>}
          {p.recent.map((path) => (
            <button key={path} role="menuitem" className={css.menuItem} title={path} onClick={() => { setOpen(false); p.onOpenRecent(path); }}>
              {shortName(path)}
            </button>
          ))}
          <div className={css.menuRule} />
          {item(tr("Open project zip…"), p.onOpenZip)}
          {p.onOpenLink && item(tr("Open a shared link…"), p.onOpenLink)}
          {item(tr("Export project as zip…"), p.onPackZip)}
          {item(tr("Import…"), p.onImport)}
          <div className={css.menuRule} />
          {p.onShare && item(tr("Share with someone…"), p.onShare)}
          {p.onSentBack && item(tr("Open what someone sent back…"), p.onSentBack)}
          {p.onLinks && item(tr("Shared links…"), p.onLinks)}
          <div className={css.menuRule} />
          {item(tr("Save"), p.onSave, "Ctrl+S")}
          {item(tr("Save as…"), p.onSaveAs, "Ctrl+Shift+S")}
          {item(tr("Save checkpoint"), p.onCheckpoint)}
          <div className={css.menuRule} />
          {item(tr("Compile and export…"), p.onCompile, "Ctrl+Shift+E")}
        </div>
      )}
    </div>
  );
}

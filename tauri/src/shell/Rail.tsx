import { BookOpen, Command, Database, FolderKanban, History, LayoutGrid, ListTree, Printer, Search, Settings, StickyNote } from "lucide-react";
import type { ReactNode } from "react";
import { tr } from "../i18n";
import { useUi, VIEWS, type View } from "../state/ui";
import css from "./Shell.module.css";

const ICONS: Record<View, ReactNode> = {
  write: <BookOpen size={20} />,
  corkboard: <LayoutGrid size={20} />,
  outline: <ListTree size={20} />,
  research: <StickyNote size={20} />,
  search: <Search size={20} />,
  database: <Database size={20} />,
  history: <History size={20} />,
  project: <FolderKanban size={20} />,
  compile: <Printer size={20} />,
  agent: <Command size={20} />,
  settings: <Settings size={20} />,
};

export function viewLabel(v: View): string {
  switch (v) {
    case "write": return tr("Write");
    case "corkboard": return tr("Corkboard");
    case "outline": return tr("Outline");
    case "research": return tr("Research");
    case "search": return tr("Search");
    case "database": return tr("Database");
    case "history": return tr("Versions");
    case "project": return tr("Project");
    case "compile": return tr("Compile");
    case "agent": return tr("Command desk");
    case "settings": return tr("Settings");
  }
}

export function Rail() {
  const { view, setView } = useUi();
  return (
    <nav className={css.rail} aria-label={tr("Pages")}>
      {VIEWS.map((v) => (
        <button key={v} className={css.railButton} aria-current={view === v ? "page" : undefined} onClick={() => setView(v)} title={viewLabel(v)}>
          {ICONS[v]}
          <span>{viewLabel(v)}</span>
        </button>
      ))}
    </nav>
  );
}

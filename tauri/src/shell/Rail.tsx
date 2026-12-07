import * as Icon from "./icons";
import type { ReactNode } from "react";
import { tr } from "../i18n";
import { useUi, VIEWS, type View } from "../state/ui";
import css from "./Shell.module.css";

const ICONS: Record<View, ReactNode> = {
  write: <Icon.Write size={22} />,
  corkboard: <Icon.Corkboard size={22} />,
  outline: <Icon.Outline size={22} />,
  research: <Icon.Research size={22} />,
  search: <Icon.Search size={22} />,
  database: <Icon.Database size={22} />,
  history: <Icon.History size={22} />,
  project: <Icon.Project size={22} />,
  compile: <Icon.Compile size={22} />,
  agent: <Icon.Agent size={22} />,
  settings: <Icon.Settings size={22} />,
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
      {VIEWS.filter((v) => v !== "agent").map((v) => (
        <button key={v} className={css.railButton} aria-current={view === v ? "page" : undefined} onClick={() => setView(v)} title={viewLabel(v)}>
          {ICONS[v]}
          <span>{viewLabel(v)}</span>
        </button>
      ))}
    </nav>
  );
}

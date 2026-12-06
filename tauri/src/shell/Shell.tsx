import type { PointerEvent } from "react";
import { trf, tr } from "../i18n";
import { useUi } from "../state/ui";
import { Binder } from "./Binder";
import { Rail, viewLabel } from "./Rail";
import css from "./Shell.module.css";
import { useProjectData } from "./useProjectData";

/** A drag handle on a panel edge; `side` says which way growing the panel moves the pointer. */
function Grip({ panel, side }: { panel: "binder" | "inspector"; side: 1 | -1 }) {
  const resize = useUi((s) => s.resize);
  const start = (e: PointerEvent<HTMLDivElement>) => {
    const from = e.clientX;
    const width = panel === "binder" ? useUi.getState().binderWidth : useUi.getState().inspectorWidth;
    const move = (m: globalThis.PointerEvent) => resize(panel, width + side * (m.clientX - from));
    const up = () => {
      resize(panel, useUi.getState()[panel === "binder" ? "binderWidth" : "inspectorWidth"], true);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  return <div className={css.grip} onPointerDown={start} role="separator" aria-orientation="vertical" />;
}

export function Shell() {
  const { view, selectedId, binderWidth, inspectorWidth } = useUi();
  const { info, rows, pages, error } = useProjectData();
  const selected = rows.find((r) => r.id === selectedId) ?? null;
  return (
    <div className={css.shell}>
      <header className={css.topbar}>
        <span className={css.brand}>Portmanteau</span>
        <span className={css.projectTitle}>{info?.title ?? ""}</span>
        <input className={css.search} type="search" placeholder={tr("Search the project")} aria-label={tr("Search the project")} />
      </header>
      <div className={css.body}>
        <Rail />
        <aside className={`${css.panel} ${css.binder}`} style={{ width: binderWidth }}>
          <Binder rows={rows} />
        </aside>
        <Grip panel="binder" side={1} />
        <main className={css.centre}>
          {error && <div className={css.error}>{error}</div>}
          <section className={css.page}>
            <h1 className={css.heading}>{view === "write" ? (selected?.title ?? tr("Nothing selected")) : viewLabel(view)}</h1>
            <p className={css.muted}>{view === "write" ? tr("The editor arrives in a later step.") : tr("This page arrives in a later step.")}</p>
          </section>
        </main>
        <Grip panel="inspector" side={-1} />
        <aside className={`${css.panel} ${css.inspector}`} style={{ width: inspectorWidth }}>
          {selected ? (
            <>
              <p className={css.fact}><span className={css.factLabel}>{tr("Title")}</span>{selected.title || tr("Untitled")}</p>
              <p className={css.fact}><span className={css.factLabel}>{tr("Words")}</span>{selected.words}</p>
              <p className={css.fact}><span className={css.factLabel}>{tr("Status")}</span>{selected.status || "—"}</p>
            </>
          ) : (
            <p className={css.muted}>{tr("Select a document to see its details.")}</p>
          )}
        </aside>
      </div>
      <footer className={css.status}>
        <span className={css.dot} style={{ background: info?.dirty ? "var(--accent)" : "var(--success)" }} />
        <span>{info?.dirty ? tr("Unsaved changes") : tr("All changes saved")}</span>
        <span className={css.spacer} />
        <span>{trf("{n} words", { n: info?.words ?? 0 })}</span>
        {pages !== null && <span>{trf("{n} pages", { n: pages })}</span>}
      </footer>
    </div>
  );
}

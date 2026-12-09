import { useState } from "react";
import type { CompileSettings } from "../api";
import type { ElementStyle } from "../api/types/ElementStyle";
import { tr } from "../i18n";
import css from "./views.module.css";
import { StyleFields } from "./StyleFields";

type Key = Exclude<keyof CompileSettings["styles"], "custom">;
const ELEMENTS: [Key, () => string][] = [
  ["body", () => tr("Body text")], ["chapter_heading", () => tr("Chapter heading")], ["subheading", () => tr("Subheading")],
  ["title_page_title", () => tr("Title page: title")], ["title_page_subtitle", () => tr("Title page: subtitle")], ["title_page_author", () => tr("Title page: author")],
  ["scene_heading", () => tr("Scene heading")], ["action", () => tr("Action")], ["character", () => tr("Character")], ["parenthetical", () => tr("Parenthetical")],
  ["dialogue", () => tr("Dialogue")], ["transition", () => tr("Transition")], ["act", () => tr("Act")], ["scene", () => tr("Scene")],
  ["stage_direction", () => tr("Stage direction")], ["general", () => tr("General")],
];
/** The type of each kind of element for this one output format (the project's base styles seed it, then it diverges). */
export function CompileStyles({ s, set }: { s: CompileSettings; set: (patch: Record<string, unknown>) => void }) {
  const [key, setKey] = useState<Key>("body");
  const f: ElementStyle = s.styles[key];
  const save = (patch: Partial<ElementStyle>) => set({ styles: { [key]: patch } });
  return (
    <>
      <h2 className={css.group}>{tr("Type for this format")}</h2>
      <div className={css.card} style={{ gap: 8 }}>
        <label className={css.formRow}>
          <span>{tr("Element")}</span>
          <select value={key} aria-label={tr("Element")} onChange={(e) => setKey(e.target.value as Key)}>
            {ELEMENTS.map(([k, l]) => <option key={k} value={k}>{l()}</option>)}
          </select>
        </label>
        <StyleFields key={key} format={f} prose={key === "body" || key === "chapter_heading" || key === "subheading"} onChange={save} />
      </div>
    </>
  );
}

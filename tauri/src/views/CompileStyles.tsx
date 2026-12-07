import { useState } from "react";
import type { CompileSettings } from "../api";
import type { ElementStyle } from "../api/types/ElementStyle";
import { tr } from "../i18n";
import css from "./views.module.css";

type Key = Exclude<keyof CompileSettings["styles"], "custom">;
const ELEMENTS: [Key, () => string][] = [
  ["body", () => tr("Body text")], ["chapter_heading", () => tr("Chapter heading")], ["subheading", () => tr("Subheading")],
  ["title_page_title", () => tr("Title page: title")], ["title_page_subtitle", () => tr("Title page: subtitle")], ["title_page_author", () => tr("Title page: author")],
  ["scene_heading", () => tr("Scene heading")], ["action", () => tr("Action")], ["character", () => tr("Character")], ["parenthetical", () => tr("Parenthetical")],
  ["dialogue", () => tr("Dialogue")], ["transition", () => tr("Transition")], ["act", () => tr("Act")], ["scene", () => tr("Scene")],
  ["stage_direction", () => tr("Stage direction")], ["general", () => tr("General")],
];
const NUMBERS = ["size", "leading", "indent", "first_line_indent", "right_indent", "before", "after"] as const;
const NUMBER_LABEL: Record<(typeof NUMBERS)[number], () => string> = {
  size: () => tr("Size"), leading: () => tr("Line spacing"), indent: () => tr("Indent"), first_line_indent: () => tr("First line"),
  right_indent: () => tr("Right indent"), before: () => tr("Space before"), after: () => tr("Space after"),
};
const FLAGS = ["uppercase", "bold", "italic", "underline"] as const;
const FLAG_LABEL = { uppercase: () => tr("Capitals"), bold: () => tr("Bold"), italic: () => tr("Italic"), underline: () => tr("Underline") };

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
        <div className={css.styleGrid} key={key + JSON.stringify(f)}>
          <label>
            {tr("Font")}
            <input type="text" aria-label={tr("Font")} defaultValue={f.font} onBlur={(e) => e.target.value !== f.font && save({ font: e.target.value })} />
          </label>
          {NUMBERS.map((n) => (
            <label key={n}>
              {NUMBER_LABEL[n]()}
              <input type="number" step="0.5" aria-label={NUMBER_LABEL[n]()} defaultValue={Math.round(f[n] * 100) / 100} onBlur={(e) => e.target.value !== "" && Math.abs(Number(e.target.value) - f[n]) > 0.005 && save({ [n]: Number(e.target.value) })} />
            </label>
          ))}
          <label>
            {tr("Alignment")}
            <select value={f.align} aria-label={tr("Alignment")} onChange={(e) => save({ align: e.target.value as ElementStyle["align"] })}>
              {(["Left", "Center", "Right", "Justify"] as const).map((a) => <option key={a} value={a}>{a === "Left" ? tr("Left") : a === "Center" ? tr("Centre") : a === "Right" ? tr("Right") : tr("Justify")}</option>)}
            </select>
          </label>
        </div>
        <div style={{ display: "flex", gap: 16, flexWrap: "wrap" }}>
          {FLAGS.map((x) => (
            <label className={css.check} key={x}>
              <input type="checkbox" checked={f[x]} onChange={(e) => save({ [x]: e.target.checked })} />
              {FLAG_LABEL[x]()}
            </label>
          ))}
        </div>
      </div>
    </>
  );
}

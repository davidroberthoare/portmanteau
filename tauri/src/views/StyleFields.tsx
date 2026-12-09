import { useEffect, useRef, useState } from "react";
import type { ElementStyle } from "../api/types/ElementStyle";
import { tr } from "../i18n";
import css from "./views.module.css";

type NumberKey = "size" | "leading" | "indent" | "first_line_indent" | "right_indent" | "before" | "after" | "border_width" | "border_padding";

/** Label, step and the range the command layer accepts. */
const NUMBERS: Record<NumberKey, { label: () => string; step: number; min: number; max: number }> = {
  size: { label: () => tr("Size"), step: 0.5, min: 4, max: 72 },
  leading: { label: () => tr("Line spacing"), step: 0.1, min: 0.5, max: 3 },
  indent: { label: () => tr("Indent"), step: 0.5, min: 0, max: 800 },
  first_line_indent: { label: () => tr("First line"), step: 0.5, min: 0, max: 800 },
  right_indent: { label: () => tr("Right indent"), step: 0.5, min: 0, max: 800 },
  before: { label: () => tr("Space before"), step: 0.5, min: 0, max: 800 },
  after: { label: () => tr("Space after"), step: 0.5, min: 0, max: 800 },
  border_width: { label: () => tr("Border width"), step: 0.25, min: 0.25, max: 12 },
  border_padding: { label: () => tr("Border padding"), step: 0.5, min: 0, max: 31 },
};
const TEXT_NUMBERS: NumberKey[] = ["size", "leading", "indent", "first_line_indent", "right_indent", "before", "after"];

const FLAGS = ["uppercase", "bold", "italic", "underline", "strikethrough"] as const;
const FLAG_LABEL: Record<(typeof FLAGS)[number], () => string> = {
  uppercase: () => tr("Capitals"), bold: () => tr("Bold"), italic: () => tr("Italic"), underline: () => tr("Underline"), strikethrough: () => tr("Strikethrough"),
};

const SIDES = [
  ["border_top", () => tr("Top")],
  ["border_bottom", () => tr("Bottom")],
  ["border_left", () => tr("Left")],
  ["border_right", () => tr("Right")],
] as const;

const round = (n: number) => String(Math.round(n * 100) / 100);

/** A field that reports every usable value as it is typed, and is left alone while you are in it. */
function Live({ label, value, number, onValue }: { label: string; value: string; number?: { step: number; min: number; max: number }; onValue: (text: string) => void }) {
  const [text, setText] = useState(value);
  const typing = useRef(false);
  useEffect(() => {
    if (!typing.current) setText(value);
  }, [value]);
  return (
    <label>
      {label}
      <input
        type={number ? "number" : "text"}
        {...number}
        aria-label={label}
        value={text}
        onFocus={() => (typing.current = true)}
        onBlur={() => {
          typing.current = false;
          setText(value);
        }}
        onChange={(e) => {
          const next = e.target.value;
          setText(next);
          // A half-typed number (the "1" of "12") that is out of range waits for the rest.
          if (!number || (next !== "" && Number(next) >= number.min && Number(next) <= number.max)) onValue(next);
        }}
      />
    </label>
  );
}

function Check({ label, value, on }: { label: string; value: boolean; on: (v: boolean) => void }) {
  return (
    <label className={css.check}>
      <input type="checkbox" checked={value} onChange={(e) => on(e.target.checked)} />
      <span>{label}</span>
    </label>
  );
}

/**
 * The look of one paragraph style: type, spacing, border and (in prose) drop cap.
 * Give it a `key` naming the style, so the fields start afresh when another is picked.
 */
export function StyleFields({ format: f, prose, onChange }: { format: ElementStyle; prose: boolean; onChange: (patch: Partial<ElementStyle>) => void }) {
  const field = (key: NumberKey) => {
    const { label, ...range } = NUMBERS[key];
    return <Live key={key} label={label()} value={round(f[key])} number={range} onValue={(v) => onChange({ [key]: Number(v) })} />;
  };
  const ruled = SIDES.some(([key]) => f[key]);
  return (
    <>
      <div className={css.styleGrid}>
        <Live label={tr("Font")} value={f.font} onValue={(font) => onChange({ font })} />
        {TEXT_NUMBERS.map(field)}
        <label>
          {tr("Alignment")}
          <select value={f.align} aria-label={tr("Alignment")} onChange={(e) => onChange({ align: e.target.value as ElementStyle["align"] })}>
            {(["Left", "Center", "Right", "Justify"] as const).map((a) => <option key={a} value={a}>{a === "Left" ? tr("Left") : a === "Center" ? tr("Centre") : a === "Right" ? tr("Right") : tr("Justify")}</option>)}
          </select>
        </label>
      </div>
      <div className={css.checkRow}>
        {FLAGS.map((x) => <Check key={x} label={FLAG_LABEL[x]()} value={f[x]} on={(v) => onChange({ [x]: v })} />)}
        {prose && <Check label={tr("Drop cap")} value={f.drop_cap} on={(drop_cap) => onChange({ drop_cap })} />}
      </div>
      <div className={css.checkRow} role="group" aria-label={tr("Border")}>
        <span className={css.rowLabel}>{tr("Border")}</span>
        {SIDES.map(([key, label]) => <Check key={key} label={label()} value={f[key]} on={(v) => onChange({ [key]: v })} />)}
      </div>
      {ruled && <div className={css.styleGrid}>{field("border_width")}{field("border_padding")}</div>}
    </>
  );
}

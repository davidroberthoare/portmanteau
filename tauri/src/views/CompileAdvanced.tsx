import type { CompileSettings, PageFurniture } from "../api";
import { tr } from "../i18n";
import css from "./views.module.css";

const SIDES = ["top", "bottom", "left", "right"] as const;
const SIDE_LABEL = { top: () => tr("Top"), bottom: () => tr("Bottom"), left: () => tr("Left"), right: () => tr("Right") };
const NUMBER_FORMATS: [string, () => string][] = [["Arabic", () => "1, 2, 3"], ["RomanLower", () => "i, ii, iii"], ["RomanUpper", () => "I, II, III"]];
const SLOTS = [() => tr("Left"), () => tr("Centre"), () => tr("Right")];

type Set = (patch: Record<string, unknown>) => void;

/** Page margins and running heads for the paged formats: the options Word keeps under Page Setup and Header & Footer. */
export function CompileAdvanced({ s, set }: { s: CompileSettings; set: Set }) {
  const hf = s.header_footer;
  const setHf = (patch: Record<string, unknown>) => set({ header_footer: patch });
  const auto = s.margins === null || s.margins === undefined;
  const furniture: PageFurniture = hf.body;
  const rows: { key: "odd" | "even"; title: string }[] = hf.different_odd_even
    ? [{ key: "odd", title: tr("Right-hand pages") }, { key: "even", title: tr("Left-hand pages") }]
    : [{ key: "odd", title: tr("Every page") }];
  const text = (key: "odd" | "even" | "first", row: "header" | "footer", i: number, label: string) => {
    const value = furniture[key][row][i];
    return (
      <input
        key={`${key}${row}${i}${value}`}
        aria-label={label}
        placeholder={SLOTS[i]()}
        defaultValue={value}
        onBlur={(e) => {
          if (e.target.value === value) return;
          const list = [...furniture[key][row]];
          list[i] = e.target.value;
          setHf({ body: { [key]: { [row]: list } } });
        }}
      />
    );
  };
  const check = (label: string, value: boolean, on: (v: boolean) => void) => (
    <label className={css.check}><input type="checkbox" checked={value} onChange={(e) => on(e.target.checked)} />{label}</label>
  );
  return (
    <>
      <h2 className={css.group}>{tr("Margins")}</h2>
      <div className={css.card} style={{ gap: 10 }}>
        {check(tr("Automatic margins"), auto, (v) => set({ margins: v ? "auto" : { top: 72, bottom: 72, left: 72, right: 72 } }))}
        {!auto && s.margins && (
          <div className={css.styleGrid}>
            {SIDES.map((side) => (
              <label key={side + s.margins![side]}>
                {SIDE_LABEL[side]()}
                <input type="number" step="1" min={0} aria-label={`${tr("Margin")}: ${side}`} defaultValue={Math.round(s.margins![side])} onBlur={(e) => e.target.value !== "" && Number(e.target.value) !== Math.round(s.margins![side]) && set({ margins: { [side]: Number(e.target.value) } })} />
              </label>
            ))}
          </div>
        )}
        <span className={css.metaLine}>{tr("Points; 72 points make an inch.")}</span>
      </div>

      <h2 className={css.group}>{tr("Headers, footers and page numbers")}</h2>
      <div className={css.card} style={{ gap: 10 }}>
        {check(tr("Page numbers"), hf.page_numbers, (v) => setHf({ page_numbers: v }))}
        <label className={css.formRow}>
          <span>{tr("Number style")}</span>
          <select value={hf.number_format} aria-label={tr("Number style")} onChange={(e) => setHf({ number_format: e.target.value })}>
            {NUMBER_FORMATS.map(([k, l]) => <option key={k} value={k}>{l()}</option>)}
          </select>
        </label>
        <label className={css.formRow}>
          <span>{tr("First page number")}</span>
          <input type="number" min={0} max={9999} step={1} aria-label={tr("First page number")} key={hf.start_number} defaultValue={hf.start_number} onBlur={(e) => e.target.value !== "" && Number(e.target.value) !== hf.start_number && setHf({ start_number: Math.max(0, Math.round(Number(e.target.value))) })} />
        </label>
        {check(tr("Start numbering again at the body"), hf.restart_body_numbering, (v) => setHf({ restart_body_numbering: v }))}
        {check(tr("Different left and right pages"), hf.different_odd_even, (v) => setHf({ different_odd_even: v }))}
        {check(tr("Different first page"), hf.different_first_page, (v) => setHf({ different_first_page: v }))}
        {check(tr("No header where a chapter opens"), hf.no_header_on_chapter_openers, (v) => setHf({ no_header_on_chapter_openers: v }))}
        {rows.map(({ key, title }) => (
          <div key={key}>
            <strong>{title}</strong>
            {(["header", "footer"] as const).map((row) => (
              <div key={row} className={css.formRow} style={{ gridTemplateColumns: "80px 1fr 1fr 1fr" }}>
                <span>{row === "header" ? tr("Header") : tr("Footer")}</span>
                {[0, 1, 2].map((i) => text(key, row, i, `${title}: ${row === "header" ? tr("Header") : tr("Footer")} ${SLOTS[i]()}`))}
              </div>
            ))}
          </div>
        ))}
        {hf.different_first_page && (
          <div>
            <strong>{tr("First page")}</strong>
            {(["header", "footer"] as const).map((row) => (
              <div key={row} className={css.formRow} style={{ gridTemplateColumns: "80px 1fr 1fr 1fr" }}>
                <span>{row === "header" ? tr("Header") : tr("Footer")}</span>
                {[0, 1, 2].map((i) => text("first", row, i, `${tr("First page")}: ${row === "header" ? tr("Header") : tr("Footer")} ${SLOTS[i]()}`))}
              </div>
            ))}
          </div>
        )}
        <span className={css.metaLine}>{tr("Fields you can type: {page}, {pages}, {title}, {author}, {chapter}, {chapter_number}.")}</span>
      </div>
    </>
  );
}

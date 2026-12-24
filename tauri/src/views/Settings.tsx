import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import type { AppSettings, ElementStyles, StyleSheet } from "../api";
import type { ElementStyle } from "../api/types/ElementStyle";
import type { VersionRules } from "../api/types/VersionRules";
import type { Trigger } from "../api/types/Trigger";
import { tr, trf } from "../i18n";
import { pickFile, pickSavePath } from "../api/dialogs";
import { applyTheme } from "../theme/themes";
import { useSettings } from "../state/settings";
import { useUi } from "../state/ui";
import css from "./views.module.css";
import { StyleFields } from "./StyleFields";

type Tab = "Preferences" | "Appearance" | "Styles";
const TABS: { id: Tab; label: () => string }[] = [
  { id: "Preferences", label: () => tr("Preferences") },
  { id: "Appearance", label: () => tr("Appearance") },
  { id: "Styles", label: () => tr("Styles") },
];

const SCALES = [0.9, 1, 1.1, 1.25];

function Switch({ label, hint, value, on }: { label: string; hint?: string; value: boolean; on: (v: boolean) => void }) {
  return (
    <label className={css.check} title={hint}>
      <input type="checkbox" checked={value} onChange={(e) => on(e.target.checked)} />
      <span>{label}</span>
    </label>
  );
}

const TRIGGERS: { key: keyof Trigger; label: () => string; choices: number[] }[] = [
  { key: "days", label: () => tr("Writing days"), choices: [0, 1, 3, 7, 14, 30] },
  { key: "hours", label: () => tr("Hours of writing"), choices: [0, 1, 2, 5, 10] },
  { key: "words", label: () => tr("Words changed"), choices: [0, 500, 1000, 5000, 10000] },
];
const LIMITS = [0, 100, 500, 1000, 2000];

/** When the app takes snapshots and checkpoints by itself. */
function AutomaticVersions() {
  const say = useUi((s) => s.say);
  const [rules, setRules] = useState<VersionRules | null>(null);
  const fail = (e: Error) => say(e.message, true);
  useEffect(() => void api.versionRules().then(setRules, fail), []); // eslint-disable-line react-hooks/exhaustive-deps
  if (!rules) return null;
  const save = (patch: Partial<VersionRules>) => void api.versionRules(patch).then(setRules, fail);
  const triggers = (what: "snapshots" | "checkpoints", title: string) => (
    <fieldset className={css.settingsSet}>
      <legend>{title}</legend>
      {TRIGGERS.map((t) => (
        <label key={t.key} className={css.formRow}>
          <span>{t.label()}</span>
          <select value={rules[what][t.key]} aria-label={`${title}: ${t.label()}`} onChange={(e) => save({ [what]: { ...rules[what], [t.key]: Number(e.target.value) } })}>
            {[...new Set([...t.choices, rules[what][t.key]])].sort((a, b) => a - b).map((n) => <option key={n} value={n}>{n === 0 ? tr("Off") : trf("Every {n}", { n })}</option>)}
          </select>
        </label>
      ))}
    </fieldset>
  );
  return (
    <div className={css.settingsCard}>
      <h2 className={css.group}>{tr("Automatic versions")}</h2>
      <p className={css.muted}>{tr("The app can keep versions as you write. Whichever of these comes first counts. Old automatic versions thin out; the ones you make yourself are kept.")}</p>
      {triggers("snapshots", tr("Snapshot of each document you work on"))}
      {triggers("checkpoints", tr("Checkpoint of the whole project"))}
      <label className={css.formRow}>
        <span>{tr("Mention history over")}</span>
        <select value={rules.limit_mb} aria-label={tr("Mention history over")} onChange={(e) => save({ limit_mb: Number(e.target.value) })}>
          {LIMITS.map((n) => <option key={n} value={n}>{n === 0 ? tr("Never") : `${n} MB`}</option>)}
        </select>
      </label>
    </div>
  );
}

function Preferences() {
  const { settings, update, languages } = useSettings();
  const say = useUi((s) => s.say);
  const [spelling, setSpelling] = useState<{ language: string; languages: { code: string; label: string }[] } | null>(null);
  useEffect(() => void api.spellLanguage().then(setSpelling, () => {}), []);
  if (!settings) return <p className={css.muted}>{tr("Loading…")}</p>;
  const set = (patch: Partial<AppSettings>) => void update(patch).catch((e: Error) => say(e.message, true));
  const fail = (e: Error) => say(e.message, true);
  const importLanguage = async () => {
    const path = await pickFile(tr("Choose a language file"));
    if (path) void api.languageImport(path).then(() => useSettings.getState().load().then(() => say(tr("Language file added"))), fail);
  };
  /** The current language as a file, or (`template`) every English text with an empty translation to fill in. */
  const exportLanguage = async (template: boolean) => {
    const current = languages.find((l) => l.code === settings.interface_language);
    const path = await pickSavePath(tr("Save the language file as"), template ? "language-template.json" : `${current?.code ?? "en"}.json`);
    if (!path) return;
    let file: object;
    if (template) {
      const all = (await import("../../../assets/languages/template.json")).default as { strings: Record<string, unknown> };
      file = { code: "xx", name: "Change the code and the name, then fill in the translations", strings: Object.fromEntries(Object.keys(all.strings).map((k) => [k, ""])) };
    } else file = { code: current?.code ?? "en", name: current?.name ?? "English", strings: current?.strings ?? {} };
    void api.languageExport(JSON.stringify(file, null, 2), path).then(() => say(tr("Language file saved")), fail);
  };
  return (
    <>
      <div className={css.settingsCard}>
        <h2 className={css.group}>{tr("Writing")}</h2>
        <Switch label={tr("Spell-checking in editors")} value={settings.spellcheck} on={(v) => set({ spellcheck: v })} />
        <Switch label={tr("Grammar panel also lists style suggestions")} value={settings.grammar_style} on={(v) => set({ grammar_style: v })} />
        <label className={css.formRow}>
          <span>{tr("Interface language")}</span>
          <select value={settings.interface_language} aria-label={tr("Interface language")} onChange={(e) => set({ interface_language: e.target.value })}>
            {languages.map((l) => <option key={l.code} value={l.code}>{l.name}</option>)}
          </select>
        </label>
        <div className={css.tools} style={{ marginLeft: 0 }}>
          <button type="button" onClick={() => void importLanguage()}>{tr("Import a language file…")}</button>
          <button type="button" onClick={() => void exportLanguage(false)}>{tr("Export this language…")}</button>
          <button type="button" onClick={() => void exportLanguage(true)}>{tr("Export the template…")}</button>
        </div>
        <label className={css.formRow}>
          <span>{tr("Spelling language")}</span>
          <select
            value={spelling?.language ?? ""}
            onChange={(e) => void api.spellLanguage({ language: e.target.value }).then(setSpelling, (er: Error) => say(er.message, true))}
          >
            {spelling?.languages.map((l) => <option key={l.code} value={l.code}>{l.label}</option>)}
          </select>
        </label>
      </div>
      <AutomaticVersions />
      <div className={css.settingsCard}>
        <h2 className={css.group}>{tr("Workspace")}</h2>
        <Switch label={tr("Show the binder")} value={settings.show_binder} on={(v) => set({ show_binder: v })} />
        <Switch label={tr("Show the neighbouring documents above and below the page")} value={settings.show_neighbours} on={(v) => set({ show_neighbours: v })} />
        <Switch label={tr("Enter at the end of a scene or chapter heading starts a new document")} value={settings.split_on_heading} on={(v) => set({ split_on_heading: v })} />
        <Switch label={tr("Show the inspector")} value={settings.show_inspector} on={(v) => set({ show_inspector: v })} />
        <label className={css.formRow}>
          <span>{tr("Interface text size")}</span>
          <select value={String(SCALES.find((s) => Math.abs(s - settings.ui_scale) < 0.04) ?? 1)} onChange={(e) => set({ ui_scale: Number(e.target.value) })} aria-label={tr("Interface text size")}>
            {SCALES.map((s) => <option key={s} value={s}>{Math.round(s * 100)}%</option>)}
          </select>
        </label>
      </div>
      <div className={css.settingsCard}>
        <h2 className={css.group}>{tr("Software updates")}</h2>
        <Switch
          label={tr("Check for updates automatically")}
          value={settings.updates.auto_check}
          on={(v) => set({ updates: { ...settings.updates, auto_check: v } })}
        />
        <span className={css.muted}>
          {trf("Last checked: {when}", { when: settings.updates.last_checked ? new Date(settings.updates.last_checked * 1000).toLocaleString() : tr("never") })}
        </span>
      </div>
    </>
  );
}

const COLOR_LABEL = (key: string) => key.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase());
const isSolid = (c: string) => /^#[0-9a-f]{6}$/i.test(c);

function Appearance() {
  const { settings, themes, update, load } = useSettings();
  const say = useUi((s) => s.say);
  const [name, setName] = useState("");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const current = themes.find((t) => t.id === settings?.theme) ?? themes[0];
  useEffect(() => setName(current?.name ?? ""), [current?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!settings || !current) return null;
  const fail = (e: unknown) => say(e instanceof Error ? e.message : String(e), true);
  const reload = async (id?: string) => {
    await load();
    if (id) await update({ theme: id });
  };
  const duplicate = () => void api.themeSave(null, trf("{name} copy", { name: current.name }), current.colors).then(reload, fail);
  const importFile = async () => {
    const path = await pickFile(tr("Choose a theme file"));
    if (path) void api.themeImport(path).then(reload, fail);
  };
  const exportFile = async () => {
    const path = await pickSavePath(tr("Save the theme as"), `${current.id}.json`);
    if (path) void api.themeExport(current.name, current.colors, path).then(() => say(tr("Theme exported")), fail);
  };
  const remove = () => void api.themeDelete(current.id).then(() => update({ theme: "light" })).then(() => load()).catch(fail);
  /** Colours change on screen at once and are written after a short pause. */
  const recolour = (colors: Record<string, string>, nextName = current.name) => {
    applyTheme({ ...current, colors });
    clearTimeout(timer.current);
    timer.current = setTimeout(() => void api.themeSave(current.id, nextName, colors).then(() => load()).catch(fail), 400);
  };
  return (
    <div className={css.settingsCard}>
      <h2 className={css.group}>{tr("Theme")}</h2>
      <div className={css.themes} role="radiogroup" aria-label={tr("Theme")}>
        {themes.map((t) => (
          <button key={t.id} type="button" role="radio" aria-checked={settings.theme === t.id} className={css.theme} onClick={() => void update({ theme: t.id }).catch(fail)}>
            <span className={css.swatches} aria-hidden>
              {["bg", "panel", "accent", "paper", "text"].map((k) => <i key={k} style={{ background: t.colors[k] }} />)}
            </span>
            <strong>{t.name}</strong>
          </button>
        ))}
      </div>
      <label className={css.formRow}>
        <span>{tr("Interface font")}</span>
        <select aria-label={tr("Interface font")} value={settings.ui_font} onChange={(e) => void update({ ui_font: e.target.value }).catch(fail)}>
          {["Liberation Sans", "Liberation Serif", "DejaVu Sans"].map((f) => <option key={f} value={f} style={{ fontFamily: f }}>{f}</option>)}
        </select>
      </label>
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
        <button type="button" onClick={duplicate}>{tr("Duplicate")}</button>
        <button type="button" onClick={() => void importFile()}>{tr("Import…")}</button>
        <button type="button" onClick={() => void exportFile()}>{tr("Export…")}</button>
        {!current.builtin && <button type="button" onClick={remove}>{tr("Delete")}</button>}
      </div>
      {current.builtin ? (
        <p className={css.muted}>{tr("Duplicate a theme to change its colours.")}</p>
      ) : (
        <>
          <label className={css.formRow}>
            <span>{tr("Name")}</span>
            <input type="text" aria-label={tr("Name")} value={name} onChange={(e) => { setName(e.target.value); recolour(current.colors, e.target.value); }} />
          </label>
          <div className={css.styleGrid}>
            {Object.entries(current.colors).map(([key, value]) => (
              <label key={key}>
                {COLOR_LABEL(key)}
                {isSolid(value) ? (
                  <input type="color" aria-label={COLOR_LABEL(key)} value={value} onChange={(e) => recolour({ ...current.colors, [key]: e.target.value }, name)} />
                ) : (
                  <input type="text" aria-label={COLOR_LABEL(key)} defaultValue={value} onBlur={(e) => /^#[0-9a-f]{6,8}$/i.test(e.target.value) ? recolour({ ...current.colors, [key]: e.target.value }, name) : (e.target.value = value)} />
                )}
              </label>
            ))}
          </div>
        </>
      )}
      <p className={css.muted}>{tr("Your own themes are the .json files in the themes folder beside the settings.")}</p>
    </div>
  );
}

/** The per-element part of a style set (what `style.update` takes). */
export const withoutCustom = (s: ElementStyles) => Object.fromEntries(Object.entries(s).filter(([k]) => k !== "custom")) as Record<string, Partial<ElementStyle>>;
const humanise = (key: string) => key.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase());

const pxOf = (pt: number) => `${(pt * 4) / 3}px`;

function styleCss(style: ElementStyle): React.CSSProperties {
  // A ruled left or right side sits outside the indent, so the text does not move.
  const outset = (ruled: boolean) => (ruled ? style.border_padding + style.border_width : 0);
  const rule = (ruled: boolean) => (ruled ? `${pxOf(style.border_width)} solid currentColor` : undefined);
  const room = (ruled: boolean) => (ruled ? pxOf(style.border_padding) : 0);
  return {
    borderTop: rule(style.border_top),
    borderRight: rule(style.border_right),
    borderBottom: rule(style.border_bottom),
    borderLeft: rule(style.border_left),
    paddingTop: room(style.border_top),
    paddingRight: room(style.border_right),
    paddingBottom: room(style.border_bottom),
    paddingLeft: room(style.border_left),
    fontFamily: style.font.trim() ? `"${style.font}", serif` : "serif",
    fontSize: pxOf(style.size),
    lineHeight: style.leading,
    marginLeft: pxOf(Math.max(0, style.indent) - outset(style.border_left)),
    marginRight: pxOf(Math.max(0, style.right_indent) - outset(style.border_right)),
    textIndent: style.drop_cap ? 0 : pxOf(style.first_line_indent),
    marginTop: pxOf(Math.max(0, style.before)),
    marginBottom: pxOf(Math.max(0, style.after)),
    textAlign: style.align === "Justify" ? "justify" : style.align === "Center" ? "center" : style.align === "Right" ? "right" : "left",
    textTransform: style.uppercase ? "uppercase" : undefined,
    fontStyle: style.italic ? "italic" : undefined,
    fontWeight: style.bold ? 700 : undefined,
    textDecoration: [style.underline && "underline", style.strikethrough && "line-through"].filter(Boolean).join(" ") || undefined,
  };
}

/** Sample words for a style, chosen by what it is for; a style of your own shows its name and a sentence. */
function sampleText(style: StyleSheet["styles"][number]): string {
  const kind = style.semantic_kind;
  if (kind === "SceneHeading") return tr("INT. HARBOUR OFFICE - NIGHT");
  if (kind === "Action") return tr("Rain ticks against the glass. MARA sits alone, the ledger open in front of her.");
  if (kind === "Character") return tr("MARA");
  if (kind === "Parenthetical") return tr("(quietly)");
  if (kind === "Dialogue") return tr("The tide had gone out, and nobody came to look for her.");
  if (kind === "Transition") return tr("CUT TO:");
  if (kind === "Shot") return tr("CLOSE ON THE LEDGER");
  if (kind === "Act") return tr("ACT ONE");
  if (kind === "Scene") return tr("Scene 1");
  if (kind === "StageDirection") return tr("(She crosses to the window and stops.)");
  if (kind === "Lyric") return tr("Down by the quay where the lamps burn low");
  if (kind === "Intercut") return tr("INTERCUT - HARBOUR / ROOFTOP");
  if (kind === "Subheading") return tr("A quieter hour");
  if (style.id === "chapter-heading") return tr("Chapter One");
  if (style.id === "image") return tr("[ Picture ]");
  if (style.id === "image-caption") return tr("Figure 1. The harbour at dusk.");
  if (style.id === "body") return tr("The tide had gone out, and nobody came to look for her. She waited on the quay until the lamps were lit, and then a little longer.");
  return `${style.name}. ${tr("The tide had gone out, and nobody came to look for her.")}`;
}

/** One sample page with every style of the writing mode together, so each can be judged beside the others. The selected style is outlined. Sizes are points (1pt = 4/3 px). */
function StylePreview({ sheet, selected }: { sheet: StyleSheet; selected: string }) {
  const page: React.CSSProperties = {
    paddingTop: pxOf(Math.min(sheet.margins.top, 72)),
    paddingBottom: pxOf(Math.min(sheet.margins.bottom, 72)),
    paddingLeft: pxOf(Math.min(sheet.margins.left, 72)),
    paddingRight: pxOf(Math.min(sheet.margins.right, 72)),
  };
  return (
    <div className={css.stylePreview} role="img" aria-label={tr("Preview of all styles")} style={page}>
      {sheet.styles.map((x) => (
        <p key={x.id} data-style={x.id} data-selected={x.id === selected ? "true" : undefined} className={x.format.drop_cap && sheet.id === "prose" ? css.dropCap : undefined} style={styleCss(x.format)}>{sampleText(x)}</p>
      ))}
    </div>
  );
}

/** The open project's style sheets: every named paragraph style's look, what Enter moves to, and each sheet's page margins. */
function Styles() {
  const say = useUi((s) => s.say);
  const [sheets, setSheets] = useState<StyleSheet[] | null>(null);
  const [sheetId, setSheetId] = useState("prose");
  const [styleId, setStyleId] = useState("body");
  const [adding, setAdding] = useState("");
  const fail = (e: Error) => say(e.message, true);
  // A reply that arrives while newer typing is still waiting must not undo it.
  const load = () => void api.styleSheets().then((next) => void (pending.current || setSheets(next)), fail);
  const pending = useRef<{ sheet: string; id: string; format: Partial<ElementStyle> } | null>(null);
  const timer = useRef(0);
  const flush = () => {
    window.clearTimeout(timer.current);
    const edit = pending.current;
    if (!edit) return;
    pending.current = null;
    void api.styleEdit(edit).then(load, (e: Error) => { fail(e); load(); });
  };
  useEffect(() => {
    load();
    return flush;
  }, []);
  const send = (p: Promise<unknown>) => void p.then(load, fail);
  if (!sheets) return <p className={css.muted}>{tr("Loading…")}</p>;
  const sheet = sheets.find((x) => x.id === sheetId) ?? sheets[0];
  const style = sheet.styles.find((x) => x.id === styleId) ?? sheet.styles[0];
  const custom = style.semantic_kind === null && !["body", "chapter-heading", "image", "image-caption"].includes(style.id);
  const f = style.format;
  /** The preview follows at once; the project is told as soon as the typing pauses. */
  const save = (format: Partial<ElementStyle>) => {
    setSheets(sheets.map((x) => (x.id !== sheet.id ? x : { ...x, styles: x.styles.map((y) => (y.id !== style.id ? y : { ...y, format: { ...y.format, ...format } })) })));
    const waiting = pending.current;
    if (waiting && (waiting.sheet !== sheet.id || waiting.id !== style.id)) flush();
    pending.current = { sheet: sheet.id, id: style.id, format: { ...pending.current?.format, ...format } };
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(flush, 250);
  };
  const pickSheet = (id: string) => {
    const next = sheets.find((x) => x.id === id);
    setSheetId(id);
    setStyleId(next?.default_style ?? next?.styles[0]?.id ?? "");
  };
  return (
    <>
    <div className={css.sideBySide}>
    <div className={`${css.settingsCard} ${css.optionsColumn}`}>
      <h2 className={css.group}>{tr("This project's styles")}</h2>
      <p className={css.muted}>{tr("Type and spacing for every kind of paragraph. The editor and every export use them; sizes are in points.")}</p>
      <label className={css.formRow}>
        <span>{tr("Writing mode")}</span>
        <select value={sheet.id} onChange={(e) => pickSheet(e.target.value)} aria-label={tr("Writing mode")}>
          {sheets.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
        </select>
      </label>
      <div className={css.formRow}>
        <span>{tr("Style")}</span>
        <select value={style.id} onChange={(e) => setStyleId(e.target.value)} aria-label={tr("Style")}>
          {sheet.styles.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
        </select>
      </div>
      <div className={css.formRow}>
        <span />
        <input type="text" placeholder={tr("New style name")} aria-label={tr("New style name")} value={adding} onChange={(e) => setAdding(e.target.value)} />
        <button
          type="button"
          disabled={!adding.trim()}
          onClick={() => void api.styleAdd({ sheet: sheet.id, name: adding.trim() }).then((r) => { setAdding(""); setStyleId(r.id); load(); }, fail)}
        >{tr("New style")}</button>
      </div>
      {custom && (
        <div className={css.formRow} key={style.id}>
          <span>{tr("Name")}</span>
          <input type="text" aria-label={tr("Name")} defaultValue={style.name} onBlur={(e) => e.target.value.trim() !== style.name && send(api.styleEdit({ sheet: sheet.id, id: style.id, name: e.target.value }))} />
          <button type="button" onClick={() => void api.styleRemove({ sheet: sheet.id, id: style.id }).then(() => { setStyleId(sheet.default_style); load(); }, fail)}>{tr("Remove")}</button>
        </div>
      )}
      <label className={css.formRow}>
        <span>{tr("Enter moves to")}</span>
        <select value={style.next_style ?? ""} aria-label={tr("Enter moves to")} onChange={(e) => send(api.styleEdit({ sheet: sheet.id, id: style.id, next_style: e.target.value || null }))}>
          <option value="">{tr("Repeat current")}</option>
          {sheet.styles.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
        </select>
      </label>
      <StyleFields key={sheet.id + style.id} format={f} prose={sheet.id === "prose"} onChange={save} />
      {sheet.id !== "prose" && (
        <>
          <h3 className={css.group}>{tr("Page margins")}</h3>
          <div className={css.styleGrid} key={sheet.id + JSON.stringify(sheet.margins)}>
            {(["top", "bottom", "left", "right"] as const).map((side) => (
              <label key={side}>
                {side === "top" ? tr("Top") : side === "bottom" ? tr("Bottom") : side === "left" ? tr("Left") : tr("Right")}
                <input type="number" step="1" aria-label={`${tr("Margin")}: ${side}`} defaultValue={Math.round(sheet.margins[side])} onBlur={(e) => e.target.value !== "" && Number(e.target.value) !== Math.round(sheet.margins[side]) && send(api.styleSheet({ sheet: sheet.id, margins: { [side]: Number(e.target.value) } }))} />
              </label>
            ))}
          </div>
        </>
      )}
    </div>
    <aside className={css.previewColumn} aria-label={tr("Preview")}>
      <h2 className={css.group} style={{ marginTop: 0 }}>{tr("Preview")}</h2>
      <StylePreview sheet={sheet} selected={style.id} />
    </aside>
    </div>
    <div className={css.settingsCard}>
      <h2 className={css.group}>{tr("Defaults for new projects")}</h2>
      <p className={css.muted}>{tr("Keep these styles as the starting point of every new project, or bring the saved defaults into this project.")}</p>
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
        <button type="button" onClick={() => void api.styleGet().then((styles) => api.styleDefaultsSave(styles)).then(() => say(tr("Defaults saved")), fail)}>{tr("Save as defaults")}</button>
        <button type="button" onClick={() => void api.styleDefaultsGet().then((d) => api.styleUpdate(withoutCustom(d))).then(() => { load(); say(tr("Defaults applied")); }, fail)}>{tr("Apply defaults to this project")}</button>
        <button type="button" onClick={() => void api.styleDefaultsSave(null).then(() => say(tr("Defaults reset")), fail)}>{tr("Reset defaults")}</button>
      </div>
    </div>
    </>
  );
}

export function Settings() {
  const [tab, setTab] = useState<Tab>("Preferences");
  return (
    <section className={css.page} style={{ maxWidth: tab === "Styles" ? 1200 : 760 }}>
      <div className={css.head}>
        <h1>{tr("Settings")}</h1>
        <p>{tr("How the program looks and behaves. Changes are saved as you make them.")}</p>
      </div>
      <div className={css.tabs} role="tablist">
        {TABS.map((t) => <button key={t.id} type="button" role="tab" className={css.tab} aria-selected={tab === t.id} onClick={() => setTab(t.id)}>{t.label()}</button>)}
      </div>
      {tab === "Preferences" ? <Preferences /> : tab === "Appearance" ? <Appearance /> : <Styles />}
    </section>
  );
}

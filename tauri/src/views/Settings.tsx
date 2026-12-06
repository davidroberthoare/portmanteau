import { useEffect, useState } from "react";
import { api } from "../api";
import type { AppSettings, ElementStyles } from "../api";
import type { ElementStyle } from "../api/types/ElementStyle";
import { tr, trf } from "../i18n";
import { useSettings } from "../state/settings";
import { useUi } from "../state/ui";
import css from "./views.module.css";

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

function Preferences() {
  const { settings, update } = useSettings();
  const say = useUi((s) => s.say);
  const [spelling, setSpelling] = useState<{ language: string; languages: { code: string; label: string }[] } | null>(null);
  useEffect(() => void api.spellLanguage().then(setSpelling, () => {}), []);
  if (!settings) return <p className={css.muted}>{tr("Loading…")}</p>;
  const set = (patch: Partial<AppSettings>) => void update(patch).catch((e: Error) => say(e.message, true));
  return (
    <>
      <div className={css.settingsCard}>
        <h2 className={css.group}>{tr("Writing")}</h2>
        <Switch label={tr("Spell-checking in editors")} value={settings.spellcheck} on={(v) => set({ spellcheck: v })} />
        <Switch label={tr("Grammar panel also lists style suggestions")} value={settings.grammar_style} on={(v) => set({ grammar_style: v })} />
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
      <div className={css.settingsCard}>
        <h2 className={css.group}>{tr("Workspace")}</h2>
        <Switch label={tr("Show the binder")} value={settings.show_binder} on={(v) => set({ show_binder: v })} />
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

function Appearance() {
  const { settings, themes, update } = useSettings();
  const say = useUi((s) => s.say);
  if (!settings) return null;
  return (
    <div className={css.settingsCard}>
      <h2 className={css.group}>{tr("Theme")}</h2>
      <div className={css.themes} role="radiogroup" aria-label={tr("Theme")}>
        {themes.map((t) => (
          <button key={t.id} type="button" role="radio" aria-checked={settings.theme === t.id} className={css.theme} onClick={() => void update({ theme: t.id }).catch((e: Error) => say(e.message, true))}>
            <span className={css.swatches} aria-hidden>
              {["bg", "panel", "accent", "paper", "text"].map((k) => <i key={k} style={{ background: t.colors[k] }} />)}
            </span>
            <strong>{t.name}</strong>
          </button>
        ))}
      </div>
      <p className={css.muted}>{tr("Your own themes are the .json files in the themes folder beside the settings.")}</p>
    </div>
  );
}

const ALIGN = ["Left", "Center", "Right", "Justify"] as const;
const FLAGS = ["uppercase", "bold", "italic", "underline", "strikethrough"] as const;
const NUMBERS = ["size", "leading", "indent", "first_line_indent", "right_indent", "before", "after"] as const;
const NUMBER_LABEL: Record<(typeof NUMBERS)[number], () => string> = {
  size: () => tr("Size"), leading: () => tr("Line spacing"), indent: () => tr("Indent"), first_line_indent: () => tr("First line"),
  right_indent: () => tr("Right indent"), before: () => tr("Space before"), after: () => tr("Space after"),
};
const FLAG_LABEL: Record<(typeof FLAGS)[number], () => string> = {
  uppercase: () => tr("Capitals"), bold: () => tr("Bold"), italic: () => tr("Italic"), underline: () => tr("Underline"), strikethrough: () => tr("Strikethrough"),
};
/** The per-element part of a style set (what `style.update` takes). */
export const withoutCustom = (s: ElementStyles) => Object.fromEntries(Object.entries(s).filter(([k]) => k !== "custom")) as Record<string, Partial<ElementStyle>>;
const humanise = (key: string) => key.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase());

/** The open project's own element styles: type, spacing and alignment for every kind of paragraph. */
function Styles() {
  const say = useUi((s) => s.say);
  const [styles, setStyles] = useState<ElementStyles | null>(null);
  const [key, setKey] = useState("body");
  const load = () => void api.styleGet().then(setStyles, (e: Error) => say(e.message, true));
  useEffect(load, []);
  const fail = (e: Error) => say(e.message, true);
  if (!styles) return <p className={css.muted}>{tr("Loading…")}</p>;
  const keys = Object.keys(styles).filter((k) => k !== "custom");
  const style = (styles as unknown as Record<string, ElementStyle>)[key];
  const save = (change: Partial<ElementStyle>) => void api.styleUpdate({ [key]: change }).then(load, (e: Error) => say(e.message, true));
  return (
    <div className={css.settingsCard}>
      <h2 className={css.group}>{tr("This project's styles")}</h2>
      <p className={css.muted}>{tr("Type and spacing for every kind of paragraph. The editor and every export use them; sizes are in points.")}</p>
      <label className={css.formRow}>
        <span>{tr("Element")}</span>
        <select value={key} onChange={(e) => setKey(e.target.value)} aria-label={tr("Element")}>
          {keys.map((k) => <option key={k} value={k}>{humanise(k)}</option>)}
        </select>
      </label>
      <div className={css.styleGrid} key={key + JSON.stringify(style)}>
        <label>
          {tr("Font")}
          <input type="text" aria-label={tr("Font")} defaultValue={style.font} onBlur={(e) => e.target.value !== style.font && save({ font: e.target.value })} />
        </label>
        {NUMBERS.map((n) => (
          <label key={n}>
            {NUMBER_LABEL[n]()}
            <input type="number" step="0.5" aria-label={NUMBER_LABEL[n]()} defaultValue={Math.round(style[n] * 100) / 100} onBlur={(e) => e.target.value !== "" && Math.abs(Number(e.target.value) - style[n]) > 0.005 && save({ [n]: Number(e.target.value) })} />
          </label>
        ))}
        <label>
          {tr("Alignment")}
          <select value={style.align} aria-label={tr("Alignment")} onChange={(e) => save({ align: e.target.value as ElementStyle["align"] })}>
            {ALIGN.map((a) => <option key={a} value={a}>{a === "Left" ? tr("Left") : a === "Center" ? tr("Centre") : a === "Right" ? tr("Right") : tr("Justify")}</option>)}
          </select>
        </label>
      </div>
      <div style={{ display: "flex", gap: 16, flexWrap: "wrap" }}>
        {FLAGS.map((f) => <Switch key={f} label={FLAG_LABEL[f]()} value={style[f]} on={(v) => save({ [f]: v })} />)}
      </div>
      <h2 className={css.group}>{tr("Defaults for new projects")}</h2>
      <p className={css.muted}>{tr("Keep these styles as the starting point of every new project, or bring the saved defaults into this project.")}</p>
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
        <button type="button" onClick={() => void api.styleDefaultsSave(styles).then(() => say(tr("Defaults saved")), fail)}>{tr("Save as defaults")}</button>
        <button type="button" onClick={() => void api.styleDefaultsGet().then((d) => api.styleUpdate(withoutCustom(d))).then(() => { load(); say(tr("Defaults applied")); }, fail)}>{tr("Apply defaults to this project")}</button>
        <button type="button" onClick={() => void api.styleDefaultsSave(null).then(() => say(tr("Defaults reset")), fail)}>{tr("Reset defaults")}</button>
      </div>
    </div>
  );
}

export function Settings() {
  const [tab, setTab] = useState<Tab>("Preferences");
  return (
    <section className={css.page} style={{ maxWidth: 760 }}>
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

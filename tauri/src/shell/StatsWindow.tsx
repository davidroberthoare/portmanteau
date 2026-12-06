import { useEffect, useRef, useState } from "react";
import { api, onProjectChanged } from "../api";
import type { ActivityReport, Goals, TextAnalysis, Totals } from "../api";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./Shell.module.css";
import stats from "./stats.module.css";

const TABS = ["Overview", "Charts", "Documents", "Writing style", "Goals & badges"] as const;
type Tab = (typeof TABS)[number];
const TAB_LABEL: Record<Tab, () => string> = {
  Overview: () => tr("Overview"),
  Charts: () => tr("Charts"),
  Documents: () => tr("Documents"),
  "Writing style": () => tr("Writing style"),
  "Goals & badges": () => tr("Goals & badges"),
};

const hours = (secs: number) => (secs >= 3600 ? `${(secs / 3600).toFixed(1)} h` : `${Math.round(secs / 60)} min`);
const percent = (share: number | null) => (share === null ? null : Math.min(100, Math.round(share * 100)));

function Bars({ values, labels, title }: { values: number[]; labels: string[]; title: string }) {
  const peak = Math.max(1, ...values);
  return (
    <div className={stats.chart} role="img" aria-label={title}>
      {values.map((v, i) => (
        <div key={i} title={`${labels[i]}: ${v}`} className={stats.bar} style={{ height: `${Math.max(2, (v / peak) * 100)}%` }} />
      ))}
    </div>
  );
}

function Meter({ label, share }: { label: string; share: number | null }) {
  const p = percent(share);
  if (p === null) return null;
  return (
    <div className={stats.meter}>
      <span>{label}</span>
      <div className={stats.track} role="progressbar" aria-valuenow={p} aria-valuemin={0} aria-valuemax={100} aria-label={label}><div style={{ width: `${p}%` }} /></div>
      <span>{p}%</span>
    </div>
  );
}

function Fact({ label, value }: { label: string; value: string | number }) {
  return <div className={stats.fact}><strong>{value}</strong><span>{label}</span></div>;
}

function Overview({ r }: { r: ActivityReport }) {
  const row = (name: string, t: Totals) => (
    <tr key={name}><th scope="row">{name}</th><td>{t.added}</td><td>{t.edited}</td><td>{t.deleted}</td><td>{hours(t.typing_secs)}</td><td>{hours(t.reading_secs)}</td></tr>
  );
  const all = r.totals.all_time;
  const perHour = all.typing_secs >= 60 ? Math.round((all.added * 3600) / all.typing_secs) : null;
  return (
    <>
      {r.goals.encouragement && r.encouragement && <p className={stats.note}>{r.encouragement}</p>}
      <div className={stats.facts}>
        <Fact label={tr("days in a row")} value={r.progress.streak} />
        <Fact label={tr("longest run")} value={r.progress.longest_streak} />
        <Fact label={tr("words per hour of typing")} value={perHour ?? "–"} />
      </div>
      <table className={stats.table}>
        <thead><tr><th /><th>{tr("Added")}</th><th>{tr("Edited")}</th><th>{tr("Deleted")}</th><th>{tr("Typing")}</th><th>{tr("Reading")}</th></tr></thead>
        <tbody>
          {row(tr("Today"), r.totals.today)}
          {row(tr("This week"), r.totals.week)}
          {row(tr("Last 30 days"), r.totals.last_30_days)}
          {row(tr("All time"), r.totals.all_time)}
        </tbody>
      </table>
    </>
  );
}

function Charts({ r }: { r: ActivityReport }) {
  return (
    <>
      <h3>{tr("Words added, last 30 days")}</h3>
      <Bars title={tr("Words added, last 30 days")} values={r.days.map((d) => d.totals.added)} labels={r.days.map((d) => d.date)} />
      <h3>{tr("Words added, by week")}</h3>
      <Bars title={tr("Words added, by week")} values={r.weeks.map((w) => w.totals.added)} labels={r.weeks.map((w) => w.week)} />
      <h3>{tr("Words added, by hour of the day")}</h3>
      <Bars title={tr("Words added, by hour of the day")} values={r.hours_of_day.map((h) => h.added)} labels={r.hours_of_day.map((_, i) => `${i}:00`)} />
    </>
  );
}

function Documents({ r }: { r: ActivityReport }) {
  if (r.documents.length === 0) return <p className={css.muted}>{tr("Nothing has been recorded yet. Write for a while and it appears here.")}</p>;
  return (
    <table className={stats.table}>
      <thead><tr><th>{tr("Document")}</th><th>{tr("Words")}</th><th>{tr("Added")}</th><th>{tr("Edited")}</th><th>{tr("Deleted")}</th><th>{tr("Typing")}</th></tr></thead>
      <tbody>
        {r.documents.map((d) => (
          <tr key={d.id}><th scope="row">{d.title || tr("Untitled")}</th><td>{d.words}</td><td>{d.totals.added}</td><td>{d.totals.edited}</td><td>{d.totals.deleted}</td><td>{hours(d.totals.typing_secs)}</td></tr>
        ))}
      </tbody>
    </table>
  );
}

function Style({ docs }: { docs: { id: string; title: string }[] }) {
  const [doc, setDoc] = useState("");
  const [a, setA] = useState<TextAnalysis | null>(null);
  useEffect(() => { void api.analysis(doc ? { id: doc } : {}).then(setA, () => setA(null)); }, [doc]);
  return (
    <>
      <label className={css.field}>
        <span>{tr("Analyse")}</span>
        <select value={doc} onChange={(e) => setDoc(e.target.value)}>
          <option value="">{tr("Whole manuscript")}</option>
          {docs.map((d) => <option key={d.id} value={d.id}>{d.title || tr("Untitled")}</option>)}
        </select>
      </label>
      {a && a.words === 0 && <p className={css.muted}>{tr("There is no text to read yet.")}</p>}
      {a && a.words > 0 && (
        <>
          <div className={stats.facts}>
            <Fact label={tr("words")} value={a.words} />
            <Fact label={tr("different words")} value={`${a.unique_words} (${Math.round(a.variety * 100)}%)`} />
            <Fact label={tr("minutes to read")} value={a.reading_minutes} />
          </div>
          <div className={stats.facts}>
            <Fact label={tr("words in an average sentence")} value={a.avg_sentence_words.toFixed(1)} />
            <Fact label={tr("reading ease (higher is easier)")} value={Math.round(a.reading_ease)} />
            <Fact label={tr("school grade")} value={a.grade_level.toFixed(1)} />
          </div>
          <div className={stats.facts}>
            <Fact label={tr("of the words are dialogue")} value={`${Math.round(a.dialogue_share * 100)}%`} />
            <Fact label={tr("words ending in -ly")} value={a.ly_words} />
            <Fact label={tr("sentences over 30 words")} value={a.long_sentences} />
          </div>
          <h3>{tr("Most used words")}</h3>
          <p className={stats.words}>{a.top_words.map(([w, n]) => `${w} ${n}`).join(" · ")}</p>
          {a.echoes.length > 0 && (
            <>
              <h3>{tr("Echoes (close repeats)")}</h3>
              <p className={stats.words}>{a.echoes.map(([w, n]) => `${w} ${n}`).join(" · ")}</p>
            </>
          )}
        </>
      )}
    </>
  );
}

function GoalsTab({ r, reload }: { r: ActivityReport; reload: () => void }) {
  const say = useUi((s) => s.say);
  const save = (goals: Partial<Goals>) => void api.projectUpdate({ goals }).then(reload, (e: Error) => say(e.message, true));
  const num = (key: "daily_words" | "weekly_words" | "daily_minutes" | "weekly_minutes", label: string) => (
    <label className={css.field} key={key}>
      <span>{label}</span>
      <input type="number" min={0} key={r.goals[key]} defaultValue={r.goals[key]} onBlur={(e) => Number(e.target.value) !== r.goals[key] && save({ [key]: Math.max(0, Number(e.target.value) || 0) })} />
    </label>
  );
  return (
    <>
      <div className={stats.goalGrid}>
        {num("daily_words", tr("Words per day"))}
        {num("weekly_words", tr("Words per week"))}
        {num("daily_minutes", tr("Minutes per day"))}
        {num("weekly_minutes", tr("Minutes per week"))}
      </div>
      <label className={css.check}><input type="checkbox" checked={r.goals.show_meter} onChange={(e) => save({ show_meter: e.target.checked })} />{tr("Show the progress meter in the top bar")}</label>
      <label className={css.check}><input type="checkbox" checked={r.goals.encouragement} onChange={(e) => save({ encouragement: e.target.checked })} />{tr("Show encouraging messages")}</label>
      <Meter label={tr("Today, words")} share={r.progress.daily_words} />
      <Meter label={tr("This week, words")} share={r.progress.weekly_words} />
      <Meter label={tr("Today, minutes")} share={r.progress.daily_minutes} />
      <Meter label={tr("This week, minutes")} share={r.progress.weekly_minutes} />
      <h3>{tr("Badges")}</h3>
      <ul className={stats.badges}>
        {r.badges.map((b) => (
          <li key={b.id} data-earned={b.earned}><strong>{tr(b.name)}</strong><span>{tr(b.description)}</span></li>
        ))}
      </ul>
    </>
  );
}

/** The statistics window: time and words, charts, documents, how the prose reads, goals and badges. */
export function StatsWindow() {
  const open = useUi((s) => s.statsOpen);
  const setOpen = useUi((s) => s.setStatsOpen);
  const ref = useRef<HTMLDialogElement>(null);
  const [tab, setTab] = useState<Tab>("Overview");
  const [r, setR] = useState<ActivityReport | null>(null);
  const [docs, setDocs] = useState<{ id: string; title: string }[]>([]);
  const load = () => {
    void api.activity().then(setR, () => {});
    void api.documentList().then((d) => setDocs(d.filter((x) => x.kind !== "Folder")), () => {});
  };
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) { d.showModal(); load(); }
    if (!open && d.open) d.close();
  }, [open]);
  useEffect(() => {
    const stop = onProjectChanged(() => open && load());
    return () => void stop.then((f) => f());
  }, [open]);
  return (
    <dialog ref={ref} className={`${css.dialog} ${stats.window}`} onClose={() => setOpen(false)} aria-label={tr("Statistics")}>
      <div className={stats.head}>
        <h2>{tr("Statistics")}</h2>
        <button type="button" onClick={() => setOpen(false)}>{tr("Close")}</button>
      </div>
      <div className={css.tabs} role="tablist">
        {TABS.map((t) => (
          <button key={t} type="button" role="tab" className={css.tab} aria-selected={tab === t} onClick={() => setTab(t)}>{TAB_LABEL[t]()}</button>
        ))}
      </div>
      <div className={stats.body}>
        {!r ? <p className={css.muted}>{tr("Loading…")}</p> : tab === "Overview" ? <Overview r={r} /> : tab === "Charts" ? <Charts r={r} /> : tab === "Documents" ? <Documents r={r} /> : tab === "Writing style" ? <Style docs={docs} /> : <GoalsTab r={r} reload={load} />}
      </div>
    </dialog>
  );
}

/** The small goal meter beside the search field; clicking it opens the statistics. */
export function GoalMeter() {
  const setOpen = useUi((s) => s.setStatsOpen);
  const [r, setR] = useState<ActivityReport | null>(null);
  useEffect(() => {
    const load = () => void api.activity().then(setR, () => {});
    load();
    const stop = onProjectChanged(load);
    return () => void stop.then((f) => f());
  }, []);
  const share = r ? r.progress.daily_words ?? r.progress.daily_minutes ?? r.progress.weekly_words ?? r.progress.weekly_minutes : null;
  const p = percent(share);
  const title = r ? trf("{n} words today", { n: r.progress.today.added }) : "";
  return (
    <button type="button" className={stats.meterButton} onClick={() => setOpen(true)} title={title} aria-label={tr("Statistics")}>
      {r?.goals.show_meter && p !== null && <span className={stats.mini} role="progressbar" aria-valuenow={p} aria-valuemin={0} aria-valuemax={100}><span style={{ width: `${p}%` }} /></span>}
      {tr("Statistics")}
    </button>
  );
}

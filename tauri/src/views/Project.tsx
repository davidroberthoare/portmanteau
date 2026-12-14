import { api } from "../api";
import type { ProjectInfo } from "../api";
import { filesAvailable, pickImage } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./views.module.css";

/** The details of the work itself, saved with the project and printed on its title page. */
export function Project({ info }: { info: ProjectInfo | null }) {
  const say = useUi((s) => s.say);
  if (!info) return null;
  const save = (change: Parameters<typeof api.projectUpdate>[0]) => void api.projectUpdate(change).catch((e: Error) => say(e.message, true));
  const text = (label: string, key: "title" | "subtitle" | "author" | "genre" | "draft_label" | "draft_date", hint = "") => (
    <label className={css.formRow}>
      <span>{label}</span>
      <input key={key + info[key]} defaultValue={info[key]} placeholder={hint} onBlur={(e) => e.target.value !== info[key] && save({ [key]: e.target.value })} />
    </label>
  );
  const area = (label: string, key: "logline" | "contact", rows: number) => (
    <label className={css.formRow}>
      <span>{label}</span>
      <textarea key={key + info[key]} rows={rows} defaultValue={info[key]} onBlur={(e) => e.target.value !== info[key] && save({ [key]: e.target.value })} />
    </label>
  );
  const cover = async (clear: boolean) => {
    const path = clear ? "" : await pickImage(tr("Choose a cover picture"), tr("Pictures"));
    if (path !== null) void api.setCover({ path }).then(() => say(clear ? tr("Cover removed") : tr("Cover set")), (e: Error) => say(e.message, true));
  };
  return (
    <section className={css.page} style={{ maxWidth: 760 }}>
      <div className={css.head}>
        <h1>{tr("Project")}</h1>
        <span className={css.muted}>{trf("{words} words", { words: info.words })}</span>
        <p>{tr("Details saved with this project and printed on its title page.")}</p>
      </div>
      <div className={css.card} style={{ gap: 10 }}>
        <h2 className={css.group}>{tr("Title page")}</h2>
        {text(tr("Title"), "title")}
        {text(tr("Subtitle"), "subtitle")}
        {text(tr("Author"), "author")}
        {text(tr("Genre"), "genre")}
        {area(tr("Logline"), "logline", 3)}
        {area(tr("Contact"), "contact", 3)}
      </div>
      <div className={css.card} style={{ gap: 10, marginTop: 12 }}>
        <h2 className={css.group}>{tr("Draft")}</h2>
        {text(tr("Draft name"), "draft_label", tr("First draft"))}
        {text(tr("Draft date"), "draft_date", tr("Blank means the day of export"))}
        <div className={css.tools} style={{ marginLeft: 0 }}>
          <button type="button" onClick={() => save({ draft_date: "" })}>{tr("Use today's date")}</button>
        </div>
      </div>
      <div className={css.card} style={{ gap: 10, marginTop: 12 }}>
        <h2 className={css.group}>{tr("Labels")}</h2>
        <p className={css.muted} style={{ margin: 0 }}>{tr("The labels a document can carry in this project, one per line. Removing one does not change documents that already have it.")}</p>
        <textarea
          key={info.labels.join("\n")}
          rows={Math.max(4, info.labels.length + 1)}
          aria-label={tr("Labels")}
          defaultValue={info.labels.join("\n")}
          onBlur={(e) => {
            const next = e.target.value.split("\n").map((l) => l.trim()).filter(Boolean);
            if (next.join("\n") !== info.labels.join("\n")) save({ labels: next });
          }}
        />
      </div>
      {filesAvailable() && <div className={css.card} style={{ gap: 10, marginTop: 12 }}>
        <h2 className={css.group}>{tr("Cover picture")}</h2>
        <div className={css.tools} style={{ marginLeft: 0 }}>
          <button type="button" onClick={() => void cover(false)}>{tr("Choose…")}</button>
          <button type="button" onClick={() => void cover(true)}>{tr("Remove")}</button>
        </div>
      </div>}
      <div className={css.card} style={{ gap: 10, marginTop: 12 }}>
        <h2 className={css.group}>{tr("Goal")}</h2>
        <label className={css.formRow}>
          <span>{tr("Words per day")}</span>
          <input type="number" min={0} key={info.goals.daily_words} defaultValue={info.goals.daily_words} onBlur={(e) => Number(e.target.value) !== info.goals.daily_words && save({ goals: { daily_words: Math.max(0, Number(e.target.value) || 0) } })} />
        </label>
        <button type="button" className={css.linkButton} style={{ alignSelf: "flex-start", margin: 0 }} onClick={() => useUi.getState().setStatsOpen(true)}>{tr("More goals and statistics…")}</button>
      </div>
    </section>
  );
}

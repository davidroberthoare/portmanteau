import { useCallback, useEffect, useState } from "react";
import { api, onProjectChanged } from "../api";
import type { Checkpoint, CheckpointDiff, HistoryInfo, SnapshotDiff, SnapshotRow } from "../api";
import { confirm } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./views.module.css";
import { checkpointName, snapshotName } from "./versionName";

/** Checkpoints of the whole project, snapshots of single documents, the comparison with per-change undo, and the last fourteen days. */
export function Versions() {
  const say = useUi((s) => s.say);
  const [checkpoints, setCheckpoints] = useState<Checkpoint[]>([]);
  const [snapshots, setSnapshots] = useState<SnapshotRow[]>([]);
  const [days, setDays] = useState<{ date: string; added: number }[]>([]);
  const [label, setLabel] = useState("");
  const [diff, setDiff] = useState<SnapshotDiff | null>(null);
  const [cpDiff, setCpDiff] = useState<CheckpointDiff | null>(null);
  const [cpDoc, setCpDoc] = useState<string | null>(null);
  const [size, setSize] = useState<HistoryInfo | null>(null);
  const fail = (e: Error) => say(e.message, true);
  const load = useCallback(() => {
    void api.checkpoints().then(setCheckpoints, fail);
    void api.snapshots().then(setSnapshots, fail);
    void api.historyInfo().then(setSize, fail);
    void api.activity().then((a) => setDays(a.days.slice(-14).map((d) => ({ date: d.date, added: d.totals.added }))), () => {});
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    load();
    const stop = onProjectChanged(load);
    return () => void stop.then((f) => f());
  }, [load]);
  const compare = (s: { document_id: string; id: string }) => void api.snapshotDiff(s).then(setDiff, fail);
  const compareCheckpoint = (c: { id: string }, document?: string) =>
    void api.checkpointDiff({ id: c.id, document }).then((d) => { setCpDiff(d); setCpDoc(document ?? null); }, fail);
  const saveCheckpoint = () => void api.checkpointSave({ label: label.trim() || undefined }).then(() => { setLabel(""); say(tr("Checkpoint saved")); }, fail);
  const restoreCheckpoint = async (c: Checkpoint) => {
    if (!(await confirm(trf("Restore the whole project to “{label}”? Your current state is kept as a checkpoint first.", { label: checkpointName(c.label) }), tr("Restore"), tr("Cancel"), tr("Restore")))) return;
    void api.checkpointRestore({ id: c.id }).then(() => { say(tr("Project restored")); load(); }, fail);
  };
  const restoreSnapshot = (d: SnapshotDiff) =>
    void api.snapshotRestore({ document_id: d.document_id, id: d.snapshot_id }).then(() => { say(tr("Version restored")); setDiff(null); }, fail);
  const revert = (d: SnapshotDiff, hunk: number) =>
    void api.snapshotRevert({ document_id: d.document_id, id: d.snapshot_id, changes: [hunk] }).then(() => api.snapshotDiff({ document_id: d.document_id, id: d.snapshot_id })).then(setDiff, fail);
  const remove = async (name: string, run: () => Promise<unknown>) => {
    if (!(await confirm(trf("Delete “{name}” for good?", { name }), tr("Delete"), tr("Cancel"), tr("Delete")))) return;
    void run().then(load, fail);
  };
  const tidy = async () => {
    const { removed } = await api.historyTidy({ preview: true });
    if (removed === 0) return say(tr("There is nothing to tidy. Delete versions you no longer need one by one."));
    if (!(await confirm(trf("Remove {n} old automatic versions? Yours are kept.", { n: removed }), tr("Tidy"), tr("Cancel"), tr("Tidy")))) return;
    await api.historyTidy();
    load();
  };
  const mb = (bytes: number) => (bytes / 1_000_000).toFixed(1);
  const peak = Math.max(1, ...days.map((d) => d.added));

  return (
    <section className={`${css.page} ${css.fill}`}>
      <div className={css.head}>
        <h1>{tr("Versions")}</h1>
        <p>{tr("A checkpoint is a copy of the whole project. A snapshot is a copy of one document. Restoring a checkpoint puts the project back as it was then, keeping your snapshots; the state you leave is kept as a new checkpoint first.")}</p>
      </div>
      <h2 className={css.group}>{tr("Words added, last 14 days")}</h2>
      <div className={css.chart} role="img" aria-label={tr("Words added, last 14 days")}>
        {days.map((d) => (
          <div key={d.date} title={`${d.date}: ${d.added}`} className={css.bar} style={{ height: `${Math.max(2, (d.added / peak) * 100)}%` }} />
        ))}
      </div>
      {size && (
        <div className={css.tools} style={{ marginLeft: 0, marginTop: 8 }}>
          <span className={css.muted}>{trf("History: {mb} MB (snapshots: {s}, checkpoints: {c})", { s: size.snapshots, c: size.checkpoints, mb: mb(size.snapshot_bytes + size.checkpoint_bytes) })}</span>
          <button type="button" onClick={() => void tidy().catch(fail)}>{tr("Tidy old versions…")}</button>
        </div>
      )}
      {size?.over && <p role="alert">{trf("The history of this project is over {n} MB. Tidy it, or delete versions you no longer need.", { n: size.limit_mb })}</p>}
      <h2 className={css.group}>{tr("Checkpoints")}</h2>
      <div className={css.tools} style={{ marginLeft: 0, marginBottom: 8 }}>
        <input value={label} placeholder={tr("Label (optional)")} aria-label={tr("Checkpoint label")} onChange={(e) => setLabel(e.target.value)} onKeyDown={(e) => e.key === "Enter" && saveCheckpoint()} style={{ minWidth: 240 }} />
        <button type="button" className={css.primary} onClick={saveCheckpoint}>{tr("Save checkpoint")}</button>
      </div>
      <ul className={`${css.list} ${css.scrollList}`} aria-label={tr("Checkpoints")}>
        {checkpoints.map((c) => (
          <li key={c.id}>
            <button type="button" style={{ cursor: "default" }}><strong>{checkpointName(c.label)}</strong><span>{[c.created, c.auto ? tr("automatic") : tr("yours"), trf("{n} words", { n: c.words })].join(" · ")}</span></button>
            <button type="button" className={css.linkButton} onClick={() => compareCheckpoint(c)}>{tr("Compare")}</button>
            <button type="button" className={css.linkButton} onClick={() => void restoreCheckpoint(c)}>{tr("Restore")}</button>
            <button type="button" className={css.linkButton} onClick={() => void remove(checkpointName(c.label), () => api.checkpointDelete({ id: c.id }))}>{tr("Delete")}</button>
          </li>
        ))}
        {checkpoints.length === 0 && <li className={css.muted}>{tr("No checkpoints yet")}</li>}
      </ul>
      <h2 className={css.group}>{tr("Snapshots")}</h2>
      <ul className={`${css.list} ${css.scrollList}`} aria-label={tr("Snapshots")}>
        {snapshots.map((s) => (
          <li key={s.id}>
            <button type="button" style={{ cursor: "default" }}><strong>{s.document} · {snapshotName(s.name, s.auto)}</strong><span>{[s.created, s.auto ? tr("automatic") : tr("yours"), trf("{n} words", { n: s.words })].join(" · ")}</span></button>
            <button type="button" className={css.linkButton} onClick={() => compare(s)}>{tr("Compare")}</button>
            <button type="button" className={css.linkButton} onClick={() => void remove(snapshotName(s.name, s.auto), () => api.snapshotDelete({ document_id: s.document_id, id: s.id }))}>{tr("Delete")}</button>
          </li>
        ))}
        {snapshots.length === 0 && <li className={css.muted}>{tr("No snapshots yet. Take one from the binder or the inspector.")}</li>}
      </ul>
      {cpDiff && (
        <dialog open className={css.diff} aria-label={tr("Compare checkpoint")}>
          <div className={css.head}>
            <h2 style={{ margin: 0 }}>{trf("Changes since “{label}”", { label: checkpointName(cpDiff.label) })}</h2>
            <span className={css.muted}>{trf("{a} words then · {b} words now", { a: cpDiff.words_before, b: cpDiff.words_after })}</span>
            <div className={css.tools}>
              <button type="button" onClick={() => void restoreCheckpoint({ id: cpDiff.id, label: cpDiff.label } as Checkpoint).then(() => setCpDiff(null))}>{tr("Restore this checkpoint")}</button>
              <button type="button" onClick={() => setCpDiff(null)}>{tr("Close")}</button>
            </div>
          </div>
          <div className={css.diffBody}>
            {cpDiff.documents.length === 0 && <p className={css.muted}>{tr("No differences")}</p>}
            {cpDiff.documents.map((d) => (
              <p key={d.id} style={{ display: "flex", gap: 10, alignItems: "baseline" }}>
                <strong>{d.title || tr("Untitled")}</strong>
                <span className={css.muted}>{d.state === "added" ? tr("added since") : d.state === "removed" ? tr("removed since") : tr("changed")} · {trf("{a} → {b} words", { a: d.words_before, b: d.words_after })}</span>
                {d.state !== "removed" && <button type="button" className={css.linkButton} onClick={() => compareCheckpoint(cpDiff, cpDoc === d.id ? undefined : d.id)}>{cpDoc === d.id ? tr("Hide changes") : tr("Show changes")}</button>}
              </p>
            ))}
            {cpDoc && cpDiff.lines && (
              <div role="region" aria-label={tr("Changes in this document")}>
                {cpDiff.lines.map((l, i) => (
                  <p key={i} className={l.kind === "add" ? css.add : l.kind === "remove" ? css.remove : undefined}>{l.kind === "add" ? "+ " : l.kind === "remove" ? "− " : "  "}{l.text || " "}</p>
                ))}
              </div>
            )}
          </div>
        </dialog>
      )}
      {diff && (
        <dialog open className={css.diff} aria-label={tr("Compare version")}>
          <div className={css.head}>
            <h2 style={{ margin: 0 }}>{diff.document} · {snapshotName(diff.snapshot, false)}</h2>
            <span className={css.muted}>{trf("{a} added · {r} removed", { a: diff.added, r: diff.removed })}</span>
            <div className={css.tools}>
              <button type="button" onClick={() => restoreSnapshot(diff)}>{tr("Restore this version")}</button>
              <button type="button" onClick={() => setDiff(null)}>{tr("Close")}</button>
            </div>
          </div>
          <div className={css.diffBody}>
            {diff.lines.map((l, i) => (
              <p key={i} className={l.kind === "add" ? css.add : l.kind === "remove" ? css.remove : undefined}>
                {l.kind === "add" ? "+ " : l.kind === "remove" ? "− " : "  "}{l.text || " "}
                {l.hunk !== undefined && diff.lines[i - 1]?.hunk !== l.hunk && <button type="button" className={css.linkButton} onClick={() => revert(diff, l.hunk!)}>{tr("Undo this change")}</button>}
              </p>
            ))}
            {diff.lines.length === 0 && <p className={css.muted}>{tr("No differences")}</p>}
          </div>
        </dialog>
      )}
    </section>
  );
}

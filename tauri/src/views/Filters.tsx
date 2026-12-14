import { create } from "zustand";
import type { DocumentRow } from "../api";
import { tr } from "../i18n";
import { STATUSES } from "../shell/Inspector";
import { useLabels } from "../state/labels";
import { isScriptMedium } from "./manuscript";

interface Filter { kind: "all" | "prose" | "script"; status: string; label: string }
interface Store extends Filter { set: (change: Partial<Filter>) => void }

/** One filter for the Outline and the Corkboard, so switching between them keeps what you narrowed down to. */
export const useFilter = create<Store>((set) => ({ kind: "all", status: "", label: "", set: (change) => set(change) }));

export function passes(row: DocumentRow, f: Filter): boolean {
  if (f.kind !== "all" && (f.kind === "script") !== isScriptMedium(row.medium)) return false;
  if (f.status && row.status !== f.status) return false;
  if (f.label && row.label !== f.label) return false;
  return true;
}

/** Type, status and label drop-downs. */
export function FilterBar() {
  const f = useFilter();
  const labels = useLabels((st) => st.labels);
  return (
    <>
      <select aria-label={tr("Show")} value={f.kind} onChange={(e) => f.set({ kind: e.target.value as Filter["kind"] })}>
        <option value="all">{tr("Everything")}</option>
        <option value="prose">{tr("Prose")}</option>
        <option value="script">{tr("Script")}</option>
      </select>
      <select aria-label={tr("Filter by status")} value={f.status} onChange={(e) => f.set({ status: e.target.value })}>
        <option value="">{tr("Any status")}</option>
        {STATUSES.map((s) => <option key={s} value={s}>{tr(s)}</option>)}
      </select>
      <select aria-label={tr("Filter by label")} value={f.label} onChange={(e) => f.set({ label: e.target.value })}>
        <option value="">{tr("Any label")}</option>
        {labels.map((l) => <option key={l} value={l}>{l}</option>)}
      </select>
    </>
  );
}

/** A status drop-down that changes the document directly. */
export function StatusSelect({ status, onChange }: { status: string; onChange: (s: string) => void }) {
  return (
    <select aria-label={tr("Status")} value={status} onChange={(e) => onChange(e.target.value)} onClick={(e) => e.stopPropagation()}>
      {(STATUSES.includes(status) ? STATUSES : [...STATUSES, status]).map((s) => <option key={s} value={s}>{tr(s)}</option>)}
    </select>
  );
}

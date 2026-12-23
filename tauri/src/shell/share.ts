import type { DocumentRow } from "../api";

/** A row of the share list: a chapter, or a folder standing for the chapters inside it. */
export interface Shareable {
  row: DocumentRow;
  depth: number;
  /** The chapters this row's checkbox stands for (itself, for a chapter). */
  texts: string[];
  inDraft: boolean;
}

/** The binder's Draft, Front Matter and Back Matter in reading order. Research is never listed. */
export function shareableRows(rows: DocumentRow[]): Shareable[] {
  const out: Shareable[] = [];
  const walk = (row: DocumentRow, depth: number, inDraft: boolean): string[] => {
    const entry: Shareable = { row, depth, texts: row.kind === "Folder" ? [] : [row.id], inDraft };
    out.push(entry);
    for (const child of rows.filter((r) => r.parent === row.id)) entry.texts.push(...walk(child, depth + 1, inDraft));
    return entry.texts;
  };
  for (const name of ["Contents", "Front Matter", "Back Matter"]) {
    const root = rows.find((r) => r.parent === null && r.kind === "Folder" && r.title === name);
    if (root) walk(root, 0, name === "Contents");
  }
  return out;
}

/** A name made safe for a file name: letters and digits of any language, joined by hyphens. */
export function fileSlug(text: string): string {
  return text.trim().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "").slice(0, 60) || "copy";
}

/** Two versions of a passage, each split into what they share before and after and what differs. */
export function changedMiddle(before: string, after: string): [[string, string, string], [string, string, string]] {
  const a = before.split(/(\s+)/), b = after.split(/(\s+)/);
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  let end = 0;
  while (end < a.length - start && end < b.length - start && a[a.length - 1 - end] === b[b.length - 1 - end]) end++;
  const split = (t: string[]): [string, string, string] => [t.slice(0, start).join(""), t.slice(start, t.length - end).join(""), t.slice(t.length - end).join("")];
  return [split(a), split(b)];
}

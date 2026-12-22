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
  for (const name of ["Draft", "Front Matter", "Back Matter"]) {
    const root = rows.find((r) => r.parent === null && r.kind === "Folder" && r.title === name);
    if (root) walk(root, 0, name === "Draft");
  }
  return out;
}

/** A name made safe for a file name: letters and digits of any language, joined by hyphens. */
export function fileSlug(text: string): string {
  return text.trim().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "").slice(0, 60) || "copy";
}

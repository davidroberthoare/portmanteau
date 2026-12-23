import type { DocumentRow } from "../api";

/** The documents of the Contents folder that carry text (chapters, scenes, plain texts), in binder order, with their part's name. */
export function manuscriptRows(rows: DocumentRow[]): { row: DocumentRow; group: string; depth: number }[] {
  const byId = new Map(rows.map((r) => [r.id, r]));
  const rootOf = (r: DocumentRow) => {
    let at = r;
    while (at.parent && byId.has(at.parent)) at = byId.get(at.parent)!;
    return at;
  };
  const out: { row: DocumentRow; group: string; depth: number }[] = [];
  for (const row of rows) {
    if (rootOf(row).title !== "Contents" || row.id === rootOf(row).id) continue;
    let depth = 0;
    for (let at = row; at.parent && byId.has(at.parent) && byId.get(at.parent)!.parent; at = byId.get(at.parent)!) depth++;
    if (row.kind === "Folder") continue;
    const parent = row.parent ? byId.get(row.parent) : undefined;
    out.push({ row, group: parent && parent.parent ? parent.title : "", depth });
  }
  return out;
}

export const isScriptMedium = (m: string) => m === "Screenplay" || m === "StagePlay" || m === "TvScript";

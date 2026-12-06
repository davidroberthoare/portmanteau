import type { DocumentRow } from "../api";

export type Zone = "before" | "after" | "into";

/** Where a drop lands: the top quarter of a row is before it, the bottom quarter after it, a folder's middle is inside it. */
export function zoneFor(offsetY: number, height: number, isFolder: boolean): Zone {
  const f = height > 0 ? offsetY / height : 0.5;
  if (f < 0.25) return "before";
  if (f > 0.75) return "after";
  return isFolder ? "into" : f < 0.5 ? "before" : "after";
}

/** Is `maybe` the row `id` itself or inside it? Dropping a folder into itself is refused. */
export function isInside(rows: DocumentRow[], id: string, maybe: string): boolean {
  for (let at: string | null = maybe; at; ) {
    if (at === id) return true;
    at = rows.find((r) => r.id === at)?.parent ?? null;
  }
  return false;
}

/** The `document.move` payload for dropping `id` on `target` in `zone`, or null if it makes no sense. */
export function movePayload(rows: DocumentRow[], id: string, target: string, zone: Zone): Record<string, unknown> | null {
  if (id === target || isInside(rows, id, target)) return null;
  if (zone === "into") return { id, parent: target };
  if (zone === "before") return { id, before: target };
  const t = rows.find((r) => r.id === target);
  if (!t) return null;
  const next = rows.filter((r) => r.parent === t.parent && r.id !== id);
  const at = next.findIndex((r) => r.id === target);
  const after = next[at + 1];
  return after ? { id, before: after.id } : { id, parent: t.parent };
}

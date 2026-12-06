import type { DocumentRow } from "../api";

export interface TreeNode {
  row: DocumentRow;
  children: TreeNode[];
}

/**
 * Turns the flat `document.list` rows (already in binder order) into a tree.
 * The Research folder and research notes live on their own page, so they and their children are left out,
 * as in the egui binder.
 */
export function buildTree(rows: DocumentRow[]): TreeNode[] {
  const hidden = new Set<string>();
  for (const r of rows) {
    if (r.kind === "Research" || (r.parent === null && r.kind === "Folder" && r.title === "Research") || (r.parent !== null && hidden.has(r.parent))) hidden.add(r.id);
  }
  const nodes = new Map<string, TreeNode>();
  for (const r of rows) if (!hidden.has(r.id)) nodes.set(r.id, { row: r, children: [] });
  const roots: TreeNode[] = [];
  for (const r of rows) {
    const node = nodes.get(r.id);
    if (!node) continue;
    const parent = r.parent === null ? undefined : nodes.get(r.parent);
    (parent ? parent.children : roots).push(node);
  }
  return roots;
}

/** Visible rows in order, skipping the children of collapsed folders. */
export function flatten(nodes: TreeNode[], collapsed: ReadonlySet<string>, depth = 0): { node: TreeNode; depth: number }[] {
  const out: { node: TreeNode; depth: number }[] = [];
  for (const n of nodes) {
    out.push({ node: n, depth });
    if (!collapsed.has(n.row.id)) out.push(...flatten(n.children, collapsed, depth + 1));
  }
  return out;
}

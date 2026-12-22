import { expect, test } from "vitest";
import type { DocumentRow } from "../api";
import { buildTree, flatten } from "./tree";

const row = (id: string, parent: string | null, kind: DocumentRow["kind"] = "Chapter"): DocumentRow => ({
  id, parent, title: id === "res" ? "Research" : id, kind, medium: "Prose", words: 0, pages: null, status: "", label: "",
  include_in_export: true, show_title: true, list_in_contents: true, synopsis: "", open_comments: 0,
});

test("builds a tree in order and leaves research out", () => {
  const rows = [row("draft", null, "Folder"), row("c1", "draft"), row("c2", "draft"), row("res", null, "Folder"), row("r1", "res", "Text")];
  const tree = buildTree(rows);
  expect(tree.map((n) => n.row.id)).toEqual(["draft"]);
  expect(tree[0].children.map((n) => n.row.id)).toEqual(["c1", "c2"]);
});

test("flatten skips the children of collapsed folders", () => {
  const tree = buildTree([row("d", null, "Folder"), row("a", "d"), row("b", "a")]);
  expect(flatten(tree, new Set()).map((x) => [x.node.row.id, x.depth])).toEqual([["d", 0], ["a", 1], ["b", 2]]);
  expect(flatten(tree, new Set(["a"])).map((x) => x.node.row.id)).toEqual(["d", "a"]);
});

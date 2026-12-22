import { expect, test } from "vitest";
import type { DocumentRow } from "../api";
import { fileSlug, shareableRows } from "./share";

const row = (id: string, parent: string | null, title = id, kind: DocumentRow["kind"] = "Chapter") => ({ id, parent, title, kind }) as DocumentRow;

test("lists the book's folders and chapters, never research", () => {
  const rows = [
    row("d", null, "Draft", "Folder"), row("part", "d", "Part", "Folder"), row("c1", "part"),
    row("r", null, "Research", "Folder"), row("note", "r"), row("f", null, "Front Matter", "Folder"),
  ];
  const list = shareableRows(rows);
  expect(list.map((r) => r.row.id)).toEqual(["d", "part", "c1", "f"]);
  expect(list[0].texts).toEqual(["c1"]);
});

test("file names keep accents and drop the rest", () => {
  expect(fileSlug(" Zoë's book: part 2! ")).toBe("Zoë-s-book-part-2");
  expect(fileSlug("///")).toBe("copy");
});

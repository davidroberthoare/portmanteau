import { expect, test } from "vitest";
import type { DocumentRow } from "../api";
import { changedMiddle, fileSlug, shareableRows } from "./share";

const row = (id: string, parent: string | null, title = id, kind: DocumentRow["kind"] = "Chapter") => ({ id, parent, title, kind }) as DocumentRow;

test("lists the book's folders and chapters, never research", () => {
  const rows = [
    row("d", null, "Contents", "Folder"), row("part", "d", "Part", "Folder"), row("c1", "part"),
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

test("marks only the words that differ", () => {
  expect(changedMiddle("The tide went out.", "The tide came in.")).toEqual([["The tide ", "went out.", ""], ["The tide ", "came in.", ""]]);
  expect(changedMiddle("a b c", "a c")[0][1]).toBe("b ");
  expect(changedMiddle("", "new")[1]).toEqual(["", "new", ""]);
});

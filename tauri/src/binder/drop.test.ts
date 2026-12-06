import { describe, expect, it } from "vitest";
import type { DocumentRow } from "../api";
import { isInside, movePayload, zoneFor } from "./drop";

const row = (id: string, parent: string | null, kind = "Chapter"): DocumentRow => ({ id, parent, title: id, kind, medium: "Prose", words: 0, pages: null, status: "", label: "", include_in_export: true, show_title: true, list_in_contents: true }) as DocumentRow;
const rows = [row("draft", null, "Folder"), row("a", "draft"), row("f", "draft", "Folder"), row("b", "f"), row("c", "draft")];

describe("binder drops", () => {
  it("reads the zone from the pointer", () => {
    expect(zoneFor(2, 20, false)).toBe("before");
    expect(zoneFor(18, 20, false)).toBe("after");
    expect(zoneFor(10, 20, true)).toBe("into");
  });
  it("refuses a folder dropped into itself", () => {
    expect(isInside(rows, "f", "b")).toBe(true);
    expect(movePayload(rows, "f", "b", "into")).toBeNull();
    expect(movePayload(rows, "a", "a", "before")).toBeNull();
  });
  it("builds the move", () => {
    expect(movePayload(rows, "c", "a", "before")).toEqual({ id: "c", before: "a" });
    expect(movePayload(rows, "a", "f", "into")).toEqual({ id: "a", parent: "f" });
    expect(movePayload(rows, "a", "f", "after")).toEqual({ id: "a", before: "c" });
    expect(movePayload(rows, "a", "c", "after")).toEqual({ id: "a", parent: "draft" });
  });
});

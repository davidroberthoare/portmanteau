import { describe, expect, it } from "vitest";
import { useUi } from "./ui";

describe("leaving Research", () => {
  it("returns to the document being written", () => {
    useUi.getState().select("chapter");
    useUi.getState().setView("research");
    useUi.getState().select("note");
    useUi.getState().setView("write");
    expect(useUi.getState().selectedId).toBe("chapter");
  });

  it("still opens a document chosen from a note", () => {
    useUi.getState().setView("research");
    useUi.getState().select("note");
    useUi.getState().setView("write");
    useUi.getState().select("other");
    expect(useUi.getState().selectedId).toBe("other");
  });
});

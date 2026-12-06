import { describe, expect, it } from "vitest";
import type { StyleSheet } from "../api";
import { cueSuggestions, cycleStyle, nextSpeaker, styleByNumber, type Line } from "./script";

const sheet = { styles: ["scene-heading", "action", "character", "dialogue"].map((id) => ({ id })) } as unknown as StyleSheet;
const cue = (text: string): Line => ({ styleId: "character", text });
const talk = (text: string): Line => ({ styleId: "dialogue", text });

describe("script styles", () => {
  it("Tab and Shift+Tab go round the sheet", () => {
    expect(cycleStyle(sheet, "action", 1)).toBe("character");
    expect(cycleStyle(sheet, "dialogue", 1)).toBe("scene-heading");
    expect(cycleStyle(sheet, "scene-heading", -1)).toBe("dialogue");
    expect(cycleStyle(sheet, "unknown", 1)).toBe("unknown");
  });
  it("Ctrl+digit picks by position", () => {
    expect(styleByNumber(sheet, 3)).toBe("character");
    expect(styleByNumber(sheet, 8)).toBeUndefined();
  });
});

describe("character cues", () => {
  const lines = [cue("MARA"), talk("Hi"), cue("BOY"), talk("Hello"), cue("")];
  it("the other half of the exchange comes first", () => {
    expect(nextSpeaker(lines, 4)).toBe("MARA");
    const s = cueSuggestions(lines, 4, "", ["Mara Venn", "The Boy", "Ona"]);
    expect(s[0]).toEqual({ label: "↺ Mara Venn", insert: "Mara Venn" });
    expect(s.map((x) => x.insert)).toEqual(["Mara Venn", "The Boy", "Ona"]);
  });
  it("a typed word filters the cast", () => {
    expect(cueSuggestions(lines, 4, "on", ["Mara Venn", "Ona"]).map((x) => x.insert)).toEqual(["Ona"]);
  });
  it("a complete known name offers nothing, an unknown one offers to add", () => {
    expect(cueSuggestions(lines, 4, "ona", ["Ona"])).toEqual([]);
    expect(cueSuggestions(lines, 4, "Zed", ["Ona"])[0].label).toBe("+ New character");
  });
});

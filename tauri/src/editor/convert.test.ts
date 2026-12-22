import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import type { RichDocument } from "../api";
import { fromTipTap, toTipTap } from "./convert";

const fixtures = JSON.parse(readFileSync(new URL("../../tests/fixtures/rich-documents.json", import.meta.url), "utf8")) as Record<string, RichDocument>;

test("every document of the demo and welcome projects survives a round trip", () => {
  const names = Object.keys(fixtures);
  expect(names.length).toBeGreaterThan(20);
  for (const name of names) {
    expect(fromTipTap(toTipTap(fixtures[name])), name).toEqual(fixtures[name]);
  }
});

test("marks, links, breaks, pictures and notes are carried exactly", () => {
  const doc: RichDocument = {
    paragraphs: [
      {
        style_id: "body",
        content: [
          { type: "text", text: "Plain " },
          { type: "text", text: "all", marks: ["bold", "italic", "underline", "strikethrough", "highlight"] },
          { type: "text", text: " site", link: "https://example.com" },
          { type: "hard_break" },
          { type: "image", asset_id: "assets/images/a.png", alt_text: "alt", caption: "cap", width: 120, align: "right", wrap: true, padding: 4 },
          { type: "note", content: { paragraphs: [{ style_id: "body", content: [{ type: "text", text: "Footnote" }] }] } },
        ],
      },
      { style_id: "chapter-heading", content: [] },
    ],
  };
  expect(fromTipTap(toTipTap(doc))).toEqual(doc);
});

test("a side-by-side paragraph stays marked, and an ordinary one carries no field", () => {
  const doc: RichDocument = {
    paragraphs: [
      { style_id: "body", content: [{ type: "text", text: "Plain" }] },
      { style_id: "body", content: [{ type: "text", text: "Beside" }], parallel: true },
    ],
  };
  const back = fromTipTap(toTipTap(doc));
  expect(back).toEqual(doc);
  expect("parallel" in back.paragraphs[0]).toBe(false);
});

test("adjacent runs with the same formatting are merged, different ones are not", () => {
  const pm = toTipTap({ paragraphs: [{ style_id: "body", content: [] }] });
  pm.content[0].content = [
    { type: "text", text: "a" },
    { type: "text", text: "b" },
    { type: "text", text: "c", marks: [{ type: "bold" }] },
  ];
  expect(fromTipTap(pm).paragraphs[0].content).toEqual([
    { type: "text", text: "ab" },
    { type: "text", text: "c", marks: ["bold"] },
  ]);
});

test("a run can carry several comments, sorted, and keeps them apart from its neighbours", () => {
  const doc: RichDocument = {
    paragraphs: [{ style_id: "body", content: [{ type: "text", text: "a ", comments: ["cmt-1"] }, { type: "text", text: "both", comments: ["cmt-1", "cmt-2"] }] }],
  };
  expect(fromTipTap(toTipTap(doc))).toEqual(doc);
});

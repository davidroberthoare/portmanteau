// @vitest-environment jsdom
import { getSchema } from "@tiptap/core";
import { Node } from "@tiptap/pm/model";
import { expect, test } from "vitest";
import { toTipTap } from "./convert";
import { byteRangeToPm, docCharToPmPos, fromPmPos, paragraphStart, pmPosToDocChar, toPmPos } from "./positions";
import { extensions } from "./schema";
import type { RichParagraph } from "../api";

const schema = getSchema(extensions({ defaultStyle: "body", nextStyle: () => undefined }));
const text = (t: string) => ({ type: "text" as const, text: t, marks: [] });
const image = { type: "image" as const, asset_id: "images/a.png", alt_text: "", caption: "" };
const note = { type: "note" as const, content: { paragraphs: [] } };
const make = (paragraphs: RichParagraph["content"][]) =>
  Node.fromJSON(schema, toTipTap({ paragraphs: paragraphs.map((content) => ({ style_id: "body", content })) }));
const slice = (doc: Node, from: number, to: number) => doc.textBetween(from, to, "|", "#");

test("plain ASCII: bytes, characters and positions agree", () => {
  const doc = make([[text("Hello world")]]);
  expect(paragraphStart(doc, 0)).toBe(1);
  expect(toPmPos(doc, 0, 6, "plain-bytes")).toBe(7);
  expect(slice(doc, ...(Object.values(byteRangeToPm(doc, 0, 6, 11)) as [number, number]))).toBe("world");
});

test("accented letters and emoji: bytes are not UTF-16 units", () => {
  // é = 2 bytes, 1 unit; 😀 = 4 bytes, 2 units, 1 character
  const doc = make([[text("café 😀 ok")]]);
  // bytes: c a f é(2) space 😀(4) space o k -> "ok" starts at byte 1+1+1+2+1+4+1 = 11
  const { from, to } = byteRangeToPm(doc, 0, 11, 13);
  expect(slice(doc, from, to)).toBe("ok");
  expect(slice(doc, ...(Object.values(byteRangeToPm(doc, 0, 6, 10)) as [number, number]))).toBe("😀");
  // characters: "ok" starts at character 7
  expect(slice(doc, toPmPos(doc, 0, 7, "editor-chars"), toPmPos(doc, 0, 9, "editor-chars"))).toBe("ok");
  // a byte in the middle of é lands before it
  expect(toPmPos(doc, 0, 4, "plain-bytes")).toBe(toPmPos(doc, 0, 3, "plain-bytes"));
});

test("a position converts back to the same offset", () => {
  const doc = make([[text("café 😀 ok")]]);
  for (const counting of ["plain-bytes", "editor-chars"] as const) {
    for (const offset of counting === "plain-bytes" ? [0, 3, 5, 6, 10, 13] : [0, 3, 4, 5, 6, 7, 9]) {
      const back = fromPmPos(doc, toPmPos(doc, 0, offset, counting), counting);
      expect(back).toEqual({ paragraph: 0, offset });
    }
  }
});

test("pictures and notes are nothing in plain text and one character in editor text", () => {
  const doc = make([[text("a"), image, text("b"), note, text("c")]]);
  // plain: "abc" -> byte 2 is "c"; PM: a(1) img(1) b(1) note(1) c
  expect(slice(doc, toPmPos(doc, 0, 2, "plain-bytes"), toPmPos(doc, 0, 3, "plain-bytes"))).toBe("c");
  // editor chars: a, ▣, b, ✎, c -> char 4 is "c"
  expect(slice(doc, toPmPos(doc, 0, 4, "editor-chars"), toPmPos(doc, 0, 5, "editor-chars"))).toBe("c");
  expect(fromPmPos(doc, toPmPos(doc, 0, 4, "editor-chars"), "editor-chars").offset).toBe(4);
  expect(fromPmPos(doc, toPmPos(doc, 0, 4, "editor-chars"), "plain-bytes").offset).toBe(2);
});

test("hard breaks are one character, and a newline byte in plain text", () => {
  const doc = make([[text("one"), { type: "hard_break" }, text("two")]]);
  expect(slice(doc, toPmPos(doc, 0, 4, "plain-bytes"), toPmPos(doc, 0, 7, "plain-bytes"))).toBe("two");
  expect(slice(doc, toPmPos(doc, 0, 4, "editor-chars"), toPmPos(doc, 0, 7, "editor-chars"))).toBe("two");
});

test("document-wide characters count one newline between paragraphs", () => {
  const doc = make([[text("héllo")], [text("wörld "), image], [text("end")]]);
  // paragraph 0: 5 chars, +1; paragraph 1: "wörld ▣" = 7 chars, +1; "end" starts at 14
  const from = docCharToPmPos(doc, 14);
  expect(slice(doc, from, from + 3)).toBe("end");
  const w = docCharToPmPos(doc, 6);
  expect(slice(doc, w, w + 5)).toBe("wörld");
  for (const char of [0, 3, 5, 6, 9, 12, 13, 14, 17]) expect(pmPosToDocChar(doc, docCharToPmPos(doc, char))).toBe(char);
});

test("an offset past the end lands at the end of the paragraph, and bad indexes do not throw", () => {
  const doc = make([[text("hi")], [text("there")]]);
  expect(toPmPos(doc, 0, 99, "plain-bytes")).toBe(3);
  expect(toPmPos(doc, 1, 99, "editor-chars")).toBe(paragraphStart(doc, 1) + 5);
  expect(() => toPmPos(doc, 7, 0, "plain-bytes")).not.toThrow();
});

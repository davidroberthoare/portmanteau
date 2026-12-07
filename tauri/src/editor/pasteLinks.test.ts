import { expect, test } from "vitest";
import { linkPieces } from "./pasteLinks";

test("addresses in pasted text become links and the sentence's own punctuation stays out of them", () => {
  expect(linkPieces("see https://example.com/a, then more")).toEqual([
    { text: "see " }, { text: "https://example.com/a", href: "https://example.com/a" }, { text: ", then more" },
  ]);
  expect(linkPieces("no address here")).toEqual([{ text: "no address here" }]);
  expect(linkPieces("(http://a.org/x).")).toEqual([{ text: "(" }, { text: "http://a.org/x", href: "http://a.org/x" }, { text: ")." }]);
});

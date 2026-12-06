import { expect, test } from "vitest";
import { tr, trf } from ".";

test("tr returns the English text and trf fills named places", () => {
  expect(tr("Write")).toBe("Write");
  expect(trf("{n} words in {where}", { n: 5, where: "Draft" })).toBe("5 words in Draft");
  expect(trf("keep {unknown}", {})).toBe("keep {unknown}");
});

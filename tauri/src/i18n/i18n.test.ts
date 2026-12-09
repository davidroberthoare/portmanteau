import { expect, test } from "vitest";
import { tr, trf } from ".";

test("tr returns the English text and trf fills named places", () => {
  expect(tr("Write")).toBe("Write");
  expect(trf("{n} words in {where}", { n: 5, where: "Draft" })).toBe("5 words in Draft");
  expect(trf("keep {unknown}", {})).toBe("keep {unknown}");
});

test("a language replaces the English text, and a text without a translation stays English", async () => {
  const { setLanguage, BUILTIN_LANGUAGES, matchLocale } = await import(".");
  setLanguage(BUILTIN_LANGUAGES.find((l) => l.code === "fr"));
  expect(tr("Apply")).toBe("Appliquer");
  expect(tr("A text nobody translated")).toBe("A text nobody translated");
  expect(trf("{n} pages", { n: 3 })).toBe("3 pages");
  expect(trf("{n} words", { n: 3 })).toBe("3 mots");
  expect(matchLocale(BUILTIN_LANGUAGES, "es_MX.UTF-8")?.code).toBe("es");
  setLanguage(undefined);
});

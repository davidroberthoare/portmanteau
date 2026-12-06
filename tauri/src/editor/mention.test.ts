import { expect, test } from "vitest";
import { currentMention, matches, type Target } from "./mention";

test("an @ that starts a word opens the mention, an e-mail address does not", () => {
  expect(currentMention("Hello @Ma")).toEqual({ back: 3, query: "Ma" });
  expect(currentMention("@")).toEqual({ back: 1, query: "" });
  expect(currentMention("write to ada@example")).toBeNull();
  expect(currentMention("Hello @Mara and")).toBeNull();
  expect(currentMention("(@Mara")).toEqual({ back: 5, query: "Mara" });
  expect(currentMention("@" + "x".repeat(40))).toBeNull();
});

test("titles that start with the text come first, then ones that contain it, then tags", () => {
  const t = (title: string, tags: string[] = []): Target => ({ link: `item:${title}`, title, group: "Character", tags });
  const all = [t("The Harbour"), t("Harbourmaster"), t("Mara", ["sailor"]), t("Old Harbour Road")];
  expect(matches(all, "harb").map((x) => x.title)).toEqual(["Harbourmaster", "The Harbour", "Old Harbour Road"]);
  expect(matches(all, "sail").map((x) => x.title)).toEqual(["Mara"]);
  expect(matches(all, "", 2)).toHaveLength(2);
});

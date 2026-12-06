import { expect, test } from "vitest";

// The store reads localStorage at start-up; the node test environment has none.
test("panel widths stay inside their limits and folders toggle", async () => {
  const { useUi } = await import("./ui");
  useUi.getState().resize("binder", 10);
  expect(useUi.getState().binderWidth).toBe(160);
  useUi.getState().resize("inspector", 9999);
  expect(useUi.getState().inspectorWidth).toBe(560);
  useUi.getState().toggleCollapsed("a");
  expect(useUi.getState().collapsed.has("a")).toBe(true);
  useUi.getState().toggleCollapsed("a");
  expect(useUi.getState().collapsed.has("a")).toBe(false);
});

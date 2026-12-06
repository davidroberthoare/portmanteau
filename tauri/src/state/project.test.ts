import { beforeEach, describe, expect, it } from "vitest";
import { useProject } from "./project";

describe("project revision store", () => {
  beforeEach(() => useProject.setState({ revision: 0, own: new Set() }));

  it("ignores the event for this window's own change but reports someone else's", () => {
    useProject.getState().sawOwn(5);
    expect(useProject.getState().sawEvent(5)).toBe(false);
    expect(useProject.getState().sawEvent(6)).toBe(true);
    expect(useProject.getState().revision).toBe(6);
  });

  it("never moves the revision backwards", () => {
    useProject.getState().sawEvent(9);
    useProject.getState().sawOwn(3);
    expect(useProject.getState().revision).toBe(9);
  });
});

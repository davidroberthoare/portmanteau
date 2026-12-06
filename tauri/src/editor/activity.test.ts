import { describe, expect, it } from "vitest";
import { ActivityTracker, hourKey } from "./activity";

const t0 = new Date(2026, 11, 6, 14, 10, 0).getTime();

describe("ActivityTracker", () => {
  it("counts typing between close keystrokes but not across a long pause", () => {
    const a = new ActivityTracker();
    a.typed(t0, 1, true);
    a.typed(t0 + 3000, 1, true);
    a.typed(t0 + 60000, 1, true);
    const [b] = a.drain();
    expect(b.typing_secs).toBe(3);
    expect(b.added).toBe(3);
    expect(b.hour).toBe("2026-12-06T14");
  });
  it("tells added, edited and deleted words apart", () => {
    const a = new ActivityTracker();
    a.typed(t0, 2, true);
    a.typed(t0 + 1000, 3, false);
    a.typed(t0 + 2000, -4, false);
    expect(a.drain()[0]).toMatchObject({ added: 2, edited: 3, deleted: 4 });
  });
  it("counts reading only while the writer is active and not typing", () => {
    const a = new ActivityTracker();
    a.acted(t0);
    for (let i = 0; i <= 5; i++) a.tick(t0 + i * 1000);
    for (let i = 6; i < 40; i++) a.tick(t0 + i * 1000);
    expect(a.drain()[0].reading_secs).toBeLessThanOrEqual(11);
  });
  it("starts a new batch at the hour and drops empty ones", () => {
    const a = new ActivityTracker();
    expect(a.drain()).toEqual([]);
    a.typed(new Date(2026, 11, 6, 14, 59, 59).getTime(), 1, true);
    a.typed(new Date(2026, 11, 6, 15, 0, 1).getTime(), 1, true);
    expect(a.drain().map((b) => b.hour)).toEqual(["2026-12-06T14", "2026-12-06T15"]);
    expect(hourKey(new Date(2026, 0, 2, 3))).toBe("2026-01-02T03");
  });
});

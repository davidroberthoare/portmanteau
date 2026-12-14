// @vitest-environment jsdom
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { useAutosave } from "./useAutosave";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

test("only the newest value is saved, 600 ms after typing stops", async () => {
  const save = vi.fn(async () => {});
  const { result } = renderHook(() => useAutosave<string>(save));
  act(() => result.current.change(() => "a"));
  await act(async () => void vi.advanceTimersByTime(300));
  act(() => result.current.change(() => "ab"));
  await act(async () => void vi.advanceTimersByTime(599));
  expect(save).not.toHaveBeenCalled();
  await act(async () => void vi.advanceTimersByTime(2));
  expect(save).toHaveBeenCalledTimes(1);
  expect(save).toHaveBeenCalledWith("ab");
});

test("flush saves at once, and leaving the screen saves what waits", async () => {
  const save = vi.fn(async () => {});
  const { result, unmount } = renderHook(() => useAutosave<string>(save));
  act(() => result.current.change(() => "x"));
  await act(async () => result.current.flush());
  expect(save).toHaveBeenCalledWith("x");
  act(() => result.current.change(() => "y"));
  unmount();
  await vi.advanceTimersByTimeAsync(0);
  expect(save).toHaveBeenLastCalledWith("y");
});

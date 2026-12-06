import { useCallback, useEffect, useRef } from "react";

/**
 * Saves 600 ms after the last change, and straight away on `flush()` (blur,
 * switching document, closing). Only the newest value is ever sent. Returns
 * `change(value)` for the editor to call, `flush`, and `pending()`.
 */
export function useAutosave<T>(save: (value: T) => Promise<void>, delayMs = 600) {
  const latest = useRef<{ value: T } | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const saveRef = useRef(save);
  saveRef.current = save;

  const flush = useCallback(async () => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = null;
    const job = latest.current;
    latest.current = null;
    if (job) await saveRef.current(job.value);
  }, []);

  const change = useCallback(
    (value: T) => {
      latest.current = { value };
      if (timer.current) clearTimeout(timer.current);
      timer.current = setTimeout(() => void flush(), delayMs);
    },
    [delayMs, flush],
  );

  const pending = useCallback(() => latest.current !== null, []);

  // Leaving the screen saves what is waiting.
  useEffect(() => () => void flush(), [flush]);

  return { change, flush, pending };
}

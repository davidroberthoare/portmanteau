/** Counts the writer's work in one document so it can be sent to `stats.record` in batches. */
export interface Batch { hour: string; typing_secs: number; reading_secs: number; added: number; edited: number; deleted: number }

/** A pause up to this long between keystrokes still counts as typing. */
export const TYPING_GAP_MS = 5000;
/** Reading counts while the writer did something (moved, scrolled, typed) within this long. */
export const READING_WINDOW_MS = 10000;

const pad = (n: number) => String(n).padStart(2, "0");
export const hourKey = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}`;

export class ActivityTracker {
  private batch: Batch | null = null;
  private lastKey = 0;
  private lastAction = 0;
  private lastTick = 0;

  private current(now: number): Batch {
    const hour = hourKey(new Date(now));
    if (!this.batch || this.batch.hour !== hour) {
      // An hour boundary: the old batch is handed out by the next drain(), so keep it first.
      const old = this.batch;
      this.batch = { hour, typing_secs: 0, reading_secs: 0, added: 0, edited: 0, deleted: 0 };
      if (old) this.finished.push(old);
    }
    return this.batch;
  }
  private finished: Batch[] = [];

  /** A change to the text: `delta` is the change in word count; `atEnd` says the caret was at the end of its paragraph. */
  typed(now: number, delta: number, atEnd: boolean) {
    this.key(now);
    this.words(now, delta, atEnd);
  }

  /** A keystroke (cheap; counts the time spent typing). */
  key(now: number) {
    const b = this.current(now);
    if (this.lastKey && now - this.lastKey <= TYPING_GAP_MS) b.typing_secs += Math.round((now - this.lastKey) / 1000);
    this.lastKey = now;
    this.lastAction = now;
  }

  /** The words added, edited or deleted since the last call (counted after a pause in typing). */
  words(now: number, delta: number, atEnd: boolean) {
    const b = this.current(now);
    if (delta > 0) { if (atEnd) b.added += delta; else b.edited += delta; }
    else if (delta < 0) b.deleted += -delta;
  }

  /** The writer moved, scrolled or clicked. */
  acted(now: number) {
    this.lastAction = now;
  }

  /** Called about once a second while the editor is in front. */
  tick(now: number) {
    const last = this.lastTick;
    this.lastTick = now;
    if (!last) return;
    const typing = this.lastKey && now - this.lastKey <= TYPING_GAP_MS;
    if (!typing && now - this.lastAction <= READING_WINDOW_MS) this.current(now).reading_secs += Math.min(2, Math.round((now - last) / 1000));
  }

  /** Everything gathered so far, ready to send; empty batches are dropped. */
  drain(): Batch[] {
    const all = [...this.finished, ...(this.batch ? [this.batch] : [])];
    this.finished = [];
    this.batch = null;
    return all.filter((b) => b.typing_secs || b.reading_secs || b.added || b.edited || b.deleted);
  }
}

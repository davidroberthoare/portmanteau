/** `@` mentions (as in the egui editor): type `@`, keep typing a name, pick what it refers to. */

export interface Target {
  /** The link the mention becomes: `item:<id>` (database) or `note:<id>` (research note, manuscript document). */
  link: string;
  title: string;
  /** Shown beside the title: "Character", "Research", "Chapter". */
  group: string;
  tags: string[];
}

export const MAX_QUERY = 32;
export const MAX_SHOWN = 8;

/**
 * The `@word` being completed: `before` is the text of the paragraph up to the caret. Null when the
 * caret is not right after an `@` that starts a word (so an e-mail address does not open it).
 * `start` counts characters back from the caret to the `@`.
 */
export function currentMention(before: string): { back: number; query: string } | null {
  const chars = [...before];
  for (let at = chars.length; at > 0; at--) {
    const c = chars[at - 1];
    if (c === "@") {
      const starts = at === 1 || /\s/.test(chars[at - 2]) || "([{\"'“‘—-".includes(chars[at - 2]);
      const query = chars.slice(at).join("");
      if (!starts || [...query].length > MAX_QUERY) return null;
      return { back: chars.length - (at - 1), query };
    }
    if (/\s/.test(c)) return null;
  }
  return null;
}

/** Titles that start with what was typed first, then titles that contain it, then matching tags. */
export function matches(targets: Target[], query: string, limit = MAX_SHOWN): Target[] {
  const needle = query.trim().toLowerCase();
  const starts: Target[] = [];
  const contains: Target[] = [];
  const tagged: Target[] = [];
  for (const t of targets) {
    const title = t.title.toLowerCase();
    if (!needle || title.startsWith(needle)) starts.push(t);
    else if (title.includes(needle)) contains.push(t);
    else if (t.tags.some((tag) => tag.toLowerCase().includes(needle))) tagged.push(t);
  }
  return [...starts, ...contains, ...tagged].slice(0, limit);
}

// Screenplay behaviour that does not need the editor: which style Tab moves to and
// which names a character cue offers (ported from src/ui/editor/script.rs).
import type { StyleSheet } from "../api";

export const DUAL_CHARACTER = "dual-character";
export const NEW_CHARACTER = "\u0001new-character";

export interface Line {
  styleId: string;
  text: string;
}

export interface Suggestion {
  label: string;
  insert: string;
}

/** The style Tab (`1`) or Shift+Tab (`-1`) moves to: the sheet's list, round and round. */
export function cycleStyle(sheet: StyleSheet, current: string, direction: 1 | -1): string {
  const n = sheet.styles.length;
  const at = sheet.styles.findIndex((s) => s.id === current);
  if (n === 0 || at < 0) return current;
  return sheet.styles[(at + direction + n) % n].id;
}

/** Ctrl+1 … Ctrl+8 pick the first eight styles of a script's sheet. */
export function styleByNumber(sheet: StyleSheet, number: number): string | undefined {
  return sheet.styles[number - 1]?.id;
}

export const isCue = (styleId: string) => styleId === "character" || styleId === DUAL_CHARACTER;

/** In a back-and-forth the next speaker is the other half of the last two distinct cues. */
export function nextSpeaker(lines: Line[], index: number): string | undefined {
  const recent: string[] = [];
  for (const line of lines.slice(0, index).reverse()) {
    const name = line.text.trim();
    if (!isCue(line.styleId) || !name || recent.some((r) => r.toLowerCase() === name.toLowerCase())) continue;
    recent.push(name);
    if (recent.length === 2) break;
  }
  return recent.length < 2 ? undefined : recent[1];
}

/**
 * Names to offer for the cue at `index`. An empty cue lists the other half of the exchange,
 * then recent speakers, then the cast; a partly typed one filters the cast; an unknown one
 * offers to add a character. A complete, known name offers nothing, so Enter moves on.
 */
export function cueSuggestions(lines: Line[], index: number, word: string, cast: string[]): Suggestion[] {
  // "MARA" for "Mara Venn": show one entry per person when exactly one character fits.
  const canonical = (name: string) => {
    const same = cast.find((k) => k.toLowerCase() === name.toLowerCase());
    if (same) return same;
    const needle = name.trim().toLowerCase();
    const fits = cast.filter((k) => k.toLowerCase().split(/\s+/).includes(needle));
    return fits.length === 1 ? fits[0] : name;
  };
  if (!word) {
    const names: string[] = [];
    const push = (name: string) => {
      if (name.trim() && !names.some((n) => n.toLowerCase() === name.toLowerCase())) names.push(name);
    };
    const speaker = nextSpeaker(lines, index);
    if (speaker) push(canonical(speaker));
    for (const line of lines.slice(0, index).reverse()) if (isCue(line.styleId)) push(canonical(line.text.trim()));
    cast.forEach(push);
    return names.slice(0, 8).map((name, i) => ({ label: i === 0 ? `↺ ${name}` : name, insert: name }));
  }
  const needle = word.toLowerCase();
  if (cast.some((n) => n.toLowerCase() === needle)) return [];
  const matches = cast.filter((n) => n.toLowerCase().includes(needle)).map((n) => ({ label: n, insert: n }));
  return matches.length ? matches : [{ label: "+ New character", insert: NEW_CHARACTER }];
}

import builtin from "./builtin-themes.json";
import type { ThemeColors, UserTheme } from "../api";

export interface Theme { id: string; name: string; colors: ThemeColors; builtin: boolean }

/** Built-in themes in the order the Settings page lists them (generated from the egui palette). */
const ORDER = ["light", "dark", "colourful", "monochrome", "cobalt", "solarized-light", "solarized-dark", "nord", "dracula", "one-dark", "monokai"];

export const BUILTIN_THEMES: Theme[] = ORDER.filter((id) => id in builtin).map((id) => {
  const t = (builtin as Record<string, { name: string; colors: ThemeColors }>)[id];
  return { id, name: t.name, colors: t.colors, builtin: true };
});

/** The built-ins, then the writer's own files; a file that is not a theme is left out. */
export function allThemes(user: UserTheme[]): Theme[] {
  const own = user
    .filter((u) => u.json && typeof u.json.name === "string" && u.json.colors && !BUILTIN_THEMES.some((b) => b.id === u.id))
    .map((u) => ({ id: u.id, name: u.json.name as string, colors: { ...BUILTIN_THEMES[0].colors, ...u.json.colors }, builtin: false }));
  return [...BUILTIN_THEMES, ...own];
}

const isDark = (colors: ThemeColors) => {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})/i.exec(colors.bg ?? "");
  return m ? 0.299 * parseInt(m[1], 16) + 0.587 * parseInt(m[2], 16) + 0.114 * parseInt(m[3], 16) < 128 : false;
};

/** Paints the page with a theme: every colour becomes a CSS variable (`paper_text` → `--paper-text`). */
export function applyTheme(theme: Theme, root: HTMLElement = document.documentElement) {
  for (const [key, value] of Object.entries(theme.colors)) root.style.setProperty(`--${key.replace(/_/g, "-")}`, value);
  root.style.colorScheme = isDark(theme.colors) ? "dark" : "light";
}

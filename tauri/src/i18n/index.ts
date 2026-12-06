// Every visible text goes through tr() (tauri-migration.md §5.7). Loading the
// language files comes with the language step; until then the English text is shown.
export function tr(english: string): string {
  return english;
}

/** Fills `{name}` places: trf("{n} words", { n: 5 }). */
export function trf(english: string, values: Record<string, string | number>): string {
  return tr(english).replace(/\{(\w+)\}/g, (whole, key: string) => (key in values ? String(values[key]) : whole));
}

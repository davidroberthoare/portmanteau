// Every visible text goes through tr() (tauri-migration.md §5.7). The built-in
// languages are the same files the egui app uses (`assets/languages/*.json`);
// the writer's own files live in the `languages` folder beside the settings.
import fr from "../../../assets/languages/fr.json";
import es from "../../../assets/languages/es.json";

export interface Language { code: string; name: string; strings: Record<string, string>; builtin: boolean }

export const BUILTIN_LANGUAGES: Language[] = [
  { code: "en", name: "English", strings: {}, builtin: true },
  { ...(fr as Omit<Language, "builtin">), builtin: true },
  { ...(es as Omit<Language, "builtin">), builtin: true },
];

/** A language file from the writer's `languages` folder (`{id, json}`), ignoring anything malformed. */
export function userLanguages(files: { id: string; json: unknown }[]): Language[] {
  const out: Language[] = [];
  for (const f of files) {
    const j = f.json as { code?: unknown; name?: unknown; strings?: unknown };
    if (typeof j?.code !== "string" || !j.code || typeof j.name !== "string" || typeof j.strings !== "object" || j.strings === null) continue;
    const strings = Object.fromEntries(Object.entries(j.strings as Record<string, unknown>).filter(([, v]) => typeof v === "string" && v !== "")) as Record<string, string>;
    out.push({ code: j.code, name: j.name, strings, builtin: false });
  }
  return out;
}

/** Built-in languages, then the writer's (a user file with a built-in's code replaces it). */
export function allLanguages(user: Language[]): Language[] {
  return [...BUILTIN_LANGUAGES.filter((b) => !user.some((u) => u.code === b.code)), ...user];
}

/** Which language best fits a locale tag such as `fr-CA` or `en_US`; `undefined` when none does. */
export function matchLocale(languages: Language[], locale: string): Language | undefined {
  const norm = (s: string) => s.replace("_", "-").split(".")[0].toLowerCase();
  const wanted = norm(locale);
  if (!wanted) return undefined;
  const base = (s: string) => s.split("-")[0];
  return languages.find((l) => norm(l.code) === wanted) ?? languages.find((l) => norm(l.code) === base(wanted)) ?? languages.find((l) => base(norm(l.code)) === base(wanted));
}

let table: Record<string, string> = {};
export function setLanguage(language: Language | undefined) {
  table = language?.strings ?? {};
}

export function tr(english: string): string {
  return table[english] ?? english;
}

/** Fills `{name}` places: trf("{n} words", { n: 5 }). */
export function trf(english: string, values: Record<string, string | number>): string {
  return tr(english).replace(/\{(\w+)\}/g, (whole, key: string) => (key in values ? String(values[key]) : whole));
}

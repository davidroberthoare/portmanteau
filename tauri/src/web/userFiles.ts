// The writer's own theme and language files. On the desktop they are files in the settings folder;
// in the browser they live in local storage under the same names (`{id, json}`), kept small.
const read = (kind: string): Record<string, unknown> => {
  try {
    return JSON.parse(localStorage.getItem(`pm.${kind}`) ?? "{}") as Record<string, unknown>;
  } catch {
    return {};
  }
};
const write = (kind: string, value: Record<string, unknown>) => localStorage.setItem(`pm.${kind}`, JSON.stringify(value));

const slug = (text: string) => text.toLowerCase().normalize("NFKD").replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "");

export const userFiles = (kind: "themes" | "languages") => ({
  list: () => Object.entries(read(kind)).sort(([a], [b]) => a.localeCompare(b)).map(([id, json]) => ({ id, json })),
  put: (id: string, json: unknown) => write(kind, { ...read(kind), [id]: json }),
  remove: (id: string) => { const all = read(kind); delete all[id]; write(kind, all); },
  has: (id: string) => id in read(kind),
});

/** Saves a theme (a new one gets an unused id from its name). Returns the id. */
export function themeSave(id: string | null, name: string, colors: Record<string, string>): string {
  if (Object.values(colors).some((c) => typeof c !== "string" || !c.startsWith("#"))) throw new Error("every colour must be a #hex text");
  const files = userFiles("themes");
  let chosen = id ? slug(id) : "";
  if (!chosen) {
    const base = slug(name) || "theme";
    chosen = base;
    for (let n = 2; files.has(chosen) || chosen === "light" || chosen === "dark"; n++) chosen = `${base}-${n}`;
  }
  files.put(chosen, { name, colors });
  return chosen;
}

export function themeImport(text: string): string {
  let value: { name?: unknown; colors?: unknown };
  try { value = JSON.parse(text); } catch (e) { throw new Error(`not a theme file: ${(e as Error).message}`); }
  if (typeof value.name !== "string") throw new Error("not a theme file: no name");
  if (!value.colors || typeof value.colors !== "object") throw new Error("not a theme file: no colours");
  return themeSave(null, value.name, value.colors as Record<string, string>);
}

export function languageImport(text: string): string {
  let value: { code?: unknown; name?: unknown; strings?: unknown };
  try { value = JSON.parse(text); } catch (e) { throw new Error(`not a language file: ${(e as Error).message}`); }
  if (typeof value.code !== "string" || !value.code.trim()) throw new Error("not a language file: no code");
  if (typeof value.name !== "string") throw new Error("not a language file: no name");
  if (!value.strings || typeof value.strings !== "object") throw new Error("not a language file: no strings");
  const id = slug(value.code);
  if (!id) throw new Error("not a language file: the code has no letters");
  userFiles("languages").put(id, value);
  return value.code;
}

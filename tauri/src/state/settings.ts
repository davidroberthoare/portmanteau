import { create } from "zustand";
import { api, type AppSettings, type UserTheme } from "../api";
import { allLanguages, matchLocale, setLanguage, userLanguages, type Language } from "../i18n";
import { allThemes, applyTheme, BUILTIN_THEMES, type Theme } from "../theme/themes";

interface SettingsState {
  settings: AppSettings | null;
  themes: Theme[];
  /** Built-in and the writer's own interface languages. */
  languages: Language[];
  /** Reads the preferences and the writer's theme files, and paints the window with them. */
  load: (themeOverride?: string | null, langOverride?: string | null) => Promise<void>;
  /** Saves a change and applies it at once. */
  update: (patch: Partial<AppSettings>) => Promise<void>;
}

/** The spelling dictionary that goes with an interface language; English keeps an English one the writer chose. */
function followWithSpelling(code: string) {
  void api.welcomeLocalize(code).catch(() => {});
  const wanted = ({ fr: "fr_FR", es: "es_ES" } as Record<string, string>)[code];
  void api.spellLanguage().then((now) => {
    if (wanted && now.language !== wanted) return api.spellLanguage({ language: wanted });
    if (!wanted && code === "en" && !now.language.startsWith("en")) return api.spellLanguage({ language: "en_CA" });
  }).catch(() => {});
}

function paint(settings: AppSettings, themes: Theme[]) {
  const theme = themes.find((t) => t.id === settings.theme) ?? BUILTIN_THEMES[0];
  applyTheme(theme);
  document.body.style.zoom = String(settings.ui_scale || 1);
  document.documentElement.style.setProperty("--font-ui", `"${settings.ui_font || "Liberation Sans"}", "DejaVu Sans", sans-serif`);
}

export const useSettings = create<SettingsState>((set, get) => ({
  settings: null,
  themes: BUILTIN_THEMES,
  languages: allLanguages([]),
  load: async (themeOverride, langOverride) => {
    const [loaded, user, files] = await Promise.all([api.settingsGet(), api.themesUser().catch((): UserTheme[] => []), api.languagesUser().catch(() => [])]);
    let settings = themeOverride ? { ...loaded, theme: themeOverride } : loaded;
    const languages = allLanguages(userLanguages(files));
    // First launch: follow the system language when we have it (the writer can change it in Settings).
    if (!settings.language_chosen && !themeOverride) {
      const found = matchLocale(languages, navigator.language);
      settings = await api.settingsUpdate({ language_chosen: true, ...(found ? { interface_language: found.code } : {}) }).catch(() => settings);
      if (found) followWithSpelling(found.code);
    }
    if (langOverride) settings = { ...settings, interface_language: langOverride };
    setLanguage(languages.find((l) => l.code === settings.interface_language));
    const themes = allThemes(user);
    set({ settings, themes, languages });
    paint(settings, themes);
  },
  update: async (patch) => {
    const settings = await api.settingsUpdate(patch);
    if (patch.interface_language !== undefined) {
      setLanguage(get().languages.find((l) => l.code === settings.interface_language));
      followWithSpelling(settings.interface_language);
    }
    set({ settings });
    paint(settings, get().themes);
  },
}));

import { create } from "zustand";
import { api, type AppSettings, type UserTheme } from "../api";
import { allThemes, applyTheme, BUILTIN_THEMES, type Theme } from "../theme/themes";

interface SettingsState {
  settings: AppSettings | null;
  themes: Theme[];
  /** Reads the preferences and the writer's theme files, and paints the window with them. */
  load: (themeOverride?: string | null) => Promise<void>;
  /** Saves a change and applies it at once. */
  update: (patch: Partial<AppSettings>) => Promise<void>;
}

function paint(settings: AppSettings, themes: Theme[]) {
  const theme = themes.find((t) => t.id === settings.theme) ?? BUILTIN_THEMES[0];
  applyTheme(theme);
  document.body.style.zoom = String(settings.ui_scale || 1);
}

export const useSettings = create<SettingsState>((set, get) => ({
  settings: null,
  themes: BUILTIN_THEMES,
  load: async (themeOverride) => {
    const [loaded, user] = await Promise.all([api.settingsGet(), api.themesUser().catch((): UserTheme[] => [])]);
    const settings = themeOverride ? { ...loaded, theme: themeOverride } : loaded;
    const themes = allThemes(user);
    set({ settings, themes });
    paint(settings, themes);
  },
  update: async (patch) => {
    const settings = await api.settingsUpdate(patch);
    set({ settings });
    paint(settings, get().themes);
  },
}));

import { LazyStore } from "@tauri-apps/plugin-store";

export type SortMode = "modified" | "name";
export type ViewMode = "edit" | "split" | "preview";
export type ThemePreference = "system" | "light" | "dark";
export type EditorFont = "mono" | "sans";
export type Language = "id" | "en";

export interface SettingsData {
  storageDir: string | null;
  lastOpenedFile: string | null;
  sortMode: SortMode;
  viewMode: ViewMode;
  theme: ThemePreference;
  fontSize: number;
  editorFont: EditorFont;
  lineNumbers: boolean;
  expandedFolders: string[];
  autoImportDownloads: boolean;
  language: Language;
  animations: boolean;
  rootNotesCollapsed: boolean;
  searchCaseSensitive: boolean;
  searchWholeWord: boolean;
  searchRegexp: boolean;
  receiveKeepFolders: boolean;
  favorites: string[];
}

export const FONT_SIZE_MIN = 12;
export const FONT_SIZE_MAX = 24;

function prefersReducedMotion(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

const DEFAULTS: SettingsData = {
  storageDir: null,
  lastOpenedFile: null,
  sortMode: "modified",
  viewMode: "edit",
  theme: "system",
  fontSize: 16,
  editorFont: "mono",
  lineNumbers: false,
  expandedFolders: [],
  autoImportDownloads: true,
  language: "id",
  animations: !prefersReducedMotion(),
  rootNotesCollapsed: false,
  searchCaseSensitive: false,
  searchWholeWord: false,
  searchRegexp: false,
  receiveKeepFolders: false,
  favorites: [],
};

function oneOf<T extends string>(value: unknown, options: readonly T[], fallback: T): T {
  return options.includes(value as T) ? (value as T) : fallback;
}

class Settings {
  #store = new LazyStore("settings.json", { defaults: { ...DEFAULTS }, autoSave: 300 });

  loaded = $state(false);
  storageDir = $state<string | null>(DEFAULTS.storageDir);
  lastOpenedFile = $state<string | null>(DEFAULTS.lastOpenedFile);
  sortMode = $state<SortMode>(DEFAULTS.sortMode);
  viewMode = $state<ViewMode>(DEFAULTS.viewMode);
  theme = $state<ThemePreference>(DEFAULTS.theme);
  fontSize = $state(DEFAULTS.fontSize);
  editorFont = $state<EditorFont>(DEFAULTS.editorFont);
  lineNumbers = $state(DEFAULTS.lineNumbers);
  expandedFolders = $state<string[]>([]);
  autoImportDownloads = $state(DEFAULTS.autoImportDownloads);
  language = $state<Language>(DEFAULTS.language);
  animations = $state(DEFAULTS.animations);
  rootNotesCollapsed = $state(DEFAULTS.rootNotesCollapsed);
  searchCaseSensitive = $state(DEFAULTS.searchCaseSensitive);
  searchWholeWord = $state(DEFAULTS.searchWholeWord);
  searchRegexp = $state(DEFAULTS.searchRegexp);
  receiveKeepFolders = $state(DEFAULTS.receiveKeepFolders);
  favorites = $state<string[]>([]);

  async load(): Promise<void> {
    const entries = await Promise.all(
      (Object.keys(DEFAULTS) as (keyof SettingsData)[]).map(
        async (key) => [key, await this.#store.get(key)] as const,
      ),
    );
    const raw = Object.fromEntries(entries) as Partial<Record<keyof SettingsData, unknown>>;
    this.storageDir = typeof raw.storageDir === "string" ? raw.storageDir : null;
    this.lastOpenedFile = typeof raw.lastOpenedFile === "string" ? raw.lastOpenedFile : null;
    this.sortMode = oneOf(raw.sortMode, ["modified", "name"], DEFAULTS.sortMode);
    this.viewMode = oneOf(raw.viewMode, ["edit", "split", "preview"], DEFAULTS.viewMode);
    this.theme = oneOf(raw.theme, ["system", "light", "dark"], DEFAULTS.theme);
    this.editorFont = oneOf(raw.editorFont, ["mono", "sans"], DEFAULTS.editorFont);
    this.lineNumbers = raw.lineNumbers === true;
    this.expandedFolders = Array.isArray(raw.expandedFolders)
      ? raw.expandedFolders.filter((item): item is string => typeof item === "string")
      : [];
    this.autoImportDownloads = raw.autoImportDownloads !== false;
    this.language = oneOf(raw.language, ["id", "en"], DEFAULTS.language);
    this.animations = typeof raw.animations === "boolean" ? raw.animations : DEFAULTS.animations;
    this.rootNotesCollapsed = raw.rootNotesCollapsed === true;
    this.searchCaseSensitive = raw.searchCaseSensitive === true;
    this.searchWholeWord = raw.searchWholeWord === true;
    this.searchRegexp = raw.searchRegexp === true;
    this.receiveKeepFolders = raw.receiveKeepFolders === true;
    this.favorites = Array.isArray(raw.favorites)
      ? raw.favorites.filter((item): item is string => typeof item === "string")
      : [];
    const size = Number(raw.fontSize);
    this.fontSize = Number.isFinite(size)
      ? Math.min(FONT_SIZE_MAX, Math.max(FONT_SIZE_MIN, Math.round(size)))
      : DEFAULTS.fontSize;
    this.loaded = true;
  }

  async update<K extends keyof SettingsData>(key: K, value: SettingsData[K], persistNow = false): Promise<void> {
    (this as unknown as SettingsData)[key] = value;
    await this.#store.set(key, value);
    if (persistNow) await this.#store.save();
  }
}

export const settings = new Settings();

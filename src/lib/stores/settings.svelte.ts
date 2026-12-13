import { LazyStore } from "@tauri-apps/plugin-store";

export type SortMode = "modified" | "name";

export interface SettingsData {
  storageDir: string | null;
  lastOpenedFile: string | null;
  sortMode: SortMode;
}

const DEFAULTS: SettingsData = {
  storageDir: null,
  lastOpenedFile: null,
  sortMode: "modified",
};

class Settings {
  #store = new LazyStore("settings.json", { defaults: { ...DEFAULTS }, autoSave: 300 });

  loaded = $state(false);
  storageDir = $state<string | null>(DEFAULTS.storageDir);
  lastOpenedFile = $state<string | null>(DEFAULTS.lastOpenedFile);
  sortMode = $state<SortMode>(DEFAULTS.sortMode);

  async load(): Promise<void> {
    const [storageDir, lastOpenedFile, sortMode] = await Promise.all([
      this.#store.get<string | null>("storageDir"),
      this.#store.get<string | null>("lastOpenedFile"),
      this.#store.get<SortMode>("sortMode"),
    ]);
    this.storageDir = storageDir ?? DEFAULTS.storageDir;
    this.lastOpenedFile = lastOpenedFile ?? DEFAULTS.lastOpenedFile;
    this.sortMode = sortMode === "name" ? "name" : "modified";
    this.loaded = true;
  }

  async update<K extends keyof SettingsData>(key: K, value: SettingsData[K], persistNow = false): Promise<void> {
    (this as unknown as SettingsData)[key] = value;
    await this.#store.set(key, value);
    if (persistNow) await this.#store.save();
  }
}

export const settings = new Settings();

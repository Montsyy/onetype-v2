import { invoke } from "@tauri-apps/api/core";
import { settings, type Language } from "../stores/settings.svelte";
import { en } from "./en";
import { id, type Messages } from "./id";

export type MessageKey = keyof Messages;
export type MessageParams = Record<string, string | number>;

export const LANGUAGES: { value: Language; label: string }[] = [
  { value: "id", label: "Indonesia" },
  { value: "en", label: "English" },
];

const dictionaries: Record<Language, Messages> = { id, en };
const TOKEN = /\{(\w+)(?::([^{}|]*)\|([^{}]*))?\}/g;

export function interpolate(template: string, params?: MessageParams): string {
  if (!params) return template;
  return template.replace(TOKEN, (match, name: string, one?: string, other?: string) => {
    const value = params[name];
    if (value === undefined) return match;
    if (one !== undefined) return Number(value) === 1 ? one : (other ?? "");
    return String(value);
  });
}

export function t(key: MessageKey, params?: MessageParams): string {
  return interpolate(dictionaries[settings.language][key] ?? id[key], params);
}

export function intlLocale(): string {
  return settings.language === "en" ? "en-US" : "id-ID";
}

export async function syncBackendLocale(): Promise<void> {
  try {
    await invoke("app_set_locale", { locale: settings.language });
  } catch {
    return;
  }
}

export function initLanguage(): () => void {
  return $effect.root(() => {
    $effect(() => {
      document.documentElement.lang = settings.language;
      void syncBackendLocale();
    });
  });
}

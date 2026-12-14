import { invoke } from "@tauri-apps/api/core";

export function checkSpelling(words: string[], langs: string[]): Promise<string[]> {
  return invoke<string[]>("spell_check", { words, langs });
}

export function suggestSpelling(word: string, langs: string[]): Promise<string[]> {
  return invoke<string[]>("spell_suggest", { word, langs });
}

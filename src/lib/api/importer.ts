import { invoke } from "@tauri-apps/api/core";
import { isAndroid } from "../platform";

export const canImportDownloads = isAndroid;

export function importFromDownloads(): Promise<string[]> {
  return invoke<string[]>("import_md_from_downloads");
}

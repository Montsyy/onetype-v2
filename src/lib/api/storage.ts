import { invoke } from "@tauri-apps/api/core";
import { appDataDir, documentDir, homeDir, join } from "@tauri-apps/api/path";
import { open } from "@tauri-apps/plugin-dialog";
import { t } from "../i18n/i18n.svelte";
import { androidBridge, isAndroid, pickAndroidFolder } from "../platform";

export interface StorageDir {
  path: string;
  name: string;
}

export const DEFAULT_FOLDER_NAME = "OneType";

export function activateStorage(path: string): Promise<StorageDir> {
  return invoke<StorageDir>("storage_activate", { path });
}

export async function pickStorageFolder(current?: string | null): Promise<string | null> {
  if (isAndroid) return pickAndroidFolder();
  const selected = await open({
    directory: true,
    multiple: false,
    recursive: true,
    canCreateDirectories: true,
    defaultPath: current ?? undefined,
    title: t("setup.pickTitle"),
  });
  return typeof selected === "string" ? selected : null;
}

export async function defaultStoragePath(): Promise<string> {
  const bridge = androidBridge();
  if (bridge) return `${bridge.documentsDir().replace(/\/$/, "")}/${DEFAULT_FOLDER_NAME}`;
  const documents = await documentDir().catch(async () => join(await homeDir(), "Documents"));
  return join(documents, DEFAULT_FOLDER_NAME);
}

export async function internalStoragePath(): Promise<string> {
  return join(await appDataDir(), "notes");
}

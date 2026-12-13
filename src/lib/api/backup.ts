import { invoke } from "@tauri-apps/api/core";

export interface ImportSummary {
  added: number;
  identical: number;
  renamed: string[];
  skipped: number;
}

export async function exportBackup(): Promise<Uint8Array> {
  const data = await invoke<ArrayBuffer | number[]>("backup_export");
  return data instanceof ArrayBuffer ? new Uint8Array(data) : Uint8Array.from(data);
}

export function importBackup(data: Uint8Array): Promise<ImportSummary> {
  return invoke<ImportSummary>("backup_import", data);
}

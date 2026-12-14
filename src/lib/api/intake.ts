import { invoke } from "@tauri-apps/api/core";

export interface IntakeSummary {
  added: string[];
  renamed: number;
  identical: number;
  unsupported: string[];
  failed: string[];
}

export function intakePaths(folder: string, paths: string[]): Promise<IntakeSummary> {
  return invoke<IntakeSummary>("intake_paths", { folder, paths });
}

export function intakeFile(folder: string, name: string, data: Uint8Array): Promise<IntakeSummary> {
  return invoke<IntakeSummary>("intake_file", data, {
    headers: { "x-folder": encodeURIComponent(folder), "x-name": encodeURIComponent(name) },
  });
}

export function startDragOut(path: string): Promise<void> {
  return invoke("drag_start", { path });
}

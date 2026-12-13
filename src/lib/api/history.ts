import { invoke } from "@tauri-apps/api/core";
import type { DiffChanges } from "./transfer";

export interface HistoryVersion {
  id: number;
  size: number;
}

export function captureHistory(path: string, force = false): Promise<boolean> {
  return invoke<boolean>("history_capture", { path, force });
}

export function listHistory(path: string): Promise<HistoryVersion[]> {
  return invoke<HistoryVersion[]>("history_list", { path });
}

export function readHistory(path: string, id: number): Promise<string> {
  return invoke<string>("history_read", { path, id });
}

export function compareHistory(path: string, id: number, current: string): Promise<DiffChanges> {
  return invoke<DiffChanges>("history_compare", { path, id, current });
}

export function renameHistory(changes: { from: string; to: string }[]): Promise<void> {
  return invoke("history_rename", { changes });
}

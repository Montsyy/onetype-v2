import { invoke } from "@tauri-apps/api/core";

export interface TrashItem {
  id: string;
  name: string;
  location: string;
  folder: boolean;
  deleted: number;
  notes: number;
  size: number;
}

export interface RestoredItem {
  path: string;
  rel: string;
  folder: boolean;
  renamed: boolean;
}

export function moveToTrash(path: string): Promise<TrashItem> {
  return invoke<TrashItem>("trash_move", { path });
}

export function listTrash(): Promise<TrashItem[]> {
  return invoke<TrashItem[]>("trash_list");
}

export function restoreTrash(id: string): Promise<RestoredItem> {
  return invoke<RestoredItem>("trash_restore", { id });
}

export function deleteTrash(id: string): Promise<void> {
  return invoke("trash_delete", { id });
}

export function emptyTrash(): Promise<void> {
  return invoke("trash_empty");
}

import { invoke } from "@tauri-apps/api/core";

export interface LinkUpdate {
  links: number;
  files: string[];
}

export function updateLinks(changes: { from: string; to: string }[], skip: string | null): Promise<LinkUpdate> {
  return invoke<LinkUpdate>("links_update", { changes, skip });
}

import { invoke } from "@tauri-apps/api/core";

export interface NoteTags {
  path: string;
  tags: string[];
}

export function scanTags(): Promise<NoteTags[]> {
  return invoke<NoteTags[]>("tags_scan");
}

import { invoke } from "@tauri-apps/api/core";

export interface SavedImage {
  path: string;
  link: string;
  name: string;
}

export interface ImportResult {
  saved: SavedImage[];
  skipped: string[];
}

export const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif"];

export function isImagePath(path: string): boolean {
  const ext = path.split(/[\\/]/).pop()?.split(".").pop()?.toLowerCase() ?? "";
  return IMAGE_EXTENSIONS.includes(ext);
}

export function saveImage(note: string, name: string, data: Uint8Array): Promise<SavedImage> {
  return invoke<SavedImage>("image_save", data, {
    headers: { "x-note": encodeURIComponent(note), "x-name": encodeURIComponent(name) },
  });
}

export function importImages(note: string, sources: string[]): Promise<ImportResult> {
  return invoke<ImportResult>("image_import", { note, sources });
}

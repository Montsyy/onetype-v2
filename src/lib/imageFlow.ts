import { open } from "@tauri-apps/plugin-dialog";
import { readFile } from "@tauri-apps/plugin-fs";
import { IMAGE_EXTENSIONS, importImages, isImagePath, saveImage, type SavedImage } from "./api/images";
import { errorMessage } from "./errors";
import { t } from "./i18n/i18n.svelte";
import { toasts } from "./stores/toast.svelte";
import { workspace } from "./stores/workspace.svelte";

function snippet(image: SavedImage): string {
  return `![${image.name}](${image.link})`;
}

function targetNote(): string | null {
  const note = workspace.active;
  if (!note || note.external || note.kind !== "md") {
    toasts.show(t("images.needNote"), "error");
    return null;
  }
  return note.path;
}

function pastedName(file: File, index: number): string {
  if (file.name && !/^image\.\w+$/i.test(file.name)) return file.name;
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, "0");
  const stamp = `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
  const ext = file.type.split("/")[1]?.replace("jpeg", "jpg").replace("svg+xml", "svg") ?? "png";
  return `gambar-${stamp}${index ? `-${index + 1}` : ""}.${ext}`;
}

function report(saved: number, failed: string[]): void {
  if (failed.length) toasts.show(t("images.failed", { names: failed.join(", ") }), "error", 6000);
  else if (saved > 1) toasts.show(t("images.saved", { count: saved }), "success");
}

export async function saveImageFiles(files: File[]): Promise<string[]> {
  const note = targetNote();
  if (!note) return [];
  const snippets: string[] = [];
  const failed: string[] = [];
  for (const [index, file] of files.entries()) {
    try {
      const saved = await saveImage(note, pastedName(file, index), new Uint8Array(await file.arrayBuffer()));
      snippets.push(snippet(saved));
    } catch (error) {
      failed.push(`${file.name || pastedName(file, index)} (${errorMessage(error)})`);
    }
  }
  if (snippets.length) await workspace.refresh();
  report(snippets.length, failed);
  return snippets;
}

export async function importImagePaths(paths: string[]): Promise<string[]> {
  const images = paths.filter(isImagePath);
  if (images.length === 0) return [];
  const note = targetNote();
  if (!note) return [];
  try {
    const result = await importImages(note, images);
    if (result.saved.length) await workspace.refresh();
    report(result.saved.length, result.skipped);
    return result.saved.map(snippet);
  } catch (error) {
    toasts.show(errorMessage(error), "error");
    return [];
  }
}

export async function pickImages(): Promise<string[]> {
  const note = targetNote();
  if (!note) return [];
  const picked = await open({
    multiple: true,
    filters: [{ name: t("images.filter"), extensions: IMAGE_EXTENSIONS }],
  });
  const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
  const snippets: string[] = [];
  const failed: string[] = [];
  for (const path of paths) {
    const name = decodeURIComponent(path.split(/[\\/]/).pop() ?? "gambar");
    try {
      snippets.push(snippet(await saveImage(note, name, await readFile(path))));
    } catch (error) {
      failed.push(`${name} (${errorMessage(error)})`);
    }
  }
  if (snippets.length) await workspace.refresh();
  report(snippets.length, failed);
  return snippets;
}

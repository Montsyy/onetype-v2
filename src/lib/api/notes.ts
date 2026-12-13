import { invoke } from "@tauri-apps/api/core";
import { exists, mkdir, readTextFile, remove, rename, stat, writeTextFile } from "@tauri-apps/plugin-fs";
import { UserError } from "../errors";
import { t } from "../i18n/i18n.svelte";

export type NoteKind = "md" | "txt";

export interface NoteEntry {
  name: string;
  path: string;
  kind: NoteKind;
  size: number;
  modified: number;
  folder: string;
  external?: boolean;
}

export interface FolderEntry {
  name: string;
  path: string;
  rel: string;
  parent: string;
}

export interface ScanResult {
  folders: FolderEntry[];
  notes: NoteEntry[];
  truncated: boolean;
}

export const NOTE_KINDS: NoteKind[] = ["md", "txt"];
const TEMP_SUFFIX = ".onetype-tmp";
const MAX_NAME_LENGTH = 120;
const INVALID_CHARS = /[<>:"/\\|?*\u0000-\u001f]/;
const RESERVED_NAMES = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i;

export function noteKind(name: string): NoteKind | null {
  const match = /\.([^.]+)$/.exec(name);
  const ext = match?.[1].toLowerCase();
  return ext === "md" || ext === "txt" ? ext : null;
}

export function splitName(name: string): { base: string; kind: NoteKind | null } {
  const kind = noteKind(name);
  return { base: kind ? name.slice(0, -(kind.length + 1)) : name, kind };
}

export function joinPath(dir: string, name: string): string {
  const separator = dir.includes("\\") && !dir.includes("/") ? "\\" : "/";
  return dir.endsWith(separator) ? `${dir}${name}` : `${dir}${separator}${name}`;
}

export function parentPath(path: string): string {
  const index = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return index > 0 ? path.slice(0, index) : path;
}

export function joinRel(parent: string, name: string): string {
  return parent ? `${parent}/${name}` : name;
}

export function isInside(path: string, dir: string): boolean {
  return path.startsWith(`${dir}/`) || path.startsWith(`${dir}\\`);
}

export function isRelInside(rel: string, ancestor: string): boolean {
  return ancestor === "" || rel === ancestor || rel.startsWith(`${ancestor}/`);
}

export function validateName(raw: string, label: "file" | "folder"): string | null {
  const base = raw.trim();
  const thing = t(label === "file" ? "validation.file" : "validation.folder");
  if (!base) return t("validation.empty", { thing });
  if (base.length > MAX_NAME_LENGTH) return t("validation.tooLong", { thing, max: MAX_NAME_LENGTH });
  if (INVALID_CHARS.test(base)) return t("validation.invalidChars", { thing });
  if (base.startsWith(".")) return t("validation.leadingDot", { thing });
  if (/[. ]$/.test(base)) return t("validation.trailing", { thing });
  if (RESERVED_NAMES.test(base)) return t("validation.reserved");
  return null;
}

export function validateBaseName(raw: string): string | null {
  return validateName(raw, "file");
}

export function fileName(base: string, kind: NoteKind): string {
  return `${base.trim()}.${kind}`;
}

export function uniqueBaseName(base: string, kind: NoteKind, taken: Iterable<string>): string {
  const names = new Set(Array.from(taken, (name) => name.toLowerCase()));
  let candidate = base;
  let counter = 2;
  while (names.has(fileName(candidate, kind).toLowerCase())) {
    candidate = `${base} ${counter++}`;
  }
  return candidate;
}

export async function scanStorage(): Promise<ScanResult> {
  const result = await invoke<ScanResult>("storage_scan");
  return {
    folders: result.folders,
    notes: result.notes.map((note) => ({ ...note, kind: noteKind(note.name) ?? note.kind })),
    truncated: result.truncated,
  };
}

export async function noteInfo(path: string): Promise<{ size: number; modified: number }> {
  const info = await stat(path);
  return { size: info.size, modified: info.mtime ? new Date(info.mtime).getTime() : Date.now() };
}

export function readNote(path: string): Promise<string> {
  return readTextFile(path);
}

export async function writeNote(path: string, content: string): Promise<{ size: number; modified: number }> {
  const temp = `${path}${TEMP_SUFFIX}`;
  await writeTextFile(temp, content);
  try {
    await rename(temp, path);
  } catch {
    await writeTextFile(path, content);
    await remove(temp).catch(() => undefined);
  }
  return noteInfo(path);
}

async function assertAvailable(
  dir: string,
  name: string,
  label: "file" | "folder" = "file",
  ignore?: string,
): Promise<string> {
  const path = joinPath(dir, name);
  if (ignore && ignore.toLowerCase() === name.toLowerCase()) return path;
  if (await exists(path)) {
    throw new UserError(t(label === "file" ? "notes.fileExists" : "notes.folderExists", { name }), "exists");
  }
  return path;
}

async function renamePath(from: string, to: string): Promise<void> {
  if (from !== to && from.toLowerCase() === to.toLowerCase()) {
    const bridge = `${from}${TEMP_SUFFIX}`;
    await rename(from, bridge);
    await rename(bridge, to);
  } else {
    await rename(from, to);
  }
}

export async function createNote(
  dir: string,
  folder: string,
  base: string,
  kind: NoteKind,
  content = "",
): Promise<NoteEntry> {
  const problem = validateBaseName(base);
  if (problem) throw new UserError(problem);
  const name = fileName(base, kind);
  const path = await assertAvailable(dir, name);
  await writeTextFile(path, content, { createNew: true });
  return { name, path, kind, folder, ...(await noteInfo(path)) };
}

export async function renameNote(note: NoteEntry, base: string, kind: NoteKind): Promise<NoteEntry> {
  const problem = validateBaseName(base);
  if (problem) throw new UserError(problem);
  const name = fileName(base, kind);
  if (name === note.name) return note;
  const path = await assertAvailable(parentPath(note.path), name, "file", note.name);
  await renamePath(note.path, path);
  return { ...note, name, path, kind, ...(await noteInfo(path)) };
}

export async function moveNote(note: NoteEntry, targetDir: string, targetFolder: string): Promise<NoteEntry> {
  const path = await assertAvailable(targetDir, note.name);
  await rename(note.path, path);
  return { ...note, path, folder: targetFolder };
}

export function deleteNote(path: string): Promise<void> {
  return remove(path);
}

export async function createFolder(parentDir: string, name: string): Promise<string> {
  const problem = validateName(name, "folder");
  if (problem) throw new UserError(problem);
  const path = await assertAvailable(parentDir, name.trim(), "folder");
  await mkdir(path);
  return path;
}

export async function renameFolder(folder: FolderEntry, name: string): Promise<string> {
  const problem = validateName(name, "folder");
  if (problem) throw new UserError(problem);
  const clean = name.trim();
  if (clean === folder.name) return folder.path;
  const path = await assertAvailable(parentPath(folder.path), clean, "folder", folder.name);
  await renamePath(folder.path, path);
  return path;
}

export async function moveFolder(folder: FolderEntry, targetDir: string): Promise<string> {
  const path = await assertAvailable(targetDir, folder.name, "folder");
  await rename(folder.path, path);
  return path;
}

export function deleteFolder(path: string): Promise<void> {
  return remove(path, { recursive: true });
}

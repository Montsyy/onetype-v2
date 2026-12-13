import {
  exists,
  readDir,
  readTextFile,
  remove,
  rename,
  stat,
  writeTextFile,
} from "@tauri-apps/plugin-fs";
import { UserError } from "../errors";

export type NoteKind = "md" | "txt";

export interface NoteEntry {
  name: string;
  path: string;
  kind: NoteKind;
  size: number;
  modified: number;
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

export function validateBaseName(raw: string): string | null {
  const base = raw.trim();
  if (!base) return "Nama file tidak boleh kosong.";
  if (base.length > MAX_NAME_LENGTH) return `Nama file maksimal ${MAX_NAME_LENGTH} karakter.`;
  if (INVALID_CHARS.test(base)) return 'Nama file tidak boleh berisi < > : " / \\ | ? *';
  if (base.startsWith(".")) return "Nama file tidak boleh diawali titik.";
  if (/[. ]$/.test(base)) return "Nama file tidak boleh diakhiri titik atau spasi.";
  if (RESERVED_NAMES.test(base)) return "Nama tersebut dicadangkan oleh sistem.";
  return null;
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

export async function listNotes(dir: string): Promise<NoteEntry[]> {
  const entries = await readDir(dir);
  const candidates = entries.filter(
    (entry) => entry.isFile && !entry.name.startsWith(".") && noteKind(entry.name) !== null,
  );
  return Promise.all(
    candidates.map(async (entry) => {
      const path = joinPath(dir, entry.name);
      const info = await stat(path).catch(() => null);
      return {
        name: entry.name,
        path,
        kind: noteKind(entry.name) as NoteKind,
        size: info?.size ?? 0,
        modified: info?.mtime ? new Date(info.mtime).getTime() : 0,
      };
    }),
  );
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

async function assertAvailable(dir: string, name: string, ignore?: string): Promise<string> {
  const path = joinPath(dir, name);
  if (ignore && ignore.toLowerCase() === name.toLowerCase()) return path;
  if (await exists(path)) throw new UserError(`File "${name}" sudah ada.`, "exists");
  return path;
}

export async function createNote(dir: string, base: string, kind: NoteKind, content = ""): Promise<NoteEntry> {
  const problem = validateBaseName(base);
  if (problem) throw new UserError(problem);
  const name = fileName(base, kind);
  const path = await assertAvailable(dir, name);
  await writeTextFile(path, content, { createNew: true });
  return { name, path, kind, ...(await noteInfo(path)) };
}

export async function renameNote(dir: string, note: NoteEntry, base: string, kind: NoteKind): Promise<NoteEntry> {
  const problem = validateBaseName(base);
  if (problem) throw new UserError(problem);
  const name = fileName(base, kind);
  if (name === note.name) return note;
  const path = await assertAvailable(dir, name, note.name);
  if (name.toLowerCase() === note.name.toLowerCase()) {
    const bridge = `${note.path}${TEMP_SUFFIX}`;
    await rename(note.path, bridge);
    await rename(bridge, path);
  } else {
    await rename(note.path, path);
  }
  return { ...note, name, path, kind, ...(await noteInfo(path)) };
}

export function deleteNote(path: string): Promise<void> {
  return remove(path);
}

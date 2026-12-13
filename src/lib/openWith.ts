import { isInside, validateBaseName, type NoteEntry, type NoteKind } from "./api/notes";
import { takePendingOpens, type OpenedFile } from "./api/open";
import { errorMessage } from "./errors";
import { t } from "./i18n/i18n.svelte";
import { isAndroid, takeAndroidOpenRequests, type AndroidOpenRequest } from "./platform";
import { toasts } from "./stores/toast.svelte";
import { workspace } from "./stores/workspace.svelte";

const MARKDOWN_EXT = /\.(md|markdown|mdown|mkd|mkdn)$/i;
const TEXT_EXT = /\.txt$/i;
const MAX_BASE = 80;

let ready = false;
let queue: Promise<void> = Promise.resolve();
let onOpened: () => void = () => undefined;

function windowsLike(path: string): boolean {
  return /^[a-z]:[\\/]/i.test(path) || path.includes("\\");
}

function samePath(a: string, b: string): boolean {
  return a === b || (windowsLike(a) && a.toLowerCase() === b.toLowerCase());
}

function insideStorage(path: string): boolean {
  const dir = workspace.dir?.path;
  if (!dir) return false;
  return windowsLike(path) ? isInside(path.toLowerCase(), dir.toLowerCase()) : isInside(path, dir);
}

async function findNote(path: string): Promise<NoteEntry | undefined> {
  const lookup = () => workspace.notes.find((note) => samePath(note.path, path));
  const found = lookup();
  if (found || !insideStorage(path)) return found;
  await workspace.refresh();
  return lookup();
}

function cleanBase(raw: string): string {
  let base = raw
    .replace(/[<>:"/\\|?*\u0000-\u001f]+/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/^[.\s]+/, "")
    .replace(/[.\s]+$/, "");
  if (base.length > MAX_BASE) base = base.slice(0, MAX_BASE).replace(/[.\s]+$/, "");
  if (/^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i.test(base)) base = `${base}_`;
  return base && !validateBaseName(base) ? base : "";
}

function sharedTitle(text: string): string {
  const line = text
    .split(/\r?\n/)
    .map((item) => item.replace(/^\s*#{1,6}\s+/, "").trim())
    .find(Boolean);
  if (!line || /^[a-z][\w+.-]*:\/\//i.test(line)) return "";
  return line.length > 50 ? line.slice(0, 50).replace(/\s+\S*$/, "") : line;
}

export function importTarget(request: AndroidOpenRequest): { base: string; kind: NoteKind } {
  const raw = (request.name ?? "").trim();
  const mime = (request.mime ?? "").toLowerCase();
  let kind: NoteKind = "md";
  let stem = raw;
  if (MARKDOWN_EXT.test(raw)) {
    stem = raw.replace(MARKDOWN_EXT, "");
  } else if (TEXT_EXT.test(raw)) {
    kind = "txt";
    stem = raw.replace(TEXT_EXT, "");
  } else if (!request.shared && mime.startsWith("text/plain")) {
    kind = "txt";
  }
  const base =
    cleanBase(stem) || (request.shared ? cleanBase(sharedTitle(request.text ?? "")) : "") || t("open.sharedName");
  return { base, kind };
}

async function openDesktop(files: OpenedFile[]): Promise<void> {
  const file = files[files.length - 1];
  if (!file) return;
  const note = await findNote(file.path);
  const opened = note ? await workspace.open(note) : await workspace.openExternal(file);
  if (!opened) return;
  if (note) await workspace.reveal(note.folder);
  onOpened();
}

async function openAndroid(requests: AndroidOpenRequest[]): Promise<void> {
  let target: NoteEntry | null = null;
  const imported: string[] = [];
  for (const request of requests) {
    const label = request.name?.trim() || t("open.unnamed");
    if (request.error) {
      toasts.show(t(`open.${request.error}`, { name: label }), "error", 6000);
      continue;
    }
    try {
      const existing = request.path ? await findNote(request.path) : undefined;
      if (existing) {
        target = existing;
        continue;
      }
      if (typeof request.text !== "string") continue;
      const { base, kind } = importTarget(request);
      const result = await workspace.importText(base, kind, request.text);
      target = result.note;
      if (result.created) imported.push(result.note.name);
    } catch (error) {
      toasts.show(t("open.failed", { name: label, error: errorMessage(error) }), "error", 6000);
    }
  }
  if (target && (await workspace.open(target))) {
    await workspace.reveal(target.folder);
    onOpened();
  }
  if (imported.length === 1) toasts.show(t("open.imported", { name: imported[0] }), "success", 5000);
  else if (imported.length > 1) toasts.show(t("open.importedMany", { count: imported.length }), "success", 5000);
}

async function drain(): Promise<void> {
  if (!workspace.dir) return;
  if (isAndroid) {
    const requests = takeAndroidOpenRequests();
    if (requests.length) await openAndroid(requests);
  } else {
    await openDesktop(await takePendingOpens());
  }
}

export function processOpenRequests(): void {
  if (!ready) return;
  queue = queue.then(drain).catch((error) => toasts.show(errorMessage(error), "error"));
}

export function startOpenWith(opened: () => void): void {
  onOpened = opened;
  ready = true;
  processOpenRequests();
}

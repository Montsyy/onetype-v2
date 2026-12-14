import { open } from "@tauri-apps/plugin-dialog";
import { intakeFile, intakePaths, startDragOut, type IntakeSummary } from "./api/intake";
import { errorMessage } from "./errors";
import { t } from "./i18n/i18n.svelte";
import { androidBridge, onAndroidEvent, type AndroidOpenRequest } from "./platform";
import { toasts } from "./stores/toast.svelte";
import { workspace } from "./stores/workspace.svelte";

const NOTE_EXTENSIONS = ["md", "txt"];

function empty(): IntakeSummary {
  return { added: [], renamed: 0, identical: 0, unsupported: [], failed: [] };
}

function merge(total: IntakeSummary, part: IntakeSummary): void {
  total.added.push(...part.added);
  total.renamed += part.renamed;
  total.identical += part.identical;
  total.unsupported.push(...part.unsupported);
  total.failed.push(...part.failed);
}

function list(names: string[]): string {
  const shown = names.slice(0, 4).join(", ");
  return names.length > 4 ? `${shown}, +${names.length - 4}` : shown;
}

async function finish(summary: IntakeSummary): Promise<void> {
  if (summary.added.length > 0) {
    await workspace.refresh();
    const first = summary.added.find((rel) => /\.(md|txt)$/i.test(rel));
    const message =
      summary.added.length === 1 && first
        ? t("intake.addedOne", { name: first.split("/").pop() ?? first })
        : t("intake.added", { count: summary.added.length });
    const note = first ? workspace.notes.find((item) => (item.folder ? `${item.folder}/${item.name}` : item.name) === first) : undefined;
    toasts.show(
      summary.renamed ? `${message} ${t("intake.renamed", { count: summary.renamed })}` : message,
      "success",
      5000,
      note ? { label: t("intake.open"), run: () => void workspace.open(note) } : undefined,
    );
  } else if (summary.identical > 0 && summary.unsupported.length === 0 && summary.failed.length === 0) {
    toasts.show(t("intake.identical", { count: summary.identical }));
  }
  if (summary.unsupported.length > 0) {
    toasts.show(t("intake.unsupported", { names: list(summary.unsupported) }), "error", 7000);
  }
  if (summary.failed.length > 0) {
    toasts.show(t("intake.failed", { names: list(summary.failed) }), "error", 7000);
  }
}

export async function importPaths(paths: string[], folder = workspace.currentFolder): Promise<void> {
  if (paths.length === 0 || !workspace.dir) return;
  try {
    await finish(await intakePaths(folder, paths));
  } catch (error) {
    toasts.show(errorMessage(error), "error");
  }
}

async function importRequests(requests: AndroidOpenRequest[], folder: string): Promise<void> {
  const total = empty();
  const encoder = new TextEncoder();
  for (const request of requests) {
    const name = request.name?.trim() || "Catatan.txt";
    if (request.error || typeof request.text !== "string") {
      if (request.error === "binary") total.unsupported.push(name);
      else total.failed.push(name);
      continue;
    }
    try {
      merge(total, await intakeFile(folder, name, encoder.encode(request.text)));
    } catch {
      total.failed.push(name);
    }
  }
  await finish(total);
}

function takeIncoming(): AndroidOpenRequest[] {
  const raw = androidBridge()?.takeIncomingFiles?.();
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as AndroidOpenRequest[]) : [];
  } catch {
    return [];
  }
}

export async function pickAndImport(folder = workspace.currentFolder): Promise<void> {
  if (!workspace.dir) return;
  const bridge = androidBridge();
  if (bridge?.pickNotes) {
    const count = await new Promise<number>((resolve) => {
      const off = onAndroidEvent<string | null>("onetype:notes-picked", (detail) => {
        off();
        resolve(Number(detail) || 0);
      });
      bridge.pickNotes!();
    });
    if (count > 0) await importRequests(takeIncoming(), folder);
    return;
  }
  const picked = await open({
    multiple: true,
    filters: [{ name: t("intake.filter"), extensions: NOTE_EXTENSIONS }],
  });
  const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
  await importPaths(paths, folder);
}

export function listenAndroidDrops(folderAt: () => string): () => void {
  return onAndroidEvent<string | null>("onetype:files-dropped", (detail) => {
    if (Number(detail) > 0) void importRequests(takeIncoming(), folderAt());
  });
}

export function dragOut(path: string): boolean {
  const bridge = androidBridge();
  if (bridge) {
    if (!bridge.startFileDrag) return false;
    bridge.startFileDrag(path);
    return true;
  }
  void startDragOut(path).catch((error) => toasts.show(errorMessage(error), "error"));
  return true;
}

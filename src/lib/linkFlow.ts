import { errorMessage } from "./errors";
import { t } from "./i18n/i18n.svelte";
import { missingTarget, resolveWikilink } from "./links";
import { confirmation } from "./stores/confirm.svelte";
import { jump } from "./stores/jump.svelte";
import { settings } from "./stores/settings.svelte";
import { toasts } from "./stores/toast.svelte";
import { workspace } from "./stores/workspace.svelte";

function headingLine(text: string, heading: string): number | null {
  const wanted = heading.trim().toLowerCase();
  if (!wanted) return null;
  const lines = text.split(/\r?\n/);
  for (let index = 0; index < lines.length; index++) {
    const match = /^\s{0,3}#{1,6}\s+(.*?)\s*#*\s*$/.exec(lines[index]);
    if (match && match[1].trim().toLowerCase() === wanted) return index + 1;
  }
  return null;
}

export function currentFolder(): string {
  const active = workspace.active;
  return active && !active.external ? active.folder : "";
}

export function wikilinkExists(target: string): boolean {
  return resolveWikilink(target, currentFolder(), workspace.notes) !== null;
}

export async function followWikilink(target: string, heading = ""): Promise<boolean> {
  const from = currentFolder();
  const note = resolveWikilink(target, from, workspace.notes);
  if (note) {
    if (heading) jump.toAnchor({ path: note.path, heading });
    if (!(await workspace.open(note))) {
      jump.takeAnchor(note.path);
      return false;
    }
    if (heading) {
      const line = headingLine(workspace.content, heading);
      if (line !== null && settings.viewMode !== "preview") {
        jump.to({ path: note.path, line, column: 1, length: 0 });
      }
    }
    return true;
  }
  const wanted = missingTarget(target, from);
  if (!wanted.base) return false;
  const folder = workspace.folders.some((item) => item.rel === wanted.folder) ? wanted.folder : from;
  const create = await confirmation.ask({
    title: t("links.createTitle"),
    message: t("links.createMessage", { name: `${wanted.base}.md`, folder: workspace.folderLabel(folder) }),
    confirmLabel: t("links.create"),
  });
  if (!create) return false;
  try {
    await workspace.create(wanted.base, "md", folder);
    toasts.show(t("links.created", { name: `${wanted.base}.md` }), "success");
    return true;
  } catch (error) {
    toasts.show(errorMessage(error), "error");
    return false;
  }
}

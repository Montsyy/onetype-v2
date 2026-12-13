import { UserError } from "./errors";
import { t } from "./i18n/i18n.svelte";
import type { MoveTarget } from "./components/Sidebar.svelte";
import { moveReview } from "./stores/moveReview.svelte";
import { toasts } from "./stores/toast.svelte";
import { workspace } from "./stores/workspace.svelte";

export async function moveItem(item: MoveTarget, target: string): Promise<boolean> {
  const name = item.kind === "note" ? item.note.name : item.folder.name;
  const folder = workspace.folderLabel(target);
  try {
    if (item.kind === "note") await workspace.moveNote(item.note, target);
    else await workspace.moveFolder(item.folder, target);
    toasts.show(t("move.done", { name, folder }), "success");
    return true;
  } catch (error) {
    if (!(error instanceof UserError && error.kind === "exists")) throw error;
  }
  const source = item.kind === "note" ? item.note.path : item.folder.path;
  const outcome = await workspace.mergeMove(source, target, (conflicts) =>
    moveReview.ask({
      name,
      folder,
      items: conflicts.map((conflict) => ({ ...conflict })),
    }),
  );
  if (!outcome) {
    toasts.show(t("moveConflict.cancelled"));
    return false;
  }
  if (outcome.left.length > 0) toasts.show(t("moveConflict.left", { count: outcome.left.length }), "info", 6000);
  else toasts.show(t("move.done", { name, folder }), "success");
  return true;
}

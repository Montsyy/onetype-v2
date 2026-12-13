<script lang="ts">
  import { dismiss } from "../dismiss";
  import { untrack } from "svelte";
  import { isRelInside } from "../api/notes";
  import { errorMessage } from "../errors";
  import { t } from "../i18n/i18n.svelte";
  import { fade, sheet } from "../motion";
  import { moveItem } from "../moveFlow";
  import { moveReview } from "../stores/moveReview.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import type { MoveTarget } from "./Sidebar.svelte";
  import FolderPicker from "./FolderPicker.svelte";

  let { target, onclose }: { target: MoveTarget; onclose: () => void } = $props();

  const item = untrack(() => target);
  const name = item.kind === "note" ? item.note.name : item.folder.name;
  const from = item.kind === "note" ? item.note.folder : item.folder.parent;

  let destination = $state(from);
  let busy = $state(false);
  let error = $state<string | null>(null);

  function blocked(rel: string): boolean {
    return item.kind === "folder" && rel !== "" && isRelInside(rel, item.folder.rel);
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || destination === from) return;
    busy = true;
    error = null;
    try {
      await moveItem(item, destination);
      onclose();
    } catch (problem) {
      error = errorMessage(problem);
    } finally {
      busy = false;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !busy && !moveReview.request) onclose();
  }
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-40 flex items-end justify-center bg-black/40 p-4 sm:items-center" role="presentation" use:dismiss={() => !busy && !moveReview.request && onclose()} transition:fade>
  <div
    class="w-full max-w-sm rounded-xl bg-white p-5 shadow-xl dark:bg-zinc-900"
    role="dialog"
    aria-modal="true"
    aria-labelledby="move-dialog-title"
    transition:sheet
  >
    <form onsubmit={submit}>
      <h2 id="move-dialog-title" class="text-base font-semibold">{t("move.title")}</h2>
      <p class="mt-0.5 mb-4 truncate text-xs text-zinc-500">
        {t(item.kind === "note" ? "move.fileSubtitle" : "move.folderSubtitle", { name, folder: workspace.folderLabel(from) })}
      </p>

      <FolderPicker bind:value={destination} disabled={blocked} label={t("move.target")} />

      {#if error}
        <p class="mt-3 text-sm text-red-600 dark:text-red-400">{error}</p>
      {/if}

      <div class="mt-5 flex justify-end gap-2">
        <button
          type="button"
          class="ot-press rounded-lg px-4 py-2 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
          onclick={onclose}
          disabled={busy}
        >
          {t("common.cancel")}
        </button>
        <button
          type="submit"
          class="ot-press rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
          disabled={busy || destination === from}
        >
          {busy ? t("move.moving") : t("move.submit")}
        </button>
      </div>
    </form>
  </div>
</div>

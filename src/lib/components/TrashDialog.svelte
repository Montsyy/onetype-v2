<script lang="ts">
  import { dismiss } from "../dismiss";
  import { onMount } from "svelte";
  import { deleteTrash, emptyTrash, listTrash, type TrashItem } from "../api/trash";
  import { errorMessage } from "../errors";
  import { formatModified, formatSize } from "../format";
  import { t } from "../i18n/i18n.svelte";
  import { fade, sheet, slide } from "../motion";
  import { confirmation } from "../stores/confirm.svelte";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import Icon from "./Icon.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let items = $state<TrashItem[]>([]);
  let loading = $state(true);
  let busy = $state<string | null>(null);

  async function load() {
    try {
      items = await listTrash();
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      loading = false;
    }
  }

  async function restore(item: TrashItem) {
    busy = item.id;
    try {
      const restored = await workspace.restore(item.id);
      items = items.filter((entry) => entry.id !== item.id);
      toasts.show(
        restored.renamed ? t("trash.restoredRenamed", { name: item.name, rel: restored.rel }) : t("trash.restored", { name: item.name }),
        "success",
        restored.renamed ? 6000 : 3500,
      );
    } catch (error) {
      toasts.show(errorMessage(error), "error");
      await load();
    } finally {
      busy = null;
    }
  }

  async function remove(item: TrashItem) {
    const confirmed = await confirmation.ask({
      title: t("trash.deleteForever"),
      message: t("trash.confirmDeleteMessage", { name: item.name }),
      confirmLabel: t("trash.deleteForever"),
      danger: true,
    });
    if (!confirmed) return;
    busy = item.id;
    try {
      await deleteTrash(item.id);
      items = items.filter((entry) => entry.id !== item.id);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      busy = null;
    }
  }

  async function clearAll() {
    const confirmed = await confirmation.ask({
      title: t("trash.confirmEmptyTitle"),
      message: t("trash.confirmEmptyMessage", { count: items.length }),
      confirmLabel: t("trash.emptyAll"),
      danger: true,
    });
    if (!confirmed) return;
    busy = "all";
    try {
      await emptyTrash();
      items = [];
      toasts.show(t("trash.emptied"));
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      busy = null;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !confirmation.current) onclose();
  }

  onMount(() => {
    void load();
  });
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-40 flex items-end justify-center bg-black/40 sm:items-center sm:p-4" role="presentation" use:dismiss={() => !confirmation.current && onclose()} transition:fade>
  <div
    class="flex max-h-[88vh] w-full max-w-lg flex-col rounded-t-2xl bg-white shadow-xl sm:rounded-2xl dark:bg-zinc-900"
    role="dialog"
    aria-modal="true"
    aria-labelledby="trash-title"
    data-testid="trash-dialog"
    transition:sheet
  >
    <div class="flex items-center gap-2 border-b border-zinc-200 px-5 py-3 dark:border-zinc-800">
      <Icon name="trash" class="h-5 w-5 text-zinc-500" />
      <div class="min-w-0 flex-1">
        <h2 id="trash-title" class="text-base font-semibold">{t("trash.title")}</h2>
        <p class="text-xs text-zinc-500">{t("trash.subtitle")}</p>
      </div>
      <button type="button" class="ot-press rounded-md p-1.5 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800" aria-label={t("common.close")} onclick={onclose}>
        <Icon name="x" class="h-4 w-4" />
      </button>
    </div>

    <div class="min-h-40 flex-1 overflow-y-auto px-3 py-3">
      {#if loading}
        <p class="py-10 text-center text-sm text-zinc-500">{t("common.loading")}</p>
      {:else if items.length === 0}
        <div class="flex flex-col items-center gap-2 py-10 text-center text-sm text-zinc-500" in:fade>
          <Icon name="trash" class="h-8 w-8 text-zinc-300 dark:text-zinc-700" strokeWidth={1.4} />
          {t("trash.empty")}
        </div>
      {:else}
        <ul class="space-y-1">
          {#each items as item (item.id)}
            <li class="flex items-center gap-3 rounded-lg px-2 py-2 hover:bg-zinc-50 dark:hover:bg-zinc-800/60" data-testid="trash-item" out:slide={{ duration: 160 }}>
              <Icon
                name={item.folder ? "folder" : item.name.toLowerCase().endsWith(".md") ? "markdown" : "file"}
                class="h-5 w-5 shrink-0 {item.folder ? 'text-amber-500' : 'text-sky-600'}"
              />
              <div class="min-w-0 flex-1">
                <p class="truncate text-sm font-medium">{item.name}</p>
                <p class="truncate text-[11px] text-zinc-500">
                  {workspace.folderLabel(item.location)} · {t("trash.deleted", { time: formatModified(item.deleted) })}
                  · {item.folder ? t("trash.notes", { count: item.notes }) : formatSize(item.size)}
                </p>
              </div>
              <button
                type="button"
                class="ot-press flex shrink-0 items-center gap-1 rounded-md border border-zinc-200 px-2.5 py-1.5 text-xs font-medium text-zinc-700 hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800"
                disabled={busy !== null}
                onclick={() => restore(item)}
              >
                <Icon name="undo" class="h-3.5 w-3.5" />
                {t("trash.restore")}
              </button>
              <button
                type="button"
                class="ot-press shrink-0 rounded-md p-1.5 text-zinc-500 hover:bg-red-50 hover:text-red-600 disabled:opacity-50 dark:hover:bg-red-950"
                aria-label={`${t("trash.deleteForever")}: ${item.name}`}
                title={t("trash.deleteForever")}
                disabled={busy !== null}
                onclick={() => remove(item)}
              >
                <Icon name="x" class="h-4 w-4" />
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    {#if items.length > 0}
      <div class="flex justify-end border-t border-zinc-200 px-5 py-3 dark:border-zinc-800">
        <button
          type="button"
          class="ot-press flex items-center gap-1.5 rounded-lg px-3 py-2 text-sm text-red-600 hover:bg-red-50 disabled:opacity-50 dark:hover:bg-red-950"
          disabled={busy !== null}
          onclick={clearAll}
        >
          <Icon name="trash" class="h-4 w-4" />
          {t("trash.emptyAll")}
        </button>
      </div>
    {/if}
  </div>
</div>

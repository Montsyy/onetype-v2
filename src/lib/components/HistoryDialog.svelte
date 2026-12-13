<script lang="ts">
  import { dismiss } from "../dismiss";
  import { onMount, untrack } from "svelte";
  import { compareHistory, listHistory, readHistory, type HistoryVersion } from "../api/history";
  import type { DiffChanges } from "../api/transfer";
  import { errorMessage } from "../errors";
  import { formatDateTime, formatModified, formatSize } from "../format";
  import { t } from "../i18n/i18n.svelte";
  import { fade, sheet } from "../motion";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import DiffView from "./DiffView.svelte";
  import Icon from "./Icon.svelte";

  let { onclose }: { onclose: () => void } = $props();

  const note = untrack(() => workspace.active);
  let versions = $state<HistoryVersion[]>([]);
  let loading = $state(true);
  let selected = $state<number | null>(null);
  let changes = $state<DiffChanges | null>(null);
  let comparing = $state(false);
  let restoring = $state(false);

  async function load() {
    if (!note) return;
    try {
      await workspace.flush();
      versions = await listHistory(note.path);
      if (versions.length > 0) await pick(versions[0].id);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      loading = false;
    }
  }

  async function pick(id: number) {
    if (!note) return;
    selected = id;
    comparing = true;
    try {
      const result = await compareHistory(note.path, id, workspace.content);
      if (selected === id) changes = result;
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      if (selected === id) comparing = false;
    }
  }

  async function restore() {
    if (!note || selected === null || workspace.active?.path !== note.path) return;
    restoring = true;
    try {
      const text = await readHistory(note.path, selected);
      const id = selected;
      if (await workspace.restoreVersion(text)) {
        toasts.show(t("history.restored", { time: formatDateTime(id) }), "success", 5000);
        onclose();
      } else {
        toasts.show(workspace.saveError ?? t("save.error"), "error");
      }
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      restoring = false;
    }
  }

  const same = $derived(changes !== null && !changes.truncated && changes.added === 0 && changes.removed === 0);

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") onclose();
  }

  $effect(() => {
    if (workspace.active?.path !== note?.path) onclose();
  });

  onMount(() => {
    void load();
  });
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-40 flex items-end justify-center bg-black/40 sm:items-center sm:p-4" role="presentation" use:dismiss={onclose} transition:fade>
  <div
    class="flex h-[88vh] w-full max-w-4xl flex-col rounded-t-2xl bg-white shadow-xl sm:h-[80vh] sm:rounded-2xl dark:bg-zinc-900"
    role="dialog"
    aria-modal="true"
    aria-labelledby="history-title"
    data-testid="history-dialog"
    transition:sheet
  >
    <div class="flex items-center gap-2 border-b border-zinc-200 px-5 py-3 dark:border-zinc-800">
      <Icon name="clock" class="h-5 w-5 text-sky-600" />
      <div class="min-w-0 flex-1">
        <h2 id="history-title" class="text-base font-semibold">{t("history.title")}</h2>
        <p class="truncate text-xs text-zinc-500">{note?.name ?? ""}</p>
      </div>
      <button type="button" class="ot-press rounded-md p-1.5 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800" aria-label={t("common.close")} onclick={onclose}>
        <Icon name="x" class="h-4 w-4" />
      </button>
    </div>

    {#if loading}
      <p class="flex-1 py-10 text-center text-sm text-zinc-500">{t("common.loading")}</p>
    {:else if versions.length === 0}
      <div class="flex flex-1 flex-col items-center justify-center gap-3 px-6 text-center text-sm text-zinc-500" in:fade>
        <Icon name="clock" class="h-9 w-9 text-zinc-300 dark:text-zinc-700" strokeWidth={1.4} />
        <p>{t("history.empty")}</p>
        <p class="max-w-md text-xs">{t("history.hint")}</p>
      </div>
    {:else}
      <div class="flex min-h-0 flex-1 flex-col sm:flex-row">
        <div class="max-h-44 shrink-0 overflow-y-auto border-b border-zinc-200 p-2 sm:max-h-none sm:w-60 sm:border-r sm:border-b-0 dark:border-zinc-800">
          <p class="px-2 pt-1 pb-2 text-[11px] text-zinc-500">{t("history.versions", { count: versions.length })}</p>
          <ul role="listbox" aria-label={t("history.title")} class="space-y-0.5">
            {#each versions as version (version.id)}
              <li>
                <button
                  type="button"
                  role="option"
                  aria-selected={selected === version.id}
                  data-testid="history-version"
                  class="w-full rounded-lg px-3 py-2 text-left transition-colors {selected === version.id
                    ? 'bg-sky-100 text-sky-900 dark:bg-sky-950 dark:text-sky-100'
                    : 'hover:bg-zinc-100 dark:hover:bg-zinc-800'}"
                  onclick={() => pick(version.id)}
                >
                  <span class="block text-sm">{formatDateTime(version.id)}</span>
                  <span class="block text-[11px] text-zinc-500">{formatModified(version.id)} · {formatSize(version.size)}</span>
                </button>
              </li>
            {/each}
          </ul>
        </div>
        <div class="flex min-h-0 min-w-0 flex-1 flex-col">
          <div class="min-h-0 flex-1 overflow-y-auto p-4 {comparing ? 'opacity-60' : ''}" data-testid="history-diff">
            {#if same}
              <p class="py-8 text-center text-sm text-zinc-500">{t("history.same")}</p>
            {:else if changes}
              <DiffView {changes} mineLabel={t("history.thisVersion")} theirsLabel={t("history.current")} />
            {/if}
          </div>
          <div class="flex items-center gap-2 border-t border-zinc-200 px-4 py-3 dark:border-zinc-800">
            <p class="mr-auto hidden text-xs text-zinc-500 sm:block">{t("history.hint")}</p>
            <button
              type="button"
              class="ot-press flex shrink-0 items-center whitespace-nowrap gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
              disabled={selected === null || restoring || comparing || same}
              onclick={restore}
            >
              <Icon name="undo" class="h-4 w-4" />
              {t("history.restore")}
            </button>
          </div>
        </div>
      </div>
    {/if}
  </div>
</div>

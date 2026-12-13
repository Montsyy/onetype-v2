<script lang="ts">
  import { dismiss } from "../dismiss";
  import { onMount, untrack } from "svelte";
  import type { Resolution } from "../api/transfer";
  import { t } from "../i18n/i18n.svelte";
  import { fade, sheet } from "../motion";
  import type { MoveReviewRequest } from "../stores/moveReview.svelte";
  import { moveReview } from "../stores/moveReview.svelte";
  import ConflictReview from "./ConflictReview.svelte";
  import Icon from "./Icon.svelte";

  let { request }: { request: MoveReviewRequest } = $props();

  const items = untrack(() => request.items);
  let choices = $state<Record<number, Resolution>>(
    Object.fromEntries(items.filter((item) => item.identical).map((item) => [item.id, "replace" as Resolution])),
  );
  const remaining = $derived(items.filter((item) => !choices[item.id]).length);

  function cancel() {
    moveReview.finish(null);
  }

  function apply() {
    if (remaining > 0) return;
    moveReview.finish({ ...choices });
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.stopPropagation();
      cancel();
    }
  }

  onMount(() => () => {
    if (moveReview.request === request) moveReview.finish(null);
  });
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-50 flex items-end justify-center bg-black/40 sm:items-center sm:p-4" role="presentation" use:dismiss={cancel} transition:fade>
  <div
    class="flex max-h-[92vh] w-full max-w-2xl flex-col rounded-t-2xl bg-white shadow-xl sm:rounded-2xl dark:bg-zinc-900"
    role="dialog"
    aria-modal="true"
    aria-labelledby="move-review-title"
    data-testid="move-review"
    transition:sheet
  >
    <div class="flex items-center gap-2 border-b border-zinc-200 px-5 py-3 dark:border-zinc-800">
      <Icon name="move" class="h-5 w-5 text-sky-600" />
      <div class="min-w-0 flex-1">
        <h2 id="move-review-title" class="truncate text-base font-semibold">{t("moveConflict.dialogTitle", { name: request.name })}</h2>
        <p class="truncate text-xs text-zinc-500">{t("moveConflict.dialogSubtitle", { folder: request.folder })}</p>
      </div>
      <button type="button" class="ot-press rounded-md p-1.5 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800" aria-label={t("common.close")} onclick={cancel}>
        <Icon name="x" class="h-4 w-4" />
      </button>
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto px-5 py-4">
      <ConflictReview mode="move" {items} bind:choices />
    </div>

    <div class="flex items-center justify-end gap-2 border-t border-zinc-200 px-5 py-3 dark:border-zinc-800">
      <p class="mr-auto text-xs {remaining ? 'text-amber-600 dark:text-amber-400' : 'text-zinc-500'}" data-testid="conflict-remaining">
        {remaining ? t("conflict.remaining", { count: remaining }) : t("conflict.ready")}
      </p>
      <button
        type="button"
        class="ot-press rounded-lg px-4 py-2 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
        onclick={cancel}
      >
        {t("common.cancel")}
      </button>
      <button
        type="button"
        class="ot-press rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
        disabled={remaining > 0}
        onclick={apply}
      >
        {t("conflict.apply")}
      </button>
    </div>
  </div>
</div>

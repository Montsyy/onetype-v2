<script lang="ts">
  import { dismiss } from "../dismiss";
  import { tick } from "svelte";
  import { t } from "../i18n/i18n.svelte";
  import { fade, sheet } from "../motion";
  import { confirmation } from "../stores/confirm.svelte";
  import Icon from "./Icon.svelte";

  let cancelButton: HTMLButtonElement | undefined = $state();

  $effect(() => {
    if (confirmation.current) tick().then(() => cancelButton?.focus());
  });

  function onkeydown(event: KeyboardEvent) {
    if (!confirmation.current || event.key !== "Escape") return;
    event.preventDefault();
    event.stopImmediatePropagation();
    confirmation.answer(false);
  }
</script>

<svelte:window {onkeydown} />

{#if confirmation.current}
  {@const request = confirmation.current}
  <div class="fixed inset-0 z-[70] flex items-end justify-center bg-black/40 p-4 sm:items-center" role="presentation" use:dismiss={() => confirmation.answer(false)} transition:fade>
    <div
      class="w-full max-w-sm rounded-xl bg-white p-5 shadow-xl dark:bg-zinc-900"
      transition:sheet
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="confirm-title"
      aria-describedby="confirm-message"
    >
      <div class="flex items-start gap-3">
        {#if request.danger}
          <span class="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-red-50 text-red-600 dark:bg-red-950 dark:text-red-400">
            <Icon name="alert" class="h-4 w-4" />
          </span>
        {/if}
        <div class="min-w-0">
          <h2 id="confirm-title" class="text-base font-semibold">{request.title}</h2>
          <p id="confirm-message" class="mt-1 text-sm break-words text-zinc-600 dark:text-zinc-400">{request.message}</p>
        </div>
      </div>
      <div class="mt-5 flex justify-end gap-2">
        <button
          bind:this={cancelButton}
          type="button"
          class="ot-press rounded-lg px-4 py-2 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
          onclick={() => confirmation.answer(false)}
        >
          {request.cancelLabel ?? t("common.cancel")}
        </button>
        <button
          type="button"
          class="ot-press rounded-lg px-4 py-2 text-sm font-medium text-white {request.danger
            ? 'bg-red-600 hover:bg-red-700'
            : 'bg-sky-600 hover:bg-sky-700'}"
          onclick={() => confirmation.answer(true)}
        >
          {request.confirmLabel ?? t("common.continue")}
        </button>
      </div>
    </div>
  </div>
{/if}

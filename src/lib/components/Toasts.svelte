<script lang="ts">
  import { flip } from "svelte/animate";
  import { t } from "../i18n/i18n.svelte";
  import { fade, fly, motionEnabled } from "../motion";
  import { toasts } from "../stores/toast.svelte";
  import Icon from "./Icon.svelte";

  const tones = {
    info: "bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900",
    success: "bg-emerald-600 text-white",
    error: "bg-red-600 text-white",
  };

  const icons = { info: null, success: "check", error: "alert" } as const;
</script>

<div class="pointer-events-none fixed inset-x-0 bottom-4 z-50 flex flex-col items-center gap-2 px-4">
  {#each toasts.items as toast (toast.id)}
    {@const icon = icons[toast.tone]}
    <div
      role="status"
      class="pointer-events-auto flex max-w-md items-start gap-3 rounded-lg px-4 py-3 text-sm shadow-lg {tones[toast.tone]}"
      in:fly={{ y: 24, duration: 260 }}
      out:fade={{ duration: 160 }}
      animate:flip={{ duration: motionEnabled() ? 220 : 0 }}
    >
      {#if icon}
        <Icon name={icon} class="mt-0.5 h-4 w-4 shrink-0" />
      {/if}
      <span class="flex-1">{toast.message}</span>
      {#if toast.action}
        {@const action = toast.action}
        <button
          type="button"
          class="-my-1 shrink-0 rounded-md px-2 py-1 text-sm font-semibold underline-offset-2 hover:underline"
          onclick={() => {
            toasts.dismiss(toast.id);
            action.run();
          }}
        >
          {action.label}
        </button>
      {/if}
      <button
        type="button"
        class="opacity-70 transition-opacity hover:opacity-100"
        aria-label={t("common.close")}
        onclick={() => toasts.dismiss(toast.id)}
      >
        <Icon name="x" class="h-4 w-4" />
      </button>
    </div>
  {/each}
</div>

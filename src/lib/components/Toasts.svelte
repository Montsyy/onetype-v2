<script lang="ts">
  import { toasts } from "../stores/toast.svelte";
  import Icon from "./Icon.svelte";

  const tones = {
    info: "bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900",
    success: "bg-emerald-600 text-white",
    error: "bg-red-600 text-white",
  };
</script>

<div class="pointer-events-none fixed inset-x-0 bottom-4 z-50 flex flex-col items-center gap-2 px-4">
  {#each toasts.items as toast (toast.id)}
    <div
      role="status"
      class="pointer-events-auto flex max-w-md items-start gap-3 rounded-lg px-4 py-3 text-sm shadow-lg {tones[toast.tone]}"
    >
      <span class="flex-1">{toast.message}</span>
      <button type="button" class="opacity-70 hover:opacity-100" aria-label="Tutup" onclick={() => toasts.dismiss(toast.id)}>
        <Icon name="x" class="h-4 w-4" />
      </button>
    </div>
  {/each}
</div>

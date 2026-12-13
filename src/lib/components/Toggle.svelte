<script lang="ts">
  let {
    checked,
    onchange,
    label,
    description,
  }: {
    checked: boolean;
    onchange: (checked: boolean) => void;
    label: string;
    description?: string;
  } = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  class="flex w-full items-start justify-between gap-3 rounded-md text-left"
  onclick={() => onchange(!checked)}
>
  <span class="min-w-0">
    <span class="block text-sm">{label}</span>
    {#if description}
      <span class="block text-xs text-zinc-500">{description}</span>
    {/if}
  </span>
  <span
    class="relative mt-0.5 inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors duration-200 {checked
      ? 'bg-sky-600'
      : 'bg-zinc-300 dark:bg-zinc-600'}"
    aria-hidden="true"
  >
    <span
      class="absolute left-0.5 h-4 w-4 rounded-full bg-white shadow-sm transition-transform duration-200 ease-out {checked
        ? 'translate-x-4'
        : 'translate-x-0'}"
    ></span>
  </span>
</button>

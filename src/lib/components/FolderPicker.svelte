<script lang="ts">
  import { t } from "../i18n/i18n.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import Icon from "./Icon.svelte";

  let {
    value = $bindable(""),
    disabled = () => false,
    label,
  }: {
    value?: string;
    disabled?: (rel: string) => boolean;
    label?: string;
  } = $props();

  const options = $derived([
    { rel: "", name: workspace.dir?.name ?? t("ws.rootLabel"), depth: 0 },
    ...workspace.folderOrder.map((folder) => ({
      rel: folder.rel,
      name: folder.name,
      depth: folder.rel.split("/").length,
    })),
  ]);
</script>

<div
  class="max-h-64 overflow-y-auto rounded-lg border border-zinc-200 p-1 dark:border-zinc-700"
  role="radiogroup"
  aria-label={label ?? t("picker.label")}
>
  {#each options as option (option.rel)}
    {@const blocked = disabled(option.rel)}
    <button
      type="button"
      role="radio"
      aria-checked={value === option.rel}
      disabled={blocked}
      class="flex w-full items-center gap-2 rounded-md py-1.5 pr-2 text-left text-sm transition-colors disabled:cursor-not-allowed disabled:opacity-40 {value ===
      option.rel
        ? 'bg-sky-100 text-sky-900 dark:bg-sky-950 dark:text-sky-100'
        : 'hover:bg-zinc-100 dark:hover:bg-zinc-800'}"
      style:padding-left="{option.depth * 16 + 8}px"
      onclick={() => (value = option.rel)}
    >
      <Icon
        name={option.rel ? "folder" : "folderOpen"}
        class="h-4 w-4 shrink-0 {option.rel ? 'text-amber-500' : 'text-sky-600'}"
      />
      <span class="min-w-0 flex-1 truncate">{option.name}</span>
      {#if value === option.rel}
        <Icon name="check" class="h-4 w-4 shrink-0" />
      {/if}
    </button>
  {/each}
</div>

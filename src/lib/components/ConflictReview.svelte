<script lang="ts">
  import type { FileConflict, Resolution } from "../api/transfer";
  import { formatModified, formatSize } from "../format";
  import { t, type MessageKey } from "../i18n/i18n.svelte";
  import { fly, slide } from "../motion";
  import { workspace } from "../stores/workspace.svelte";
  import DiffView from "./DiffView.svelte";
  import Icon from "./Icon.svelte";

  let {
    conflicts,
    sender,
    baseFolder,
    choices = $bindable(),
  }: {
    conflicts: FileConflict[];
    sender: string;
    baseFolder: string;
    choices: Record<number, Resolution>;
  } = $props();

  const actions: { value: Resolution; label: MessageKey; hint: MessageKey }[] = [
    { value: "replace", label: "conflict.replace", hint: "conflict.replaceHint" },
    { value: "keepBoth", label: "conflict.keepBoth", hint: "conflict.keepBothHint" },
    { value: "skip", label: "conflict.skip", hint: "conflict.skipHint" },
  ];

  let expanded = $state<Record<number, boolean>>({});

  function isOpen(conflict: FileConflict): boolean {
    return expanded[conflict.id] ?? conflicts.length === 1;
  }

  function toggle(conflict: FileConflict) {
    expanded[conflict.id] = !isOpen(conflict);
  }

  function choose(id: number, action: Resolution) {
    choices[id] = action;
  }

  function chooseAll(action: Resolution) {
    for (const conflict of conflicts) choices[conflict.id] = action;
  }

  function hintFor(id: number): string {
    const action = actions.find((item) => item.value === choices[id]);
    return action ? t(action.hint, { sender }) : t("conflict.chooseHint");
  }
</script>

<div class="space-y-3" data-testid="conflict-review">
  <div class="flex items-start gap-2 rounded-lg bg-amber-50 px-3 py-2.5 text-sm text-amber-900 dark:bg-amber-950/50 dark:text-amber-200">
    <Icon name="files" class="mt-0.5 h-4 w-4 shrink-0" />
    <div class="min-w-0 space-y-1">
      <p class="font-semibold" data-testid="receive-status">{t("conflict.title", { count: conflicts.length })}</p>
      <p class="text-xs">{t("conflict.intro", { sender })}</p>
    </div>
  </div>

  {#if conflicts.length > 1}
    <div class="flex flex-wrap items-center gap-1.5 text-xs" data-testid="conflict-all">
      <span class="text-zinc-500">{t("conflict.applyAll")}</span>
      {#each actions as action (action.value)}
        <button
          type="button"
          class="ot-press rounded-full border border-zinc-300 px-2.5 py-1 font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
          onclick={() => chooseAll(action.value)}
        >
          {t(action.label)}
        </button>
      {/each}
    </div>
  {/if}

  <ul class="space-y-2.5">
    {#each conflicts as conflict, index (conflict.id)}
      <li
        class="rounded-lg border border-zinc-200 p-3 dark:border-zinc-800"
        data-testid="conflict-item"
        in:fly|global={{ y: 8, duration: 220, delay: 60 + Math.min(index, 8) * 45 }}
      >
        <div class="flex items-start gap-2.5">
          <Icon name={conflict.name.toLowerCase().endsWith(".md") ? "markdown" : "file"} class="mt-0.5 h-4 w-4 shrink-0 text-sky-600" />
          <div class="min-w-0 flex-1">
            <p class="truncate text-sm font-medium">{conflict.name}</p>
            <p class="truncate text-[11px] text-zinc-500">
              {workspace.folderLabel([baseFolder, conflict.folder].filter(Boolean).join("/"))}
            </p>
            <p class="text-[11px] text-zinc-500">
              {t("conflict.sizes", {
                mine: formatSize(conflict.existingSize),
                time: formatModified(conflict.existingModified),
                theirs: formatSize(conflict.incomingSize),
              })}
            </p>
          </div>
          {#if conflict.changes.added || conflict.changes.removed}
            <div class="flex shrink-0 flex-col items-end gap-0.5 text-[11px] font-medium" data-testid="conflict-stats">
              {#if conflict.changes.added}<span class="text-emerald-600 dark:text-emerald-400">{t("conflict.added", { count: conflict.changes.added })}</span>{/if}
              {#if conflict.changes.removed}<span class="text-red-600 dark:text-red-400">{t("conflict.removed", { count: conflict.changes.removed })}</span>{/if}
            </div>
          {/if}
        </div>

        <button
          type="button"
          class="mt-2 flex items-center gap-1 text-xs font-medium text-sky-600 hover:underline"
          aria-expanded={isOpen(conflict)}
          onclick={() => toggle(conflict)}
        >
          <Icon name="chevron" class="h-3.5 w-3.5 transition-transform {isOpen(conflict) ? 'rotate-90' : ''}" />
          {isOpen(conflict) ? t("conflict.hideDiff") : t("conflict.showDiff")}
        </button>
        {#if isOpen(conflict)}
          <div class="mt-2" transition:slide>
            <DiffView changes={conflict.changes} {sender} />
          </div>
        {/if}

        <div class="mt-2.5 grid grid-cols-3 gap-1.5" role="radiogroup" aria-label={conflict.name}>
          {#each actions as action (action.value)}
            {@const selected = choices[conflict.id] === action.value}
            <button
              type="button"
              role="radio"
              aria-checked={selected}
              class="ot-press rounded-lg border px-1.5 py-2 text-xs leading-tight font-medium transition-colors {selected
                ? 'border-sky-600 bg-sky-600 text-white'
                : 'border-zinc-300 hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800'}"
              data-action={action.value}
              onclick={() => choose(conflict.id, action.value)}
            >
              {t(action.label)}
            </button>
          {/each}
        </div>
        <p class="mt-1.5 text-[11px] {choices[conflict.id] ? 'text-zinc-500' : 'text-amber-600 dark:text-amber-400'}">{hintFor(conflict.id)}</p>
      </li>
    {/each}
  </ul>
</div>

<script lang="ts" module>
  import type { DiffChanges, Resolution } from "../api/transfer";

  export interface ReviewItem {
    id: number;
    name: string;
    location: string;
    existingSize: number;
    existingModified: number;
    incomingSize: number;
    changes: DiffChanges;
    identical?: boolean;
  }

  export type ReviewMode = "receive" | "move" | "sync";
</script>

<script lang="ts">
  import { formatModified, formatSize } from "../format";
  import { t, type MessageKey } from "../i18n/i18n.svelte";
  import { fly, slide } from "../motion";
  import { workspace } from "../stores/workspace.svelte";
  import DiffView from "./DiffView.svelte";
  import Icon from "./Icon.svelte";

  let {
    items,
    mode,
    sender = "",
    choices = $bindable(),
  }: {
    items: ReviewItem[];
    mode: ReviewMode;
    sender?: string;
    choices: Record<number, Resolution>;
  } = $props();

  interface Action {
    value: Resolution;
    label: MessageKey;
    hint: MessageKey;
  }

  const receiveActions: Action[] = [
    { value: "replace", label: "conflict.replace", hint: "conflict.replaceHint" },
    { value: "keepBoth", label: "conflict.keepBoth", hint: "conflict.keepBothHint" },
    { value: "skip", label: "conflict.skip", hint: "conflict.skipHint" },
  ];
  const moveActions: Action[] = [
    { value: "replace", label: "moveConflict.replace", hint: "moveConflict.replaceHint" },
    { value: "keepBoth", label: "conflict.keepBoth", hint: "moveConflict.keepBothHint" },
    { value: "skip", label: "moveConflict.skip", hint: "moveConflict.skipHint" },
  ];
  const syncActions: Action[] = [
    { value: "replace", label: "syncConflict.useTheirs", hint: "syncConflict.useTheirsHint" },
    { value: "keepBoth", label: "conflict.keepBoth", hint: "syncConflict.keepBothHint" },
    { value: "skip", label: "conflict.skip", hint: "syncConflict.keepMineHint" },
  ];
  const removeCopy: Action = { value: "replace", label: "moveConflict.removeCopy", hint: "moveConflict.removeCopyHint" };

  const allActions = $derived(mode === "receive" ? receiveActions : mode === "sync" ? syncActions : moveActions);
  const differing = $derived(items.filter((item) => !item.identical).length);
  const text = $derived(
    mode === "sync"
      ? {
          title: t("syncConflict.title", { count: items.length }),
          intro: t("syncConflict.intro", { sender }),
          mine: t("conflict.legendMine"),
          theirs: t("conflict.legendIncoming", { sender }),
          sizes: "conflict.sizes" as MessageKey,
        }
      : mode === "receive"
      ? {
          title: t("conflict.title", { count: items.length }),
          intro: t("conflict.intro", { sender }),
          mine: t("conflict.legendMine"),
          theirs: t("conflict.legendIncoming", { sender }),
          sizes: "conflict.sizes" as MessageKey,
        }
      : {
          title: t("moveConflict.title", { count: items.length }),
          intro: t("moveConflict.intro"),
          mine: t("moveConflict.legendTarget"),
          theirs: t("moveConflict.legendMoved"),
          sizes: "moveConflict.sizes" as MessageKey,
        },
  );

  let expanded = $state<Record<number, boolean>>({});

  function actionsFor(item: ReviewItem): Action[] {
    return item.identical ? allActions.map((action) => (action.value === "replace" ? removeCopy : action)) : allActions;
  }

  function isOpen(item: ReviewItem): boolean {
    return expanded[item.id] ?? differing === 1;
  }

  function toggle(item: ReviewItem) {
    expanded[item.id] = !isOpen(item);
  }

  function chooseAll(action: Resolution) {
    for (const item of items) choices[item.id] = action;
  }

  function hintFor(item: ReviewItem): string {
    const action = actionsFor(item).find((entry) => entry.value === choices[item.id]);
    return action ? t(action.hint, { sender }) : t("conflict.chooseHint");
  }
</script>

<div class="space-y-3" data-testid="conflict-review">
  <div class="flex items-start gap-2 rounded-lg bg-amber-50 px-3 py-2.5 text-sm text-amber-900 dark:bg-amber-950/50 dark:text-amber-200">
    <Icon name="files" class="mt-0.5 h-4 w-4 shrink-0" />
    <div class="min-w-0 space-y-1">
      <p class="font-semibold" data-testid="review-title">{text.title}</p>
      <p class="text-xs">{text.intro}</p>
    </div>
  </div>

  {#if items.length > 1}
    <div class="flex flex-wrap items-center gap-1.5 text-xs" data-testid="conflict-all">
      <span class="text-zinc-500">{t("conflict.applyAll")}</span>
      {#each allActions as action (action.value)}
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
    {#each items as item, index (item.id)}
      <li
        class="rounded-lg border border-zinc-200 p-3 dark:border-zinc-800"
        data-testid="conflict-item"
        in:fly|global={{ y: 8, duration: 220, delay: 60 + Math.min(index, 8) * 45 }}
      >
        <div class="flex items-start gap-2.5">
          <Icon name={item.name.toLowerCase().endsWith(".md") ? "markdown" : "file"} class="mt-0.5 h-4 w-4 shrink-0 text-sky-600" />
          <div class="min-w-0 flex-1">
            <p class="truncate text-sm font-medium">{item.name}</p>
            <p class="truncate text-[11px] text-zinc-500">{workspace.folderLabel(item.location)}</p>
            <p class="text-[11px] text-zinc-500">
              {t(text.sizes, {
                mine: formatSize(item.existingSize),
                time: formatModified(item.existingModified),
                theirs: formatSize(item.incomingSize),
              })}
            </p>
          </div>
          {#if item.identical}
            <span class="shrink-0 rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] font-semibold text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300" data-testid="conflict-identical">
              {t("moveConflict.identical")}
            </span>
          {:else if item.changes.added || item.changes.removed}
            <div class="flex shrink-0 flex-col items-end gap-0.5 text-[11px] font-medium" data-testid="conflict-stats">
              {#if item.changes.added}<span class="text-emerald-600 dark:text-emerald-400">{t("conflict.added", { count: item.changes.added })}</span>{/if}
              {#if item.changes.removed}<span class="text-red-600 dark:text-red-400">{t("conflict.removed", { count: item.changes.removed })}</span>{/if}
            </div>
          {/if}
        </div>

        {#if !item.identical}
          <button
            type="button"
            class="mt-2 flex items-center gap-1 text-xs font-medium text-sky-600 hover:underline"
            aria-expanded={isOpen(item)}
            onclick={() => toggle(item)}
          >
            <Icon name="chevron" class="h-3.5 w-3.5 transition-transform {isOpen(item) ? 'rotate-90' : ''}" />
            {isOpen(item) ? t("conflict.hideDiff") : t("conflict.showDiff")}
          </button>
          {#if isOpen(item)}
            <div class="mt-2" transition:slide>
              <DiffView changes={item.changes} mineLabel={text.mine} theirsLabel={text.theirs} />
            </div>
          {/if}
        {/if}

        <div class="mt-2.5 grid grid-cols-3 gap-1.5" role="radiogroup" aria-label={item.name}>
          {#each actionsFor(item) as action (action.value)}
            {@const selected = choices[item.id] === action.value}
            <button
              type="button"
              role="radio"
              aria-checked={selected}
              class="ot-press rounded-lg border px-1.5 py-2 text-xs leading-tight font-medium transition-colors {selected
                ? 'border-sky-600 bg-sky-600 text-white'
                : 'border-zinc-300 hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800'}"
              data-action={action.value}
              onclick={() => (choices[item.id] = action.value)}
            >
              {t(action.label)}
            </button>
          {/each}
        </div>
        <p class="mt-1.5 text-[11px] {choices[item.id] ? 'text-zinc-500' : 'text-amber-600 dark:text-amber-400'}">{hintFor(item)}</p>
      </li>
    {/each}
  </ul>
</div>

<script lang="ts">
  import type { DiffChanges, DiffKind } from "../api/transfer";
  import { t } from "../i18n/i18n.svelte";

  let { changes, sender }: { changes: DiffChanges; sender: string } = $props();

  const rowClass: Record<DiffKind, string> = {
    same: "text-zinc-600 dark:text-zinc-400",
    added: "bg-emerald-50 text-emerald-900 dark:bg-emerald-950/50 dark:text-emerald-200",
    removed: "bg-red-50 text-red-900 dark:bg-red-950/50 dark:text-red-200",
  };
  const markClass: Record<DiffKind, string> = {
    same: "",
    added: "rounded-sm bg-emerald-200 text-inherit dark:bg-emerald-800/80",
    removed: "rounded-sm bg-red-200 text-inherit line-through decoration-red-500/60 dark:bg-red-800/80",
  };
  const sign: Record<DiffKind, string> = { same: " ", added: "+", removed: "-" };
  const empty = $derived(changes.hunks.length === 0);
</script>

<div class="space-y-1.5" data-testid="diff-view">
  <div class="flex flex-wrap gap-x-3 gap-y-1 text-[11px] text-zinc-500">
    <span class="flex items-center gap-1"><span class="h-2.5 w-2.5 rounded-sm bg-red-200 dark:bg-red-800"></span>{t("conflict.legendMine")}</span>
    <span class="flex items-center gap-1"><span class="h-2.5 w-2.5 rounded-sm bg-emerald-200 dark:bg-emerald-800"></span>{t("conflict.legendIncoming", { sender })}</span>
  </div>
  {#if empty}
    <p class="rounded-md bg-zinc-100 px-2.5 py-2 text-xs text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300">
      {changes.truncated ? t("conflict.unavailable") : t("conflict.invisible")}
    </p>
  {:else}
    <div class="max-h-72 overflow-y-auto rounded-md border border-zinc-200 font-mono text-[11px] leading-[1.15rem] dark:border-zinc-800">
      {#each changes.hunks as hunk, index (index)}
        {#if index > 0}
          <div class="border-y border-zinc-200 bg-zinc-50 text-center text-zinc-400 select-none dark:border-zinc-800 dark:bg-zinc-900" aria-hidden="true">⋯</div>
        {/if}
        {#each hunk.lines as line, row (row)}
          <div class="flex {rowClass[line.kind]}" data-kind={line.kind}>
            <span class="w-7 shrink-0 pr-1 text-right text-zinc-400 select-none">{line.old ?? ""}</span>
            <span class="w-7 shrink-0 pr-1 text-right text-zinc-400 select-none">{line.new ?? ""}</span>
            <span class="w-3.5 shrink-0 text-center font-semibold select-none" aria-hidden="true">{sign[line.kind]}</span>
            <span class="min-w-0 flex-1 pr-2 break-words whitespace-pre-wrap">{#each line.parts as part, i (i)}{#if part.mark}<mark class={markClass[line.kind]}>{part.text}</mark>{:else}{part.text}{/if}{/each}{#if line.parts.length === 0}{" "}{/if}</span>
          </div>
        {/each}
      {/each}
    </div>
    {#if changes.truncated}
      <p class="text-[11px] text-zinc-500">{t("conflict.truncated")}</p>
    {/if}
  {/if}
</div>

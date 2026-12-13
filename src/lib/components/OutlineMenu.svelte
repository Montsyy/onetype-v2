<script lang="ts">
  import { outlineOf, scrollEditorTo, scrollPreviewTo, type OutlineItem } from "../editor/outline";
  import { t } from "../i18n/i18n.svelte";
  import { fade, pop } from "../motion";
  import type { ViewMode } from "../stores/settings.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import Icon from "./Icon.svelte";

  let {
    open = $bindable(false),
    mode,
    button = true,
  }: { open?: boolean; mode: ViewMode; button?: boolean } = $props();

  const items = $derived(open ? outlineOf(workspace.content) : []);
  const baseLevel = $derived(items.reduce((min, item) => Math.min(min, item.level), 6));

  function jump(item: OutlineItem) {
    open = false;
    const total = items.length;
    if (mode === "preview") {
      scrollPreviewTo(item, total, true);
      return;
    }
    scrollEditorTo(item.from, window.matchMedia("(pointer: fine)").matches);
    if (mode === "split") setTimeout(() => scrollPreviewTo(item, total, false), 160);
  }

  function onwindowclick(event: MouseEvent) {
    const target = event.target as HTMLElement;
    if (open && !target.closest("[data-outline]") && !target.closest("[data-outline-trigger]")) open = false;
  }

  function onkeydown(event: KeyboardEvent) {
    if (open && event.key === "Escape") open = false;
  }
</script>

<svelte:window onclick={onwindowclick} {onkeydown} />

<div class={button ? "relative" : "contents"} data-outline>
  {#if button}
    <button
      type="button"
      class="ot-press rounded-md p-2 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800 {open ? 'bg-zinc-100 dark:bg-zinc-800' : ''}"
      aria-label={t("outline.title")}
      aria-expanded={open}
      title={t("outline.title")}
      onclick={() => (open = !open)}
    >
      <Icon name="toc" class="h-[18px] w-[18px]" />
    </button>
  {/if}

  {#if open}
    <div
      class="absolute top-full z-40 mt-2 flex {button ? 'right-0' : 'right-2'} max-h-[min(30rem,calc(100dvh-4.5rem))] w-72 max-w-[calc(100vw-1rem)] origin-top-right flex-col overflow-hidden rounded-xl border border-zinc-200 bg-white text-sm shadow-xl dark:border-zinc-700 dark:bg-zinc-900"
      role="dialog"
      aria-label={t("outline.title")}
      data-testid="outline"
      in:pop={{ duration: 170, y: -6, start: 0.94 }}
      out:fade={{ duration: 120 }}
    >
      <p class="flex shrink-0 items-center gap-1.5 border-b border-zinc-200 px-3 py-2 text-xs font-medium text-zinc-500 dark:border-zinc-800">
        <Icon name="toc" class="h-3.5 w-3.5" />
        {t("outline.title")}
        {#if items.length > 0}<span class="ml-auto tabular-nums">{items.length}</span>{/if}
      </p>
      {#if items.length === 0}
        <p class="px-3 py-4 text-zinc-500">{t("outline.empty")}</p>
      {:else}
        <ul class="min-h-0 overflow-y-auto py-1">
          {#each items as item (item.from)}
            <li>
              <button
                type="button"
                class="flex w-full items-baseline gap-2 py-1.5 pr-3 text-left transition-colors hover:bg-zinc-100 dark:hover:bg-zinc-800 {item.level ===
                baseLevel
                  ? 'font-medium text-zinc-800 dark:text-zinc-100'
                  : 'text-zinc-600 dark:text-zinc-300'}"
                style:padding-left="{(item.level - baseLevel) * 14 + 12}px"
                onclick={() => jump(item)}
              >
                <span class="shrink-0 text-[10px] font-semibold text-zinc-400 tabular-nums">H{item.level}</span>
                <span class="min-w-0 truncate">{item.text || t("outline.untitled")}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
</div>

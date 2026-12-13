<script lang="ts">
  import { t } from "../i18n/i18n.svelte";
  import { fade, pop } from "../motion";
  import Icon, { type IconName } from "./Icon.svelte";

  let {
    outline = false,
    busy = false,
    onoutline,
    onprint,
    onexport,
    onhistory,
    favorite = null,
    onfavorite,
  }: {
    outline?: boolean;
    busy?: boolean;
    onoutline: () => void;
    onprint: () => void;
    onexport: () => void;
    onhistory?: () => void;
    favorite?: boolean | null;
    onfavorite?: () => void;
  } = $props();

  let open = $state(false);

  function choose(action: () => void) {
    open = false;
    action();
  }

  function onwindowclick(event: MouseEvent) {
    if (open && !(event.target as HTMLElement).closest("[data-note-actions]")) open = false;
  }

  function onkeydown(event: KeyboardEvent) {
    if (open && event.key === "Escape") open = false;
  }
</script>

<svelte:window onclick={onwindowclick} {onkeydown} />

{#snippet item(icon: IconName, label: string, action: () => void, trigger = false)}
  <button
    type="button"
    role="menuitem"
    class="flex w-full items-center gap-2.5 px-3 py-2 text-left text-sm transition-colors hover:bg-zinc-100 disabled:opacity-50 dark:hover:bg-zinc-800"
    data-outline-trigger={trigger ? "" : undefined}
    disabled={busy}
    onclick={() => choose(action)}
  >
    <Icon name={icon} class="h-4 w-4 shrink-0 text-zinc-500" />
    {label}
  </button>
{/snippet}

<div class="relative" data-note-actions>
  <button
    type="button"
    class="ot-press rounded-md p-2 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800 {open ? 'bg-zinc-100 dark:bg-zinc-800' : ''}"
    aria-label={t("note.actions")}
    aria-haspopup="menu"
    aria-expanded={open}
    title={t("note.actions")}
    onclick={() => (open = !open)}
  >
    <Icon name="more" class="h-[18px] w-[18px] {busy ? 'animate-pulse' : ''}" />
  </button>

  {#if open}
    <div
      class="absolute top-full right-0 z-40 mt-2 w-60 origin-top-right overflow-hidden rounded-xl border border-zinc-200 bg-white py-1 shadow-xl dark:border-zinc-700 dark:bg-zinc-900"
      role="menu"
      aria-label={t("note.actions")}
      in:pop={{ duration: 160, y: -6, start: 0.94 }}
      out:fade={{ duration: 100 }}
    >
      {#if outline}
        {@render item("toc", t("outline.title"), onoutline, true)}
      {/if}
      {#if onfavorite && favorite !== null}
        {@render item("star", favorite ? t("favorites.remove") : t("favorites.add"), onfavorite)}
      {/if}
      {#if onhistory}
        {@render item("clock", t("history.open"), onhistory)}
      {/if}
      {@render item("printer", t("note.print"), onprint)}
      {@render item("export", t("note.exportHtml"), onexport)}
    </div>
  {/if}
</div>

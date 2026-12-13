<script lang="ts">
  import { untrack } from "svelte";
  import { NoteEditor } from "../editor/codemirror";
  import { runFormat, type FormatAction } from "../editor/commands";
  import { settings } from "../stores/settings.svelte";
  import { themeState } from "../stores/theme.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  let { onscroll }: { onscroll?: (ratio: number) => void } = $props();

  type ToolbarItem = { action: FormatAction; icon: IconName; label: string } | "divider";

  const markdownTools: ToolbarItem[] = [
    { action: "heading", icon: "heading", label: "Judul" },
    { action: "bold", icon: "bold", label: "Tebal (Ctrl+B)" },
    { action: "italic", icon: "italic", label: "Miring (Ctrl+I)" },
    { action: "strike", icon: "strike", label: "Coret" },
    { action: "code", icon: "code", label: "Kode" },
    { action: "link", icon: "link", label: "Tautan (Ctrl+K)" },
    "divider",
    { action: "bullet", icon: "list", label: "Daftar" },
    { action: "ordered", icon: "ordered", label: "Daftar bernomor" },
    { action: "task", icon: "task", label: "Checklist" },
    { action: "quote", icon: "quote", label: "Kutipan" },
    "divider",
  ];

  const commonTools: ToolbarItem[] = [
    { action: "undo", icon: "undo", label: "Urungkan (Ctrl+Z)" },
    { action: "redo", icon: "redo", label: "Ulangi (Ctrl+Y)" },
    { action: "search", icon: "search", label: "Cari & ganti (Ctrl+F)" },
  ];

  let host: HTMLDivElement;
  let editor = $state.raw<NoteEditor | null>(null);
  let line = $state(1);
  let column = $state(1);
  let loadedVersion = untrack(() => workspace.docVersion);

  const kind = $derived(workspace.active?.kind ?? "txt");
  const tools = $derived(kind === "md" ? [...markdownTools, ...commonTools] : commonTools);
  const words = $derived(workspace.content.match(/\S+/g)?.length ?? 0);
  const characters = $derived(workspace.content.length);

  $effect(() => {
    const instance = new NoteEditor(
      host,
      untrack(() => workspace.content),
      {
        kind: untrack(() => kind),
        dark: untrack(() => themeState.dark),
        lineNumbers: untrack(() => settings.lineNumbers),
      },
      {
        onChange: (text) => workspace.update(text),
        onCursor: (l, c) => {
          line = l;
          column = c;
        },
        onScroll: (ratio) => onscroll?.(ratio),
      },
    );
    editor = instance;
    return () => {
      instance.destroy();
      editor = null;
    };
  });

  $effect(() => {
    const version = workspace.docVersion;
    if (!editor || version === loadedVersion) return;
    loadedVersion = version;
    editor.load(
      untrack(() => workspace.content),
      untrack(() => kind),
    );
  });

  $effect(() => editor?.setKind(kind));
  $effect(() => editor?.setDark(themeState.dark));
  $effect(() => editor?.setLineNumbers(settings.lineNumbers));

  function run(action: FormatAction) {
    if (editor) runFormat(editor.view, action);
  }
</script>

<div class="flex h-full min-h-0 flex-col">
  <div
    class="order-last flex shrink-0 items-center gap-1 border-t border-zinc-200 bg-zinc-50/80 px-2 py-1 md:order-first md:border-t-0 md:border-b dark:border-zinc-800 dark:bg-zinc-900/60"
  >
    <div class="no-scrollbar flex min-w-0 flex-1 items-center gap-0.5 overflow-x-auto" role="toolbar" aria-label="Format teks">
      {#each tools as item, index (typeof item === "string" ? `divider-${index}` : item.action)}
        {#if item === "divider"}
          <span class="mx-1 h-5 w-px shrink-0 bg-zinc-300 dark:bg-zinc-700"></span>
        {:else}
          <button
            type="button"
            class="shrink-0 rounded-md p-2 text-zinc-600 hover:bg-zinc-200 active:bg-zinc-300 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:active:bg-zinc-700"
            title={item.label}
            aria-label={item.label}
            onpointerdown={(event) => event.preventDefault()}
            onclick={() => run(item.action)}
          >
            <Icon name={item.icon} class="h-[18px] w-[18px]" />
          </button>
        {/if}
      {/each}
    </div>
    <span class="hidden shrink-0 px-2 text-xs text-zinc-500 tabular-nums sm:inline">
      Ln {line}, Kol {column} · {words} kata · {characters} karakter
    </span>
    <span class="shrink-0 px-1 text-[11px] text-zinc-500 tabular-nums sm:hidden">{words} kata</span>
  </div>
  <div bind:this={host} class="min-h-0 flex-1"></div>
</div>

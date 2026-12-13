<script lang="ts" module>
  import type { FolderEntry, NoteEntry } from "../api/notes";

  export type MoveTarget = { kind: "note"; note: NoteEntry } | { kind: "folder"; folder: FolderEntry };
</script>

<script lang="ts">
  import { canImportDownloads } from "../api/importer";
  import { isRelInside } from "../api/notes";
  import { errorMessage } from "../errors";
  import { formatModified, formatSize } from "../format";
  import { importer } from "../stores/importer.svelte";
  import { settings } from "../stores/settings.svelte";
  import { confirmation } from "../stores/confirm.svelte";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  let {
    oncreate,
    oncreatefolder,
    onrename,
    onrenamefolder,
    onmove,
    onsend,
    onreceive,
    onopened,
    onchangefolder,
  }: {
    oncreate: (folder: string) => void;
    oncreatefolder: (parent: string) => void;
    onrename: (note: NoteEntry) => void;
    onrenamefolder: (folder: FolderEntry) => void;
    onmove: (target: MoveTarget) => void;
    onsend: (paths: string[]) => void;
    onreceive: () => void;
    onopened: () => void;
    onchangefolder: () => void;
  } = $props();

  let menuFor = $state<string | null>(null);

  const searching = $derived(workspace.query.trim().length > 0);
  const isEmpty = $derived(workspace.notes.length === 0 && workspace.folders.length === 0);

  async function open(note: NoteEntry) {
    menuFor = null;
    if (await workspace.open(note)) onopened();
  }

  function toggleFolder(folder: FolderEntry) {
    menuFor = null;
    const expanded = workspace.expanded.has(folder.rel);
    if (expanded && workspace.currentFolder !== folder.rel) {
      workspace.selectFolder(folder.rel);
      return;
    }
    workspace.selectFolder(folder.rel);
    void workspace.setExpanded(folder.rel, !expanded);
  }

  function act(action: () => void) {
    return () => {
      menuFor = null;
      action();
    };
  }

  async function confirmDelete(note: NoteEntry) {
    menuFor = null;
    const confirmed = await confirmation.ask({
      title: "Hapus file",
      message: `Hapus "${note.name}"? File akan dihapus permanen dari folder.`,
      confirmLabel: "Hapus",
      danger: true,
    });
    if (!confirmed) return;
    try {
      await workspace.remove(note);
      toasts.show(`"${note.name}" dihapus.`);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    }
  }

  async function confirmDeleteFolder(folder: FolderEntry) {
    menuFor = null;
    const count = workspace.folderCounts.get(folder.rel) ?? 0;
    const detail = count > 0 ? ` beserta ${count} file catatan di dalamnya` : "";
    const confirmed = await confirmation.ask({
      title: "Hapus folder",
      message: `Hapus folder "${folder.name}"${detail}? Seluruh isi folder akan dihapus permanen.`,
      confirmLabel: "Hapus",
      danger: true,
    });
    if (!confirmed) return;
    try {
      await workspace.deleteFolder(folder);
      toasts.show(`Folder "${folder.name}" dihapus.`);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    }
  }

  function sendFolder(folder: FolderEntry) {
    const paths = workspace.notes.filter((note) => isRelInside(note.folder, folder.rel)).map((note) => note.path);
    if (paths.length === 0) {
      toasts.show("Folder ini belum berisi file .md atau .txt.");
      return;
    }
    onsend(paths);
  }

  function toggleSort() {
    void settings.update("sortMode", settings.sortMode === "modified" ? "name" : "modified");
  }

  function onwindowclick(event: MouseEvent) {
    if (menuFor && !(event.target as HTMLElement).closest("[data-note-menu]")) menuFor = null;
  }
</script>

<svelte:window onclick={onwindowclick} />

{#snippet menuButton(key: string, label: string)}
  <button
    type="button"
    data-note-menu
    class="mr-1 rounded-md p-2 text-zinc-500 hover:bg-zinc-300/60 md:opacity-0 md:group-hover:opacity-100 md:focus:opacity-100 dark:hover:bg-zinc-700 {menuFor ===
    key
      ? 'md:opacity-100'
      : ''}"
    aria-label="Aksi untuk {label}"
    onclick={() => (menuFor = menuFor === key ? null : key)}
  >
    <Icon name="more" class="h-4 w-4" />
  </button>
{/snippet}

{#snippet menuItem(icon: IconName, label: string, action: () => void, danger = false)}
  <button
    type="button"
    class="flex w-full items-center gap-2 px-3 py-2 text-left text-sm {danger
      ? 'text-red-600 hover:bg-red-50 dark:hover:bg-red-950'
      : 'hover:bg-zinc-100 dark:hover:bg-zinc-800'}"
    onclick={action}
  >
    <Icon name={icon} class="h-4 w-4 shrink-0" />
    {label}
  </button>
{/snippet}

{#snippet noteRow(note: NoteEntry, depth: number, showFolder: boolean)}
  {@const isActive = workspace.active?.path === note.path}
  {@const key = `n:${note.path}`}
  <li class="relative" role="treeitem" aria-selected={isActive}>
    <div
      class="group flex items-center rounded-lg {isActive
        ? 'bg-sky-100 text-sky-900 dark:bg-sky-950 dark:text-sky-100'
        : 'hover:bg-zinc-200/60 dark:hover:bg-zinc-800/70'}"
    >
      <button
        type="button"
        class="flex min-w-0 flex-1 items-center gap-2.5 py-2 pr-2 text-left"
        style:padding-left="{depth * 16 + 10}px"
        onclick={() => open(note)}
      >
        <Icon
          name={note.kind === "md" ? "markdown" : "file"}
          class="h-4 w-4 shrink-0 {note.kind === 'md' ? 'text-sky-600' : 'text-zinc-500'}"
        />
        <span class="min-w-0 flex-1">
          <span class="block truncate text-sm">{note.name}</span>
          <span class="block truncate text-[11px] text-zinc-500">
            {#if showFolder && note.folder}{workspace.folderLabel(note.folder)} · {/if}{formatModified(note.modified)} · {formatSize(
              note.size,
            )}
            {#if isActive && workspace.dirty}<span class="text-amber-600"> · belum tersimpan</span>{/if}
          </span>
        </span>
      </button>
      {@render menuButton(key, note.name)}
    </div>

    {#if menuFor === key}
      <div
        data-note-menu
        class="absolute top-full right-2 z-30 mt-1 w-44 overflow-hidden rounded-lg border border-zinc-200 bg-white py-1 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
      >
        {@render menuItem("pencil", "Ganti nama", act(() => onrename(note)))}
        {@render menuItem("move", "Pindahkan", act(() => onmove({ kind: "note", note })))}
        {@render menuItem("send", "Kirim via LAN", act(() => onsend([note.path])))}
        {@render menuItem("trash", "Hapus", () => confirmDelete(note), true)}
      </div>
    {/if}
  </li>
{/snippet}

{#snippet folderRow(folder: FolderEntry, depth: number)}
  {@const expanded = workspace.expanded.has(folder.rel)}
  {@const selected = workspace.currentFolder === folder.rel}
  {@const key = `f:${folder.rel}`}
  <li class="relative" role="treeitem" aria-expanded={expanded} aria-selected={selected}>
    <div
      class="group flex items-center rounded-lg {selected
        ? 'bg-zinc-200/80 dark:bg-zinc-800'
        : 'hover:bg-zinc-200/60 dark:hover:bg-zinc-800/70'}"
    >
      <button
        type="button"
        class="flex min-w-0 flex-1 items-center gap-1.5 py-2 pr-2 text-left"
        style:padding-left="{depth * 16 + 2}px"
        title={folder.rel}
        onclick={() => toggleFolder(folder)}
      >
        <Icon name="chevron" class="h-3.5 w-3.5 shrink-0 text-zinc-400 transition-transform {expanded ? 'rotate-90' : ''}" />
        <Icon name={expanded ? "folderOpen" : "folder"} class="h-4 w-4 shrink-0 text-amber-500" />
        <span class="min-w-0 flex-1 truncate text-sm font-medium">{folder.name}</span>
        <span class="shrink-0 text-[11px] text-zinc-400 tabular-nums">{workspace.folderCounts.get(folder.rel) ?? 0}</span>
      </button>
      {@render menuButton(key, folder.name)}
    </div>

    {#if menuFor === key}
      <div
        data-note-menu
        class="absolute top-full right-2 z-30 mt-1 w-52 overflow-hidden rounded-lg border border-zinc-200 bg-white py-1 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
      >
        {@render menuItem("plus", "File baru di sini", act(() => oncreate(folder.rel)))}
        {@render menuItem("folderPlus", "Subfolder baru", act(() => oncreatefolder(folder.rel)))}
        {@render menuItem("pencil", "Ganti nama", act(() => onrenamefolder(folder)))}
        {@render menuItem("move", "Pindahkan", act(() => onmove({ kind: "folder", folder })))}
        {@render menuItem("send", "Kirim isi folder", act(() => sendFolder(folder)))}
        {@render menuItem("trash", "Hapus folder", () => confirmDeleteFolder(folder), true)}
      </div>
    {/if}
  </li>
{/snippet}

{#snippet branch(rel: string, depth: number)}
  {#each workspace.folderChildren.get(rel) ?? [] as folder (folder.rel)}
    {@render folderRow(folder, depth)}
    {#if workspace.expanded.has(folder.rel)}
      {@render branch(folder.rel, depth + 1)}
      {#if !workspace.folderChildren.get(folder.rel)?.length && !workspace.noteChildren.get(folder.rel)?.length}
        <li class="py-1.5 text-xs text-zinc-400 italic" style:padding-left="{(depth + 1) * 16 + 10}px">Folder kosong</li>
      {/if}
    {/if}
  {/each}
  {#each workspace.noteChildren.get(rel) ?? [] as note (note.path)}
    {@render noteRow(note, depth, false)}
  {/each}
{/snippet}

<div class="flex h-full flex-col">
  <div class="flex items-center gap-1 border-b border-zinc-200 px-3 py-2 dark:border-zinc-800">
    <button
      type="button"
      class="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1.5 text-left hover:bg-zinc-200/60 dark:hover:bg-zinc-800"
      title={workspace.dir?.path}
      onclick={onchangefolder}
    >
      <Icon name="folder" class="h-4 w-4 shrink-0 text-sky-600" />
      <span class="truncate text-sm font-medium">{workspace.dir?.name ?? "Folder"}</span>
    </button>
    <button
      type="button"
      class="rounded-md p-2 text-zinc-500 hover:bg-zinc-200/60 dark:hover:bg-zinc-800"
      aria-label="Muat ulang daftar file"
      title="Muat ulang"
      onclick={() => workspace.refresh()}
    >
      <Icon name="refresh" class="h-4 w-4 {workspace.loading ? 'animate-spin' : ''}" />
    </button>
  </div>

  <div class="space-y-2 px-3 py-3">
    <div class="relative">
      <Icon name="search" class="pointer-events-none absolute top-1/2 left-2.5 h-4 w-4 -translate-y-1/2 text-zinc-400" />
      <input
        type="search"
        bind:value={workspace.query}
        placeholder="Cari file..."
        class="w-full rounded-lg border border-zinc-200 bg-white py-1.5 pr-3 pl-8 text-sm outline-none focus:border-sky-500 dark:border-zinc-800 dark:bg-zinc-950"
      />
    </div>
    <div class="flex gap-2">
      <button
        type="button"
        class="flex flex-1 items-center justify-center gap-1.5 rounded-lg bg-sky-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-sky-700"
        onclick={() => oncreate(workspace.currentFolder)}
      >
        <Icon name="plus" class="h-4 w-4" />
        File baru
      </button>
      <button
        type="button"
        class="flex items-center rounded-lg border border-zinc-200 px-2.5 py-1.5 text-zinc-600 hover:bg-zinc-100 dark:border-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-800"
        aria-label="Folder baru"
        title="Folder baru"
        onclick={() => oncreatefolder(workspace.currentFolder)}
      >
        <Icon name="folderPlus" class="h-4 w-4" />
      </button>
      <button
        type="button"
        class="flex items-center gap-1.5 rounded-lg border border-zinc-200 px-2.5 py-1.5 text-xs text-zinc-600 hover:bg-zinc-100 dark:border-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-800"
        title="Ubah urutan"
        onclick={toggleSort}
      >
        <Icon name="sort" class="h-4 w-4" />
        {settings.sortMode === "modified" ? "Terbaru" : "Nama"}
      </button>
    </div>
    <div class="flex gap-2">
      <button
        type="button"
        class="flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-zinc-200 px-3 py-1.5 text-sm text-zinc-700 hover:bg-zinc-100 dark:border-zinc-800 dark:text-zinc-300 dark:hover:bg-zinc-800"
        onclick={() => onsend(workspace.active ? [workspace.active.path] : [])}
      >
        <Icon name="send" class="h-4 w-4" />
        Kirim
      </button>
      <button
        type="button"
        class="flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-zinc-200 px-3 py-1.5 text-sm text-zinc-700 hover:bg-zinc-100 dark:border-zinc-800 dark:text-zinc-300 dark:hover:bg-zinc-800"
        onclick={onreceive}
      >
        <Icon name="inbox" class="h-4 w-4" />
        Terima
      </button>
    </div>
    {#if canImportDownloads}
      <button
        type="button"
        class="flex w-full items-center justify-center gap-1.5 rounded-lg border border-dashed border-zinc-300 px-3 py-1.5 text-sm text-zinc-700 hover:bg-zinc-100 disabled:opacity-60 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
        disabled={importer.running}
        onclick={() => importer.run(true)}
      >
        <Icon name="download" class="h-4 w-4 {importer.running ? 'animate-pulse' : ''}" />
        {importer.running ? "Memindai Download..." : "Scan Download"}
      </button>
    {/if}
    {#if workspace.currentFolder}
      <div class="flex items-center gap-1.5 rounded-md bg-amber-50 px-2 py-1 text-xs text-amber-800 dark:bg-amber-950/40 dark:text-amber-300">
        <Icon name="folderOpen" class="h-3.5 w-3.5 shrink-0" />
        <span class="min-w-0 flex-1 truncate" title={workspace.currentFolder}>
          File baru masuk ke <strong>{workspace.folderLabel(workspace.currentFolder)}</strong>
        </span>
        <button
          type="button"
          class="rounded p-0.5 hover:bg-amber-100 dark:hover:bg-amber-900"
          aria-label="Kembali ke folder utama"
          title="Kembali ke folder utama"
          onclick={() => workspace.selectFolder("")}
        >
          <Icon name="x" class="h-3.5 w-3.5" />
        </button>
      </div>
    {/if}
  </div>

  <ul class="min-h-0 flex-1 overflow-y-auto px-2 pb-4" role="tree" aria-label="Daftar file">
    {#if searching}
      {#each workspace.visibleNotes as note (note.path)}
        {@render noteRow(note, 0, true)}
      {:else}
        <li class="px-3 py-8 text-center text-sm text-zinc-500">Tidak ada file yang cocok.</li>
      {/each}
    {:else if isEmpty}
      <li class="px-3 py-8 text-center text-sm text-zinc-500">
        {workspace.loading ? "Memuat..." : "Belum ada file .md atau .txt di folder ini."}
      </li>
    {:else}
      {@render branch("", 0)}
    {/if}
  </ul>
</div>

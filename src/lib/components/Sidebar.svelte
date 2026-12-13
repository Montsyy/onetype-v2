<script lang="ts">
  import { ask } from "@tauri-apps/plugin-dialog";
  import type { NoteEntry } from "../api/notes";
  import { errorMessage } from "../errors";
  import { formatModified, formatSize } from "../format";
  import { settings } from "../stores/settings.svelte";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import Icon from "./Icon.svelte";

  let {
    oncreate,
    onrename,
    onopened,
    onchangefolder,
  }: {
    oncreate: () => void;
    onrename: (note: NoteEntry) => void;
    onopened: () => void;
    onchangefolder: () => void;
  } = $props();

  let menuFor = $state<string | null>(null);

  async function open(note: NoteEntry) {
    menuFor = null;
    if (await workspace.open(note)) onopened();
  }

  async function confirmDelete(note: NoteEntry) {
    menuFor = null;
    const confirmed = await ask(`Hapus "${note.name}"? File akan dihapus permanen dari folder.`, {
      title: "Hapus file",
      kind: "warning",
      okLabel: "Hapus",
      cancelLabel: "Batal",
    });
    if (!confirmed) return;
    try {
      await workspace.remove(note);
      toasts.show(`"${note.name}" dihapus.`);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    }
  }

  function toggleSort() {
    void settings.update("sortMode", settings.sortMode === "modified" ? "name" : "modified");
  }

  function onwindowclick(event: MouseEvent) {
    if (menuFor && !(event.target as HTMLElement).closest("[data-note-menu]")) menuFor = null;
  }
</script>

<svelte:window onclick={onwindowclick} />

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
        onclick={oncreate}
      >
        <Icon name="plus" class="h-4 w-4" />
        File baru
      </button>
      <button
        type="button"
        class="flex items-center gap-1.5 rounded-lg border border-zinc-200 px-3 py-1.5 text-xs text-zinc-600 hover:bg-zinc-100 dark:border-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-800"
        title="Ubah urutan"
        onclick={toggleSort}
      >
        <Icon name="sort" class="h-4 w-4" />
        {settings.sortMode === "modified" ? "Terbaru" : "Nama"}
      </button>
    </div>
  </div>

  <ul class="min-h-0 flex-1 overflow-y-auto px-2 pb-4">
    {#each workspace.visibleNotes as note (note.path)}
      {@const isActive = workspace.active?.path === note.path}
      <li class="relative">
        <div
          class="group flex items-center rounded-lg {isActive
            ? 'bg-sky-100 text-sky-900 dark:bg-sky-950 dark:text-sky-100'
            : 'hover:bg-zinc-200/60 dark:hover:bg-zinc-800/70'}"
        >
          <button type="button" class="flex min-w-0 flex-1 items-center gap-2.5 px-2.5 py-2 text-left" onclick={() => open(note)}>
            <Icon
              name={note.kind === "md" ? "markdown" : "file"}
              class="h-4 w-4 shrink-0 {note.kind === 'md' ? 'text-sky-600' : 'text-zinc-500'}"
            />
            <span class="min-w-0 flex-1">
              <span class="block truncate text-sm">{note.name}</span>
              <span class="block text-[11px] text-zinc-500">
                {formatModified(note.modified)} · {formatSize(note.size)}
                {#if isActive && workspace.dirty}<span class="text-amber-600"> · belum tersimpan</span>{/if}
              </span>
            </span>
          </button>
          <button
            type="button"
            data-note-menu
            class="mr-1 rounded-md p-2 text-zinc-500 hover:bg-zinc-300/60 md:opacity-0 md:group-hover:opacity-100 md:focus:opacity-100 dark:hover:bg-zinc-700 {menuFor ===
            note.path
              ? 'md:opacity-100'
              : ''}"
            aria-label="Aksi untuk {note.name}"
            onclick={() => (menuFor = menuFor === note.path ? null : note.path)}
          >
            <Icon name="more" class="h-4 w-4" />
          </button>
        </div>

        {#if menuFor === note.path}
          <div
            data-note-menu
            class="absolute top-full right-2 z-30 mt-1 w-40 overflow-hidden rounded-lg border border-zinc-200 bg-white py-1 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
          >
            <button
              type="button"
              class="flex w-full items-center gap-2 px-3 py-2 text-sm hover:bg-zinc-100 dark:hover:bg-zinc-800"
              onclick={() => {
                menuFor = null;
                onrename(note);
              }}
            >
              <Icon name="pencil" class="h-4 w-4" /> Ganti nama
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 px-3 py-2 text-sm text-red-600 hover:bg-red-50 dark:hover:bg-red-950"
              onclick={() => confirmDelete(note)}
            >
              <Icon name="trash" class="h-4 w-4" /> Hapus
            </button>
          </div>
        {/if}
      </li>
    {:else}
      <li class="px-3 py-8 text-center text-sm text-zinc-500">
        {#if workspace.loading}
          Memuat...
        {:else if workspace.query}
          Tidak ada file yang cocok.
        {:else}
          Belum ada file .md atau .txt di folder ini.
        {/if}
      </li>
    {/each}
  </ul>
</div>

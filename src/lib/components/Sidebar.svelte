<script lang="ts" module>
  import type { FolderEntry, NoteEntry } from "../api/notes";

  export type MoveTarget = { kind: "note"; note: NoteEntry } | { kind: "folder"; folder: FolderEntry };
</script>

<script lang="ts">
  import { isRelInside } from "../api/notes";
  import { errorMessage } from "../errors";
  import { formatModified, formatSize } from "../format";
  import { moveItem } from "../moveFlow";
  import { t } from "../i18n/i18n.svelte";
  import { fade, pop, scale, slide } from "../motion";
  import { settings } from "../stores/settings.svelte";
  import { confirmation } from "../stores/confirm.svelte";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import { jump } from "../stores/jump.svelte";
  import { searchNotes, type LineMatch, type SearchHit } from "../api/search";
  import Icon, { type IconName } from "./Icon.svelte";
  import { dragName, dragSource, TreeDrag, type DragItem } from "./treeDrag.svelte";
  import { dragOut, pickAndImport } from "../intakeFlow";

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

  const searching = $derived(workspace.query.trim().length > 0 || workspace.tagFilter !== null);
  const nameQuery = $derived(workspace.query.trim().length > 0);
  let tagsExpanded = $state(false);
  const TAG_LIMIT = 8;
  const shownTags = $derived(tagsExpanded ? workspace.allTags : workspace.allTags.slice(0, TAG_LIMIT));

  async function toggleFavorite(note: NoteEntry) {
    menuFor = null;
    const on = await workspace.toggleFavorite(note);
    toasts.show(t(on ? "favorites.added" : "favorites.removed", { name: note.name }));
  }
  let contentHits = $state<SearchHit[]>([]);
  let contentTruncated = $state(false);
  let contentLoading = $state(false);
  let searchTicket = 0;

  $effect(() => {
    const query = workspace.query.trim();
    void workspace.notes;
    const ticket = ++searchTicket;
    if (query.length < 2) {
      contentHits = [];
      contentTruncated = false;
      contentLoading = false;
      return;
    }
    contentLoading = true;
    const timer = setTimeout(() => {
      searchNotes(query)
        .then((result) => {
          if (ticket !== searchTicket) return;
          contentHits = result.hits;
          contentTruncated = result.truncated;
        })
        .catch(() => {
          if (ticket !== searchTicket) return;
          contentHits = [];
          contentTruncated = false;
        })
        .finally(() => {
          if (ticket === searchTicket) contentLoading = false;
        });
    }, 250);
    return () => clearTimeout(timer);
  });

  async function openMatch(hit: SearchHit, match: LineMatch | null) {
    menuFor = null;
    const note = workspace.notes.find((item) => item.path === hit.path);
    if (!note) return;
    if (!(await workspace.open(note))) return;
    if (match) {
      if (settings.viewMode === "preview") void settings.update("viewMode", "edit");
      jump.to({ path: hit.path, line: match.line, column: match.column, length: Array.from(match.matched).length });
    }
    onopened();
  }
  const isEmpty = $derived(workspace.notes.length === 0 && workspace.folders.length === 0);
  const rootFolders = $derived(workspace.folderChildren.get("") ?? []);
  const rootNotes = $derived(workspace.noteChildren.get("") ?? []);
  const rootCollapsed = $derived(settings.rootNotesCollapsed);
  const rootSelected = $derived(workspace.currentFolder === "");

  const drag = new TreeDrag({
    enabled: () => !searching,
    resolve: (key) => {
      if (key.startsWith("n:")) {
        const note = workspace.notes.find((item) => item.path === key.slice(2));
        return note ? { kind: "note", note } : null;
      }
      const folder = workspace.folders.find((item) => item.rel === key.slice(2));
      return folder ? { kind: "folder", folder } : null;
    },
    drop: (item, target) => void dropTo(item, target),
    expand: (rel) => void workspace.setExpanded(rel, true),
    start: () => (menuFor = null),
    exportOut: (item) => (item.kind === "note" && !item.note.external ? dragOut(item.note.path) : false),
  });

  const ghostLeft = $derived(Math.max(8, drag.x + (drag.touch ? -24 : 14)));
  const ghostTop = $derived(Math.max(8, drag.y + (drag.touch ? -76 : 14)));

  function isDragged(key: string): boolean {
    const item = drag.item;
    if (!item) return false;
    return item.kind === "note" ? key === `n:${item.note.path}` : key === `f:${item.folder.rel}`;
  }

  async function dropTo(item: DragItem, target: string) {
    try {
      await moveItem(item, target);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    }
  }

  const dropHighlight = "bg-sky-50 ring-2 ring-sky-400 dark:bg-sky-950/50 dark:ring-sky-500";

  async function open(note: NoteEntry) {
    menuFor = null;
    if (await workspace.open(note)) onopened();
  }

  function toggleFolder(folder: FolderEntry) {
    menuFor = null;
    workspace.selectFolder(folder.rel);
    void workspace.setExpanded(folder.rel, !workspace.expanded.has(folder.rel));
  }

  function toggleRootNotes() {
    menuFor = null;
    workspace.selectFolder("");
    void settings.update("rootNotesCollapsed", !settings.rootNotesCollapsed);
  }

  function act(action: () => void) {
    return () => {
      menuFor = null;
      action();
    };
  }

  function undoAction(id: string) {
    return {
      label: t("toast.undo"),
      run: () => {
        workspace.restore(id).catch((error) => toasts.show(errorMessage(error), "error"));
      },
    };
  }

  async function confirmDelete(note: NoteEntry) {
    menuFor = null;
    const confirmed = await confirmation.ask({
      title: t("confirm.deleteFileTitle"),
      message: t("confirm.deleteFileMessage", { name: note.name }),
      confirmLabel: t("common.delete"),
      danger: true,
    });
    if (!confirmed) return;
    try {
      const item = await workspace.remove(note);
      toasts.show(t("toast.fileDeleted", { name: note.name }), "info", 6000, undoAction(item.id));
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    }
  }

  async function confirmDeleteFolder(folder: FolderEntry) {
    menuFor = null;
    const count = workspace.folderCounts.get(folder.rel) ?? 0;
    const confirmed = await confirmation.ask({
      title: t("confirm.deleteFolderTitle"),
      message:
        count > 0
          ? t("confirm.deleteFolderMessageCount", { name: folder.name, count })
          : t("confirm.deleteFolderMessage", { name: folder.name }),
      confirmLabel: t("common.delete"),
      danger: true,
    });
    if (!confirmed) return;
    try {
      const item = await workspace.deleteFolder(folder);
      toasts.show(t("toast.folderDeleted", { name: folder.name }), "info", 6000, undoAction(item.id));
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    }
  }

  function sendFolder(folder: FolderEntry) {
    const paths = workspace.notes.filter((note) => isRelInside(note.folder, folder.rel)).map((note) => note.path);
    if (paths.length === 0) {
      toasts.show(t("toast.folderNothingToSend"));
      return;
    }
    onsend(paths);
  }

  let reloadState = $state<"idle" | "spinning" | "done">("idle");
  let reloadTimer: ReturnType<typeof setTimeout> | undefined;

  async function reload() {
    if (reloadState === "spinning") return;
    clearTimeout(reloadTimer);
    reloadState = "spinning";
    const started = Date.now();
    await workspace.refresh();
    await new Promise((resolve) => setTimeout(resolve, Math.max(0, 600 - (Date.now() - started))));
    reloadState = "done";
    reloadTimer = setTimeout(() => (reloadState = "idle"), 1200);
  }

  function toggleSort() {
    void settings.update("sortMode", settings.sortMode === "modified" ? "name" : "modified");
  }

  function onwindowclick(event: MouseEvent) {
    if (menuFor && !(event.target as HTMLElement).closest("[data-note-menu]")) menuFor = null;
  }

  function onkeydown(event: KeyboardEvent) {
    if (menuFor && event.key === "Escape") menuFor = null;
  }

  const menuClass =
    "absolute top-full right-2 z-30 mt-1 origin-top-right overflow-hidden rounded-lg border border-zinc-200 bg-white py-1 shadow-lg dark:border-zinc-700 dark:bg-zinc-900";
</script>

<svelte:window onclick={onwindowclick} {onkeydown} />

{#snippet menuButton(key: string, label: string)}
  <button
    type="button"
    data-note-menu
    class="ot-press mr-1 rounded-md p-2 text-zinc-500 hover:bg-zinc-300/60 md:opacity-0 md:group-hover:opacity-100 md:focus:opacity-100 dark:hover:bg-zinc-700 {menuFor ===
    key
      ? 'md:opacity-100'
      : ''}"
    aria-label={t("sidebar.actionsFor", { name: label })}
    aria-expanded={menuFor === key}
    onclick={() => (menuFor = menuFor === key ? null : key)}
  >
    <Icon name="more" class="h-4 w-4" />
  </button>
{/snippet}

{#snippet menuItem(icon: IconName, label: string, action: () => void, danger = false)}
  <button
    type="button"
    class="flex w-full items-center gap-2 px-3 py-2 text-left text-sm transition-colors {danger
      ? 'text-red-600 hover:bg-red-50 dark:hover:bg-red-950'
      : 'hover:bg-zinc-100 dark:hover:bg-zinc-800'}"
    onclick={action}
  >
    <Icon name={icon} class="h-4 w-4 shrink-0" />
    {label}
  </button>
{/snippet}

{#snippet noteRow(note: NoteEntry, depth: number, showFolder: boolean, scope = "")}
  {@const isActive = workspace.active?.path === note.path}
  {@const key = `n:${note.path}`}
  {@const menuKey = scope + key}
  <li role="treeitem" aria-selected={isActive} in:slide={{ duration: 180 }}>
    <div
      data-drag={key}
      data-drop={note.folder}
      class="group relative flex items-center rounded-lg transition-[background-color,opacity] duration-150 {isActive
        ? 'bg-sky-100 text-sky-900 dark:bg-sky-950 dark:text-sky-100'
        : 'hover:bg-zinc-200/60 dark:hover:bg-zinc-800/70'} {isDragged(key) ? 'opacity-40' : ''}"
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
          <span class="flex items-center gap-1">
            <span class="truncate text-sm">{note.name}</span>
            {#if workspace.isFavorite(note.path)}
              <Icon name="star" class="h-3 w-3 shrink-0 fill-amber-400 text-amber-500" strokeWidth={1.5} />
            {/if}
          </span>
          <span class="block truncate text-[11px] text-zinc-500">
            {#if showFolder && note.folder}{`${workspace.folderLabel(note.folder)} · `}{/if}{formatModified(note.modified)} · {formatSize(
              note.size,
            )}
            {#if isActive && workspace.dirty}<span class="text-amber-600" transition:fade> · {t("sidebar.unsaved")}</span>{/if}
          </span>
        </span>
      </button>
      {@render menuButton(menuKey, note.name)}

      {#if menuFor === menuKey}
        <div data-note-menu class="{menuClass} w-44" in:pop out:fade={{ duration: 100 }}>
          {@render menuItem(
            "star",
            workspace.isFavorite(note.path) ? t("favorites.remove") : t("favorites.add"),
            () => void toggleFavorite(note),
          )}
          {@render menuItem("pencil", t("menu.rename"), act(() => onrename(note)))}
          {@render menuItem("move", t("menu.move"), act(() => onmove({ kind: "note", note })))}
          {@render menuItem("send", t("menu.sendLan"), act(() => onsend([note.path])))}
          {@render menuItem("trash", t("common.delete"), () => confirmDelete(note), true)}
        </div>
      {/if}
    </div>
  </li>
{/snippet}

{#snippet folderRow(folder: FolderEntry, depth: number)}
  {@const expanded = workspace.expanded.has(folder.rel)}
  {@const selected = workspace.currentFolder === folder.rel}
  {@const key = `f:${folder.rel}`}
  <li
    role="treeitem"
    aria-expanded={expanded}
    aria-selected={selected}
    data-drop={folder.rel}
    data-collapsed={expanded ? undefined : ""}
    class="rounded-lg transition-[background-color,box-shadow,opacity] duration-150 {drag.target === folder.rel
      ? dropHighlight
      : ''} {isDragged(key) ? 'opacity-40' : ''}"
    in:slide={{ duration: 180 }}
  >
    <div
      data-drag={key}
      class="group relative flex items-center rounded-lg transition-colors duration-150 {selected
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
        <Icon
          name="chevron"
          class="h-3.5 w-3.5 shrink-0 text-zinc-400 transition-transform duration-200 {expanded ? 'rotate-90' : ''}"
        />
        <Icon name={expanded ? "folderOpen" : "folder"} class="h-4 w-4 shrink-0 text-amber-500" />
        <span class="min-w-0 flex-1 truncate text-sm font-medium">{folder.name}</span>
        <span class="shrink-0 text-[11px] text-zinc-400 tabular-nums">{workspace.folderCounts.get(folder.rel) ?? 0}</span>
      </button>
      {@render menuButton(key, folder.name)}

      {#if menuFor === key}
        <div data-note-menu class="{menuClass} w-52" in:pop out:fade={{ duration: 100 }}>
          {@render menuItem("plus", t("menu.newFileHere"), act(() => oncreate(folder.rel)))}
          {@render menuItem("folderPlus", t("menu.newSubfolder"), act(() => oncreatefolder(folder.rel)))}
          {@render menuItem("pencil", t("menu.rename"), act(() => onrenamefolder(folder)))}
          {@render menuItem("move", t("menu.move"), act(() => onmove({ kind: "folder", folder })))}
          {@render menuItem("send", t("menu.sendFolder"), act(() => sendFolder(folder)))}
          {@render menuItem("trash", t("menu.deleteFolder"), () => confirmDeleteFolder(folder), true)}
        </div>
      {/if}
    </div>

    {#if expanded}
      <ul role="group" transition:slide>
        {@render branch(folder.rel, depth + 1)}
        {#if !workspace.folderChildren.get(folder.rel)?.length && !workspace.noteChildren.get(folder.rel)?.length}
          <li class="py-1.5 text-xs text-zinc-400 italic" style:padding-left="{(depth + 1) * 16 + 10}px">
            {t("sidebar.emptyFolder")}
          </li>
        {/if}
      </ul>
    {/if}
  </li>
{/snippet}

{#snippet branch(rel: string, depth: number)}
  {#each workspace.folderChildren.get(rel) ?? [] as folder (folder.rel)}
    {@render folderRow(folder, depth)}
  {/each}
  {#each workspace.noteChildren.get(rel) ?? [] as note (note.path)}
    {@render noteRow(note, depth, false)}
  {/each}
{/snippet}

<div class="flex h-full flex-col">
  <div class="flex items-center gap-1 border-b border-zinc-200 px-3 py-2 dark:border-zinc-800">
    <button
      type="button"
      class="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1.5 text-left transition-colors hover:bg-zinc-200/60 dark:hover:bg-zinc-800"
      title={workspace.dir?.path}
      onclick={onchangefolder}
    >
      <Icon name="folder" class="h-4 w-4 shrink-0 text-sky-600" />
      <span class="truncate text-sm font-medium">{workspace.dir?.name ?? t("sidebar.folderFallback")}</span>
    </button>
    <button
      type="button"
      class="ot-press rounded-md p-2 text-zinc-500 hover:bg-zinc-200/60 dark:hover:bg-zinc-800"
      aria-label={t("sidebar.reloadLabel")}
      title={t("sidebar.reload")}
      data-testid="reload"
      data-state={reloadState}
      disabled={reloadState === "spinning"}
      onclick={reload}
    >
      {#if reloadState === "done"}
        <span class="block" in:scale={{ duration: 160, start: 0.6 }}>
          <Icon name="check" class="h-4 w-4 text-emerald-600" />
        </span>
      {:else}
        <Icon name="refresh" class="h-4 w-4 {reloadState === 'spinning' || workspace.loading ? 'ot-spin text-sky-600' : ''}" />
      {/if}
    </button>
  </div>

  <div class="relative space-y-2 px-3 py-3">
    {#if drag.item && dragSource(drag.item) !== ""}
      <div
        data-drop=""
        data-testid="drop-root"
        class="absolute inset-2 z-10 m-0 flex items-center justify-center gap-2 rounded-xl border-2 border-dashed px-3 text-center text-sm font-medium transition-colors duration-150 {drag.target ===
        ''
          ? 'border-sky-500 bg-sky-50 text-sky-700 dark:bg-sky-950 dark:text-sky-200'
          : 'border-zinc-300 bg-zinc-50 text-zinc-600 dark:border-zinc-600 dark:bg-zinc-900 dark:text-zinc-300'}"
        transition:fade={{ duration: 120 }}
      >
        <Icon name="files" class="h-4 w-4 shrink-0" />
        {t("sidebar.dropRoot")}
      </div>
    {/if}
    <div class="relative">
      <Icon name="search" class="pointer-events-none absolute top-1/2 left-2.5 h-4 w-4 -translate-y-1/2 text-zinc-400" />
      <input
        type="search"
        bind:value={workspace.query}
        placeholder={t("sidebar.searchPlaceholder")}
        aria-label={t("sidebar.searchPlaceholder")}
        class="w-full rounded-lg border border-zinc-200 bg-white py-1.5 pr-3 pl-8 text-sm outline-none transition-colors focus:border-sky-500 dark:border-zinc-800 dark:bg-zinc-950"
      />
    </div>
    {#if workspace.allTags.length > 0 || workspace.tagFilter}
      <div>
      <button
        type="button"
        class="ot-press flex w-full items-center gap-1 rounded-md px-1 py-0.5 text-[11px] font-semibold tracking-wide text-zinc-500 uppercase hover:bg-zinc-100 dark:hover:bg-zinc-800"
        aria-expanded={!settings.tagsCollapsed}
        title={t("tags.toggle")}
        data-testid="tags-toggle"
        onclick={() => settings.update("tagsCollapsed", !settings.tagsCollapsed, true)}
      >
        <Icon name="chevron" class="h-3 w-3 transition-transform duration-200 {settings.tagsCollapsed ? '' : 'rotate-90'}" />
        <span class="flex-1 text-left">{t("tags.title")}</span>
        <span class="font-normal tabular-nums">{workspace.allTags.length}</span>
      </button>
      {#if settings.tagsCollapsed}
        {#if workspace.tagFilter}
          <div class="mt-1 flex">
            <button
              type="button"
              class="ot-press flex items-center gap-1 rounded-full bg-sky-600 px-2 py-0.5 text-xs text-white"
              data-testid="tag-active"
              onclick={() => workspace.setTagFilter(null)}
            >
              #{workspace.tagFilter}
              <Icon name="x" class="h-3 w-3" />
            </button>
          </div>
        {/if}
      {:else}
      <div
        class="mt-1 flex max-h-32 flex-wrap items-center gap-1 overflow-y-auto"
        data-testid="tag-list"
        aria-label={t("tags.label")}
        transition:slide={{ duration: 160 }}
      >
        {#if workspace.tagFilter && !workspace.allTags.some((tag) => tag.name === workspace.tagFilter)}
          <button
            type="button"
            class="ot-press flex items-center gap-1 rounded-full bg-sky-600 px-2 py-0.5 text-xs text-white"
            onclick={() => workspace.setTagFilter(null)}
          >
            #{workspace.tagFilter}
            <Icon name="x" class="h-3 w-3" />
          </button>
        {/if}
        {#each shownTags as tag (tag.name)}
          {@const on = workspace.tagFilter === tag.name}
          <button
            type="button"
            class="ot-press flex items-center gap-1 rounded-full px-2 py-0.5 text-xs transition-colors {on
              ? 'bg-sky-600 text-white'
              : 'bg-zinc-200/70 text-zinc-600 hover:bg-zinc-300/70 dark:bg-zinc-800 dark:text-zinc-300 dark:hover:bg-zinc-700'}"
            aria-pressed={on}
            data-testid="tag-chip"
            onclick={() => workspace.setTagFilter(on ? null : tag.name)}
          >
            #{tag.name}
            {#if on}
              <Icon name="x" class="h-3 w-3" />
            {:else}
              <span class="text-[10px] opacity-60 tabular-nums">{tag.count}</span>
            {/if}
          </button>
        {/each}
        {#if workspace.allTags.length > TAG_LIMIT}
          <button
            type="button"
            class="rounded-full px-2 py-0.5 text-xs text-sky-700 hover:underline dark:text-sky-400"
            onclick={() => (tagsExpanded = !tagsExpanded)}
          >
            {tagsExpanded ? t("tags.less") : t("tags.more", { count: workspace.allTags.length - TAG_LIMIT })}
          </button>
        {/if}
      </div>
      {/if}
      </div>
    {/if}
    <div class="flex gap-2">
      <button
        type="button"
        class="ot-press flex h-9 min-w-0 flex-1 items-center justify-center gap-1.5 rounded-lg bg-sky-600 px-3 text-sm font-medium whitespace-nowrap text-white hover:bg-sky-700"
        aria-label={t("common.newFile")}
        title={t("common.newFile")}
        onclick={() => oncreate(workspace.currentFolder)}
      >
        <Icon name="plus" class="h-4 w-4 shrink-0" />
        {t("sidebar.new")}
      </button>
      <button
        type="button"
        class="ot-press flex h-9 shrink-0 items-center rounded-lg border border-zinc-200 px-2.5 text-zinc-600 hover:bg-zinc-100 dark:border-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-800"
        aria-label={t("common.newFolder")}
        title={t("common.newFolder")}
        onclick={() => oncreatefolder(workspace.currentFolder)}
      >
        <Icon name="folderPlus" class="h-4 w-4" />
      </button>
      <button
        type="button"
        class="ot-press flex h-9 shrink-0 items-center rounded-lg border border-zinc-200 px-2.5 text-zinc-600 hover:bg-zinc-100 dark:border-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-800"
        aria-label={t("intake.import")}
        title={t("intake.importTitle", { folder: workspace.folderLabel(workspace.currentFolder) })}
        data-testid="import-files"
        onclick={() => void pickAndImport(workspace.currentFolder)}
      >
        <Icon name="fileImport" class="h-4 w-4" />
      </button>
      <button
        type="button"
        class="ot-press flex h-9 shrink-0 items-center gap-1.5 rounded-lg border border-zinc-200 px-2.5 text-xs text-zinc-600 hover:bg-zinc-100 dark:border-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-800"
        title={t("sidebar.sortTitle")}
        onclick={toggleSort}
      >
        <Icon name="sort" class="h-4 w-4 shrink-0" />
        <span class="grid text-left">
          <span class="invisible col-start-1 row-start-1" aria-hidden="true">{t("sidebar.sortRecent")}</span>
          <span class="invisible col-start-1 row-start-1" aria-hidden="true">{t("sidebar.sortName")}</span>
          <span class="col-start-1 row-start-1">{settings.sortMode === "modified" ? t("sidebar.sortRecent") : t("sidebar.sortName")}</span>
        </span>
      </button>
    </div>
    <div class="flex gap-2">
      <button
        type="button"
        class="ot-press flex h-9 flex-1 items-center justify-center gap-1.5 rounded-lg border border-zinc-200 px-3 text-sm text-zinc-700 hover:bg-zinc-100 dark:border-zinc-800 dark:text-zinc-300 dark:hover:bg-zinc-800"
        onclick={() => onsend(workspace.active ? [workspace.active.path] : [])}
      >
        <Icon name="send" class="h-4 w-4" />
        {t("sidebar.send")}
      </button>
      <button
        type="button"
        class="ot-press flex h-9 flex-1 items-center justify-center gap-1.5 rounded-lg border border-zinc-200 px-3 text-sm text-zinc-700 hover:bg-zinc-100 dark:border-zinc-800 dark:text-zinc-300 dark:hover:bg-zinc-800"
        onclick={onreceive}
      >
        <Icon name="inbox" class="h-4 w-4" />
        {t("sidebar.receive")}
      </button>
    </div>
  </div>

  <ul
    class="min-h-0 flex-1 overflow-y-auto px-2 pb-4 select-none [-webkit-touch-callout:none]"
    role="tree"
    aria-label={t("sidebar.treeLabel")}
    data-testid="file-tree"
    {@attach drag.attach}
  >
    {#if searching}
      {#if workspace.visibleNotes.length > 0}
        <li class="px-3 pt-2 pb-1 text-[11px] font-semibold tracking-wide text-zinc-400 uppercase" role="none">
          {workspace.tagFilter && !nameQuery
            ? t("tags.notesWith", { tag: workspace.tagFilter })
            : t("search.byName")}
        </li>
      {/if}
      {#each workspace.visibleNotes as note (note.path)}
        {@render noteRow(note, 0, true)}
      {/each}
      {#if contentHits.length > 0}
        <li
          class="flex items-center gap-2 px-3 pt-3 pb-1 text-[11px] font-semibold tracking-wide text-zinc-400 uppercase"
          role="none"
          data-testid="content-heading"
        >
          <span class="flex-1">{t("search.inNotes")}</span>
          <span class="font-normal normal-case tabular-nums">
            {contentTruncated ? t("search.countMore", { count: contentHits.length }) : t("search.count", { count: contentHits.length })}
          </span>
        </li>
        {#each contentHits as hit (hit.path)}
          <li role="none" class="mb-1" data-testid="content-hit" in:fade={{ duration: 120 }}>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded-lg px-3 pt-1.5 pb-0.5 text-left hover:bg-zinc-200/60 dark:hover:bg-zinc-800/70"
              onclick={() => openMatch(hit, hit.matches[0] ?? null)}
            >
              <Icon name={hit.name.toLowerCase().endsWith(".txt") ? "file" : "markdown"} class="h-4 w-4 shrink-0 text-sky-600" />
              <span class="min-w-0 flex-1">
                <span class="block truncate text-sm font-medium">{hit.name}</span>
                {#if hit.folder}
                  <span class="block truncate text-[11px] text-zinc-500">{hit.folder}</span>
                {/if}
              </span>
              <span class="shrink-0 rounded-full bg-zinc-200 px-1.5 text-[11px] text-zinc-600 tabular-nums dark:bg-zinc-800 dark:text-zinc-300">
                {hit.total}
              </span>
            </button>
            {#each hit.matches as match (match.line + ":" + match.column)}
              <button
                type="button"
                class="flex w-full items-baseline gap-2 rounded-md py-0.5 pr-3 pl-9 text-left text-xs text-zinc-600 hover:bg-zinc-200/60 dark:text-zinc-400 dark:hover:bg-zinc-800/70"
                data-testid="content-match"
                onclick={() => openMatch(hit, match)}
              >
                <span class="w-7 shrink-0 text-right text-[10px] text-zinc-400 tabular-nums">{match.line}</span>
                <span class="min-w-0 flex-1 truncate">{match.before}<mark
                    class="rounded-sm bg-amber-200 px-0.5 text-zinc-900 dark:bg-amber-500/40 dark:text-amber-50">{match.matched}</mark
                  >{match.after}</span>
              </button>
            {/each}
            {#if hit.total > hit.matches.length}
              <p class="pl-9 text-[11px] text-zinc-400">{t("search.moreInNote", { count: hit.total - hit.matches.length })}</p>
            {/if}
          </li>
        {/each}
      {/if}
      {#if workspace.visibleNotes.length === 0 && contentHits.length === 0}
        <li class="px-3 py-8 text-center text-sm text-zinc-500" in:fade>
          {contentLoading ? t("search.searching") : t("sidebar.noMatch")}
        </li>
      {/if}
    {:else if isEmpty}
      <li class="px-3 py-8 text-center text-sm text-zinc-500" in:fade>
        {workspace.loading ? t("common.loading") : t("sidebar.empty")}
      </li>
    {:else}
      {#if workspace.favoriteNotes.length > 0}
        <li class="px-3 pt-2 pb-1 text-[11px] font-semibold tracking-wide text-zinc-400 uppercase" role="none">
          {t("favorites.title")}
        </li>
        <li role="none" data-testid="favorites">
          <ul role="group">
            {#each workspace.favoriteNotes as note (note.path)}
              {@render noteRow(note, 0, true, "fav:")}
            {/each}
          </ul>
        </li>
        <li class="mx-3 my-1.5 border-t border-zinc-200 dark:border-zinc-800" role="none"></li>
      {/if}
      {#each rootFolders as folder (folder.rel)}
        {@render folderRow(folder, 0)}
      {/each}
      {#if rootNotes.length > 0 && rootFolders.length > 0}
        <li
          role="treeitem"
          aria-expanded={!rootCollapsed}
          aria-selected={rootSelected}
          class="mt-1 rounded-lg transition-[background-color,box-shadow] duration-150 {drag.target === '' ? dropHighlight : ''}"
          data-testid="root-group"
          data-drop=""
        >
          <div
            class="group flex items-center rounded-lg transition-colors duration-150 {rootSelected
              ? 'bg-zinc-200/80 dark:bg-zinc-800'
              : 'hover:bg-zinc-200/60 dark:hover:bg-zinc-800/70'}"
          >
            <button
              type="button"
              class="flex min-w-0 flex-1 items-center gap-1.5 py-2 pr-3 pl-0.5 text-left"
              title={rootCollapsed ? t("sidebar.rootExpand") : t("sidebar.rootCollapse")}
              onclick={toggleRootNotes}
            >
              <Icon
                name="chevron"
                class="h-3.5 w-3.5 shrink-0 text-zinc-400 transition-transform duration-200 {rootCollapsed ? '' : 'rotate-90'}"
              />
              <Icon name="files" class="h-4 w-4 shrink-0 text-sky-600" />
              <span class="min-w-0 flex-1 truncate text-sm font-medium text-zinc-600 dark:text-zinc-300">
                {t("sidebar.rootGroup")}
              </span>
              <span class="shrink-0 text-[11px] text-zinc-400 tabular-nums">{rootNotes.length}</span>
            </button>
          </div>
          {#if !rootCollapsed}
            <ul role="group" transition:slide>
              {#each rootNotes as note (note.path)}
                {@render noteRow(note, 1, false)}
              {/each}
            </ul>
          {/if}
        </li>
      {:else}
        {#each rootNotes as note (note.path)}
          {@render noteRow(note, 0, false)}
        {/each}
      {/if}
    {/if}
  </ul>
</div>

{#if drag.item}
  {@const item = drag.item}
  <div
    class="pointer-events-none fixed z-50 flex max-w-64 items-center gap-2.5 rounded-lg border border-sky-200 bg-white px-3 py-2 shadow-xl dark:border-sky-800 dark:bg-zinc-900"
    style:left="{ghostLeft}px"
    style:top="{ghostTop}px"
    data-testid="drag-ghost"
    in:pop={{ start: 0.9, y: 6 }}
  >
    <Icon
      name={item.kind === "folder" ? "folder" : item.note.kind === "md" ? "markdown" : "file"}
      class="h-4 w-4 shrink-0 {item.kind === 'folder' ? 'text-amber-500' : 'text-sky-600'}"
    />
    <span class="min-w-0">
      <span class="block truncate text-sm font-medium">{dragName(item)}</span>
      <span class="block truncate text-[11px] {drag.target === null ? 'text-zinc-500' : 'text-sky-700 dark:text-sky-300'}">
        {drag.target === null ? t("sidebar.dragHint") : t("sidebar.dropInto", { folder: workspace.folderLabel(drag.target) })}
      </span>
      {#if item.kind === "note" && drag.target === null}
        <span class="block truncate text-[11px] text-zinc-400">{t("sidebar.dragOutHint")}</span>
      {/if}
    </span>
  </div>
{/if}

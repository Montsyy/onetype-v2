<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { isImagePath } from "./lib/api/images";
  import { importPaths, listenAndroidDrops } from "./lib/intakeFlow";
  import {
    splitName,
    uniqueBaseName,
    validateName,
    type FolderEntry,
    type NoteEntry,
    type NoteKind,
  } from "./lib/api/notes";
  import { onOpenFiles } from "./lib/api/open";
  import { openEditorSearch } from "./lib/editor/search.svelte";
  import { errorMessage } from "./lib/errors";
  import { exportHtml, printNote } from "./lib/export";
  import { initLanguage, syncBackendLocale, t } from "./lib/i18n/i18n.svelte";
  import { drawer, fade, scale } from "./lib/motion";
  import { processOpenRequests, startOpenWith } from "./lib/openWith";
  import { isAndroid, onAndroidEvent, setAndroidBackgroundService } from "./lib/platform";
  import { importer } from "./lib/stores/importer.svelte";
  import { FONT_SIZE_MAX, FONT_SIZE_MIN, settings, type ViewMode } from "./lib/stores/settings.svelte";
  import { scanner } from "./lib/stores/scanner.svelte";
  import { themeState } from "./lib/stores/theme.svelte";
  import { toasts } from "./lib/stores/toast.svelte";
  import { runBackupExport, runBackupImport } from "./lib/backupFlow";
  import { workspace, type SaveState } from "./lib/stores/workspace.svelte";
  import AboutDialog, { type AboutTab } from "./lib/components/AboutDialog.svelte";
  import ConfirmDialog from "./lib/components/ConfirmDialog.svelte";
  import Icon from "./lib/components/Icon.svelte";
  import MoveDialog from "./lib/components/MoveDialog.svelte";
  import NameDialog from "./lib/components/NameDialog.svelte";
  import NoteMenu from "./lib/components/NoteMenu.svelte";
  import NoteView from "./lib/components/NoteView.svelte";
  import OutlineMenu from "./lib/components/OutlineMenu.svelte";
  import ReceiveDialog from "./lib/components/ReceiveDialog.svelte";
  import ScanOverlay from "./lib/components/ScanOverlay.svelte";
  import Segmented, { type SegmentOption } from "./lib/components/Segmented.svelte";
  import SendDialog from "./lib/components/SendDialog.svelte";
  import SettingsMenu from "./lib/components/SettingsMenu.svelte";
  import Sidebar, { type MoveTarget } from "./lib/components/Sidebar.svelte";
  import StorageSetup from "./lib/components/StorageSetup.svelte";
  import Toasts from "./lib/components/Toasts.svelte";
  import MoveReviewDialog from "./lib/components/MoveReviewDialog.svelte";
  import TrashDialog from "./lib/components/TrashDialog.svelte";
  import DevicesDialog from "./lib/components/DevicesDialog.svelte";
  import AccessBanner from "./lib/components/AccessBanner.svelte";
  import { peers } from "./lib/stores/peers.svelte";
  import HistoryDialog from "./lib/components/HistoryDialog.svelte";
  import type { LibraryLink } from "./lib/components/SettingsMenu.svelte";
  import { moveReview } from "./lib/stores/moveReview.svelte";

  type DialogState =
    | { type: "createNote"; folder: string }
    | { type: "renameNote"; note: NoteEntry }
    | { type: "createFolder"; parent: string }
    | { type: "renameFolder"; folder: FolderEntry }
    | { type: "move"; target: MoveTarget }
    | { type: "send"; paths: string[] }
    | { type: "receive" }
    | { type: "about"; tab: AboutTab }
    | { type: "trash" }
    | { type: "devices" }
    | { type: "history" };

  let booting = $state(true);
  let showSetup = $state(false);
  let setupError = $state<string | null>(null);
  let wide = $state(true);
  let fileDrop = $state<{ folder: string } | null>(null);

  function folderAt(position: { x: number; y: number }): string {
    const ratio = window.devicePixelRatio || 1;
    const zone = document.elementFromPoint(position.x / ratio, position.y / ratio)?.closest<HTMLElement>("[data-drop]");
    return zone?.dataset.drop ?? workspace.currentFolder;
  }
  let splitCapable = $state(true);
  let sidebarOpen = $state(true);
  let dialog = $state<DialogState | null>(null);
  let outlineOpen = $state(false);
  let exporting = $state(false);
  let lastRefresh = 0;

  const saveLabels = $derived<Record<SaveState, string>>({
    idle: "",
    pending: t("save.pending"),
    saving: t("save.saving"),
    saved: t("save.saved"),
    error: t("save.error"),
  });

  const viewModes = $derived<SegmentOption<ViewMode>[]>(
    [
      { value: "edit" as const, label: t("view.edit"), icon: "pencil" as const, title: `${t("view.edit")} (Ctrl+E)` },
      { value: "split" as const, label: t("view.split"), icon: "columns" as const, title: t("view.split") },
      { value: "preview" as const, label: t("view.preview"), icon: "eye" as const, title: `${t("view.preview")} (Ctrl+E)` },
    ]
      .filter((option) => option.value !== "split" || splitCapable)
      .map((option) => ({ ...option, labelClass: "hidden lg:inline" })),
  );

  const libraryLinks = $derived<LibraryLink[]>([
    { icon: "devices", label: t("devices.open"), testid: "open-devices", run: () => (dialog = { type: "devices" }) },
    { icon: "trash", label: t("trash.open"), testid: "open-trash", run: () => (dialog = { type: "trash" }) },
    { icon: "archive", label: t("backup.export"), testid: "backup-export", run: () => void runBackupExport() },
    { icon: "download", label: t("backup.import"), testid: "backup-import", run: () => void runBackupImport() },
  ]);

  const isMarkdown = $derived(workspace.active?.kind === "md");
  const viewMode = $derived<ViewMode>(
    !isMarkdown ? "edit" : settings.viewMode === "split" && !splitCapable ? "edit" : settings.viewMode,
  );

  const backgroundWanted = $derived(
    isAndroid && settings.loaded && peers.info !== null
      ? settings.backgroundSync && peers.devices.some((device) => device.sync)
      : null,
  );
  const backgroundTitle = $derived(t("devices.backgroundTitle"));
  const backgroundNotice = $derived(t("devices.backgroundNotice"));

  $effect(() => {
    if (backgroundWanted === null) return;
    setAndroidBackgroundService(backgroundWanted, backgroundTitle, backgroundNotice);
  });

  $effect(() => {
    document.documentElement.classList.toggle("ot-reduce-motion", !settings.animations);
  });

  $effect(() => {
    if (workspace.tagFilter && !untrack(() => wide)) sidebarOpen = true;
  });

  $effect(() => {
    void workspace.active?.path;
    outlineOpen = false;
  });

  function setViewMode(mode: ViewMode) {
    void settings.update("viewMode", mode);
  }

  function togglePreview() {
    if (!isMarkdown) return;
    setViewMode(viewMode === "preview" ? "edit" : "preview");
  }

  let wheelDelta = 0;
  let wheelReset: ReturnType<typeof setTimeout> | undefined;

  function onZoomWheel(event: WheelEvent) {
    if (!(event.ctrlKey || event.metaKey)) return;
    event.preventDefault();
    const unit = event.deltaMode === 1 ? 40 : event.deltaMode === 2 ? 400 : 1;
    const delta = event.deltaY * unit;
    if (delta === 0) return;
    clearTimeout(wheelReset);
    wheelReset = setTimeout(() => (wheelDelta = 0), 250);
    if (Math.abs(delta) >= 50) {
      wheelDelta = 0;
      changeFontSize(delta < 0 ? 1 : -1);
      return;
    }
    wheelDelta += delta;
    if (Math.abs(wheelDelta) >= 50) {
      changeFontSize(wheelDelta < 0 ? 1 : -1);
      wheelDelta = 0;
    }
  }

  function changeFontSize(delta: number | null) {
    const next = delta === null ? 16 : settings.fontSize + delta;
    void settings.update("fontSize", Math.min(FONT_SIZE_MAX, Math.max(FONT_SIZE_MIN, next)));
  }

  function createSuggestion(folder: string): string {
    return uniqueBaseName(t("app.newNoteName"), "md", workspace.namesIn(folder));
  }

  function folderSuggestion(parent: string): string {
    const base = t("app.newFolderName");
    const taken = new Set(workspace.folders.filter((f) => f.parent === parent).map((f) => f.name.toLowerCase()));
    let candidate = base;
    let counter = 2;
    while (taken.has(candidate.toLowerCase())) candidate = `${base} ${counter++}`;
    return candidate;
  }

  function refreshSoon() {
    const now = Date.now();
    if (now - lastRefresh < 1500) return;
    lastRefresh = now;
    void workspace.refresh();
  }

  function onNoteOpened() {
    if (!wide) sidebarOpen = false;
  }

  function openSetup() {
    setupError = null;
    showSetup = true;
  }

  async function saveNow() {
    if (!workspace.active) return;
    if (await workspace.flush()) toasts.show(t("save.saved"), "success", 1500);
    else toasts.show(workspace.saveError ?? t("save.error"), "error");
  }

  async function printActive() {
    const note = workspace.active;
    if (!note || exporting) return;
    exporting = true;
    try {
      await printNote(note, workspace.content, workspace.imageBase, workspace.imageRoot);
    } catch (error) {
      toasts.show(t("note.printFailed", { error: errorMessage(error) }), "error");
    } finally {
      exporting = false;
    }
  }

  async function exportActive() {
    const note = workspace.active;
    if (!note || exporting) return;
    exporting = true;
    try {
      const saved = await exportHtml(
        note,
        workspace.content,
        workspace.imageBase,
        settings.language,
        workspace.imageRoot,
      );
      if (saved) toasts.show(t("note.exported", { name: saved }), "success", 5000);
    } catch (error) {
      toasts.show(t("note.exportFailed", { error: errorMessage(error) }), "error");
    } finally {
      exporting = false;
    }
  }

  async function submitName(base: string, kind: NoteKind, folder: string) {
    const current = dialog;
    if (!current) return;
    if (current.type === "createNote") {
      workspace.selectFolder(folder);
      await workspace.create(base, kind, folder);
      onNoteOpened();
    } else if (current.type === "renameNote") {
      const renamed = await workspace.rename(current.note, base, kind);
      toasts.show(t("toast.renamed", { name: renamed.name }), "success");
    } else if (current.type === "createFolder") {
      await workspace.createFolder(base, folder);
      toasts.show(t("toast.folderCreated", { name: base.trim() }), "success");
    } else if (current.type === "renameFolder") {
      await workspace.renameFolder(current.folder, base);
      toasts.show(t("toast.folderRenamed", { name: base.trim() }), "success");
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (!(event.ctrlKey || event.metaKey) || showSetup) return;
    const key = event.key.toLowerCase();
    if (key === "s") {
      event.preventDefault();
      void saveNow();
    } else if (key === "n" && event.shiftKey) {
      event.preventDefault();
      dialog = { type: "createFolder", parent: workspace.currentFolder };
    } else if (key === "n") {
      event.preventDefault();
      dialog = { type: "createNote", folder: workspace.currentFolder };
    } else if (key === "e") {
      event.preventDefault();
      togglePreview();
    } else if (key === "=" || key === "+") {
      event.preventDefault();
      changeFontSize(1);
    } else if (key === "-") {
      event.preventDefault();
      changeFontSize(-1);
    } else if (key === "0") {
      event.preventDefault();
      changeFontSize(null);
    } else if (key === "p" && !event.shiftKey && !event.altKey) {
      event.preventDefault();
      void printActive();
    } else if ((key === "f" || key === "h") && !event.shiftKey && !event.altKey && !event.defaultPrevented && !dialog) {
      if (openEditorSearch(key === "h")) event.preventDefault();
    }
  }

  function toggleSidebar() {
    sidebarOpen = !sidebarOpen;
    if (wide) void settings.update("sidebarCollapsed", !sidebarOpen, true);
  }

  $effect(() => {
    if (peers.reviewRequest && dialog?.type !== "devices") dialog = { type: "devices" };
  });

  onMount(() => {
    const disposeTheme = themeState.init();
    const disposeLanguage = initLanguage();
    const media = window.matchMedia("(min-width: 768px)");
    const splitMedia = window.matchMedia("(min-width: 1024px)");
    const applyLayout = () => {
      wide = media.matches;
      sidebarOpen = wide ? !settings.sidebarCollapsed : !workspace.active;
    };
    const applySplit = () => (splitCapable = splitMedia.matches);
    applyLayout();
    applySplit();
    media.addEventListener("change", applyLayout);
    splitMedia.addEventListener("change", applySplit);

    const onVisibility = () => {
      if (document.visibilityState === "hidden") {
        void workspace.flush();
      } else {
        refreshSoon();
        void importer.run();
      }
    };
    document.addEventListener("visibilitychange", onVisibility);
    window.addEventListener("focus", refreshSoon);
    const offResume = onAndroidEvent("onetype:resume", () => void importer.run());
    const offOpenRequest = onAndroidEvent("onetype:open-request", processOpenRequests);
    let unlistenOpen: (() => void) | undefined;
    if (!isAndroid) {
      onOpenFiles(processOpenRequests)
        .then((unlisten) => (unlistenOpen = unlisten))
        .catch(() => undefined);
    }

    let unlistenClose: (() => void) | undefined;
    let unlistenDrop: (() => void) | undefined;
    const offAndroidDrop = listenAndroidDrops(() => workspace.currentFolder);
    if (!isAndroid) {
      getCurrentWebview()
        .onDragDropEvent((event) => {
          const payload = event.payload;
          if (payload.type === "leave") {
            fileDrop = null;
            return;
          }
          if (payload.type === "enter") {
            fileDrop = workspace.dir && payload.paths.some((path) => !isImagePath(path)) ? { folder: folderAt(payload.position) } : null;
            return;
          }
          if (payload.type === "over") {
            if (fileDrop) fileDrop = { folder: folderAt(payload.position) };
            return;
          }
          const notes = payload.paths.filter((path) => !isImagePath(path));
          const folder = folderAt(payload.position);
          fileDrop = null;
          if (notes.length > 0) void importPaths(notes, folder);
        })
        .then((stop) => (unlistenDrop = stop))
        .catch(() => undefined);
    }
    if (!isAndroid) window.addEventListener("wheel", onZoomWheel, { passive: false });
    let stopPeers: (() => void) | undefined;
    if (!isAndroid) {
      getCurrentWindow()
        .onCloseRequested(async () => {
          await workspace.flush();
        })
        .then((unlisten) => (unlistenClose = unlisten));
    }

    (async () => {
      try {
        await settings.load();
        await syncBackendLocale();
        if (settings.storageDir) {
          try {
            await workspace.activate(settings.storageDir, true);
          } catch (error) {
            setupError = t("app.previousFolderError", { error: errorMessage(error) });
            showSetup = true;
          }
        } else {
          showSetup = true;
        }
      } catch (error) {
        setupError = errorMessage(error);
        showSetup = true;
      } finally {
        sidebarOpen = wide ? !settings.sidebarCollapsed : !workspace.active;
        booting = false;
      }
      startOpenWith(onNoteOpened);
      void importer.run();
      stopPeers = await peers.start();
    })();

    return () => {
      disposeTheme();
      disposeLanguage();
      media.removeEventListener("change", applyLayout);
      splitMedia.removeEventListener("change", applySplit);
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("focus", refreshSoon);
      offResume();
      offOpenRequest();
      unlistenOpen?.();
      unlistenClose?.();
      unlistenDrop?.();
      offAndroidDrop();
      stopPeers?.();
      window.removeEventListener("wheel", onZoomWheel);
    };
  });
</script>

<svelte:window {onkeydown} />

<div class="flex h-full flex-col">
  {#if booting}
    <div class="flex flex-1 items-center justify-center gap-2 text-sm text-zinc-500" out:fade={{ duration: 120 }}>
      <span class="h-4 w-4 animate-spin rounded-full border-2 border-zinc-300 border-t-sky-600 dark:border-zinc-700 dark:border-t-sky-400"></span>
      {t("common.loading")}
    </div>
  {:else if showSetup}
    <StorageSetup
      current={workspace.dir?.path ?? null}
      initialError={setupError}
      ondone={() => {
        showSetup = false;
        setupError = null;
        sidebarOpen = wide ? !settings.sidebarCollapsed : !workspace.active;
        processOpenRequests();
        void importer.run();
      }}
      oncancel={workspace.dir ? () => (showSetup = false) : undefined}
      onterms={() => (dialog = { type: "about", tab: "terms" })}
    />
  {:else}
    <header class="relative flex h-12 shrink-0 items-center gap-1 border-b border-zinc-200 px-2 dark:border-zinc-800" in:fade={{ duration: 200 }}>
      <button
        type="button"
        class="ot-press rounded-md p-2 hover:bg-zinc-100 dark:hover:bg-zinc-800"
        aria-label={sidebarOpen ? t("app.hideList") : t("app.showList")}
        title={wide ? (sidebarOpen ? t("sidebar.collapse") : t("sidebar.expand")) : undefined}
        aria-expanded={sidebarOpen}
        data-testid="toggle-sidebar"
        onclick={toggleSidebar}
      >
        <Icon name="menu" />
      </button>

      <div class="flex min-w-0 flex-1 items-center gap-2 px-1">
        {#if workspace.active}
          {#key workspace.active.path}
            <span class="flex min-w-0 items-center gap-2" in:fade={{ duration: 180 }}>
              <span class="truncate text-sm font-medium">{splitName(workspace.active.name).base}</span>
              <span
                class="shrink-0 rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] font-semibold text-zinc-500 uppercase dark:bg-zinc-800"
              >
                {workspace.active.kind}
              </span>
              {#if workspace.active.external}
                <span
                  class="shrink-0 rounded bg-amber-100 px-1.5 py-0.5 text-[10px] font-semibold text-amber-700 uppercase dark:bg-amber-950 dark:text-amber-300"
                  title={t("app.externalHint", { path: workspace.active.path })}
                  data-testid="external-badge"
                >
                  {t("app.external")}
                </span>
              {/if}
            </span>
          {/key}
        {:else}
          <span class="text-sm font-semibold" in:fade={{ duration: 180 }}>OneType</span>
        {/if}
      </div>

      {#if workspace.active && workspace.saveState !== "idle"}
        {#if workspace.saveState === "error"}
          <button
            type="button"
            class="ot-press ot-shake flex items-center gap-1.5 rounded-md px-2 py-1 text-xs text-red-600 hover:bg-red-50 dark:hover:bg-red-950"
            title={workspace.saveError ?? ""}
            onclick={saveNow}
          >
            <Icon name="alert" class="h-4 w-4" />
            <span>{t("save.retry")}</span>
          </button>
        {:else}
          <span class="flex items-center gap-1.5 px-2 text-xs text-zinc-500" aria-live="polite" data-testid="save-state">
            {#if workspace.saveState === "saved"}
              <span class="flex" in:scale={{ start: 0.4, duration: 260 }}>
                <Icon name="check" class="h-4 w-4 text-emerald-600" />
              </span>
            {:else}
              <span
                class="h-2 w-2 rounded-full transition-colors {workspace.saveState === 'saving'
                  ? 'animate-pulse bg-sky-500'
                  : 'bg-amber-500'}"
              ></span>
            {/if}
            <span class="hidden sm:inline">{saveLabels[workspace.saveState]}</span>
          </span>
        {/if}
      {/if}

      {#if isMarkdown}
        {#if wide}
          <div class="shrink-0">
            <Segmented options={viewModes} value={viewMode} onchange={setViewMode} label={t("view.modeLabel")} size="sm" />
          </div>
        {:else}
          <button
            type="button"
            class="ot-press rounded-md p-2 text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
            aria-label={viewMode === "preview" ? t("view.backToEditor") : t("view.showPreview")}
            onclick={togglePreview}
          >
            {#key viewMode === "preview"}
              <span class="flex" in:scale={{ start: 0.6, duration: 200 }}>
                <Icon name={viewMode === "preview" ? "pencil" : "eye"} class="h-[18px] w-[18px]" />
              </span>
            {/key}
          </button>
        {/if}
      {/if}

      {#if workspace.active}
        {#if isMarkdown}
          <OutlineMenu bind:open={outlineOpen} mode={viewMode} button={wide} />
        {/if}
        <NoteMenu
          outline={isMarkdown && !wide}
          busy={exporting}
          onoutline={() => (outlineOpen = true)}
          onprint={printActive}
          onexport={exportActive}
          onhistory={workspace.active.external ? undefined : () => (dialog = { type: "history" })}
          favorite={workspace.active.external ? null : workspace.isFavorite(workspace.active.path)}
          onfavorite={() => {
            const note = workspace.active;
            if (!note) return;
            void workspace.toggleFavorite(note).then((on) =>
              toasts.show(t(on ? "favorites.added" : "favorites.removed", { name: note.name })),
            );
          }}
        />
      {/if}

      <SettingsMenu links={libraryLinks} onabout={() => (dialog = { type: "about", tab: "terms" })} />

      {#if workspace.active}
        <button
          type="button"
          class="ot-press rounded-md p-2 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          aria-label={t("app.closeFile")}
          title={t("app.closeFile")}
          onclick={() => {
            void workspace.close();
            if (!wide) sidebarOpen = true;
          }}
          transition:scale={{ start: 0.6, duration: 160 }}
        >
          <Icon name="x" class="h-4 w-4" />
        </button>
      {/if}
    </header>

    <AccessBanner />

    <div class="relative flex min-h-0 flex-1 overflow-hidden">
      {#if sidebarOpen && !wide}
        <button
          type="button"
          class="absolute inset-0 z-10 bg-black/30"
          aria-label={t("app.closeList")}
          onclick={() => (sidebarOpen = false)}
          transition:fade={{ duration: 200 }}
        ></button>
      {/if}
      {#if sidebarOpen}
        <aside
          class="absolute inset-y-0 left-0 z-20 w-[min(20rem,85vw)] shrink-0 border-r border-zinc-200 bg-zinc-50 shadow-xl md:static md:z-auto md:w-72 md:shadow-none dark:border-zinc-800 dark:bg-zinc-900"
          transition:drawer={{ wide }}
        >
          <div class="h-full w-[min(20rem,85vw)] md:w-72">
            <Sidebar
              oncreate={(folder) => (dialog = { type: "createNote", folder })}
              oncreatefolder={(parent) => (dialog = { type: "createFolder", parent })}
              onrename={(note) => (dialog = { type: "renameNote", note })}
              onrenamefolder={(folder) => (dialog = { type: "renameFolder", folder })}
              onmove={(target) => (dialog = { type: "move", target })}
              onsend={(paths) => (dialog = { type: "send", paths })}
              onreceive={() => (dialog = { type: "receive" })}
              onopened={onNoteOpened}
              onchangefolder={openSetup}
            />
          </div>
        </aside>
      {/if}

      <main class="flex min-w-0 flex-1 flex-col">
        {#if workspace.active}
          <NoteView mode={viewMode} />
        {:else}
          <div class="flex flex-1 flex-col items-center justify-center gap-3 p-6 text-center text-zinc-500" in:fade={{ duration: 220 }}>
            <span class="ot-float">
              <Icon name="file" class="h-10 w-10 text-zinc-300 dark:text-zinc-700" strokeWidth={1.4} />
            </span>
            <p class="text-sm">{t("app.emptyHint")}</p>
            <button
              type="button"
              class="ot-press flex items-center gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700"
              onclick={() => (dialog = { type: "createNote", folder: workspace.currentFolder })}
            >
              <Icon name="plus" class="h-4 w-4" />
              {t("common.newFile")}
            </button>
          </div>
        {/if}
      </main>
    </div>
  {/if}
</div>

{#if dialog?.type === "createNote"}
  <NameDialog
    title={t("name.newFileTitle")}
    submitLabel={t("common.create")}
    location={dialog.folder}
    suggest={createSuggestion}
    initialName={createSuggestion(dialog.folder)}
    onsubmit={submitName}
    onclose={() => (dialog = null)}
  />
{:else if dialog?.type === "renameNote"}
  <NameDialog
    title={t("name.renameFileTitle")}
    submitLabel={t("common.save")}
    initialName={splitName(dialog.note.name).base}
    initialKind={dialog.note.kind}
    onsubmit={submitName}
    onclose={() => (dialog = null)}
  />
{:else if dialog?.type === "createFolder"}
  <NameDialog
    title={t("name.newFolderTitle")}
    submitLabel={t("name.createFolder")}
    nameLabel={t("name.folderLabel")}
    kindSelectable={false}
    location={dialog.parent}
    suggest={folderSuggestion}
    validator={(name) => validateName(name, "folder")}
    initialName={folderSuggestion(dialog.parent)}
    onsubmit={submitName}
    onclose={() => (dialog = null)}
  />
{:else if dialog?.type === "renameFolder"}
  <NameDialog
    title={t("name.renameFolderTitle")}
    submitLabel={t("common.save")}
    nameLabel={t("name.folderLabel")}
    kindSelectable={false}
    validator={(name) => validateName(name, "folder")}
    initialName={dialog.folder.name}
    onsubmit={submitName}
    onclose={() => (dialog = null)}
  />
{:else if dialog?.type === "move"}
  <MoveDialog target={dialog.target} onclose={() => (dialog = null)} />
{:else if dialog?.type === "send"}
  <SendDialog initialPaths={dialog.paths} onclose={() => (dialog = null)} />
{:else if dialog?.type === "receive"}
  <ReceiveDialog initialFolder={workspace.currentFolder} onclose={() => (dialog = null)} onopened={onNoteOpened} />
{:else if dialog?.type === "about"}
  <AboutDialog initialTab={dialog.tab} onclose={() => (dialog = null)} />
{:else if dialog?.type === "trash"}
  <TrashDialog onclose={() => (dialog = null)} />
{:else if dialog?.type === "devices"}
  <DevicesDialog onclose={() => (dialog = null)} />
{:else if dialog?.type === "history"}
  <HistoryDialog onclose={() => (dialog = null)} />
{/if}

{#if moveReview.request}
  <MoveReviewDialog request={moveReview.request} />
{/if}
<ConfirmDialog />
{#if fileDrop}
  <div
    class="pointer-events-none fixed inset-2 z-[60] flex items-center justify-center rounded-2xl border-2 border-dashed border-sky-500 bg-sky-500/10"
    data-testid="file-drop"
    transition:fade={{ duration: 120 }}
  >
    <div class="rounded-xl bg-white px-5 py-3 text-center shadow-xl dark:bg-zinc-900">
      <p class="flex items-center justify-center gap-2 text-sm font-medium">
        <Icon name="fileImport" class="h-4 w-4 text-sky-600" />
        {t("intake.dropHere", { folder: workspace.folderLabel(fileDrop.folder) })}
      </p>
      <p class="mt-1 text-xs text-zinc-500">{t("intake.dropHint")}</p>
    </div>
  </div>
{/if}

<Toasts />

{#if scanner.active}
  <ScanOverlay />
{/if}

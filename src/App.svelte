<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {
    splitName,
    uniqueBaseName,
    validateName,
    type FolderEntry,
    type NoteEntry,
    type NoteKind,
  } from "./lib/api/notes";
  import { errorMessage } from "./lib/errors";
  import { isAndroid, onAndroidEvent } from "./lib/platform";
  import { importer } from "./lib/stores/importer.svelte";
  import { FONT_SIZE_MAX, FONT_SIZE_MIN, settings, type ViewMode } from "./lib/stores/settings.svelte";
  import { scanner } from "./lib/stores/scanner.svelte";
  import { themeState } from "./lib/stores/theme.svelte";
  import { toasts } from "./lib/stores/toast.svelte";
  import { workspace, type SaveState } from "./lib/stores/workspace.svelte";
  import AppearanceMenu from "./lib/components/AppearanceMenu.svelte";
  import Icon, { type IconName } from "./lib/components/Icon.svelte";
  import MoveDialog from "./lib/components/MoveDialog.svelte";
  import ReceiveDialog from "./lib/components/ReceiveDialog.svelte";
  import ScanOverlay from "./lib/components/ScanOverlay.svelte";
  import SendDialog from "./lib/components/SendDialog.svelte";
  import NameDialog from "./lib/components/NameDialog.svelte";
  import NoteView from "./lib/components/NoteView.svelte";
  import Sidebar, { type MoveTarget } from "./lib/components/Sidebar.svelte";
  import StorageSetup from "./lib/components/StorageSetup.svelte";
  import Toasts from "./lib/components/Toasts.svelte";

  type DialogState =
    | { type: "createNote"; folder: string }
    | { type: "renameNote"; note: NoteEntry }
    | { type: "createFolder"; parent: string }
    | { type: "renameFolder"; folder: FolderEntry }
    | { type: "move"; target: MoveTarget }
    | { type: "send"; paths: string[] }
    | { type: "receive" };

  let booting = $state(true);
  let showSetup = $state(false);
  let setupError = $state<string | null>(null);
  let wide = $state(true);
  let splitCapable = $state(true);
  let sidebarOpen = $state(true);
  let dialog = $state<DialogState | null>(null);
  let lastRefresh = 0;

  const saveLabels: Record<SaveState, string> = {
    idle: "",
    pending: "Belum tersimpan",
    saving: "Menyimpan...",
    saved: "Tersimpan",
    error: "Gagal menyimpan",
  };

  const viewModes: { value: ViewMode; label: string; icon: IconName }[] = [
    { value: "edit", label: "Edit", icon: "pencil" },
    { value: "split", label: "Berdampingan", icon: "columns" },
    { value: "preview", label: "Preview", icon: "eye" },
  ];

  const isMarkdown = $derived(workspace.active?.kind === "md");
  const viewMode = $derived<ViewMode>(
    !isMarkdown ? "edit" : settings.viewMode === "split" && !splitCapable ? "edit" : settings.viewMode,
  );

  function setViewMode(mode: ViewMode) {
    void settings.update("viewMode", mode);
  }

  function togglePreview() {
    if (!isMarkdown) return;
    setViewMode(viewMode === "preview" ? "edit" : "preview");
  }

  function changeFontSize(delta: number | null) {
    const next = delta === null ? 16 : settings.fontSize + delta;
    void settings.update("fontSize", Math.min(FONT_SIZE_MAX, Math.max(FONT_SIZE_MIN, next)));
  }

  function createSuggestion(folder: string): string {
    return uniqueBaseName("Catatan baru", "md", workspace.namesIn(folder));
  }

  function folderSuggestion(parent: string): string {
    const taken = new Set(workspace.folders.filter((f) => f.parent === parent).map((f) => f.name.toLowerCase()));
    let candidate = "Folder baru";
    let counter = 2;
    while (taken.has(candidate.toLowerCase())) candidate = `Folder baru ${counter++}`;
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
    if (await workspace.flush()) toasts.show("Tersimpan", "success", 1500);
    else toasts.show(workspace.saveError ?? "Gagal menyimpan", "error");
  }

  async function submitName(base: string, kind: NoteKind) {
    const current = dialog;
    if (!current) return;
    if (current.type === "createNote") {
      await workspace.create(base, kind, current.folder);
      onNoteOpened();
    } else if (current.type === "renameNote") {
      const renamed = await workspace.rename(current.note, base, kind);
      toasts.show(`Diganti menjadi "${renamed.name}"`, "success");
    } else if (current.type === "createFolder") {
      await workspace.createFolder(base, current.parent);
      toasts.show(`Folder "${base.trim()}" dibuat.`, "success");
    } else if (current.type === "renameFolder") {
      await workspace.renameFolder(current.folder, base);
      toasts.show(`Folder diganti menjadi "${base.trim()}"`, "success");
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
    }
  }

  $effect(() => {
    document.documentElement.classList.toggle("ot-scanning", scanner.active);
  });

  onMount(() => {
    const disposeTheme = themeState.init();
    const media = window.matchMedia("(min-width: 768px)");
    const splitMedia = window.matchMedia("(min-width: 1024px)");
    const applyLayout = () => {
      wide = media.matches;
      sidebarOpen = wide || !workspace.active;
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

    let unlistenClose: (() => void) | undefined;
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
        if (settings.storageDir) {
          try {
            await workspace.activate(settings.storageDir, true);
          } catch (error) {
            setupError = `Folder sebelumnya tidak bisa dibuka: ${errorMessage(error)}`;
            showSetup = true;
          }
        } else {
          showSetup = true;
        }
      } catch (error) {
        setupError = errorMessage(error);
        showSetup = true;
      } finally {
        sidebarOpen = wide || !workspace.active;
        booting = false;
      }
      void importer.run();
    })();

    return () => {
      disposeTheme();
      media.removeEventListener("change", applyLayout);
      splitMedia.removeEventListener("change", applySplit);
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("focus", refreshSoon);
      offResume();
      unlistenClose?.();
    };
  });
</script>

<svelte:window {onkeydown} />

<div class="contents {scanner.active ? 'invisible' : ''}">
<div class="flex h-full flex-col">
  {#if booting}
    <div class="flex flex-1 items-center justify-center text-sm text-zinc-500">Memuat...</div>
  {:else if showSetup}
    <StorageSetup
      current={workspace.dir?.path ?? null}
      initialError={setupError}
      ondone={() => {
        showSetup = false;
        setupError = null;
        sidebarOpen = wide || !workspace.active;
        void importer.run();
      }}
      oncancel={workspace.dir ? () => (showSetup = false) : undefined}
    />
  {:else}
    <header class="flex h-12 shrink-0 items-center gap-1 border-b border-zinc-200 px-2 dark:border-zinc-800">
      <button
        type="button"
        class="rounded-md p-2 hover:bg-zinc-100 dark:hover:bg-zinc-800"
        aria-label={sidebarOpen ? "Sembunyikan daftar file" : "Tampilkan daftar file"}
        onclick={() => (sidebarOpen = !sidebarOpen)}
      >
        <Icon name="menu" />
      </button>

      <div class="flex min-w-0 flex-1 items-center gap-2 px-1">
        {#if workspace.active}
          <span class="truncate text-sm font-medium">{splitName(workspace.active.name).base}</span>
          <span class="shrink-0 rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] font-semibold text-zinc-500 uppercase dark:bg-zinc-800">
            {workspace.active.kind}
          </span>
        {:else}
          <span class="text-sm font-semibold">OneType</span>
        {/if}
      </div>

      {#if workspace.active && workspace.saveState !== "idle"}
        {#if workspace.saveState === "error"}
          <button
            type="button"
            class="flex items-center gap-1.5 rounded-md px-2 py-1 text-xs text-red-600 hover:bg-red-50 dark:hover:bg-red-950"
            title={workspace.saveError ?? ""}
            onclick={saveNow}
          >
            <Icon name="alert" class="h-4 w-4" />
            <span>Coba simpan lagi</span>
          </button>
        {:else}
          <span class="flex items-center gap-1.5 px-2 text-xs text-zinc-500" aria-live="polite">
            {#if workspace.saveState === "saved"}
              <Icon name="check" class="h-4 w-4 text-emerald-600" />
            {:else}
              <span class="h-2 w-2 rounded-full {workspace.saveState === 'saving' ? 'animate-pulse bg-sky-500' : 'bg-amber-500'}"></span>
            {/if}
            <span class="hidden sm:inline">{saveLabels[workspace.saveState]}</span>
          </span>
        {/if}
      {/if}

      {#if isMarkdown}
        {#if wide}
          <div class="flex items-center gap-0.5 rounded-lg bg-zinc-100 p-0.5 dark:bg-zinc-800" role="group" aria-label="Mode tampilan">
            {#each viewModes as option (option.value)}
              {#if option.value !== "split" || splitCapable}
                <button
                  type="button"
                  class="flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs transition {viewMode === option.value
                    ? 'bg-white text-zinc-900 shadow-sm dark:bg-zinc-700 dark:text-white'
                    : 'text-zinc-500 hover:text-zinc-900 dark:hover:text-white'}"
                  aria-pressed={viewMode === option.value}
                  title={option.value === "split" ? option.label : `${option.label} (Ctrl+E)`}
                  onclick={() => setViewMode(option.value)}
                >
                  <Icon name={option.icon} class="h-4 w-4" />
                  <span class="hidden lg:inline">{option.label}</span>
                </button>
              {/if}
            {/each}
          </div>
        {:else}
          <button
            type="button"
            class="rounded-md p-2 text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
            aria-label={viewMode === "preview" ? "Kembali ke editor" : "Lihat preview"}
            onclick={togglePreview}
          >
            <Icon name={viewMode === "preview" ? "pencil" : "eye"} class="h-[18px] w-[18px]" />
          </button>
        {/if}
      {/if}

      <AppearanceMenu />

      {#if workspace.active}
        <button
          type="button"
          class="rounded-md p-2 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
          aria-label="Tutup file"
          title="Tutup file"
          onclick={() => {
            void workspace.close();
            if (!wide) sidebarOpen = true;
          }}
        >
          <Icon name="x" class="h-4 w-4" />
        </button>
      {/if}
    </header>

    <div class="relative flex min-h-0 flex-1">
      {#if sidebarOpen}
        {#if !wide}
          <button
            type="button"
            class="absolute inset-0 z-10 bg-black/30"
            aria-label="Tutup daftar file"
            onclick={() => (sidebarOpen = false)}
          ></button>
        {/if}
        <aside
          class="absolute inset-y-0 left-0 z-20 w-[min(20rem,85vw)] border-r border-zinc-200 bg-zinc-50 md:static md:z-auto md:w-72 dark:border-zinc-800 dark:bg-zinc-900"
        >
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
        </aside>
      {/if}

      <main class="flex min-w-0 flex-1 flex-col">
        {#if workspace.active}
          <NoteView mode={viewMode} />
        {:else}
          <div class="flex flex-1 flex-col items-center justify-center gap-3 p-6 text-center text-zinc-500">
            <Icon name="file" class="h-10 w-10 text-zinc-300 dark:text-zinc-700" strokeWidth={1.4} />
            <p class="text-sm">Pilih file dari daftar atau buat file baru.</p>
            <button
              type="button"
              class="flex items-center gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700"
              onclick={() => (dialog = { type: "createNote", folder: workspace.currentFolder })}
            >
              <Icon name="plus" class="h-4 w-4" />
              File baru
            </button>
          </div>
        {/if}
      </main>
    </div>
  {/if}
</div>

{#if dialog?.type === "createNote"}
  <NameDialog
    title="File baru"
    subtitle="Di {workspace.folderLabel(dialog.folder)}"
    submitLabel="Buat"
    initialName={createSuggestion(dialog.folder)}
    onsubmit={submitName}
    onclose={() => (dialog = null)}
  />
{:else if dialog?.type === "renameNote"}
  <NameDialog
    title="Ganti nama file"
    submitLabel="Simpan"
    initialName={splitName(dialog.note.name).base}
    initialKind={dialog.note.kind}
    onsubmit={submitName}
    onclose={() => (dialog = null)}
  />
{:else if dialog?.type === "createFolder"}
  <NameDialog
    title="Folder baru"
    subtitle="Di {workspace.folderLabel(dialog.parent)}"
    submitLabel="Buat folder"
    nameLabel="Nama folder"
    kindSelectable={false}
    validator={(name) => validateName(name, "folder")}
    initialName={folderSuggestion(dialog.parent)}
    onsubmit={submitName}
    onclose={() => (dialog = null)}
  />
{:else if dialog?.type === "renameFolder"}
  <NameDialog
    title="Ganti nama folder"
    submitLabel="Simpan"
    nameLabel="Nama folder"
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
{/if}

<Toasts />
</div>

{#if scanner.active}
  <ScanOverlay />
{/if}

<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { splitName, uniqueBaseName, type NoteEntry, type NoteKind } from "./lib/api/notes";
  import { errorMessage } from "./lib/errors";
  import { isAndroid } from "./lib/platform";
  import { initTheme } from "./lib/theme";
  import { settings } from "./lib/stores/settings.svelte";
  import { toasts } from "./lib/stores/toast.svelte";
  import { workspace, type SaveState } from "./lib/stores/workspace.svelte";
  import Icon from "./lib/components/Icon.svelte";
  import NameDialog from "./lib/components/NameDialog.svelte";
  import PlainEditor from "./lib/components/PlainEditor.svelte";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import StorageSetup from "./lib/components/StorageSetup.svelte";
  import Toasts from "./lib/components/Toasts.svelte";

  type NameDialogState = { mode: "create" } | { mode: "rename"; note: NoteEntry };

  let booting = $state(true);
  let showSetup = $state(false);
  let setupError = $state<string | null>(null);
  let wide = $state(true);
  let sidebarOpen = $state(true);
  let nameDialog = $state<NameDialogState | null>(null);
  let lastRefresh = 0;

  const saveLabels: Record<SaveState, string> = {
    idle: "",
    pending: "Belum tersimpan",
    saving: "Menyimpan...",
    saved: "Tersimpan",
    error: "Gagal menyimpan",
  };

  const createSuggestion = $derived(
    uniqueBaseName("Catatan baru", "md", workspace.notes.map((note) => note.name)),
  );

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
    if (!nameDialog) return;
    if (nameDialog.mode === "create") {
      await workspace.create(base, kind);
      onNoteOpened();
    } else {
      const renamed = await workspace.rename(nameDialog.note, base, kind);
      toasts.show(`Diganti menjadi "${renamed.name}"`, "success");
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (!(event.ctrlKey || event.metaKey) || showSetup) return;
    const key = event.key.toLowerCase();
    if (key === "s") {
      event.preventDefault();
      void saveNow();
    } else if (key === "n") {
      event.preventDefault();
      nameDialog = { mode: "create" };
    }
  }

  onMount(() => {
    const disposeTheme = initTheme();
    const media = window.matchMedia("(min-width: 768px)");
    const applyLayout = () => {
      wide = media.matches;
      sidebarOpen = wide || !workspace.active;
    };
    applyLayout();
    media.addEventListener("change", applyLayout);

    const onVisibility = () => {
      if (document.visibilityState === "hidden") void workspace.flush();
      else refreshSoon();
    };
    document.addEventListener("visibilitychange", onVisibility);
    window.addEventListener("focus", refreshSoon);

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
    })();

    return () => {
      disposeTheme();
      media.removeEventListener("change", applyLayout);
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("focus", refreshSoon);
      unlistenClose?.();
    };
  });
</script>

<svelte:window {onkeydown} />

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
            oncreate={() => (nameDialog = { mode: "create" })}
            onrename={(note) => (nameDialog = { mode: "rename", note })}
            onopened={onNoteOpened}
            onchangefolder={openSetup}
          />
        </aside>
      {/if}

      <main class="flex min-w-0 flex-1 flex-col">
        {#if workspace.active}
          <PlainEditor />
        {:else}
          <div class="flex flex-1 flex-col items-center justify-center gap-3 p-6 text-center text-zinc-500">
            <Icon name="file" class="h-10 w-10 text-zinc-300 dark:text-zinc-700" strokeWidth={1.4} />
            <p class="text-sm">Pilih file dari daftar atau buat file baru.</p>
            <button
              type="button"
              class="flex items-center gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700"
              onclick={() => (nameDialog = { mode: "create" })}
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

{#if nameDialog}
  {@const dialog = nameDialog}
  <NameDialog
    title={dialog.mode === "create" ? "File baru" : "Ganti nama file"}
    submitLabel={dialog.mode === "create" ? "Buat" : "Simpan"}
    initialName={dialog.mode === "create" ? createSuggestion : splitName(dialog.note.name).base}
    initialKind={dialog.mode === "create" ? "md" : dialog.note.kind}
    onsubmit={submitName}
    onclose={() => (nameDialog = null)}
  />
{/if}

<Toasts />

<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";

  let sidebarOpen = $state(true);
  let version = $state("");

  onMount(async () => {
    sidebarOpen = window.matchMedia("(min-width: 768px)").matches;
    try {
      version = await getVersion();
    } catch {
      version = "web";
    }
  });
</script>

<div class="flex h-full flex-col">
  <header
    class="flex h-12 shrink-0 items-center gap-2 border-b border-zinc-200 px-3 dark:border-zinc-800"
  >
    <button
      type="button"
      class="rounded-md p-2 hover:bg-zinc-100 dark:hover:bg-zinc-800"
      aria-label="Toggle sidebar"
      onclick={() => (sidebarOpen = !sidebarOpen)}
    >
      <svg class="h-5 w-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M4 6h16M4 12h16M4 18h16" stroke-linecap="round" />
      </svg>
    </button>
    <span class="font-semibold">OneType</span>
    <span class="ml-auto text-xs text-zinc-500">v{version}</span>
  </header>

  <div class="relative flex min-h-0 flex-1">
    {#if sidebarOpen}
      <aside
        class="absolute inset-y-0 left-0 z-20 w-72 border-r border-zinc-200 bg-zinc-50 md:static md:z-auto dark:border-zinc-800 dark:bg-zinc-900"
      >
        <div class="p-4 text-sm text-zinc-500">Daftar file</div>
      </aside>
    {/if}

    <main class="flex min-w-0 flex-1 items-center justify-center p-6 text-zinc-500">
      Editor
    </main>
  </div>
</div>

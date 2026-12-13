<script lang="ts">
  import {
    FONT_SIZE_MAX,
    FONT_SIZE_MIN,
    settings,
    type EditorFont,
    type ThemePreference,
  } from "../stores/settings.svelte";
  import { canImportDownloads } from "../api/importer";
  import { importer } from "../stores/importer.svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  let open = $state(false);

  const themes: { value: ThemePreference; label: string; icon: IconName }[] = [
    { value: "system", label: "Sistem", icon: "monitor" },
    { value: "light", label: "Terang", icon: "sun" },
    { value: "dark", label: "Gelap", icon: "moon" },
  ];

  const fonts: { value: EditorFont; label: string }[] = [
    { value: "mono", label: "Monospace" },
    { value: "sans", label: "Sans" },
  ];

  function setFontSize(size: number) {
    void settings.update("fontSize", Math.min(FONT_SIZE_MAX, Math.max(FONT_SIZE_MIN, size)));
  }

  function onwindowclick(event: MouseEvent) {
    if (open && !(event.target as HTMLElement).closest("[data-appearance]")) open = false;
  }

  function onkeydown(event: KeyboardEvent) {
    if (open && event.key === "Escape") open = false;
  }

  const segment = (active: boolean) =>
    `flex flex-1 items-center justify-center gap-1.5 rounded-md px-2 py-1.5 text-xs transition ${
      active
        ? "bg-white text-zinc-900 shadow-sm dark:bg-zinc-700 dark:text-white"
        : "text-zinc-600 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-white"
    }`;
</script>

<svelte:window onclick={onwindowclick} {onkeydown} />

<div class="relative" data-appearance>
  <button
    type="button"
    class="rounded-md p-2 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800 {open ? 'bg-zinc-100 dark:bg-zinc-800' : ''}"
    aria-label="Pengaturan tampilan"
    aria-expanded={open}
    title="Tampilan"
    onclick={() => (open = !open)}
  >
    <Icon name="type" class="h-[18px] w-[18px]" />
  </button>

  {#if open}
    <div
      class="absolute top-full right-0 z-40 mt-2 w-72 space-y-4 rounded-xl border border-zinc-200 bg-white p-4 text-sm shadow-xl dark:border-zinc-700 dark:bg-zinc-900"
      role="dialog"
      aria-label="Pengaturan tampilan"
    >
      <div>
        <p class="mb-1.5 text-xs font-medium text-zinc-500">Tema</p>
        <div class="flex gap-1 rounded-lg bg-zinc-100 p-1 dark:bg-zinc-800">
          {#each themes as theme (theme.value)}
            <button
              type="button"
              class={segment(settings.theme === theme.value)}
              aria-pressed={settings.theme === theme.value}
              onclick={() => settings.update("theme", theme.value)}
            >
              <Icon name={theme.icon} class="h-4 w-4" />
              {theme.label}
            </button>
          {/each}
        </div>
      </div>

      <div>
        <p class="mb-1.5 text-xs font-medium text-zinc-500">Ukuran huruf</p>
        <div class="flex items-center gap-2">
          <button
            type="button"
            class="rounded-md border border-zinc-200 p-1.5 hover:bg-zinc-100 disabled:opacity-40 dark:border-zinc-700 dark:hover:bg-zinc-800"
            aria-label="Perkecil huruf"
            disabled={settings.fontSize <= FONT_SIZE_MIN}
            onclick={() => setFontSize(settings.fontSize - 1)}
          >
            <Icon name="minus" class="h-4 w-4" />
          </button>
          <input
            type="range"
            min={FONT_SIZE_MIN}
            max={FONT_SIZE_MAX}
            value={settings.fontSize}
            oninput={(event) => setFontSize(Number(event.currentTarget.value))}
            class="flex-1 accent-sky-600"
            aria-label="Ukuran huruf"
          />
          <button
            type="button"
            class="rounded-md border border-zinc-200 p-1.5 hover:bg-zinc-100 disabled:opacity-40 dark:border-zinc-700 dark:hover:bg-zinc-800"
            aria-label="Perbesar huruf"
            disabled={settings.fontSize >= FONT_SIZE_MAX}
            onclick={() => setFontSize(settings.fontSize + 1)}
          >
            <Icon name="plus" class="h-4 w-4" />
          </button>
          <span class="w-10 text-right text-xs text-zinc-500 tabular-nums">{settings.fontSize}px</span>
        </div>
      </div>

      <div>
        <p class="mb-1.5 text-xs font-medium text-zinc-500">Huruf editor</p>
        <div class="flex gap-1 rounded-lg bg-zinc-100 p-1 dark:bg-zinc-800">
          {#each fonts as font (font.value)}
            <button
              type="button"
              class="{segment(settings.editorFont === font.value)} {font.value === 'mono' ? 'font-mono' : 'font-sans'}"
              aria-pressed={settings.editorFont === font.value}
              onclick={() => settings.update("editorFont", font.value)}
            >
              {font.label}
            </button>
          {/each}
        </div>
      </div>

      <label class="flex cursor-pointer items-center justify-between">
        <span class="text-sm">Nomor baris</span>
        <input
          type="checkbox"
          class="h-4 w-4 accent-sky-600"
          checked={settings.lineNumbers}
          onchange={(event) => settings.update("lineNumbers", event.currentTarget.checked)}
        />
      </label>

      {#if canImportDownloads}
        <div class="border-t border-zinc-200 pt-3 dark:border-zinc-700">
          <label class="flex cursor-pointer items-start justify-between gap-3">
            <span>
              <span class="block text-sm">Auto-Import Download</span>
              <span class="block text-xs text-zinc-500">
                Pindahkan file .md dari folder Download ke folder aktif saat aplikasi dibuka.
              </span>
            </span>
            <input
              type="checkbox"
              class="mt-0.5 h-4 w-4 shrink-0 accent-sky-600"
              checked={settings.autoImportDownloads}
              onchange={(event) => {
                const enabled = event.currentTarget.checked;
                void settings.update("autoImportDownloads", enabled, true);
                if (enabled) void importer.run(true);
              }}
            />
          </label>
        </div>
      {/if}
    </div>
  {/if}
</div>

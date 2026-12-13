<script lang="ts">
  import {
    FONT_SIZE_MAX,
    FONT_SIZE_MIN,
    settings,
    type EditorFont,
    type Language,
    type ThemePreference,
  } from "../stores/settings.svelte";
  import { canImportDownloads } from "../api/importer";
  import { LANGUAGES, t } from "../i18n/i18n.svelte";
  import { fade, pop, withViewTransition } from "../motion";
  import { importer } from "../stores/importer.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import Segmented from "./Segmented.svelte";
  import Toggle from "./Toggle.svelte";

  export interface LibraryLink {
    icon: IconName;
    label: string;
    testid: string;
    run: () => void;
  }

  let { onabout, links = [] }: { onabout?: () => void; links?: LibraryLink[] } = $props();

  let open = $state(false);

  const themes = $derived<{ value: ThemePreference; label: string; icon: "monitor" | "sun" | "moon" }[]>([
    { value: "system", label: t("theme.system"), icon: "monitor" },
    { value: "light", label: t("theme.light"), icon: "sun" },
    { value: "dark", label: t("theme.dark"), icon: "moon" },
  ]);

  const fonts: { value: EditorFont; label: string; class: string }[] = [
    { value: "mono", label: "Monospace", class: "font-mono" },
    { value: "sans", label: "Sans", class: "font-sans" },
  ];

  function setFontSize(size: number) {
    void settings.update("fontSize", Math.min(FONT_SIZE_MAX, Math.max(FONT_SIZE_MIN, size)));
  }

  function setLanguage(language: Language) {
    if (language === settings.language) return;
    withViewTransition(() => void settings.update("language", language, true));
  }

  function setTheme(theme: ThemePreference) {
    if (theme === settings.theme) return;
    withViewTransition(() => void settings.update("theme", theme));
  }

  function onwindowclick(event: MouseEvent) {
    if (open && !(event.target as HTMLElement).closest("[data-settings]")) open = false;
  }

  function onkeydown(event: KeyboardEvent) {
    if (open && event.key === "Escape") open = false;
  }
</script>

<svelte:window onclick={onwindowclick} {onkeydown} />

<div class="relative" data-settings>
  <button
    type="button"
    class="ot-press rounded-md p-2 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800 {open ? 'bg-zinc-100 dark:bg-zinc-800' : ''}"
    aria-label={t("settings.title")}
    aria-expanded={open}
    title={t("settings.title")}
    onclick={() => (open = !open)}
  >
    <Icon name="sliders" class="h-[18px] w-[18px] transition-transform duration-300 {open ? 'rotate-90' : ''}" />
  </button>

  {#if open}
    <div
      class="absolute top-full right-0 z-40 mt-2 max-h-[calc(100dvh-4.5rem)] w-72 origin-top-right space-y-4 overflow-y-auto rounded-xl border border-zinc-200 bg-white p-4 text-sm shadow-xl dark:border-zinc-700 dark:bg-zinc-900"
      role="dialog"
      aria-label={t("settings.title")}
      in:pop={{ duration: 170, y: -6, start: 0.94 }}
      out:fade={{ duration: 120 }}
    >
      <div>
        <p class="mb-1.5 flex items-center gap-1.5 text-xs font-medium text-zinc-500">
          <Icon name="globe" class="h-3.5 w-3.5" />
          {t("settings.language")}
        </p>
        <Segmented
          options={LANGUAGES}
          value={settings.language}
          onchange={setLanguage}
          label={t("settings.language")}
        />
      </div>

      <div>
        <p class="mb-1.5 text-xs font-medium text-zinc-500">{t("settings.theme")}</p>
        <Segmented options={themes} value={settings.theme} onchange={setTheme} label={t("settings.theme")} />
      </div>

      <div>
        <p class="mb-1.5 text-xs font-medium text-zinc-500">{t("settings.fontSize")}</p>
        <div class="flex items-center gap-2">
          <button
            type="button"
            class="ot-press rounded-md border border-zinc-200 p-1.5 hover:bg-zinc-100 disabled:opacity-40 dark:border-zinc-700 dark:hover:bg-zinc-800"
            aria-label={t("settings.fontSmaller")}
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
            aria-label={t("settings.fontSize")}
          />
          <button
            type="button"
            class="ot-press rounded-md border border-zinc-200 p-1.5 hover:bg-zinc-100 disabled:opacity-40 dark:border-zinc-700 dark:hover:bg-zinc-800"
            aria-label={t("settings.fontLarger")}
            disabled={settings.fontSize >= FONT_SIZE_MAX}
            onclick={() => setFontSize(settings.fontSize + 1)}
          >
            <Icon name="plus" class="h-4 w-4" />
          </button>
          <span class="w-10 text-right text-xs text-zinc-500 tabular-nums">{settings.fontSize}px</span>
        </div>
      </div>

      <div>
        <p class="mb-1.5 text-xs font-medium text-zinc-500">{t("settings.editorFont")}</p>
        <Segmented
          options={fonts}
          value={settings.editorFont}
          onchange={(value) => settings.update("editorFont", value)}
          label={t("settings.editorFont")}
        />
      </div>

      <div class="space-y-3">
        <Toggle
          label={t("settings.lineNumbers")}
          checked={settings.lineNumbers}
          onchange={(checked) => settings.update("lineNumbers", checked)}
        />
        <Toggle
          label={t("settings.animations")}
          description={t("settings.animationsHint")}
          checked={settings.animations}
          onchange={(checked) => settings.update("animations", checked, true)}
        />
      </div>

      {#if canImportDownloads}
        <div class="space-y-3 border-t border-zinc-200 pt-3 dark:border-zinc-700">
          <Toggle
            label={t("settings.autoImport")}
            description={t("settings.autoImportHint")}
            checked={settings.autoImportDownloads}
            onchange={(enabled) => {
              void settings.update("autoImportDownloads", enabled, true);
              if (enabled) void importer.run(true);
            }}
          />
          <button
            type="button"
            class="ot-press flex w-full items-center justify-center gap-1.5 rounded-lg border border-dashed border-zinc-300 px-3 py-1.5 text-zinc-700 hover:bg-zinc-100 disabled:opacity-60 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
            disabled={importer.running}
            onclick={() => importer.run(true)}
          >
            <Icon name="download" class="h-4 w-4 {importer.running ? 'animate-pulse' : ''}" />
            {importer.running ? t("settings.scanningDownload") : t("settings.scanDownload")}
          </button>
        </div>
      {/if}

      {#if links.length > 0}
        <div class="border-t border-zinc-200 pt-3 dark:border-zinc-700">
          <p class="mb-1 text-xs font-medium text-zinc-500">{t("settings.library")}</p>
          {#each links as link (link.testid)}
            <button
              type="button"
              data-testid={link.testid}
              class="ot-press flex w-full items-center gap-2 rounded-lg px-2 py-2 text-left text-zinc-700 hover:bg-zinc-100 dark:text-zinc-200 dark:hover:bg-zinc-800"
              onclick={() => {
                open = false;
                link.run();
              }}
            >
              <Icon name={link.icon} class="h-4 w-4 shrink-0 text-zinc-500" />
              <span class="flex-1">{link.label}</span>
              <Icon name="chevron" class="h-4 w-4 shrink-0 text-zinc-400" />
            </button>
          {/each}
        </div>
      {/if}

      {#if onabout}
        <div class="border-t border-zinc-200 pt-3 dark:border-zinc-700">
          <button
            type="button"
            class="ot-press flex w-full items-center gap-2 rounded-lg px-2 py-2 text-left text-zinc-700 hover:bg-zinc-100 dark:text-zinc-200 dark:hover:bg-zinc-800"
            onclick={() => {
              open = false;
              onabout();
            }}
          >
            <Icon name="info" class="h-4 w-4 shrink-0 text-zinc-500" />
            <span class="flex-1">{t("about.open")}</span>
            <Icon name="chevron" class="h-4 w-4 shrink-0 text-zinc-400" />
          </button>
        </div>
      {/if}
    </div>
  {/if}
</div>

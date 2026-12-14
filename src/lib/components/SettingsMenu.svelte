<script lang="ts">
  import {
    FONT_SIZE_MAX,
    FONT_SIZE_MIN,
    settings,
    type EditorFont,
    type Language,
    type SpellLanguages,
    type ThemePreference,
  } from "../stores/settings.svelte";
  import { updates } from "../stores/updates.svelte";
  import { toasts } from "../stores/toast.svelte";
  import { canImportDownloads } from "../api/importer";
  import { LANGUAGES, t } from "../i18n/i18n.svelte";
  import { fade, fly, pop, withViewTransition } from "../motion";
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

  type Page = "root" | "appearance" | "preferences" | "library";

  let open = $state(false);
  let page = $state<Page>("root");
  let direction = $state(1);

  const themes = $derived<{ value: ThemePreference; label: string; icon: "monitor" | "sun" | "moon" }[]>([
    { value: "system", label: t("theme.system"), icon: "monitor" },
    { value: "light", label: t("theme.light"), icon: "sun" },
    { value: "dark", label: t("theme.dark"), icon: "moon" },
  ]);

  const languageLabel = $derived(LANGUAGES.find((option) => option.value === settings.language)?.label ?? "");
  const themeLabel = $derived(themes.find((option) => option.value === settings.theme)?.label ?? "");
  const appearanceSummary = $derived(`${languageLabel} · ${themeLabel} · ${settings.fontSize}px`);
  const preferencesSummary = $derived(
    [
      settings.lineNumbers ? t("settings.lineNumbers") : null,
      settings.animations ? t("settings.animations") : null,
      settings.spellCheck ? t("settings.spellCheck") : null,
      canImportDownloads && settings.autoImportDownloads ? t("settings.autoImport") : null,
    ]
      .filter(Boolean)
      .join(" · ") || t("settings.allOff"),
  );
  const pageTitle = $derived(
    page === "appearance" ? t("settings.appearance") : page === "preferences" ? t("settings.preferences") : t("settings.library"),
  );

  function go(next: Page) {
    direction = next === "root" ? -1 : 1;
    page = next;
  }

  function toggleOpen() {
    open = !open;
    if (open) page = "root";
  }

  const fonts: { value: EditorFont; label: string; class: string }[] = [
    { value: "mono", label: "Monospace", class: "font-mono" },
    { value: "sans", label: "Sans", class: "font-sans" },
  ];

  const spellOptions = $derived<{ value: SpellLanguages; label: string }[]>([
    { value: "id", label: "Indonesia" },
    { value: "en", label: "English" },
    { value: "both", label: t("settings.spellBoth") },
  ]);

  function clearSpellWords() {
    void settings.update("spellWords", [], true);
    toasts.show(t("settings.spellCleared"));
  }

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
    if (!open) return;
    const inside = event.composedPath().some((node) => node instanceof HTMLElement && node.hasAttribute("data-settings"));
    if (!inside) open = false;
  }

  function onkeydown(event: KeyboardEvent) {
    if (!open || event.key !== "Escape") return;
    if (page === "root") open = false;
    else go("root");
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
    onclick={toggleOpen}
  >
    <Icon name="sliders" class="h-[18px] w-[18px] transition-transform duration-300 {open ? 'rotate-90' : ''}" />
  </button>

  {#if open}
    <div
      class="absolute top-full right-0 z-40 mt-2 max-h-[calc(100dvh-4.5rem)] w-72 origin-top-right overflow-x-hidden overflow-y-auto rounded-xl border border-zinc-200 bg-white text-sm shadow-xl dark:border-zinc-700 dark:bg-zinc-900"
      role="dialog"
      aria-label={t("settings.title")}
      data-testid="settings-panel"
      in:pop={{ duration: 170, y: -6, start: 0.94 }}
      out:fade={{ duration: 120 }}
    >
      {#key page}
        <div class="p-2" in:fly={{ x: 24 * direction, duration: 180 }}>
          {#if page === "root"}
            {@render entry("appearance", "sun", t("settings.appearance"), appearanceSummary)}
            {@render entry("preferences", "sliders", t("settings.preferences"), preferencesSummary)}
            {#if links.length > 0}
              {@render entry("library", "archive", t("settings.library"), t("settings.librarySummary"))}
            {/if}
            {#if onabout}
              <div class="my-1 border-t border-zinc-200 dark:border-zinc-700"></div>
              <button
                type="button"
                class="ot-press flex w-full items-center gap-3 rounded-lg px-2.5 py-2.5 text-left text-zinc-700 hover:bg-zinc-100 dark:text-zinc-200 dark:hover:bg-zinc-800"
                data-testid="settings-about"
                onclick={() => {
                  open = false;
                  onabout();
                }}
              >
                <Icon name="info" class="h-4 w-4 shrink-0 text-zinc-500" />
                <span class="flex-1 font-medium">{t("about.open")}</span>
                <Icon name="chevron" class="h-4 w-4 shrink-0 text-zinc-400" />
              </button>
            {/if}
          {:else}
            <div class="mb-1 flex items-center gap-1 border-b border-zinc-200 pb-2 dark:border-zinc-700">
              <button
                type="button"
                class="ot-press rounded-md p-1.5 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
                aria-label={t("settings.back")}
                title={t("settings.back")}
                data-testid="settings-back"
                onclick={() => go("root")}
              >
                <Icon name="chevron" class="h-4 w-4 rotate-180" />
              </button>
              <p class="font-semibold">{pageTitle}</p>
            </div>
            <div class="space-y-4 p-2">
              {#if page === "appearance"}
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
              {:else if page === "preferences"}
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

              <div class="space-y-3 border-t border-zinc-200 pt-4 dark:border-zinc-700">
                <Toggle
                  label={t("settings.spellCheck")}
                  description={t("settings.spellCheckHint")}
                  checked={settings.spellCheck}
                  onchange={(checked) => settings.update("spellCheck", checked, true)}
                />
                {#if settings.spellCheck}
                  <div data-testid="spell-languages">
                    <p class="mb-1.5 text-xs font-medium text-zinc-500">{t("settings.spellLanguages")}</p>
                    <Segmented
                      options={spellOptions}
                      value={settings.spellLanguages}
                      onchange={(value) => settings.update("spellLanguages", value, true)}
                      label={t("settings.spellLanguages")}
                    />
                  </div>
                  {#if settings.spellWords.length > 0}
                    <div class="flex items-center justify-between gap-2 text-xs text-zinc-500">
                      <span>{t("settings.spellWords", { count: settings.spellWords.length })}</span>
                      <button
                        type="button"
                        class="ot-press rounded-md px-2 py-1 font-medium text-sky-700 hover:bg-zinc-100 dark:text-sky-400 dark:hover:bg-zinc-800"
                        onclick={clearSpellWords}
                      >
                        {t("settings.spellClear")}
                      </button>
                    </div>
                  {/if}
                {/if}
              </div>

              <div class="space-y-3 border-t border-zinc-200 pt-4 dark:border-zinc-700">
                <Toggle
                  label={t("settings.updateCheck")}
                  description={t("settings.updateCheckHint")}
                  checked={settings.updateCheck}
                  onchange={(checked) => settings.update("updateCheck", checked, true)}
                />
                <button
                  type="button"
                  data-testid="update-check"
                  class="ot-press flex w-full items-center justify-center gap-1.5 rounded-lg border border-dashed border-zinc-300 px-3 py-1.5 text-zinc-700 hover:bg-zinc-100 disabled:opacity-60 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
                  disabled={updates.checking}
                  onclick={() => updates.check(true)}
                >
                  <Icon name="refresh" class="h-4 w-4 {updates.checking ? 'ot-spin' : ''}" />
                  {updates.checking ? t("settings.updateChecking") : t("settings.updateNow")}
                </button>
              </div>

              {#if canImportDownloads}
                <div class="space-y-3 border-t border-zinc-200 pt-4 dark:border-zinc-700">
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
              {:else}
              {#if links.length > 0}
                <div class="-mx-2 -my-2">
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
                    </button>
                  {/each}
                </div>
              {/if}
              {/if}
            </div>
          {/if}
        </div>
      {/key}
    </div>
  {/if}
</div>

{#snippet entry(target: Page, icon: IconName, label: string, summary: string)}
  <button
    type="button"
    class="ot-press flex w-full items-center gap-3 rounded-lg px-2.5 py-2.5 text-left hover:bg-zinc-100 dark:hover:bg-zinc-800"
    data-testid="settings-{target}"
    onclick={() => go(target)}
  >
    <span class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300">
      <Icon name={icon} class="h-4 w-4" />
    </span>
    <span class="min-w-0 flex-1">
      <span class="block font-medium text-zinc-800 dark:text-zinc-100">{label}</span>
      <span class="block truncate text-xs text-zinc-500">{summary}</span>
    </span>
    <Icon name="chevron" class="h-4 w-4 shrink-0 text-zinc-400" />
  </button>
{/snippet}

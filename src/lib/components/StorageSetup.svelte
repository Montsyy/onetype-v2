<script lang="ts">
  import { onMount } from "svelte";
  import { defaultStoragePath, internalStoragePath, pickStorageFolder } from "../api/storage";
  import { toAppError } from "../errors";
  import { LANGUAGES, t } from "../i18n/i18n.svelte";
  import { fade, fly, withViewTransition } from "../motion";
  import { androidBridge, hasAllFilesAccess, isAndroid, onAndroidEvent } from "../platform";
  import { settings, type Language } from "../stores/settings.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import Icon from "./Icon.svelte";
  import Segmented from "./Segmented.svelte";

  let {
    current = null,
    initialError = null,
    ondone,
    oncancel,
    onterms,
  }: {
    current?: string | null;
    initialError?: string | null;
    ondone: () => void;
    oncancel?: () => void;
    onterms?: () => void;
  } = $props();

  let busy = $state(false);
  let error = $state<string | null>(null);
  let hasAccess = $state(hasAllFilesAccess());
  let defaultPath = $state("");
  let internalPath = $state("");
  let awaitingPermission = $state(false);

  const shownError = $derived(error ?? initialError);

  function recheckAccess() {
    hasAccess = hasAllFilesAccess();
    if (hasAccess && awaitingPermission) {
      awaitingPermission = false;
      error = null;
    }
  }

  onMount(() => {
    defaultStoragePath().then((path) => (defaultPath = path));
    if (isAndroid) internalStoragePath().then((path) => (internalPath = path));
    const offResume = onAndroidEvent("onetype:resume", recheckAccess);
    const onVisible = () => document.visibilityState === "visible" && recheckAccess();
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      offResume();
      document.removeEventListener("visibilitychange", onVisible);
    };
  });

  function requestAccess() {
    awaitingPermission = true;
    androidBridge()?.requestAllFilesAccess();
  }

  async function use(path: string | null) {
    if (!path || busy) return;
    busy = true;
    error = null;
    try {
      await workspace.activate(path);
      ondone();
    } catch (err) {
      const appError = toAppError(err);
      error = appError.message;
      if (appError.kind === "permission") recheckAccess();
    } finally {
      busy = false;
    }
  }

  async function pick() {
    if (isAndroid && !hasAccess) {
      requestAccess();
      return;
    }
    try {
      await use(await pickStorageFolder(current));
    } catch (err) {
      error = toAppError(err).message;
    }
  }

  const needsAccess = $derived(isAndroid && !hasAccess);

  function setLanguage(language: Language) {
    if (language === settings.language) return;
    withViewTransition(() => void settings.update("language", language, true));
  }
</script>

<div class="flex h-full items-start justify-center overflow-y-auto p-4 sm:items-center" in:fade={{ duration: 200 }}>
  <div class="w-full max-w-lg py-6">
    <div class="mb-6 flex justify-end" in:fly|global={{ y: -8, duration: 260 }}>
      <div class="w-48">
        <Segmented
          options={LANGUAGES}
          value={settings.language}
          onchange={setLanguage}
          label={t("settings.language")}
          size="sm"
        />
      </div>
    </div>

    <div class="mb-6 flex items-center gap-3" in:fly|global={{ y: 12, duration: 300 }}>
      <div class="flex h-11 w-11 items-center justify-center rounded-xl bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900">
        <Icon name="folder" />
      </div>
      <div>
        <h1 class="text-lg font-semibold">{t("setup.title")}</h1>
        <p class="text-sm text-zinc-500">{t("setup.subtitle")}</p>
      </div>
    </div>

    {#if current}
      <p class="mb-4 truncate rounded-lg bg-zinc-100 px-3 py-2 text-xs text-zinc-600 dark:bg-zinc-900 dark:text-zinc-400" title={current}>
        {t("setup.current", { path: current })}
      </p>
    {/if}

    {#if shownError}
      <div
        class="ot-shake mb-4 flex gap-2 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700 dark:border-red-900 dark:bg-red-950 dark:text-red-300"
        in:fade
      >
        <Icon name="alert" class="mt-0.5 h-4 w-4 shrink-0" />
        <span>{shownError}</span>
      </div>
    {/if}

    {#if needsAccess}
      <div class="mb-4 rounded-xl border border-amber-300 bg-amber-50 p-4 dark:border-amber-900 dark:bg-amber-950/60">
        <div class="flex gap-3">
          <Icon name="shield" class="h-5 w-5 shrink-0 text-amber-600" />
          <div class="text-sm">
            <p class="font-medium text-amber-900 dark:text-amber-200">{t("setup.permissionTitle")}</p>
            <p class="mt-1 text-amber-800 dark:text-amber-300/80">{t("setup.permissionBody")}</p>
            <button
              type="button"
              class="ot-press mt-3 rounded-lg bg-amber-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-amber-700"
              onclick={requestAccess}
            >
              {awaitingPermission ? t("setup.permissionAgain") : t("setup.permissionGrant")}
            </button>
          </div>
        </div>
      </div>
    {/if}

    <div class="space-y-2">
      <button
        type="button"
        class="ot-press ot-lift flex w-full items-center gap-3 rounded-xl bg-sky-600 px-4 py-3 text-left text-white hover:bg-sky-700 disabled:opacity-50"
        onclick={pick}
        disabled={busy}
        in:fly|global={{ y: 16, duration: 320, delay: 60 }}
      >
        <Icon name="folder" />
        <span class="flex-1">
          <span class="block font-medium">{t("setup.pick")}</span>
          <span class="block text-xs text-sky-100">{t("setup.pickHint")}</span>
        </span>
      </button>

      <button
        type="button"
        class="ot-press ot-lift flex w-full items-center gap-3 rounded-xl border border-zinc-200 px-4 py-3 text-left hover:bg-zinc-50 disabled:opacity-50 dark:border-zinc-800 dark:hover:bg-zinc-900"
        onclick={() => use(defaultPath)}
        disabled={busy || !defaultPath || needsAccess}
        in:fly|global={{ y: 16, duration: 320, delay: 120 }}
      >
        <Icon name="file" />
        <span class="min-w-0 flex-1">
          <span class="block font-medium">{t("setup.useDefault")}</span>
          <span class="block truncate text-xs text-zinc-500" title={defaultPath}>{defaultPath || "..."}</span>
        </span>
      </button>

      {#if isAndroid}
        <button
          type="button"
          class="ot-press ot-lift flex w-full items-center gap-3 rounded-xl border border-zinc-200 px-4 py-3 text-left hover:bg-zinc-50 disabled:opacity-50 dark:border-zinc-800 dark:hover:bg-zinc-900"
          onclick={() => use(internalPath)}
          disabled={busy || !internalPath}
          in:fly|global={{ y: 16, duration: 320, delay: 180 }}
        >
          <Icon name="phone" />
          <span class="min-w-0 flex-1">
            <span class="block font-medium">{t("setup.internal")}</span>
            <span class="block text-xs text-zinc-500">{t("setup.internalHint")}</span>
          </span>
        </button>
      {/if}
    </div>

    {#if oncancel}
      <div class="mt-6 flex justify-end">
        <button
          type="button"
          class="ot-press rounded-lg px-4 py-2 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
          onclick={oncancel}
          disabled={busy}
        >
          {t("common.cancel")}
        </button>
      </div>
    {/if}

    {#if onterms}
      <p class="mt-8 text-center text-xs text-zinc-500" in:fade|global={{ duration: 300, delay: 240 }}>
        {t("setup.termsPrefix")}
        <button
          type="button"
          class="rounded font-medium text-sky-600 underline-offset-2 hover:underline dark:text-sky-400"
          onclick={onterms}>{t("setup.termsLink")}</button
        >.
      </p>
    {/if}
  </div>
</div>

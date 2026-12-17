<script lang="ts">
  import { onMount } from "svelte";
  import { internalStoragePath } from "../api/storage";
  import { t } from "../i18n/i18n.svelte";
  import { slide } from "../motion";
  import { androidBridge, hasAllFilesAccess, isAndroid, onAndroidEvent } from "../platform";
  import { workspace } from "../stores/workspace.svelte";
  import Icon from "./Icon.svelte";

  let hasAccess = $state(hasAllFilesAccess());
  let internalPath = $state<string | null>(null);
  let asked = $state(false);

  const dirPath = $derived(workspace.dir?.path ?? null);
  const internal = $derived(
    internalPath !== null && dirPath !== null && (dirPath === internalPath || dirPath.startsWith(`${internalPath}/`)),
  );
  const visible = $derived(isAndroid && dirPath !== null && internalPath !== null && !internal && !hasAccess);

  function recheck() {
    const granted = hasAllFilesAccess();
    if (granted && !hasAccess) {
      asked = false;
      void workspace.refresh();
    }
    hasAccess = granted;
  }

  function request() {
    asked = true;
    androidBridge()?.requestAllFilesAccess();
  }

  onMount(() => {
    if (!isAndroid) return;
    internalStoragePath()
      .then((path) => (internalPath = path.replace(/\/+$/, "")))
      .catch(() => (internalPath = ""));
    const offResume = onAndroidEvent("onetype:resume", recheck);
    const onVisible = () => document.visibilityState === "visible" && recheck();
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      offResume();
      document.removeEventListener("visibilitychange", onVisible);
    };
  });
</script>

{#if visible}
  <div
    class="shrink-0 border-b border-amber-300 bg-amber-50 px-4 py-3 dark:border-amber-900 dark:bg-amber-950/60"
    role="alert"
    data-testid="access-banner"
    transition:slide={{ duration: 180 }}
  >
    <div class="flex gap-3">
      <Icon name="shield" class="mt-0.5 h-5 w-5 shrink-0 text-amber-600" />
      <div class="min-w-0 text-sm">
        <p class="font-medium text-amber-900 dark:text-amber-200">{t("access.title")}</p>
        <p class="mt-1 text-amber-800 dark:text-amber-300/80">{t("access.body")}</p>
        <button
          type="button"
          class="ot-press mt-2 rounded-lg bg-amber-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-amber-700"
          data-testid="access-grant"
          onclick={request}
        >
          {asked ? t("setup.permissionAgain") : t("setup.permissionGrant")}
        </button>
      </div>
    </div>
  </div>
{/if}

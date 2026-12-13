<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import {
    cancelReceive,
    canScan,
    CODE_LENGTH,
    normalizeCode,
    onReceiveEvent,
    openAppSettings,
    parseQrPayload,
    receiveFiles,
    scanQr,
    setMulticast,
    type ConnectTarget,
    type ReceiveEvent,
    type ReceiveResult,
  } from "../api/transfer";
  import { toAppError } from "../errors";
  import { formatSize } from "../format";
  import { t } from "../i18n/i18n.svelte";
  import { fade, fly, scale, sheet, slide } from "../motion";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import FolderPicker from "./FolderPicker.svelte";
  import Icon from "./Icon.svelte";

  let {
    initialFolder = "",
    onclose,
    onopened,
  }: { initialFolder?: string; onclose: () => void; onopened?: () => void } = $props();

  type Phase = "input" | "receiving" | "done" | "error";

  let phase = $state<Phase>("input");
  let code = $state("");
  let folder = $state(untrack(() => initialFolder));
  let choosingFolder = $state(false);
  let progress = $state<ReceiveEvent | null>(null);
  let result = $state<ReceiveResult | null>(null);
  let error = $state<string | null>(null);
  let permissionProblem = $state(false);
  let scanning = $state(false);
  let input: HTMLInputElement | undefined = $state();

  const percent = $derived(progress && progress.total > 0 ? (progress.received / progress.total) * 100 : 0);

  async function focusInput() {
    await tick();
    input?.focus();
  }

  async function receive(target: ConnectTarget) {
    if (phase === "receiving") return;
    phase = "receiving";
    choosingFolder = false;
    progress = null;
    error = null;
    try {
      result = await receiveFiles(target, folder);
      phase = "done";
    } catch (problem) {
      const info = toAppError(problem);
      if (info.kind === "cancelled") {
        phase = "input";
        void focusInput();
      } else {
        error = info.message;
        phase = "error";
      }
    } finally {
      await workspace.refresh();
    }
  }

  function submit(event?: SubmitEvent) {
    event?.preventDefault();
    if (code.length !== CODE_LENGTH) return;
    void receive({ code, hosts: [], port: null });
  }

  function oninput() {
    code = normalizeCode(code);
    if (code.length === CODE_LENGTH) submit();
  }

  async function startScan() {
    error = null;
    permissionProblem = false;
    scanning = true;
    try {
      const raw = await scanQr();
      if (raw === null) return;
      const target = parseQrPayload(raw);
      if (!target) {
        toasts.show(t("receive.unknownQr"), "error");
        return;
      }
      code = target.code;
      await receive(target);
    } catch (problem) {
      const info = toAppError(problem);
      permissionProblem = info.kind === "permission";
      error = info.message;
      phase = "error";
    } finally {
      scanning = false;
    }
  }

  async function openReceived(path: string) {
    const note = workspace.notes.find((item) => item.path === path);
    if (note && (await workspace.open(note))) {
      onopened?.();
      onclose();
    }
  }

  function close() {
    if (phase === "receiving") void cancelReceive();
    onclose();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !scanning) close();
  }

  onMount(() => {
    setMulticast(true);
    void focusInput();
    let unlisten: (() => void) | undefined;
    let disposed = false;
    onReceiveEvent((event) => {
      if (phase === "receiving") progress = event;
    }).then((off) => {
      if (disposed) off();
      else unlisten = off;
    });
    return () => {
      disposed = true;
      unlisten?.();
      if (phase === "receiving") void cancelReceive();
      setMulticast(false);
    };
  });
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-40 flex items-end justify-center bg-black/40 sm:items-center sm:p-4" role="presentation" transition:fade>
  <div
    class="flex max-h-[92vh] w-full max-w-md flex-col rounded-t-2xl bg-white shadow-xl sm:rounded-2xl dark:bg-zinc-900"
    role="dialog"
    aria-modal="true"
    aria-labelledby="receive-title"
    transition:sheet
  >
    <div class="flex items-center gap-2 border-b border-zinc-200 px-5 py-3 dark:border-zinc-800">
      <Icon name="inbox" class="h-5 w-5 text-sky-600" />
      <h2 id="receive-title" class="flex-1 text-base font-semibold">{t("receive.title")}</h2>
      <button type="button" class="ot-press rounded-md p-1.5 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800" aria-label={t("common.close")} onclick={close}>
        <Icon name="x" class="h-4 w-4" />
      </button>
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto px-5 py-4">
      {#if phase === "input"}
        <form onsubmit={submit} class="space-y-4" in:fade={{ duration: 160 }}>
          <div>
            <label for="receive-code" class="mb-1.5 block text-sm text-zinc-600 dark:text-zinc-400">
              {t("receive.codeLabel", { length: CODE_LENGTH })}
            </label>
            <input
              id="receive-code"
              bind:this={input}
              bind:value={code}
              {oninput}
              inputmode="numeric"
              autocomplete="one-time-code"
              maxlength={CODE_LENGTH + 2}
              placeholder="000000"
              class="w-full rounded-xl border border-zinc-300 bg-white py-3 text-center font-mono text-3xl tracking-[0.4em] outline-none placeholder:text-zinc-300 focus:border-sky-500 dark:border-zinc-700 dark:bg-zinc-950 dark:placeholder:text-zinc-700"
            />
          </div>

          <div class="flex gap-2">
            {#if canScan}
              <button
                type="button"
                class="ot-press flex flex-1 items-center justify-center gap-2 rounded-lg border border-zinc-300 px-4 py-2.5 text-sm font-medium hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700 dark:hover:bg-zinc-800"
                disabled={scanning}
                onclick={startScan}
              >
                <Icon name="scan" class="h-4 w-4" />
                {t("receive.scan")}
              </button>
            {/if}
            <button
              type="submit"
              class="ot-press flex flex-1 items-center justify-center gap-2 rounded-lg bg-sky-600 px-4 py-2.5 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
              disabled={code.length !== CODE_LENGTH}
            >
              <Icon name="inbox" class="h-4 w-4" />
              {t("receive.submit")}
            </button>
          </div>

          <div class="rounded-lg bg-zinc-100 px-3 py-2 text-xs dark:bg-zinc-800">
            <div class="flex items-center gap-2">
              <Icon name="folderOpen" class="h-4 w-4 shrink-0 text-amber-500" />
              <span class="min-w-0 flex-1 truncate">{t("receive.saveTo")} <strong>{workspace.folderLabel(folder)}</strong></span>
              <button
                type="button"
                class="font-medium text-sky-600 hover:underline"
                aria-expanded={choosingFolder}
                onclick={() => (choosingFolder = !choosingFolder)}
              >
                {choosingFolder ? t("common.done") : t("common.change")}
              </button>
            </div>
            {#if choosingFolder}
              <div class="mt-2" transition:slide>
                <FolderPicker bind:value={folder} label={t("move.target")} />
              </div>
            {/if}
          </div>

          <p class="flex gap-2 text-xs text-zinc-500">
            <Icon name="wifi" class="h-4 w-4 shrink-0" />
            {t("receive.tip")}
          </p>
        </form>
      {:else if phase === "receiving"}
        <div class="flex flex-col items-center py-6 text-center" aria-live="polite" in:fade={{ duration: 160 }}>
          <span class="ot-radar relative flex h-16 w-16 items-center justify-center rounded-full bg-sky-50 text-sky-600 dark:bg-sky-950/60">
            <Icon name={progress?.state === "receiving" ? "inbox" : "wifi"} class="relative h-8 w-8" />
          </span>
          <p class="mt-3 text-sm font-medium" data-testid="receive-status">
            {#if progress?.state === "receiving"}
              {t("receive.receiving", {
                sender: progress.sender ?? t("receive.senderFallback"),
                received: progress.received,
                total: progress.total,
              })}
            {:else}
              {t("receive.searching")}
            {/if}
          </p>
          {#if progress?.file}
            <p class="mt-1 max-w-full truncate text-xs text-zinc-500">{progress.file}</p>
          {/if}
          <div class="mt-4 h-1.5 w-full overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800">
            {#if progress?.state === "receiving"}
              <div class="h-full bg-sky-500 transition-all duration-300" style:width="{percent}%"></div>
            {:else}
              <div class="ot-indeterminate h-full w-1/3 rounded-full bg-sky-500"></div>
            {/if}
          </div>
        </div>
      {:else if phase === "done" && result}
        <div class="space-y-3" in:fade={{ duration: 160 }}>
          <div class="flex items-start gap-2 rounded-lg bg-emerald-50 px-3 py-2.5 text-sm text-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-300">
            <span in:scale|global={{ start: 0.3, duration: 320, delay: 80 }}>
              <Icon name="check" class="mt-0.5 h-4 w-4 shrink-0" />
            </span>
            <span data-testid="receive-status">{t("receive.done", { count: result.files.length, sender: result.sender })}</span>
          </div>
          <ul class="divide-y divide-zinc-100 rounded-lg border border-zinc-200 dark:divide-zinc-800 dark:border-zinc-800">
            {#each result.files as file, index (file.path)}
              <li in:fly|global={{ y: 8, duration: 220, delay: 120 + Math.min(index, 8) * 45 }}>
                <button
                  type="button"
                  class="flex w-full items-center gap-2.5 px-3 py-2 text-left hover:bg-zinc-50 dark:hover:bg-zinc-800/60"
                  onclick={() => openReceived(file.path)}
                >
                  <Icon name={file.name.toLowerCase().endsWith(".md") ? "markdown" : "file"} class="h-4 w-4 shrink-0 text-sky-600" />
                  <span class="min-w-0 flex-1">
                    <span class="block truncate text-sm">{file.name}</span>
                    <span class="block truncate text-[11px] text-zinc-500">
                      {workspace.folderLabel([folder, file.folder].filter(Boolean).join("/"))} · {formatSize(file.size)}
                      {#if file.name !== file.original}· {t("receive.originalName", { name: file.original })}{/if}
                    </span>
                  </span>
                </button>
              </li>
            {/each}
          </ul>
        </div>
      {:else}
        <div class="space-y-3" in:fade={{ duration: 160 }}>
          <div class="ot-shake flex items-start gap-2 rounded-lg bg-red-50 px-3 py-2.5 text-sm text-red-700 dark:bg-red-950/50 dark:text-red-300">
            <Icon name="alert" class="mt-0.5 h-4 w-4 shrink-0" />
            <span data-testid="receive-status">{error}</span>
          </div>
          {#if permissionProblem}
            <button type="button" class="text-sm font-medium text-sky-600 hover:underline" onclick={() => openAppSettings()}>
              {t("receive.openSettings")}
            </button>
          {/if}
        </div>
      {/if}
    </div>

    <div class="flex justify-end gap-2 border-t border-zinc-200 px-5 py-3 dark:border-zinc-800">
      {#if phase === "receiving"}
        <button
          type="button"
          class="ot-press rounded-lg border border-zinc-300 px-4 py-2 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
          onclick={() => cancelReceive()}
        >
          {t("common.cancel")}
        </button>
      {:else if phase === "error" || phase === "done"}
        <button
          type="button"
          class="ot-press rounded-lg px-4 py-2 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
          onclick={() => {
            phase = "input";
            code = "";
            void focusInput();
          }}
        >
          {phase === "done" ? t("receive.again") : t("receive.retry")}
        </button>
        <button type="button" class="ot-press rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700" onclick={close}>
          {t("common.close")}
        </button>
      {:else}
        <button
          type="button"
          class="ot-press rounded-lg px-4 py-2 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
          onclick={close}
        >
          {t("common.cancel")}
        </button>
      {/if}
    </div>
  </div>
</div>

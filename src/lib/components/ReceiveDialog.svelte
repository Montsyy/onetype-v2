<script lang="ts">
  import { dismiss } from "../dismiss";
  import { onMount, tick, untrack } from "svelte";
  import {
    cancelReceive,
    canScan,
    CODE_LENGTH,
    discardConflicts,
    normalizeCode,
    onReceiveEvent,
    openAppSettings,
    parseQrPayload,
    receiveFiles,
    resolveConflicts,
    scanQr,
    setMulticast,
    type ConnectTarget,
    type ReceiveEvent,
    type ReceiveResult,
    type ReceivedFile,
    type Resolution,
  } from "../api/transfer";
  import { toAppError } from "../errors";
  import { formatSize } from "../format";
  import { t, type MessageKey } from "../i18n/i18n.svelte";
  import { fade, fly, scale, sheet, slide } from "../motion";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import ConflictReview from "./ConflictReview.svelte";
  import { settings } from "../stores/settings.svelte";
  import FolderPicker from "./FolderPicker.svelte";
  import Segmented from "./Segmented.svelte";
  import Icon from "./Icon.svelte";

  let {
    initialFolder = "",
    onclose,
    onopened,
  }: { initialFolder?: string; onclose: () => void; onopened?: () => void } = $props();

  type Phase = "input" | "receiving" | "conflicts" | "done" | "error";
  type Status = "new" | "identical" | "replaced" | "copy" | "skipped" | "failed";

  interface Entry {
    key: string;
    file: ReceivedFile;
    status: Status;
    error?: string;
  }

  const statusLabel: Record<Exclude<Status, "failed">, MessageKey> = {
    new: "receive.statusNew",
    identical: "receive.statusIdentical",
    replaced: "receive.statusReplaced",
    copy: "receive.statusCopy",
    skipped: "receive.statusSkipped",
  };
  const statusClass: Record<Status, string> = {
    new: "bg-sky-100 text-sky-700 dark:bg-sky-950 dark:text-sky-300",
    identical: "bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300",
    replaced: "bg-emerald-100 text-emerald-700 dark:bg-emerald-950 dark:text-emerald-300",
    copy: "bg-violet-100 text-violet-700 dark:bg-violet-950 dark:text-violet-300",
    skipped: "bg-amber-100 text-amber-700 dark:bg-amber-950 dark:text-amber-300",
    failed: "bg-red-100 text-red-700 dark:bg-red-950 dark:text-red-300",
  };

  let phase = $state<Phase>("input");
  let code = $state("");
  let folder = $state(untrack(() => initialFolder));
  let choosingFolder = $state(false);
  let progress = $state<ReceiveEvent | null>(null);
  let result = $state<ReceiveResult | null>(null);
  let entries = $state<Entry[]>([]);
  let choices = $state<Record<number, Resolution>>({});
  let resolving = $state(false);
  let error = $state<string | null>(null);
  let permissionProblem = $state(false);
  let scanning = $state(false);
  let input: HTMLInputElement | undefined = $state();

  const percent = $derived(progress && progress.total > 0 ? (progress.received / progress.total) * 100 : 0);
  const remaining = $derived(result ? result.conflicts.filter((item) => !choices[item.id]).length : 0);
  const marked = $derived(entries.some((entry) => entry.status !== "new"));

  function baseEntries(received: ReceiveResult): Entry[] {
    return [
      ...received.files.map((file) => ({ key: `new:${file.path}`, file, status: "new" as const })),
      ...received.identical.map((file) => ({ key: `same:${file.path}`, file, status: "identical" as const })),
    ];
  }

  function statusText(entry: Entry): string {
    return entry.status === "failed" ? t("receive.statusFailed", { error: entry.error ?? "" }) : t(statusLabel[entry.status]);
  }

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
    result = null;
    entries = [];
    choices = {};
    try {
      await workspace.flush();
      const received = await receiveFiles(target, folder, settings.receiveKeepFolders);
      result = received;
      entries = baseEntries(received);
      phase = received.conflicts.length > 0 ? "conflicts" : "done";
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

  async function applyChoices() {
    if (!result || remaining > 0 || resolving) return;
    resolving = true;
    try {
      await workspace.flush();
      const resolved = await resolveConflicts(result.conflicts.map((item) => ({ id: item.id, action: choices[item.id] })));
      const extra: Entry[] = [];
      for (const item of resolved) {
        const conflict = result.conflicts.find((entry) => entry.id === item.id);
        if (!conflict) continue;
        const existing: ReceivedFile = {
          name: conflict.name,
          folder: conflict.folder,
          path: conflict.path,
          original: conflict.original,
          size: conflict.existingSize,
        };
        if (item.error) extra.push({ key: `fail:${item.id}`, file: existing, status: "failed", error: item.error });
        else if (item.action === "skip" || !item.file) extra.push({ key: `skip:${item.id}`, file: existing, status: "skipped" });
        else extra.push({ key: `${item.action}:${item.id}`, file: item.file, status: item.action === "replace" ? "replaced" : "copy" });
      }
      entries = [...entries, ...extra];
      phase = "done";
    } catch (problem) {
      error = toAppError(problem).message;
      phase = "error";
    } finally {
      resolving = false;
      await workspace.refresh();
    }
  }

  function discardPending() {
    if (phase !== "conflicts" || !result) return;
    void discardConflicts();
    toasts.show(t("conflict.discarded", { count: result.conflicts.length }), "info", 6000);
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
    discardPending();
    onclose();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !scanning && !resolving) close();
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
      if (phase === "conflicts") void discardConflicts();
      setMulticast(false);
    };
  });
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-40 flex items-end justify-center bg-black/40 sm:items-center sm:p-4" role="presentation" use:dismiss={() => !scanning && !resolving && close()} transition:fade>
  <div
    class="flex max-h-[92vh] w-full {phase === 'conflicts' ? 'max-w-2xl' : 'max-w-md'} flex-col rounded-t-2xl bg-white shadow-xl sm:rounded-2xl dark:bg-zinc-900"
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
            <div class="mt-2 border-t border-zinc-200 pt-2 dark:border-zinc-700" data-testid="receive-layout">
              <Segmented
                size="sm"
                label={t("receive.layout")}
                options={[
                  { value: "keep", label: t("receive.keepFolders"), icon: "folder" },
                  { value: "flat", label: t("receive.flatten"), icon: "file" },
                ]}
                value={settings.receiveKeepFolders ? "keep" : "flat"}
                onchange={(value) => void settings.update("receiveKeepFolders", value === "keep")}
              />
              <p class="mt-1.5 text-[11px] text-zinc-500">{settings.receiveKeepFolders ? t("receive.keepFoldersHint") : t("receive.flattenHint")}</p>
            </div>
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
      {:else if phase === "conflicts" && result}
        <div in:fade={{ duration: 160 }}>
          <ConflictReview
            mode="receive"
            items={result.conflicts.map((item) => ({ ...item, location: [folder, item.folder].filter(Boolean).join("/") }))}
            sender={result.sender}
            bind:choices
          />
        </div>
      {:else if phase === "done" && result}
        <div class="space-y-3" in:fade={{ duration: 160 }}>
          <div class="flex items-start gap-2 rounded-lg bg-emerald-50 px-3 py-2.5 text-sm text-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-300">
            <span in:scale|global={{ start: 0.3, duration: 320, delay: 80 }}>
              <Icon name="check" class="mt-0.5 h-4 w-4 shrink-0" />
            </span>
            <span data-testid="receive-status">{t("receive.done", { count: entries.length, sender: result.sender })}</span>
          </div>
          {#if result.identical.length > 0}
            <p class="text-xs text-zinc-500" data-testid="receive-identical">{t("receive.identical", { count: result.identical.length })}</p>
          {/if}
          <ul class="divide-y divide-zinc-100 rounded-lg border border-zinc-200 dark:divide-zinc-800 dark:border-zinc-800">
            {#each entries as entry, index (entry.key)}
              {@const file = entry.file}
              <li in:fly|global={{ y: 8, duration: 220, delay: 120 + Math.min(index, 8) * 45 }} data-status={entry.status}>
                <button
                  type="button"
                  class="flex w-full items-center gap-2.5 px-3 py-2 text-left hover:bg-zinc-50 dark:hover:bg-zinc-800/60"
                  onclick={() => openReceived(file.path)}
                >
                  <Icon name={file.name.toLowerCase().endsWith(".md") ? "markdown" : "file"} class="h-4 w-4 shrink-0 text-sky-600" />
                  <span class="min-w-0 flex-1">
                    <span class="flex items-center gap-1.5">
                      <span class="truncate text-sm">{file.name}</span>
                      {#if marked && entry.status !== "failed"}
                        <span class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-semibold {statusClass[entry.status]}">{statusText(entry)}</span>
                      {/if}
                    </span>
                    {#if entry.status === "failed"}
                      <span class="block text-[11px] text-red-600 dark:text-red-400">{statusText(entry)}</span>
                    {/if}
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
      {:else if phase === "conflicts"}
        <p class="mr-auto self-center text-xs {remaining ? 'text-amber-600 dark:text-amber-400' : 'text-zinc-500'}" data-testid="conflict-remaining">
          {remaining ? t("conflict.remaining", { count: remaining }) : t("conflict.ready")}
        </p>
        <button
          type="button"
          class="ot-press rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
          disabled={remaining > 0 || resolving}
          onclick={applyChoices}
        >
          {t("conflict.apply")}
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

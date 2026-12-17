<script lang="ts">
  import { dismiss } from "../dismiss";
  import { onDestroy, onMount } from "svelte";
  import {
    applySync,
    cancelPairing,
    discardSync,
    hostPairing,
    joinPairing,
    planSync,
    removePeer,
    setPeerSync,
    type PairCode,
    type SyncPreview,
    type TrustedDevice,
  } from "../api/peers";
  import { setMulticast, type Resolution } from "../api/transfer";
  import { errorMessage } from "../errors";
  import { formatModified } from "../format";
  import { isAndroid } from "../platform";
  import { t } from "../i18n/i18n.svelte";
  import { fade, sheet, slide } from "../motion";
  import { confirmation } from "../stores/confirm.svelte";
  import { peers } from "../stores/peers.svelte";
  import { AUTO_SYNC_MAX_MINUTES, AUTO_SYNC_PRESETS, clampAutoSync, settings } from "../stores/settings.svelte";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import ConflictReview from "./ConflictReview.svelte";
  import Icon from "./Icon.svelte";
  import Segmented from "./Segmented.svelte";
  import Toggle from "./Toggle.svelte";

  let { onclose }: { onclose: () => void } = $props();

  type View = "list" | "host" | "join" | "review";

  let view = $state<View>("list");
  let loading = $state(true);
  let busy = $state<string | null>(null);
  let pairCode = $state<PairCode | null>(null);
  let codeInput = $state("");
  let joinError = $state<string | null>(null);
  let preview = $state<SyncPreview | null>(null);
  let choices = $state<Record<number, Resolution>>({});
  let now = $state(Date.now());
  let ticker: ReturnType<typeof setInterval> | undefined;

  const remaining = $derived(pairCode ? Math.max(0, Math.round((pairCode.expiresAt - now) / 1000)) : 0);
  const countdown = $derived(`${Math.floor(remaining / 60)}:${String(remaining % 60).padStart(2, "0")}`);
  const formattedCode = $derived(pairCode ? `${pairCode.code.slice(0, 3)} ${pairCode.code.slice(3)}` : "");
  const unresolved = $derived(preview ? preview.conflicts.filter((item) => !choices[item.id]).length : 0);
  const devices = $derived(peers.devices);
  type SyncUnit = "minutes" | "hours";

  const intervals = $derived([
    ...AUTO_SYNC_PRESETS.map((value) => ({
      value: String(value),
      label:
        value === 0 ? t("devices.autoSyncOff") : value === 60 ? t("devices.autoSyncHour") : t("devices.autoSyncMinutes", { count: value }),
    })),
    { value: "custom", label: t("devices.autoSyncCustom") },
  ]);
  const units = $derived<{ value: SyncUnit; label: string }[]>([
    { value: "minutes", label: t("devices.unitMinutes") },
    { value: "hours", label: t("devices.unitHours") },
  ]);

  function unitFor(minutes: number): SyncUnit {
    return minutes >= 60 && minutes % 60 === 0 ? "hours" : "minutes";
  }

  function unitMax(unit: SyncUnit): number {
    return unit === "hours" ? AUTO_SYNC_MAX_MINUTES / 60 : AUTO_SYNC_MAX_MINUTES;
  }

  function parseAmount(raw: string, unit: SyncUnit): number | null {
    const text = raw.trim();
    if (!/^\d+$/.test(text)) return null;
    const amount = Number(text);
    return amount >= 1 && amount <= unitMax(unit) ? amount : null;
  }

  function toMinutes(amount: number, unit: SyncUnit): number {
    return unit === "hours" ? amount * 60 : amount;
  }

  function formatInterval(minutes: number): string {
    const hours = Math.floor(minutes / 60);
    const rest = minutes % 60;
    const parts: string[] = [];
    if (hours) parts.push(t("devices.durationHours", { count: hours }));
    if (rest || !hours) parts.push(t("devices.durationMinutes", { count: rest }));
    return parts.join(" ");
  }

  const startMinutes = settings.autoSyncMinutes;
  const startUnit = unitFor(startMinutes);
  let customOpen = $state(!AUTO_SYNC_PRESETS.includes(startMinutes));
  let customUnit = $state<SyncUnit>(startUnit);
  let customAmount = $state(String(startUnit === "hours" ? startMinutes / 60 : startMinutes));

  const autoSyncValue = $derived(customOpen ? "custom" : String(settings.autoSyncMinutes));
  const customInvalid = $derived(customOpen && parseAmount(customAmount, customUnit) === null);

  $effect(() => {
    peers.manual = view === "review" || (busy !== null && busy !== "host");
  });

  function saveAutoSync(minutes: number) {
    const next = clampAutoSync(minutes);
    if (next !== settings.autoSyncMinutes) void settings.update("autoSyncMinutes", next, true);
  }

  function setAutoSync(value: string) {
    if (value === "custom") {
      const current = settings.autoSyncMinutes || 10;
      customOpen = true;
      customUnit = unitFor(current);
      customAmount = String(customUnit === "hours" ? current / 60 : current);
      saveAutoSync(current);
      return;
    }
    customOpen = false;
    saveAutoSync(Number(value));
  }

  function typeCustom(raw: string) {
    customAmount = raw;
    const amount = parseAmount(raw, customUnit);
    if (amount !== null) saveAutoSync(toMinutes(amount, customUnit));
  }

  function commitCustom() {
    const rounded = Math.round(Number(customAmount.trim()));
    const amount = Number.isFinite(rounded) && rounded >= 1 ? Math.min(unitMax(customUnit), rounded) : 1;
    customAmount = String(amount);
    saveAutoSync(toMinutes(amount, customUnit));
  }

  function setUnit(unit: SyncUnit) {
    if (unit === customUnit) return;
    const minutes = toMinutes(parseAmount(customAmount, customUnit) ?? 1, customUnit);
    const amount = unit === "hours" ? Math.min(unitMax(unit), Math.max(1, Math.round(minutes / 60))) : minutes;
    customUnit = unit;
    customAmount = String(amount);
    saveAutoSync(toMinutes(amount, unit));
  }

  $effect(() => {
    if (view === "host" && pairCode && remaining === 0) {
      void stopHosting();
    }
  });

  async function load() {
    try {
      await peers.load(false);
      loading = false;
      await peers.load(true);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      loading = false;
    }
  }

  async function startHosting() {
    busy = "host";
    try {
      pairCode = await hostPairing();
      view = "host";
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      busy = null;
    }
  }

  async function stopHosting() {
    pairCode = null;
    view = "list";
    await cancelPairing().catch(() => undefined);
  }

  async function join() {
    joinError = null;
    busy = "join";
    try {
      const device = await joinPairing(codeInput);
      toasts.show(t("devices.pairedWith", { name: device.name }), "success");
      codeInput = "";
      view = "list";
      await peers.load(false);
      void peers.load(true).catch(() => undefined);
    } catch (error) {
      joinError = errorMessage(error);
    } finally {
      busy = null;
    }
  }

  async function toggleSync(device: TrustedDevice, on: boolean) {
    try {
      await setPeerSync(device.id, on);
      await peers.load(false);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    }
  }

  async function remove(device: TrustedDevice) {
    const confirmed = await confirmation.ask({
      title: t("devices.removeTitle"),
      message: t("devices.removeMessage", { name: device.name }),
      confirmLabel: t("devices.remove"),
      danger: true,
    });
    if (!confirmed) return;
    busy = device.id;
    try {
      await removePeer(device.id);
      toasts.show(t("devices.removed", { name: device.name }));
      await peers.load(false);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      busy = null;
    }
  }

  function hasChanges(plan: SyncPreview): boolean {
    return plan.pull + plan.push + plan.deleteLocal + plan.deleteRemote + plan.conflicts.length > 0;
  }

  async function sync(device: TrustedDevice) {
    busy = device.id;
    try {
      await workspace.flush();
      const plan = await planSync(device.id);
      if (!hasChanges(plan)) {
        await applySync(plan.planId, []);
        toasts.show(t("devices.upToDate", { name: device.name }), "success");
        await peers.load(false);
        return;
      }
      preview = plan;
      choices = {};
      view = "review";
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      busy = null;
    }
  }

  async function cancelReview() {
    if (preview) await discardSync(preview.planId).catch(() => undefined);
    preview = null;
    view = "list";
  }

  async function confirmSync() {
    if (!preview || unresolved > 0) return;
    busy = "apply";
    const plan = preview;
    try {
      const summary = await applySync(
        plan.planId,
        plan.conflicts.map((item) => ({ id: item.id, action: choices[item.id] })),
      );
      const changed = summary.pulled + summary.pushed + summary.deleted + summary.copies;
      toasts.show(
        t("devices.synced", { name: plan.device, count: changed }),
        summary.failed ? "error" : "success",
        summary.failed ? 7000 : 3500,
      );
      if (summary.failed) toasts.show(t("devices.syncFailed", { count: summary.failed }), "error", 7000);
      preview = null;
      view = "list";
      await workspace.refresh();
      await peers.load(false);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      busy = null;
    }
  }

  function close() {
    if (view === "host") void cancelPairing().catch(() => undefined);
    if (preview) void discardSync(preview.planId).catch(() => undefined);
    onclose();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !confirmation.current) close();
  }

  onMount(() => {
    setMulticast(true);
    ticker = setInterval(() => (now = Date.now()), 1000);
    void load().then(() => {
      const requested = peers.reviewRequest;
      peers.reviewRequest = null;
      const device = requested ? peers.devices.find((item) => item.id === requested) : null;
      if (device) void sync(device);
    });
  });

  onDestroy(() => {
    peers.manual = false;
    clearInterval(ticker);
    setMulticast(false);
  });
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-40 flex items-end justify-center bg-black/40 sm:items-center sm:p-4" role="presentation" use:dismiss={close} transition:fade>
  <div
    class="flex max-h-[88vh] w-full max-w-lg flex-col rounded-t-2xl bg-white shadow-xl sm:rounded-2xl dark:bg-zinc-900"
    role="dialog"
    aria-modal="true"
    aria-labelledby="devices-title"
    data-testid="devices-dialog"
    transition:sheet
  >
    <div class="flex items-center gap-2 border-b border-zinc-200 px-5 py-3 dark:border-zinc-800">
      <Icon name={view === "review" ? "sync" : "devices"} class="h-5 w-5 text-zinc-500" />
      <div class="min-w-0 flex-1">
        <h2 id="devices-title" class="text-base font-semibold">
          {view === "review" && preview ? t("devices.reviewTitle", { name: preview.device }) : t("devices.title")}
        </h2>
        <p class="truncate text-xs text-zinc-500">
          {peers.info ? t("devices.thisDevice", { name: peers.info.name }) : t("devices.subtitle")}
        </p>
      </div>
      <button type="button" class="ot-press rounded-md p-1.5 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800" aria-label={t("common.close")} onclick={close}>
        <Icon name="x" class="h-4 w-4" />
      </button>
    </div>

    <div class="min-h-40 flex-1 overflow-y-auto px-4 py-4">
      {#if view === "host" && pairCode}
        <div class="flex flex-col items-center gap-3 py-4 text-center" data-testid="pair-host" in:fade>
          <p class="text-sm text-zinc-600 dark:text-zinc-300">{t("devices.hostIntro")}</p>
          <p class="font-mono text-4xl font-semibold tracking-[0.2em]" data-testid="pair-code">{formattedCode}</p>
          <p class="text-xs text-zinc-500">{t("devices.expiresIn", { time: countdown })}</p>
          <p class="max-w-sm text-xs text-zinc-500">{t("devices.hostHint")}</p>
        </div>
      {:else if view === "join"}
        <form
          class="space-y-3 py-2"
          data-testid="pair-join"
          onsubmit={(event) => {
            event.preventDefault();
            void join();
          }}
          in:fade
        >
          <p class="text-sm text-zinc-600 dark:text-zinc-300">{t("devices.joinIntro")}</p>
          <input
            class="w-full rounded-lg border border-zinc-300 bg-transparent px-3 py-2.5 text-center font-mono text-2xl tracking-[0.3em] outline-none focus:border-sky-600 dark:border-zinc-700"
            inputmode="numeric"
            autocomplete="off"
            maxlength="7"
            placeholder="000000"
            aria-label={t("devices.codeLabel")}
            data-testid="pair-input"
            bind:value={codeInput}
          />
          {#if joinError}
            <p class="text-xs text-red-600 dark:text-red-400" data-testid="pair-error" transition:slide>{joinError}</p>
          {/if}
        </form>
      {:else if view === "review" && preview}
        <div class="space-y-3" data-testid="sync-review">
          <ul class="grid grid-cols-2 gap-2 text-xs" data-testid="sync-counts">
            {#each [["devices.countPull", preview.pull], ["devices.countPush", preview.push], ["devices.countDeleteLocal", preview.deleteLocal], ["devices.countDeleteRemote", preview.deleteRemote]] as const as [key, count] (key)}
              {#if count > 0}
                <li class="rounded-lg bg-zinc-50 px-3 py-2 dark:bg-zinc-800/60">{t(key, { count })}</li>
              {/if}
            {/each}
          </ul>
          {#if preview.deleteLocal + preview.deleteRemote > 0}
            <p class="text-xs text-zinc-500">{t("devices.trashNote")}</p>
          {/if}
          {#if preview.conflicts.length}
            <ConflictReview
              mode="sync"
              sender={preview.device}
              items={preview.conflicts.map((item) => ({ ...item, location: item.folder }))}
              bind:choices
            />
          {/if}
        </div>
      {:else if loading}
        <p class="py-10 text-center text-sm text-zinc-500">{t("common.loading")}</p>
      {:else}
        {#if devices.length === 0}
          <div class="flex flex-col items-center gap-2 py-8 text-center text-sm text-zinc-500" data-testid="devices-empty" in:fade>
            <Icon name="devices" class="h-8 w-8 text-zinc-300 dark:text-zinc-700" strokeWidth={1.4} />
            <p>{t("devices.empty")}</p>
            <p class="max-w-sm text-xs">{t("devices.emptyHint")}</p>
          </div>
        {:else}
          <div class="mb-3 rounded-lg border border-zinc-200 p-3 dark:border-zinc-800" data-testid="auto-sync">
            <p class="mb-1 text-sm font-medium">{t("devices.autoSync")}</p>
            <p class="mb-2 text-[11px] text-zinc-500">{t("devices.autoSyncHint")}</p>
            <div class="@container">
              <Segmented
                options={intervals}
                value={autoSyncValue}
                onchange={setAutoSync}
                label={t("devices.autoSync")}
                layout="grid grid-cols-3 @sm:grid-cols-6"
              />
            </div>
            {#if customOpen}
              <div class="mt-2" data-testid="auto-sync-custom" transition:slide={{ duration: 160 }}>
                <div class="flex flex-wrap items-center gap-2">
                  <span class="text-xs text-zinc-500">{t("devices.autoSyncEvery")}</span>
                  <input
                    type="text"
                    inputmode="numeric"
                    autocomplete="off"
                    maxlength="4"
                    class="w-20 rounded-md border bg-transparent px-2 py-1 text-center text-sm tabular-nums outline-none {customInvalid
                      ? 'border-red-500 focus:border-red-500 dark:border-red-500'
                      : 'border-zinc-300 focus:border-sky-600 dark:border-zinc-700'}"
                    aria-label={t("devices.autoSyncAmount")}
                    aria-invalid={customInvalid}
                    data-testid="auto-sync-amount"
                    value={customAmount}
                    oninput={(event) => typeCustom(event.currentTarget.value)}
                    onchange={commitCustom}
                    onkeydown={(event) => {
                      if (event.key === "Enter") event.currentTarget.blur();
                    }}
                  />
                  <div class="min-w-36 flex-1">
                    <Segmented size="sm" options={units} value={customUnit} onchange={setUnit} label={t("devices.autoSyncUnit")} />
                  </div>
                </div>
                <p class="mt-1.5 text-[11px] {customInvalid ? 'text-red-600 dark:text-red-400' : 'text-zinc-500'}" data-testid="auto-sync-summary">
                  {customInvalid
                    ? t(customUnit === "hours" ? "devices.autoSyncRangeHours" : "devices.autoSyncRangeMinutes")
                    : t("devices.autoSyncSummary", { interval: formatInterval(settings.autoSyncMinutes) })}
                </p>
              </div>
            {/if}
            {#if isAndroid}
              <div class="mt-3 border-t border-zinc-200 pt-3 dark:border-zinc-800" data-testid="background-sync">
                <Toggle
                  label={t("devices.background")}
                  description={t("devices.backgroundHint")}
                  checked={settings.backgroundSync}
                  onchange={(checked) => settings.update("backgroundSync", checked, true)}
                />
              </div>
            {/if}
          </div>
          <ul class="space-y-2">
            {#each devices as device (device.id)}
              <li class="rounded-lg border border-zinc-200 p-3 dark:border-zinc-800" data-testid="device-item" out:slide={{ duration: 160 }}>
                <div class="flex items-start gap-3">
                  <span class="relative mt-0.5 shrink-0">
                    <Icon name="devices" class="h-5 w-5 text-sky-600" />
                    <span
                      class="absolute -right-0.5 -bottom-0.5 h-2.5 w-2.5 rounded-full border-2 border-white dark:border-zinc-900 {device.online ? 'bg-emerald-500' : 'bg-zinc-300 dark:bg-zinc-600'}"
                      data-testid="device-status"
                      data-online={device.online}
                    ></span>
                  </span>
                  <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-medium" data-testid="device-name">{device.name}</p>
                    <p class="truncate text-[11px] text-zinc-500">
                      {device.online ? t("devices.online") : peers.probing ? t("devices.checking") : t("devices.offline")}
                      · {device.lastSync ? t("devices.lastSync", { time: formatModified(device.lastSync) }) : t("devices.neverSynced")}
                    </p>
                  </div>
                </div>
                <div class="mt-3">
                  <Toggle
                    checked={device.sync}
                    label={t("devices.syncToggle")}
                    description={device.sync ? t("devices.syncOnHint") : t("devices.syncOffHint")}
                    onchange={(on) => void toggleSync(device, on)}
                  />
                </div>
                <div class="mt-3 flex gap-2">
                  <button
                    type="button"
                    class="ot-press flex flex-1 items-center justify-center gap-1.5 rounded-md bg-sky-600 px-3 py-2 text-xs font-medium text-white hover:bg-sky-700 disabled:opacity-50"
                    disabled={busy !== null || !device.sync}
                    data-testid="device-sync"
                    onclick={() => sync(device)}
                  >
                    <Icon name="sync" class="h-3.5 w-3.5 {busy === device.id ? 'animate-spin' : ''}" />
                    {busy === device.id ? t("devices.syncing") : t("devices.syncNow")}
                  </button>
                  <button
                    type="button"
                    class="ot-press flex items-center gap-1.5 rounded-md border border-zinc-200 px-3 py-2 text-xs font-medium text-red-600 hover:bg-red-50 disabled:opacity-50 dark:border-zinc-700 dark:hover:bg-red-950/40"
                    disabled={busy !== null}
                    data-testid="device-remove"
                    onclick={() => remove(device)}
                  >
                    <Icon name="trash" class="h-3.5 w-3.5" />
                    {t("devices.remove")}
                  </button>
                </div>
              </li>
            {/each}
          </ul>
        {/if}
        <p class="mt-4 text-[11px] text-zinc-500">{t("devices.securityNote")}</p>
      {/if}
    </div>

    <div class="flex flex-wrap justify-end gap-2 border-t border-zinc-200 px-5 py-3 dark:border-zinc-800">
      {#if view === "host"}
        <button type="button" class="ot-press rounded-md px-3 py-2 text-sm font-medium hover:bg-zinc-100 dark:hover:bg-zinc-800" data-testid="pair-cancel" onclick={stopHosting}>
          {t("common.cancel")}
        </button>
      {:else if view === "join"}
        <button type="button" class="ot-press rounded-md px-3 py-2 text-sm font-medium hover:bg-zinc-100 dark:hover:bg-zinc-800" onclick={() => ((view = "list"), (joinError = null))}>
          {t("common.cancel")}
        </button>
        <button
          type="button"
          class="ot-press rounded-md bg-sky-600 px-3 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
          disabled={busy !== null || codeInput.replace(/\D/g, "").length < 6}
          data-testid="pair-connect"
          onclick={join}
        >
          {busy === "join" ? t("devices.connecting") : t("devices.connect")}
        </button>
      {:else if view === "review"}
        <button type="button" class="ot-press rounded-md px-3 py-2 text-sm font-medium hover:bg-zinc-100 dark:hover:bg-zinc-800" data-testid="sync-cancel" onclick={cancelReview}>
          {t("common.cancel")}
        </button>
        <button
          type="button"
          class="ot-press rounded-md bg-sky-600 px-3 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
          disabled={busy !== null || unresolved > 0}
          data-testid="sync-apply"
          onclick={confirmSync}
        >
          {busy === "apply" ? t("devices.syncing") : t("devices.syncNow")}
        </button>
      {:else}
        <button
          type="button"
          class="ot-press flex items-center gap-1.5 rounded-md border border-zinc-200 px-3 py-2 text-sm font-medium hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700 dark:hover:bg-zinc-800"
          disabled={busy !== null}
          data-testid="pair-join-open"
          onclick={() => (view = "join")}
        >
          <Icon name="pencil" class="h-4 w-4" />
          {t("devices.enterCode")}
        </button>
        <button
          type="button"
          class="ot-press flex items-center gap-1.5 rounded-md bg-sky-600 px-3 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
          disabled={busy !== null}
          data-testid="pair-host-open"
          onclick={startHosting}
        >
          <Icon name="qr" class="h-4 w-4" />
          {t("devices.showCode")}
        </button>
      {/if}
    </div>
  </div>
</div>

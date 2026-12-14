import { deviceName } from "../api/transfer";
import {
  applySync,
  discardSync,
  listPeers,
  planSync,
  onPeerChanged,
  onPeerInbox,
  onPeerPaired,
  onPeerUnpaired,
  startPeers,
  type PeersInfo,
  type TrustedDevice,
} from "../api/peers";
import { t } from "../i18n/i18n.svelte";
import { settings } from "./settings.svelte";
import { toasts } from "./toast.svelte";
import { workspace } from "./workspace.svelte";

const AUTO_TICK = 30 * 1000;

class PeersStore {
  info = $state<PeersInfo | null>(null);
  probing = $state(false);
  manual = $state(false);
  autoRunning = $state(false);
  reviewRequest = $state<string | null>(null);
  #refreshTimer: ReturnType<typeof setTimeout> | undefined;
  #lastAuto = Date.now();

  get devices(): TrustedDevice[] {
    return this.info?.devices ?? [];
  }

  async start(): Promise<() => void> {
    try {
      this.info = await startPeers(deviceName());
    } catch {
      this.info = null;
    }
    const offs = await Promise.all([
      onPeerInbox((event) => {
        toasts.show(
          event.status === "same"
            ? t("devices.inboxSame", { name: event.name, device: event.from })
            : t("devices.inboxSaved", { name: event.name, device: event.from }),
          "success",
        );
        this.#refreshLibrary();
      }).catch(() => undefined),
      onPeerChanged(() => this.#refreshLibrary()).catch(() => undefined),
      onPeerPaired((name) => {
        void this.load();
        if (name) toasts.show(t("devices.pairedWith", { name }), "success");
      }).catch(() => undefined),
      onPeerUnpaired((name) => {
        void this.load();
        if (name) toasts.show(t("devices.unpairedBy", { name }), "info", 6000);
      }).catch(() => undefined),
    ]);
    const ticker = setInterval(() => void this.autoTick(), AUTO_TICK);
    return () => {
      clearInterval(ticker);
      offs.forEach((off) => off?.());
    };
  }

  async autoTick(now = Date.now()): Promise<void> {
    const minutes = settings.autoSyncMinutes;
    if (!minutes || this.autoRunning || this.manual) return;
    if (now - this.#lastAuto < minutes * 60 * 1000) return;
    if (typeof document !== "undefined" && document.visibilityState === "hidden") return;
    this.#lastAuto = now;
    await this.autoSync();
  }

  async autoSync(): Promise<void> {
    if (this.autoRunning || this.manual || !workspace.dir) return;
    if (!this.info?.devices.some((device) => device.sync)) return;
    this.autoRunning = true;
    let touched = false;
    try {
      await this.load(true).catch(() => undefined);
      const targets = this.devices.filter((device) => device.sync && device.online);
      for (const device of targets) {
        if (this.manual) break;
        try {
          await workspace.flush();
          const plan = await planSync(device.id);
          if (plan.conflicts.length > 0) {
            await discardSync(plan.planId).catch(() => undefined);
            toasts.show(t("devices.autoSyncConflict", { name: plan.device, count: plan.conflicts.length }), "info", 15000, {
              label: t("devices.review"),
              run: () => (this.reviewRequest = device.id),
            });
            continue;
          }
          const summary = await applySync(plan.planId, []);
          const changed = summary.pulled + summary.pushed + summary.deleted + summary.copies;
          if (changed > 0) {
            touched = true;
            toasts.show(t("devices.autoSynced", { name: plan.device, count: changed }), "success");
          }
          if (summary.failed) toasts.show(t("devices.syncFailed", { count: summary.failed }), "error", 7000);
        } catch {
          continue;
        }
      }
    } finally {
      this.autoRunning = false;
    }
    if (touched) await workspace.refresh();
    await this.load(false).catch(() => undefined);
  }

  #refreshLibrary() {
    clearTimeout(this.#refreshTimer);
    this.#refreshTimer = setTimeout(() => void workspace.refresh(), 400);
  }

  async load(probe = false): Promise<void> {
    if (probe) this.probing = true;
    try {
      const next = await listPeers(probe);
      if (!probe && this.info) {
        const online = new Map(this.info.devices.map((device) => [device.id, device.online]));
        next.devices = next.devices.map((device) => ({ ...device, online: online.get(device.id) ?? false }));
      }
      this.info = next;
    } finally {
      if (probe) this.probing = false;
    }
  }
}

export const peers = new PeersStore();

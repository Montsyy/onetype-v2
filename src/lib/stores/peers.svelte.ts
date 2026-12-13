import { deviceName } from "../api/transfer";
import {
  listPeers,
  onPeerChanged,
  onPeerInbox,
  onPeerPaired,
  startPeers,
  type PeersInfo,
  type TrustedDevice,
} from "../api/peers";
import { t } from "../i18n/i18n.svelte";
import { toasts } from "./toast.svelte";
import { workspace } from "./workspace.svelte";

class PeersStore {
  info = $state<PeersInfo | null>(null);
  probing = $state(false);
  #refreshTimer: ReturnType<typeof setTimeout> | undefined;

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
    ]);
    return () => offs.forEach((off) => off?.());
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

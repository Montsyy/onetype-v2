import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { t } from "../i18n/i18n.svelte";
import { settings } from "./settings.svelte";
import { toasts } from "./toast.svelte";

export const RELEASES_URL = "https://github.com/Montsyy/onetype-v2/releases";
const LATEST_API = "https://api.github.com/repos/Montsyy/onetype-v2/releases/latest";
const DAY = 24 * 60 * 60 * 1000;
const FIRST_DELAY = 8000;
const RECHECK = 3 * 60 * 60 * 1000;

export interface ReleaseInfo {
  version: string;
  url: string;
}

function parts(version: string): number[] {
  return version
    .replace(/^v/i, "")
    .split(/[-+]/)[0]
    .split(".")
    .map((part) => Number.parseInt(part, 10) || 0);
}

export function compareVersions(a: string, b: string): number {
  const left = parts(a);
  const right = parts(b);
  for (let index = 0; index < Math.max(left.length, right.length); index++) {
    const diff = (left[index] ?? 0) - (right[index] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

function safeReleaseUrl(url: unknown, version: string): string {
  if (typeof url === "string" && url.startsWith(`${RELEASES_URL}/`)) return url;
  return `${RELEASES_URL}/tag/v${version}`;
}

export async function fetchLatestRelease(): Promise<ReleaseInfo> {
  const response = await fetch(LATEST_API, {
    headers: { Accept: "application/vnd.github+json" },
    cache: "no-store",
    referrerPolicy: "no-referrer",
  });
  if (!response.ok) throw new Error(String(response.status));
  const data = (await response.json()) as { tag_name?: unknown; html_url?: unknown; draft?: unknown; prerelease?: unknown };
  if (typeof data.tag_name !== "string" || data.draft === true || data.prerelease === true) throw new Error("invalid");
  const version = data.tag_name.replace(/^v/i, "");
  if (!/^\d+(\.\d+){1,3}$/.test(version)) throw new Error("invalid");
  return { version, url: safeReleaseUrl(data.html_url, version) };
}

export async function openReleasePage(url: string): Promise<void> {
  try {
    await openUrl(url);
  } catch {
    toasts.show(t("update.openFailed", { url }), "error", 8000);
  }
}

class Updates {
  checking = $state(false);
  available = $state<ReleaseInfo | null>(null);
  #timer: ReturnType<typeof setTimeout> | undefined;
  #interval: ReturnType<typeof setInterval> | undefined;

  start(): () => void {
    this.#timer = setTimeout(() => void this.auto(), FIRST_DELAY);
    this.#interval = setInterval(() => void this.auto(), RECHECK);
    return () => {
      clearTimeout(this.#timer);
      clearInterval(this.#interval);
    };
  }

  async auto(): Promise<void> {
    if (!settings.loaded || !settings.updateCheck) return;
    if (Date.now() - settings.updateCheckedAt < DAY) return;
    await this.check(false);
  }

  async check(manual: boolean): Promise<void> {
    if (this.checking) return;
    this.checking = true;
    try {
      const [current, latest] = await Promise.all([getVersion(), fetchLatestRelease()]);
      await settings.update("updateCheckedAt", Date.now(), true);
      if (compareVersions(latest.version, current) > 0) {
        this.available = latest;
        toasts.show(t("update.available", { version: latest.version, current }), "info", 20000, {
          label: t("update.open"),
          run: () => void openReleasePage(latest.url),
        });
      } else {
        this.available = null;
        if (manual) toasts.show(t("update.latest", { version: current }), "success");
      }
    } catch {
      if (manual) toasts.show(t("update.failed"), "error");
    } finally {
      this.checking = false;
    }
  }
}

export const updates = new Updates();

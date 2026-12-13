import { canImportDownloads, importFromDownloads } from "../api/importer";
import { errorMessage } from "../errors";
import { androidBridge, hasAllFilesAccess } from "../platform";
import { settings } from "./settings.svelte";
import { toasts } from "./toast.svelte";
import { workspace } from "./workspace.svelte";

const AUTO_INTERVAL = 3000;

class DownloadImporter {
  running = $state(false);
  #lastAuto = 0;

  async run(manual = false): Promise<string[]> {
    if (!canImportDownloads || !workspace.dir || this.running) return [];
    if (!manual) {
      if (!settings.autoImportDownloads) return [];
      if (Date.now() - this.#lastAuto < AUTO_INTERVAL) return [];
      this.#lastAuto = Date.now();
    }
    if (!hasAllFilesAccess()) {
      if (manual) {
        toasts.show("Izinkan akses semua file agar OneType bisa membaca folder Download.", "error", 6000);
        androidBridge()?.requestAllFilesAccess();
      }
      return [];
    }

    this.running = true;
    try {
      const files = await importFromDownloads();
      if (files.length > 0) {
        await workspace.refresh();
        toasts.show(
          files.length === 1 ? `1 file .md baru diimpor: ${files[0]}` : `${files.length} file .md baru diimpor`,
          "success",
        );
      } else if (manual) {
        toasts.show("Tidak ada file .md baru di folder Download.");
      }
      return files;
    } catch (error) {
      if (manual) toasts.show(errorMessage(error), "error");
      return [];
    } finally {
      this.running = false;
    }
  }
}

export const importer = new DownloadImporter();

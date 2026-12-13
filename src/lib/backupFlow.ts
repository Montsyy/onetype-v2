import { open, save } from "@tauri-apps/plugin-dialog";
import { readFile, writeFile } from "@tauri-apps/plugin-fs";
import { exportBackup, importBackup } from "./api/backup";
import { errorMessage, UserError } from "./errors";
import { exportLabel } from "./export";
import { t } from "./i18n/i18n.svelte";
import { confirmation } from "./stores/confirm.svelte";
import { toasts } from "./stores/toast.svelte";
import { workspace } from "./stores/workspace.svelte";

let busy = false;

function stamp(): string {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}`;
}

export async function runBackupExport(): Promise<void> {
  if (busy) return;
  busy = true;
  try {
    if (!workspace.dir) throw new UserError(t("ws.noStorage"));
    if (!(await workspace.flush())) throw new UserError(t("backup.saveFirst"));
    const name = `OneType-${stamp()}.zip`;
    const target = await save({ defaultPath: name, filters: [{ name: "ZIP", extensions: ["zip"] }] });
    if (!target) return;
    toasts.show(t("backup.exporting"));
    const data = await exportBackup();
    await writeFile(target, data);
    toasts.show(t("backup.exported", { name: exportLabel(target, name) }), "success", 6000);
  } catch (error) {
    toasts.show(t("backup.exportFailed", { error: errorMessage(error) }), "error", 6000);
  } finally {
    busy = false;
  }
}

export async function runBackupImport(): Promise<void> {
  if (busy) return;
  busy = true;
  try {
    if (!workspace.dir) throw new UserError(t("ws.noStorage"));
    const picked = await open({ multiple: false, filters: [{ name: "ZIP", extensions: ["zip"] }] });
    const path = Array.isArray(picked) ? picked[0] : picked;
    if (!path) return;
    const proceed = await confirmation.ask({
      title: t("backup.importTitle"),
      message: t("backup.importMessage", { folder: workspace.dir.name }),
      confirmLabel: t("backup.importConfirm"),
    });
    if (!proceed) return;
    if (!(await workspace.flush())) throw new UserError(t("backup.saveFirst"));
    const summary = await importBackup(await readFile(path));
    await workspace.refresh();
    const parts = [t("backup.added", { count: summary.added })];
    if (summary.renamed.length) parts.push(t("backup.renamed", { count: summary.renamed.length }));
    if (summary.identical) parts.push(t("backup.identical", { count: summary.identical }));
    if (summary.skipped) parts.push(t("backup.skipped", { count: summary.skipped }));
    toasts.show(t("backup.imported", { details: parts.join(", ") }), "success", 8000);
  } catch (error) {
    toasts.show(t("backup.importFailed", { error: errorMessage(error) }), "error", 6000);
  } finally {
    busy = false;
  }
}

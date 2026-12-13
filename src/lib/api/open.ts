import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { NoteKind } from "./notes";

export interface OpenedFile {
  name: string;
  path: string;
  kind: NoteKind;
  size: number;
  modified: number;
}

export function takePendingOpens(): Promise<OpenedFile[]> {
  return invoke<OpenedFile[]>("take_pending_opens");
}

export function onOpenFiles(handler: () => void): Promise<UnlistenFn> {
  return listen("onetype://open-files", handler);
}

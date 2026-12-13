import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { androidBridge, isAndroid } from "../platform";
import { scanner } from "../stores/scanner.svelte";

export const CODE_LENGTH = 6;

export interface TransferFile {
  id: number;
  name: string;
  folder: string;
  size: number;
}

export interface SendInfo {
  sessionId: number;
  code: string;
  port: number;
  ip: string;
  ips: string[];
  device: string;
  expiresAt: number;
  files: TransferFile[];
}

export type SendState = "connected" | "sending" | "completed" | "expired" | "cancelled" | "blocked";

export interface SendEvent {
  sessionId: number;
  state: SendState;
  peer: string | null;
  sent: number;
  total: number;
}

export type ReceiveState = "searching" | "receiving" | "completed";

export interface ReceiveEvent {
  sessionId: number;
  state: ReceiveState;
  sender: string | null;
  received: number;
  total: number;
  file: string | null;
}

export interface ReceivedFile {
  name: string;
  folder: string;
  path: string;
  original: string;
  size: number;
}

export type DiffKind = "same" | "added" | "removed";

export interface DiffPart {
  text: string;
  mark: boolean;
}

export interface DiffLine {
  kind: DiffKind;
  old: number | null;
  new: number | null;
  parts: DiffPart[];
}

export interface DiffChanges {
  added: number;
  removed: number;
  hunks: { lines: DiffLine[] }[];
  truncated: boolean;
}

export interface FileConflict {
  id: number;
  name: string;
  folder: string;
  path: string;
  original: string;
  existingSize: number;
  existingModified: number;
  incomingSize: number;
  changes: DiffChanges;
}

export type Resolution = "replace" | "keepBoth" | "skip";

export interface ResolvedConflict {
  id: number;
  action: Resolution;
  file: ReceivedFile | null;
  error: string | null;
}

export interface ReceiveResult {
  sender: string;
  files: ReceivedFile[];
  identical: ReceivedFile[];
  conflicts: FileConflict[];
}

export interface ConnectTarget {
  code: string;
  hosts: string[];
  port: number | null;
}

export function deviceName(): string | undefined {
  try {
    return androidBridge()?.deviceName() || undefined;
  } catch {
    return undefined;
  }
}

export function setMulticast(enabled: boolean): void {
  try {
    androidBridge()?.setMulticastLock(enabled);
  } catch {
    return;
  }
}

export function startSend(paths: string[]): Promise<SendInfo> {
  return invoke<SendInfo>("transfer_start_send", { paths, deviceName: deviceName() ?? null });
}

export function stopSend(): Promise<void> {
  return invoke("transfer_stop_send");
}

export function receiveFiles(target: ConnectTarget, folder: string, keepFolders = true): Promise<ReceiveResult> {
  return invoke<ReceiveResult>("transfer_receive", {
    code: target.code,
    hosts: target.hosts,
    port: target.port,
    folder,
    keepFolders,
  });
}

export function cancelReceive(): Promise<void> {
  return invoke("transfer_cancel_receive");
}

export function resolveConflicts(choices: { id: number; action: Resolution }[]): Promise<ResolvedConflict[]> {
  return invoke<ResolvedConflict[]>("transfer_resolve", { choices });
}

export function discardConflicts(): Promise<void> {
  return invoke("transfer_discard_pending");
}

export function onSendEvent(handler: (event: SendEvent) => void): Promise<UnlistenFn> {
  return listen<SendEvent>("transfer:send", (event) => handler(event.payload));
}

export function onReceiveEvent(handler: (event: ReceiveEvent) => void): Promise<UnlistenFn> {
  return listen<ReceiveEvent>("transfer:receive", (event) => handler(event.payload));
}

export function qrPayload(info: SendInfo): string {
  return JSON.stringify({
    v: 1,
    ip: info.ip,
    port: info.port,
    token: info.code,
    ips: info.ips.slice(0, 4),
  });
}

export function normalizeCode(raw: string): string {
  return raw.replace(/\D/g, "").slice(0, CODE_LENGTH);
}

const IPV4 = /^(25[0-5]|2[0-4]\d|1?\d?\d)(\.(25[0-5]|2[0-4]\d|1?\d?\d)){3}$/;

export function parseQrPayload(text: string): ConnectTarget | null {
  const trimmed = text.trim();
  if (/^\d{4,8}$/.test(trimmed)) return { code: trimmed, hosts: [], port: null };
  let data: unknown;
  try {
    data = JSON.parse(trimmed);
  } catch {
    return null;
  }
  if (!data || typeof data !== "object") return null;
  const record = data as Record<string, unknown>;
  const token = typeof record.token === "string" ? record.token.trim() : String(record.token ?? "");
  if (!/^\d{4,8}$/.test(token)) return null;
  const port = Number(record.port);
  const candidates = [record.ip, ...(Array.isArray(record.ips) ? record.ips : [])];
  const hosts = [...new Set(candidates.filter((ip): ip is string => typeof ip === "string" && IPV4.test(ip)))];
  return {
    code: token,
    hosts,
    port: Number.isInteger(port) && port > 0 && port < 65536 ? port : null,
  };
}

export const canScan = isAndroid;

export function scanQr(): Promise<string | null> {
  if (!canScan) return Promise.resolve(null);
  return scanner.open((text) => parseQrPayload(text) !== null);
}

export function stopScan() {
  scanner.cancel();
}

export function openAppSettings() {
  androidBridge()?.openAppSettings();
}

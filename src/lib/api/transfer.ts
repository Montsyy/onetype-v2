import { onBackButtonPress } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  cancel as cancelScanner,
  checkPermissions,
  Format,
  openAppSettings,
  requestPermissions,
  scan,
} from "@tauri-apps/plugin-barcode-scanner";
import { UserError } from "../errors";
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

export interface ReceiveResult {
  sender: string;
  files: ReceivedFile[];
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

export function receiveFiles(target: ConnectTarget, folder: string): Promise<ReceiveResult> {
  return invoke<ReceiveResult>("transfer_receive", {
    code: target.code,
    hosts: target.hosts,
    port: target.port,
    folder,
  });
}

export function cancelReceive(): Promise<void> {
  return invoke("transfer_cancel_receive");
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

export async function scanQr(): Promise<string | null> {
  if (!canScan) return null;
  let permission = await checkPermissions();
  if (permission !== "granted") permission = await requestPermissions();
  if (permission !== "granted") {
    throw new UserError("Izin kamera ditolak. Aktifkan izin Kamera untuk OneType di Pengaturan, atau masukkan kode secara manual.", "permission");
  }

  scanner.active = true;
  const back = await onBackButtonPress(() => void cancelScanner()).catch(() => null);
  try {
    const result = await scan({ formats: [Format.QRCode], windowed: true });
    return result.content;
  } catch (error) {
    const message = String((error as { message?: string })?.message ?? error).toLowerCase();
    if (message.includes("cancel")) return null;
    throw error;
  } finally {
    scanner.active = false;
    await back?.unregister().catch(() => undefined);
  }
}

export function stopScan(): Promise<void> {
  return cancelScanner().catch(() => undefined);
}

export { openAppSettings };

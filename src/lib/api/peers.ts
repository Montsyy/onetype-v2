import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { FileConflict, Resolution } from "./transfer";

export interface TrustedDevice {
  id: string;
  name: string;
  sync: boolean;
  added: number;
  lastSeen: number;
  lastSync: number;
  online: boolean;
}

export interface PeersInfo {
  id: string;
  name: string;
  running: boolean;
  devices: TrustedDevice[];
}

export interface PairCode {
  code: string;
  expiresAt: number;
  name: string;
}

export interface SyncPreview {
  planId: string;
  device: string;
  pull: number;
  push: number;
  deleteLocal: number;
  deleteRemote: number;
  same: number;
  conflicts: FileConflict[];
}

export interface SyncSummary {
  pulled: number;
  pushed: number;
  deleted: number;
  copies: number;
  failed: number;
}

export interface SendSummary {
  saved: number;
  same: number;
}

export interface InboxEvent {
  from: string;
  name: string;
  status: "saved" | "same";
}

export function startPeers(name?: string): Promise<PeersInfo> {
  return invoke<PeersInfo>("peers_start", { name: name ?? null });
}

export function listPeers(probe = false): Promise<PeersInfo> {
  return invoke<PeersInfo>("peers_list", { probe });
}

export function hostPairing(): Promise<PairCode> {
  return invoke<PairCode>("peers_pair_host");
}

export function cancelPairing(): Promise<void> {
  return invoke("peers_pair_cancel");
}

export function joinPairing(code: string): Promise<TrustedDevice> {
  return invoke<TrustedDevice>("peers_pair_join", { code });
}

export function removePeer(id: string): Promise<void> {
  return invoke("peers_remove", { id });
}

export function setPeerSync(id: string, on: boolean): Promise<void> {
  return invoke("peers_set_sync", { id, on });
}

export function sendToPeer(id: string, paths: string[]): Promise<SendSummary> {
  return invoke<SendSummary>("peers_send", { id, paths });
}

export function planSync(id: string): Promise<SyncPreview> {
  return invoke<SyncPreview>("peers_sync_plan", { id });
}

export function applySync(planId: string, choices: { id: number; action: Resolution }[]): Promise<SyncSummary> {
  return invoke<SyncSummary>("peers_sync_apply", { planId, choices });
}

export function discardSync(planId: string): Promise<void> {
  return invoke("peers_sync_discard", { planId });
}

export function onPeerInbox(handler: (event: InboxEvent) => void): Promise<UnlistenFn> {
  return listen<InboxEvent>("peers:inbox", (event) => handler(event.payload));
}

export function onPeerChanged(handler: () => void): Promise<UnlistenFn> {
  return listen("peers:changed", () => handler());
}

export function onPeerPaired(handler: (name: string) => void): Promise<UnlistenFn> {
  return listen<string>("peers:paired", (event) => handler(event.payload));
}

export function onPeerUnpaired(handler: (name: string) => void): Promise<UnlistenFn> {
  return listen<string>("peers:unpaired", (event) => handler(event.payload));
}

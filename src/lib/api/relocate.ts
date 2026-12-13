import { invoke } from "@tauri-apps/api/core";
import type { DiffChanges, Resolution } from "./transfer";

export interface MoveConflict {
  id: number;
  rel: string;
  name: string;
  location: string;
  target: string;
  identical: boolean;
  existingSize: number;
  existingModified: number;
  incomingSize: number;
  changes: DiffChanges;
}

export interface MoveOutcome {
  moved: { from: string; to: string }[];
  replaced: string[];
  left: string[];
  sourceRemains: boolean;
  destination: string;
}

export function checkMove(source: string, targetDir: string): Promise<{ conflicts: MoveConflict[] }> {
  return invoke("move_check", { source, targetDir });
}

export function applyMove(
  source: string,
  targetDir: string,
  choices: { rel: string; action: Resolution }[],
): Promise<MoveOutcome> {
  return invoke("move_apply", { source, targetDir, choices });
}

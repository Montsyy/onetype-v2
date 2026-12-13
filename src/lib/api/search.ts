import { invoke } from "@tauri-apps/api/core";

export interface LineMatch {
  line: number;
  column: number;
  before: string;
  matched: string;
  after: string;
}

export interface SearchHit {
  path: string;
  name: string;
  folder: string;
  modified: number;
  total: number;
  matches: LineMatch[];
}

export interface SearchResult {
  hits: SearchHit[];
  truncated: boolean;
}

export function searchNotes(query: string, caseSensitive = false): Promise<SearchResult> {
  return invoke<SearchResult>("notes_search", { query, caseSensitive });
}

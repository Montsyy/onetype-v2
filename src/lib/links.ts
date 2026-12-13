import type { NoteEntry } from "./api/notes";

export interface WikiParts {
  target: string;
  heading: string;
  label: string;
}

const EXT = /\.(md|txt)$/i;

export function noteRel(note: Pick<NoteEntry, "folder" | "name">): string {
  return note.folder ? `${note.folder}/${note.name}` : note.name;
}

function stem(rel: string): string {
  return rel.replace(EXT, "");
}

function baseName(rel: string): string {
  const value = stem(rel);
  return value.slice(value.lastIndexOf("/") + 1);
}

function extension(rel: string): string | null {
  return EXT.exec(rel)?.[1].toLowerCase() ?? null;
}

export function splitWikilink(inner: string): WikiParts {
  const pipe = inner.indexOf("|");
  const head = pipe >= 0 ? inner.slice(0, pipe) : inner;
  const label = pipe >= 0 ? inner.slice(pipe + 1).trim() : "";
  const hash = head.indexOf("#");
  const target = (hash >= 0 ? head.slice(0, hash) : head).trim();
  const heading = hash >= 0 ? head.slice(hash + 1).trim() : "";
  return { target, heading, label };
}

function rank(note: NoteEntry, fromFolder: string): [number, number, number, string] {
  const rel = noteRel(note);
  return [
    note.folder === fromFolder ? 0 : 1,
    note.kind === "md" ? 0 : 1,
    (rel.match(/\//g) ?? []).length,
    rel.toLowerCase(),
  ];
}

function compare(a: [number, number, number, string], b: [number, number, number, string]): number {
  return a[0] - b[0] || a[1] - b[1] || a[2] - b[2] || (a[3] < b[3] ? -1 : a[3] > b[3] ? 1 : 0);
}

function pick(candidates: NoteEntry[], fromFolder: string, ext: string | null): NoteEntry | null {
  const filtered = ext ? candidates.filter((note) => extension(note.name) === ext) : [];
  const pool = filtered.length ? filtered : candidates;
  let best: NoteEntry | null = null;
  let bestRank: [number, number, number, string] | null = null;
  for (const note of pool) {
    const current = rank(note, fromFolder);
    if (!bestRank || compare(current, bestRank) < 0) {
      best = note;
      bestRank = current;
    }
  }
  return best;
}

export function resolveWikilink(target: string, fromFolder: string, notes: NoteEntry[]): NoteEntry | null {
  let wanted = target.trim().replace(/^\.\//, "").replace(/^\/+/, "");
  const ext = extension(wanted);
  if (ext) wanted = stem(wanted);
  const lower = wanted.toLowerCase();
  if (!lower) return null;
  if (lower.includes("/")) {
    const exact = notes.filter((note) => stem(noteRel(note)).toLowerCase() === lower);
    if (exact.length) return pick(exact, fromFolder, ext);
    if (!fromFolder) return null;
    const local = `${fromFolder.toLowerCase()}/${lower}`;
    return pick(
      notes.filter((note) => stem(noteRel(note)).toLowerCase() === local),
      fromFolder,
      ext,
    );
  }
  return pick(
    notes.filter((note) => baseName(note.name).toLowerCase() === lower),
    fromFolder,
    ext,
  );
}

export function wikilinkText(note: NoteEntry, fromFolder: string, notes: NoteEntry[]): string {
  const name = baseName(note.name);
  return resolveWikilink(name, fromFolder, notes)?.path === note.path ? name : stem(noteRel(note));
}

export function missingTarget(target: string, fromFolder: string): { folder: string; base: string } {
  const clean = stem(target.trim().replace(/^\.\//, "").replace(/^\/+/, ""));
  const slash = clean.lastIndexOf("/");
  if (slash < 0) return { folder: fromFolder, base: clean };
  return { folder: clean.slice(0, slash), base: clean.slice(slash + 1) };
}

import {
  createFolder,
  createNote,
  fileName,
  isInside,
  isRelInside,
  joinPath,
  joinRel,
  moveFolder,
  moveNote,
  noteInfo,
  parentPath,
  readNote,
  renameFolder,
  renameNote,
  scanStorage,
  uniqueBaseName,
  writeNote,
  type FolderEntry,
  type NoteEntry,
  type NoteKind,
} from "../api/notes";
import type { OpenedFile } from "../api/open";
import { activateStorage, type StorageDir } from "../api/storage";
import { errorMessage, UserError } from "../errors";
import { t } from "../i18n/i18n.svelte";
import { applyMove, checkMove, type MoveConflict, type MoveOutcome } from "../api/relocate";
import { captureHistory, renameHistory } from "../api/history";
import { updateLinks } from "../api/links";
import { scanTags } from "../api/tags";
import { extractTags, tagMatches } from "../tags";
import { moveToTrash, restoreTrash, type RestoredItem, type TrashItem } from "../api/trash";
import type { Resolution } from "../api/transfer";
import { settings } from "./settings.svelte";
import { toasts } from "./toast.svelte";

export type SaveState = "idle" | "pending" | "saving" | "saved" | "error";

const SAVE_DELAY = 700;
const SAVE_MAX_WAIT = 4000;
const collator = new Intl.Collator("id", { numeric: true, sensitivity: "base" });

export type DocReload = "disk" | "restore" | null;

class Workspace {
  dir = $state<StorageDir | null>(null);
  notes = $state<NoteEntry[]>([]);
  folders = $state<FolderEntry[]>([]);
  currentFolder = $state("");
  truncated = $state(false);
  loading = $state(false);
  query = $state("");
  tagFilter = $state<string | null>(null);
  noteTags = $state.raw<Map<string, string[]>>(new Map());
  active = $state<NoteEntry | null>(null);
  content = $state("");
  dirty = $state(false);
  docVersion = $state(0);
  docReload: DocReload = null;
  saveState = $state<SaveState>("idle");
  saveError = $state<string | null>(null);

  sortedNotes = $derived.by(() => {
    const list = [...this.notes];
    if (settings.sortMode === "name") return list.sort((a, b) => collator.compare(a.name, b.name));
    return list.sort((a, b) => b.modified - a.modified || collator.compare(a.name, b.name));
  });

  visibleNotes = $derived.by(() => {
    const query = this.query.trim().toLowerCase();
    const tag = this.tagFilter;
    if (!query && !tag) return this.sortedNotes;
    return this.sortedNotes.filter(
      (note) =>
        (!tag || tagMatches(this.noteTags.get(note.path), tag)) &&
        (!query || note.name.toLowerCase().includes(query) || note.folder.toLowerCase().includes(query)),
    );
  });

  allTags = $derived.by(() => {
    const counts = new Map<string, number>();
    const known = new Set(this.notes.map((note) => note.path));
    for (const [path, tags] of this.noteTags) {
      if (!known.has(path)) continue;
      for (const tag of tags) counts.set(tag, (counts.get(tag) ?? 0) + 1);
    }
    return Array.from(counts, ([name, count]) => ({ name, count })).sort(
      (a, b) => b.count - a.count || collator.compare(a.name, b.name),
    );
  });

  favoriteNotes = $derived.by(() => {
    const byPath = new Map(this.notes.map((note) => [note.path, note]));
    return settings.favorites.map((path) => byPath.get(path)).filter((note): note is NoteEntry => !!note);
  });

  isFavorite(path: string): boolean {
    return settings.favorites.includes(path);
  }

  async toggleFavorite(note: NoteEntry): Promise<boolean> {
    const on = !this.isFavorite(note.path);
    await settings.update(
      "favorites",
      on ? [...settings.favorites, note.path] : settings.favorites.filter((path) => path !== note.path),
    );
    return on;
  }

  setTagFilter(tag: string | null): void {
    this.tagFilter = tag ? tag.toLowerCase() : null;
  }

  async #remapFavorites(changes: { from: string; to: string }[], removed: string[] = []): Promise<void> {
    if (settings.favorites.length === 0) return;
    const next = settings.favorites
      .filter((path) => !removed.some((gone) => path === gone || isInside(path, gone)))
      .map((path) => {
        for (const change of changes) {
          if (path === change.from) return change.to;
          if (isInside(path, change.from)) return change.to + path.slice(change.from.length);
        }
        return path;
      });
    if (next.some((path, index) => path !== settings.favorites[index]) || next.length !== settings.favorites.length) {
      await settings.update("favorites", next);
    }
  }

  async loadTags(): Promise<void> {
    try {
      const list = await scanTags();
      this.noteTags = new Map(list.map((item) => [item.path, item.tags]));
    } catch {
      return;
    }
  }

  #setNoteTags(path: string, text: string): void {
    const tags = extractTags(text);
    const previous = this.noteTags.get(path) ?? [];
    if (tags.length === previous.length && tags.every((tag, index) => tag === previous[index])) return;
    const next = new Map(this.noteTags);
    if (tags.length) next.set(path, tags);
    else next.delete(path);
    this.noteTags = next;
  }

  folderChildren = $derived.by(() => {
    const map = new Map<string, FolderEntry[]>();
    for (const folder of this.folders) {
      const list = map.get(folder.parent) ?? [];
      list.push(folder);
      map.set(folder.parent, list);
    }
    for (const list of map.values()) list.sort((a, b) => collator.compare(a.name, b.name));
    return map;
  });

  noteChildren = $derived.by(() => {
    const map = new Map<string, NoteEntry[]>();
    for (const note of this.sortedNotes) {
      const list = map.get(note.folder) ?? [];
      list.push(note);
      map.set(note.folder, list);
    }
    return map;
  });

  folderCounts = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const note of this.notes) {
      let rel = note.folder;
      while (rel) {
        counts.set(rel, (counts.get(rel) ?? 0) + 1);
        const index = rel.lastIndexOf("/");
        rel = index === -1 ? "" : rel.slice(0, index);
      }
    }
    return counts;
  });

  folderOrder = $derived.by(() => {
    const ordered: FolderEntry[] = [];
    const visit = (rel: string) => {
      for (const folder of this.folderChildren.get(rel) ?? []) {
        ordered.push(folder);
        visit(folder.rel);
      }
    };
    visit("");
    return ordered;
  });

  expanded = $derived(new Set(settings.expandedFolders));

  imageBase = $derived(this.active ? parentPath(this.active.path) : (this.dir?.path ?? null));
  imageRoot = $derived(this.active && !this.active.external ? (this.dir?.path ?? null) : null);

  #debounce: ReturnType<typeof setTimeout> | null = null;
  #maxWait: ReturnType<typeof setTimeout> | null = null;
  #queue: Promise<unknown> = Promise.resolve();
  #knownModified = 0;

  async activate(path: string, restoreLast = false): Promise<void> {
    if (!(await this.flush())) throw new UserError(t("ws.unsavedBeforeSwitch"));
    const info = await activateStorage(path);
    const changed = this.dir?.path !== info.path;
    this.dir = info;
    if (changed) {
      this.#closeActive();
      this.query = "";
      this.tagFilter = null;
      this.currentFolder = "";
    }
    await settings.update("storageDir", info.path, true);
    await this.refresh();
    if (restoreLast && settings.lastOpenedFile) {
      const last = this.notes.find((note) => note.path === settings.lastOpenedFile);
      if (last) await this.open(last);
    }
  }

  async refresh(): Promise<void> {
    if (!this.dir) return;
    this.loading = true;
    try {
      const result = await scanStorage();
      this.notes = result.notes;
      this.folders = result.folders;
      void this.loadTags();
      if (result.truncated && !this.truncated) {
        toasts.show(t("ws.tooLarge"), "error", 6000);
      }
      this.truncated = result.truncated;
      if (this.currentFolder && !this.folders.some((folder) => folder.rel === this.currentFolder)) {
        this.currentFolder = "";
      }
      await this.#syncActive(result.notes);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      this.loading = false;
    }
  }

  async #syncActive(list: NoteEntry[]): Promise<void> {
    const active = this.active;
    if (!active || this.dirty) return;
    if (active.external) {
      await this.#syncExternal(active);
      return;
    }
    const current = list.find((note) => note.path === active.path);
    if (!current) {
      this.#closeActive();
      toasts.show(t("ws.missing", { name: active.name }));
      return;
    }
    if (current.modified > this.#knownModified + 1) {
      this.content = await readNote(current.path);
      this.active = current;
      this.#knownModified = current.modified;
      this.#bump("disk");
      toasts.show(t("ws.reloaded", { name: current.name }));
    }
  }

  async #syncExternal(active: NoteEntry): Promise<void> {
    let info: { size: number; modified: number };
    try {
      info = await noteInfo(active.path);
    } catch {
      if (this.active?.path !== active.path || this.dirty) return;
      this.#closeActive();
      toasts.show(t("ws.missing", { name: active.name }));
      return;
    }
    if (this.active?.path !== active.path || this.dirty || info.modified <= this.#knownModified + 1) return;
    const text = await readNote(active.path);
    if (this.active?.path !== active.path || this.dirty) return;
    this.content = text;
    this.active = { ...active, ...info };
    this.#knownModified = info.modified;
    this.#bump("disk");
    toasts.show(t("ws.reloaded", { name: active.name }));
  }

  async #load(note: NoteEntry): Promise<boolean> {
    if (this.active?.path === note.path) return true;
    if (!(await this.flush())) {
      toasts.show(t("ws.openBlocked"), "error");
      return false;
    }
    try {
      const text = await readNote(note.path);
      this.active = note;
      this.content = text;
      this.dirty = false;
      this.saveState = "idle";
      this.saveError = null;
      this.#knownModified = note.modified;
      this.#bump(null);
      return true;
    } catch (error) {
      toasts.show(errorMessage(error), "error");
      return false;
    }
  }

  async open(note: NoteEntry): Promise<boolean> {
    if (this.active?.path === note.path) return true;
    if (!(await this.#load(note))) return false;
    this.currentFolder = note.folder;
    await settings.update("lastOpenedFile", note.path);
    return true;
  }

  openExternal(file: OpenedFile): Promise<boolean> {
    return this.#load({ ...file, folder: "", external: true });
  }

  async importText(base: string, kind: NoteKind, text: string): Promise<{ note: NoteEntry; created: boolean }> {
    if (!this.dir) throw new UserError(t("ws.noStorage"));
    const wanted = fileName(base, kind).toLowerCase();
    const existing = (this.noteChildren.get("") ?? []).find((note) => note.name.toLowerCase() === wanted);
    if (existing && (await readNote(existing.path).catch(() => null)) === text) {
      return { note: existing, created: false };
    }
    const taken = new Set(this.namesIn(""));
    for (let attempt = 0; attempt < 20; attempt++) {
      const unique = uniqueBaseName(base, kind, taken);
      try {
        const note = await createNote(this.dir.path, "", unique, kind, text);
        this.notes = [...this.notes.filter((item) => item.path !== note.path), note];
        return { note, created: true };
      } catch (error) {
        if (!(error instanceof UserError) || error.kind !== "exists") throw error;
        taken.add(fileName(unique, kind));
      }
    }
    throw new UserError(t("notes.fileExists", { name: fileName(base, kind) }), "exists");
  }

  async close(): Promise<void> {
    if (!(await this.flush())) return;
    const external = this.active?.external;
    this.#closeActive();
    if (!external) await settings.update("lastOpenedFile", null);
  }

  update(text: string): void {
    if (!this.active || text === this.content) return;
    this.content = text;
    this.dirty = true;
    this.saveState = "pending";
    this.#schedule();
  }

  flush(): Promise<boolean> {
    this.#clearTimers();
    const job = this.#queue.then(() => this.#save());
    this.#queue = job.catch(() => undefined);
    return job;
  }

  folderPath(rel: string): string {
    if (!this.dir) throw new UserError(t("ws.noStorage"));
    if (!rel) return this.dir.path;
    const folder = this.folders.find((item) => item.rel === rel);
    if (!folder) throw new UserError(t("ws.folderNotFound"), "notFound");
    return folder.path;
  }

  folderLabel(rel: string): string {
    return rel ? rel.split("/").join(" / ") : (this.dir?.name ?? t("ws.rootLabel"));
  }

  namesIn(rel: string): string[] {
    return (this.noteChildren.get(rel) ?? []).map((note) => note.name);
  }

  selectFolder(rel: string): void {
    this.currentFolder = rel;
  }

  async setExpanded(rel: string, open: boolean): Promise<void> {
    const next = new Set(settings.expandedFolders);
    if (open) {
      let cursor = rel;
      while (cursor) {
        next.add(cursor);
        const index = cursor.lastIndexOf("/");
        cursor = index === -1 ? "" : cursor.slice(0, index);
      }
    } else {
      next.delete(rel);
    }
    await settings.update("expandedFolders", [...next]);
  }

  async reveal(rel: string): Promise<void> {
    if (rel) await this.setExpanded(rel, true);
    else if (settings.rootNotesCollapsed) await settings.update("rootNotesCollapsed", false);
  }

  async create(base: string, kind: NoteKind, folder = this.currentFolder): Promise<NoteEntry> {
    const note = await createNote(this.folderPath(folder), folder, base, kind);
    this.notes = [...this.notes.filter((item) => item.path !== note.path), note];
    await this.reveal(folder);
    await this.open(note);
    return note;
  }

  async createFolder(name: string, parent = this.currentFolder): Promise<string> {
    await createFolder(this.folderPath(parent), name);
    const rel = joinRel(parent, name.trim());
    await this.refresh();
    if (!this.folders.some((folder) => folder.rel === rel)) {
      this.folders = [
        ...this.folders,
        { name: name.trim(), path: joinPath(this.folderPath(parent), name.trim()), rel, parent },
      ];
    }
    await this.setExpanded(rel, true);
    this.currentFolder = rel;
    return rel;
  }

  async #prepareFolderChange(path: string): Promise<void> {
    if (this.active && isInside(this.active.path, path) && !(await this.flush())) {
      throw new UserError(t("ws.saveBeforeFolderChange"));
    }
  }

  async #updateLinks(changes: { from: string; to: string }[]): Promise<void> {
    const moved = changes.filter((change) => change.from !== change.to);
    if (moved.length === 0) return;
    const active = this.active;
    const saved = active && !active.external ? await this.flush() : true;
    const skip = !saved && active ? active.path : null;
    let result;
    try {
      result = await updateLinks(moved, skip);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
      return;
    }
    if (result.links === 0) return;
    const current = this.active;
    if (current && !current.external && !this.dirty && result.files.includes(current.path)) {
      this.content = await readNote(current.path);
      const info = await noteInfo(current.path).catch(() => null);
      if (info) {
        this.active = { ...current, ...info };
        this.#knownModified = info.modified;
      }
      this.#bump("disk");
    }
    toasts.show(t("links.updated", { links: result.links, files: result.files.length }), "success", 5000);
  }

  async #relocate(oldPath: string, newPath: string, oldRel: string, newRel: string): Promise<void> {
    await renameHistory([{ from: oldPath, to: newPath }]).catch(() => undefined);
    if (this.active && isInside(this.active.path, oldPath)) {
      const path = newPath + this.active.path.slice(oldPath.length);
      const folder = newRel + this.active.folder.slice(oldRel.length);
      this.active = { ...this.active, path, folder };
      await settings.update("lastOpenedFile", path);
    }
    const remap = (rel: string) => (isRelInside(rel, oldRel) ? newRel + rel.slice(oldRel.length) : rel);
    await settings.update("expandedFolders", settings.expandedFolders.map(remap));
    this.currentFolder = remap(this.currentFolder);
    await this.#updateLinks([{ from: oldPath, to: newPath }]);
    await this.#remapFavorites([{ from: oldPath, to: newPath }]);
    await this.refresh();
  }

  async renameFolder(folder: FolderEntry, name: string): Promise<string> {
    await this.#prepareFolderChange(folder.path);
    const path = await renameFolder(folder, name);
    const rel = joinRel(folder.parent, name.trim());
    await this.#relocate(folder.path, path, folder.rel, rel);
    return rel;
  }

  async moveFolder(folder: FolderEntry, target: string): Promise<string> {
    if (isRelInside(target, folder.rel) && target !== "") {
      throw new UserError(t("ws.moveIntoSelf"));
    }
    if (target === folder.parent) return folder.rel;
    await this.#prepareFolderChange(folder.path);
    const path = await moveFolder(folder, this.folderPath(target));
    const rel = joinRel(target, folder.name);
    await this.#relocate(folder.path, path, folder.rel, rel);
    if (target) await this.setExpanded(target, true);
    return rel;
  }

  async deleteFolder(folder: FolderEntry): Promise<TrashItem> {
    const affectsActive = !!this.active && isInside(this.active.path, folder.path);
    if (affectsActive && !(await this.flush())) throw new UserError(t("ws.saveBeforeFolderChange"));
    const item = await moveToTrash(folder.path);
    if (affectsActive) {
      this.#closeActive();
      await settings.update("lastOpenedFile", null);
    }
    await settings.update(
      "expandedFolders",
      settings.expandedFolders.filter((rel) => !isRelInside(rel, folder.rel)),
    );
    if (isRelInside(this.currentFolder, folder.rel)) this.currentFolder = folder.parent;
    await this.#remapFavorites([], [folder.path]);
    await this.refresh();
    return item;
  }

  async restore(id: string): Promise<RestoredItem> {
    const restored = await restoreTrash(id);
    await this.refresh();
    const parent = restored.folder ? restored.rel : restored.rel.split("/").slice(0, -1).join("/");
    await this.reveal(parent);
    return restored;
  }

  async mergeMove(
    source: string,
    target: string,
    ask: (conflicts: MoveConflict[]) => Promise<Record<number, Resolution> | null>,
  ): Promise<MoveOutcome | null> {
    if (!(await this.flush())) throw new UserError(t("ws.saveBeforeMove"));
    const targetDir = this.folderPath(target);
    const plan = await checkMove(source, targetDir);
    let choices: { rel: string; action: Resolution }[] = [];
    if (plan.conflicts.length > 0) {
      const picked = await ask(plan.conflicts);
      if (!picked) return null;
      choices = plan.conflicts.map((conflict) => ({ rel: conflict.rel, action: picked[conflict.id] ?? "skip" }));
    }
    if (!(await this.flush())) throw new UserError(t("ws.saveBeforeMove"));
    const outcome = await applyMove(source, targetDir, choices);
    await this.#afterMove(outcome);
    if (target) await this.setExpanded(target, true);
    return outcome;
  }

  async #afterMove(outcome: MoveOutcome): Promise<void> {
    await renameHistory(outcome.moved).catch(() => undefined);
    const linkChanges = outcome.moved;
    const remap = (path: string): string | null => {
      for (const change of outcome.moved) {
        if (path === change.from) return change.to;
        if (isInside(path, change.from)) return change.to + path.slice(change.from.length);
      }
      return null;
    };
    const active = this.active;
    let replacedActive = false;
    if (active) {
      const next = remap(active.path);
      if (next) {
        this.active = { ...active, path: next };
        await settings.update("lastOpenedFile", next);
      } else if (outcome.replaced.includes(active.path)) {
        replacedActive = true;
      }
    }
    await this.#updateLinks(linkChanges);
    await this.#remapFavorites(linkChanges, outcome.replaced);
    await this.refresh();
    const current = this.active;
    if (!current) return;
    const fresh = this.notes.find((note) => note.path === current.path);
    if (!fresh) return;
    this.active = fresh;
    this.#knownModified = fresh.modified;
    if (replacedActive && !this.dirty) {
      const text = await readNote(fresh.path);
      if (text !== this.content) {
        this.content = text;
        this.#bump("disk");
        toasts.show(t("ws.reloaded", { name: fresh.name }));
      }
    }
  }

  async moveNote(note: NoteEntry, target: string): Promise<NoteEntry> {
    if (target === note.folder) return note;
    const isActive = this.active?.path === note.path;
    if (isActive && !(await this.flush())) throw new UserError(t("ws.saveBeforeMove"));
    const moved = await moveNote(note, this.folderPath(target), target);
    await renameHistory([{ from: note.path, to: moved.path }]).catch(() => undefined);
    this.notes = this.notes.map((item) => (item.path === note.path ? moved : item));
    if (isActive) {
      this.active = moved;
      await settings.update("lastOpenedFile", moved.path);
    }
    await this.#updateLinks([{ from: note.path, to: moved.path }]);
    await this.#remapFavorites([{ from: note.path, to: moved.path }]);
    void this.loadTags();
    await this.reveal(target);
    return moved;
  }

  async rename(note: NoteEntry, base: string, kind: NoteKind): Promise<NoteEntry> {
    const isActive = this.active?.path === note.path;
    if (isActive && !(await this.flush())) throw new UserError(t("ws.saveBeforeRename"));
    const renamed = await renameNote(note, base, kind);
    if (renamed.path !== note.path) await renameHistory([{ from: note.path, to: renamed.path }]).catch(() => undefined);
    this.notes = this.notes.map((item) => (item.path === note.path ? renamed : item));
    if (isActive) {
      this.active = renamed;
      this.#knownModified = renamed.modified;
      await settings.update("lastOpenedFile", renamed.path);
    }
    await this.#updateLinks([{ from: note.path, to: renamed.path }]);
    await this.#remapFavorites([{ from: note.path, to: renamed.path }]);
    void this.loadTags();
    return renamed;
  }

  async remove(note: NoteEntry): Promise<TrashItem> {
    const isActive = this.active?.path === note.path;
    if (isActive && !(await this.flush())) throw new UserError(t("ws.saveBeforeDelete"));
    const item = await moveToTrash(note.path);
    this.notes = this.notes.filter((entry) => entry.path !== note.path);
    await this.#remapFavorites([], [note.path]);
    if (isActive) {
      this.#closeActive();
      await settings.update("lastOpenedFile", null);
    }
    return item;
  }

  async restoreVersion(text: string): Promise<boolean> {
    const note = this.active;
    if (!note || !(await this.flush())) return false;
    await captureHistory(note.path, true).catch(() => false);
    this.content = text;
    this.dirty = true;
    this.#bump("restore");
    return this.flush();
  }

  async #save(): Promise<boolean> {
    const note = this.active;
    if (!note || !this.dirty) return true;
    const snapshot = this.content;
    this.saveState = "saving";
    try {
      if (!note.external) await captureHistory(note.path).catch(() => false);
      const info = await writeNote(note.path, snapshot);
      const saved = { ...note, ...info };
      if (!note.external && note.kind === "md") this.#setNoteTags(note.path, snapshot);
      this.#knownModified = info.modified;
      if (!note.external) {
        this.notes = this.notes.some((item) => item.path === note.path)
          ? this.notes.map((item) => (item.path === note.path ? saved : item))
          : [...this.notes, saved];
      }
      if (this.active?.path !== note.path) return true;
      this.active = saved;
      this.saveError = null;
      if (this.content === snapshot) {
        this.dirty = false;
        this.saveState = "saved";
      } else {
        this.saveState = "pending";
        this.#schedule();
      }
      return true;
    } catch (error) {
      this.saveState = "error";
      this.saveError = errorMessage(error);
      return false;
    }
  }

  #schedule(): void {
    if (this.#debounce) clearTimeout(this.#debounce);
    this.#debounce = setTimeout(() => void this.flush(), SAVE_DELAY);
    this.#maxWait ??= setTimeout(() => void this.flush(), SAVE_MAX_WAIT);
  }

  #clearTimers(): void {
    if (this.#debounce) clearTimeout(this.#debounce);
    if (this.#maxWait) clearTimeout(this.#maxWait);
    this.#debounce = null;
    this.#maxWait = null;
  }

  #bump(reload: DocReload): void {
    this.docReload = reload;
    this.docVersion++;
  }

  #closeActive(): void {
    this.#clearTimers();
    this.active = null;
    this.content = "";
    this.dirty = false;
    this.saveState = "idle";
    this.saveError = null;
    this.#knownModified = 0;
    this.#bump(null);
  }
}

export const workspace = new Workspace();

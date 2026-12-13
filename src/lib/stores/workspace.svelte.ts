import {
  createNote,
  deleteNote,
  listNotes,
  readNote,
  renameNote,
  writeNote,
  type NoteEntry,
  type NoteKind,
} from "../api/notes";
import { activateStorage, type StorageDir } from "../api/storage";
import { errorMessage, UserError } from "../errors";
import { settings } from "./settings.svelte";
import { toasts } from "./toast.svelte";

export type SaveState = "idle" | "pending" | "saving" | "saved" | "error";

const SAVE_DELAY = 700;
const SAVE_MAX_WAIT = 4000;
const collator = new Intl.Collator("id", { numeric: true, sensitivity: "base" });

class Workspace {
  dir = $state<StorageDir | null>(null);
  notes = $state<NoteEntry[]>([]);
  loading = $state(false);
  query = $state("");
  active = $state<NoteEntry | null>(null);
  content = $state("");
  dirty = $state(false);
  docVersion = $state(0);
  saveState = $state<SaveState>("idle");
  saveError = $state<string | null>(null);

  visibleNotes = $derived.by(() => {
    const query = this.query.trim().toLowerCase();
    const list = query ? this.notes.filter((note) => note.name.toLowerCase().includes(query)) : [...this.notes];
    if (settings.sortMode === "name") return list.sort((a, b) => collator.compare(a.name, b.name));
    return list.sort((a, b) => b.modified - a.modified || collator.compare(a.name, b.name));
  });

  #debounce: ReturnType<typeof setTimeout> | null = null;
  #maxWait: ReturnType<typeof setTimeout> | null = null;
  #queue: Promise<unknown> = Promise.resolve();
  #knownModified = 0;

  async activate(path: string, restoreLast = false): Promise<void> {
    if (!(await this.flush())) throw new UserError("Perubahan belum tersimpan. Coba simpan ulang sebelum mengganti folder.");
    const info = await activateStorage(path);
    const changed = this.dir?.path !== info.path;
    this.dir = info;
    if (changed) {
      this.#closeActive();
      this.query = "";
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
      const list = await listNotes(this.dir.path);
      this.notes = list;
      await this.#syncActive(list);
    } catch (error) {
      toasts.show(errorMessage(error), "error");
    } finally {
      this.loading = false;
    }
  }

  async #syncActive(list: NoteEntry[]): Promise<void> {
    const active = this.active;
    if (!active || this.dirty) return;
    const current = list.find((note) => note.path === active.path);
    if (!current) {
      this.#closeActive();
      toasts.show(`"${active.name}" sudah tidak ada di folder.`);
      return;
    }
    if (current.modified > this.#knownModified + 1) {
      this.content = await readNote(current.path);
      this.active = current;
      this.#knownModified = current.modified;
      this.docVersion++;
      toasts.show(`"${current.name}" dimuat ulang karena diubah dari luar.`);
    }
  }

  async open(note: NoteEntry): Promise<boolean> {
    if (this.active?.path === note.path) return true;
    if (!(await this.flush())) {
      toasts.show("Gagal menyimpan file saat ini. File lain belum dibuka.", "error");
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
      this.docVersion++;
      await settings.update("lastOpenedFile", note.path);
      return true;
    } catch (error) {
      toasts.show(errorMessage(error), "error");
      return false;
    }
  }

  async close(): Promise<void> {
    if (!(await this.flush())) return;
    this.#closeActive();
    await settings.update("lastOpenedFile", null);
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

  async create(base: string, kind: NoteKind): Promise<NoteEntry> {
    if (!this.dir) throw new UserError("Folder penyimpanan belum dipilih.");
    const note = await createNote(this.dir.path, base, kind);
    this.notes = [...this.notes.filter((item) => item.path !== note.path), note];
    await this.open(note);
    return note;
  }

  async rename(note: NoteEntry, base: string, kind: NoteKind): Promise<NoteEntry> {
    if (!this.dir) throw new UserError("Folder penyimpanan belum dipilih.");
    const isActive = this.active?.path === note.path;
    if (isActive && !(await this.flush())) throw new UserError("Perubahan gagal disimpan, rename dibatalkan.");
    const renamed = await renameNote(this.dir.path, note, base, kind);
    this.notes = this.notes.map((item) => (item.path === note.path ? renamed : item));
    if (isActive) {
      this.active = renamed;
      this.#knownModified = renamed.modified;
      await settings.update("lastOpenedFile", renamed.path);
    }
    return renamed;
  }

  async remove(note: NoteEntry): Promise<void> {
    const isActive = this.active?.path === note.path;
    if (isActive) {
      this.#clearTimers();
      this.dirty = false;
      await this.#queue;
    }
    await deleteNote(note.path);
    this.notes = this.notes.filter((item) => item.path !== note.path);
    if (isActive) {
      this.#closeActive();
      await settings.update("lastOpenedFile", null);
    }
  }

  async #save(): Promise<boolean> {
    const note = this.active;
    if (!note || !this.dirty) return true;
    const snapshot = this.content;
    this.saveState = "saving";
    try {
      const info = await writeNote(note.path, snapshot);
      const saved = { ...note, ...info };
      this.#knownModified = info.modified;
      this.notes = this.notes.some((item) => item.path === note.path)
        ? this.notes.map((item) => (item.path === note.path ? saved : item))
        : [...this.notes, saved];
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

  #closeActive(): void {
    this.#clearTimers();
    this.active = null;
    this.content = "";
    this.dirty = false;
    this.saveState = "idle";
    this.saveError = null;
    this.#knownModified = 0;
    this.docVersion++;
  }
}

export const workspace = new Workspace();

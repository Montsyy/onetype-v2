import { isRelInside, type FolderEntry, type NoteEntry } from "../api/notes";
import { androidBridge } from "../platform";

export type DragItem = { kind: "note"; note: NoteEntry } | { kind: "folder"; folder: FolderEntry };

export interface TreeDragOptions {
  enabled: () => boolean;
  resolve: (key: string) => DragItem | null;
  drop: (item: DragItem, target: string) => void;
  expand: (rel: string) => void;
  start?: () => void;
  exportOut?: (item: DragItem) => boolean;
}

const HOLD_MS = 420;
const TOUCH_SLOP = 10;
const MOUSE_SLOP = 5;
const EDGE = 56;
const MAX_SPEED = 14;
const EXPAND_MS = 700;
const WINDOW_EDGE = 4;

export function dragSource(item: DragItem): string {
  return item.kind === "note" ? item.note.folder : item.folder.parent;
}

export function dragName(item: DragItem): string {
  return item.kind === "note" ? item.note.name : item.folder.name;
}

function insideDragged(item: DragItem, rel: string): boolean {
  return item.kind === "folder" && rel !== "" && isRelInside(rel, item.folder.rel);
}

export function canDrop(item: DragItem, target: string): boolean {
  return target !== dragSource(item) && !insideDragged(item, target);
}

function capturePointer(node: HTMLElement | null, pointer: number): void {
  if (!node) return;
  try {
    node.setPointerCapture(pointer);
  } catch {
    return;
  }
}

function suppressNextClick(): void {
  const stop = (event: Event) => {
    event.stopPropagation();
    event.preventDefault();
    clear();
  };
  const clear = () => {
    clearTimeout(timer);
    window.removeEventListener("click", stop, true);
    window.removeEventListener("pointerdown", clear, true);
  };
  const timer = setTimeout(clear, 600);
  window.addEventListener("click", stop, true);
  window.addEventListener("pointerdown", clear, true);
}

export class TreeDrag {
  item = $state.raw<DragItem | null>(null);
  target = $state<string | null>(null);
  x = $state(0);
  y = $state(0);
  touch = $state(false);

  #options: TreeDragOptions;
  #scroller: HTMLElement | null = null;
  #key: string | null = null;
  #pointer = -1;
  #startX = 0;
  #startY = 0;
  #hold: ReturnType<typeof setTimeout> | undefined;
  #expand: ReturnType<typeof setTimeout> | undefined;
  #expandRel: string | null = null;
  #frame = 0;

  constructor(options: TreeDragOptions) {
    this.#options = options;
  }

  attach = (node: HTMLElement) => {
    this.#scroller = node;
    const touchmove = (event: TouchEvent) => {
      if (this.item && event.cancelable) event.preventDefault();
    };
    const contextmenu = (event: Event) => {
      if (this.item || this.#key !== null) event.preventDefault();
    };
    node.addEventListener("pointerdown", this.#down);
    node.addEventListener("touchmove", touchmove, { passive: false });
    node.addEventListener("contextmenu", contextmenu);
    return () => {
      node.removeEventListener("pointerdown", this.#down);
      node.removeEventListener("touchmove", touchmove);
      node.removeEventListener("contextmenu", contextmenu);
      this.cancel();
      this.#scroller = null;
    };
  };

  cancel(): void {
    clearTimeout(this.#hold);
    clearTimeout(this.#expand);
    cancelAnimationFrame(this.#frame);
    if (this.item && this.#scroller?.hasPointerCapture(this.#pointer)) {
      this.#scroller.releasePointerCapture(this.#pointer);
    }
    window.removeEventListener("pointermove", this.#move);
    window.removeEventListener("pointerup", this.#up);
    window.removeEventListener("pointercancel", this.#abort);
    window.removeEventListener("keydown", this.#escape, true);
    this.item = null;
    this.target = null;
    this.#key = null;
    this.#pointer = -1;
    this.#expandRel = null;
  }

  #down = (event: PointerEvent) => {
    if (event.button !== 0 || this.item || this.#key !== null || !this.#options.enabled()) return;
    const element = event.target as HTMLElement;
    const source = element.closest<HTMLElement>("[data-drag]");
    if (!source?.dataset.drag || element.closest("[data-note-menu]")) return;
    this.#key = source.dataset.drag;
    this.#pointer = event.pointerId;
    this.#startX = this.x = event.clientX;
    this.#startY = this.y = event.clientY;
    this.touch = event.pointerType !== "mouse";
    window.addEventListener("pointermove", this.#move);
    window.addEventListener("pointerup", this.#up);
    window.addEventListener("pointercancel", this.#abort);
    if (this.touch) this.#hold = setTimeout(this.#begin, HOLD_MS);
  };

  #begin = () => {
    clearTimeout(this.#hold);
    const item = this.#key === null ? null : this.#options.resolve(this.#key);
    if (!item) {
      this.cancel();
      return;
    }
    this.#options.start?.();
    this.item = item;
    this.target = null;
    capturePointer(this.#scroller, this.#pointer);
    window.addEventListener("keydown", this.#escape, true);
    if (this.touch) androidBridge()?.haptic?.();
    this.#locate();
    this.#frame = requestAnimationFrame(this.#tick);
  };

  #move = (event: PointerEvent) => {
    if (event.pointerId !== this.#pointer) return;
    this.x = event.clientX;
    this.y = event.clientY;
    if (!this.item) {
      const distance = Math.hypot(this.x - this.#startX, this.y - this.#startY);
      if (this.touch && distance > TOUCH_SLOP) this.cancel();
      else if (!this.touch && distance > MOUSE_SLOP) this.#begin();
      return;
    }
    event.preventDefault();
    if (this.#leaving()) {
      const item = this.item;
      suppressNextClick();
      this.cancel();
      this.#options.exportOut?.(item);
      return;
    }
    this.#locate();
  };

  #leaving(): boolean {
    if (this.item?.kind !== "note" || !this.#options.exportOut) return false;
    return (
      this.x <= WINDOW_EDGE ||
      this.y <= WINDOW_EDGE ||
      this.x >= window.innerWidth - WINDOW_EDGE ||
      this.y >= window.innerHeight - WINDOW_EDGE
    );
  }

  #up = (event: PointerEvent) => {
    if (event.pointerId !== this.#pointer) return;
    const item = this.item;
    const target = this.target;
    if (item) suppressNextClick();
    this.cancel();
    if (item && target !== null) this.#options.drop(item, target);
  };

  #abort = (event: PointerEvent) => {
    if (event.pointerId === this.#pointer) this.cancel();
  };

  #escape = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    this.cancel();
  };

  #locate() {
    const item = this.item;
    if (!item) return;
    const zone = document.elementFromPoint(this.x, this.y)?.closest<HTMLElement>("[data-drop]") ?? null;
    const rel = zone?.dataset.drop ?? null;
    this.target = rel !== null && canDrop(item, rel) ? rel : null;
    const expandRel = rel !== null && zone?.dataset.collapsed !== undefined && !insideDragged(item, rel) ? rel : null;
    if (expandRel === this.#expandRel) return;
    clearTimeout(this.#expand);
    this.#expandRel = expandRel;
    if (expandRel === null) return;
    this.#expand = setTimeout(() => {
      if (this.item && this.#expandRel === expandRel) this.#options.expand(expandRel);
    }, EXPAND_MS);
  }

  #tick = () => {
    if (!this.item) return;
    const node = this.#scroller;
    if (node) {
      const rect = node.getBoundingClientRect();
      let delta = 0;
      if (this.x >= rect.left && this.x <= rect.right) {
        if (this.y >= rect.top && this.y < rect.top + EDGE) {
          delta = -Math.ceil(((rect.top + EDGE - this.y) / EDGE) * MAX_SPEED);
        } else if (this.y <= rect.bottom && this.y > rect.bottom - EDGE) {
          delta = Math.ceil(((this.y - (rect.bottom - EDGE)) / EDGE) * MAX_SPEED);
        }
      }
      if (delta) {
        const before = node.scrollTop;
        node.scrollTop += delta;
        if (node.scrollTop !== before) this.#locate();
      }
    }
    this.#frame = requestAnimationFrame(this.#tick);
  };
}

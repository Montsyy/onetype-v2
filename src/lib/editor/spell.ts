import { syntaxTree } from "@codemirror/language";
import { StateEffect, type Extension, type Range } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, type DecorationSet, type ViewUpdate } from "@codemirror/view";
import { checkSpelling, suggestSpelling } from "../api/spell";
import { t } from "../i18n/i18n.svelte";

export interface SpellConfig {
  langs: string[];
  ignored: () => string[];
  onAdd: (word: string) => void;
}

interface WordMatch {
  from: number;
  to: number;
  word: string;
}

const SKIP_NODES = new Set([
  "FencedCode",
  "CodeBlock",
  "InlineCode",
  "URL",
  "Autolink",
  "HTMLBlock",
  "HTMLTag",
  "CommentBlock",
  "Comment",
  "ProcessingInstructionBlock",
  "LinkReference",
]);

const SKIP_PATTERNS = [
  /\[\[[^[\]\n]*\]\]/g,
  /(?<=^|[\s([,;"'])#[\p{L}\p{N}_/-]+/gmu,
  /\b(?:https?:\/\/|www\.)\S+/gi,
  /\S+@\S+\.\S+/g,
];

const WORD = /[\p{L}\p{M}]+(?:['’-][\p{L}\p{M}]+)*/gu;
const EDGE = /[\p{N}_@/\\.]/u;
const MAX_BATCH = 400;

const cache = new Map<string, Map<string, boolean>>();
const refresh = StateEffect.define<null>();
const mark = Decoration.mark({ class: "cm-misspelled" });

function cacheFor(langs: string[]): Map<string, boolean> {
  const key = langs.join(",");
  let map = cache.get(key);
  if (!map) {
    map = new Map();
    cache.set(key, map);
  }
  return map;
}

function skippable(word: string): boolean {
  if (word.length < 2 || word.length > 60) return true;
  return /\p{Lu}/u.test(word.slice(1));
}

function scan(view: EditorView): WordMatch[] {
  const { state } = view;
  const tree = syntaxTree(state);
  const found: WordMatch[] = [];
  for (const visible of view.visibleRanges) {
    const from = state.doc.lineAt(visible.from).from;
    const to = state.doc.lineAt(visible.to).to;
    const skipped: [number, number][] = [];
    tree.iterate({
      from,
      to,
      enter(node) {
        if (!SKIP_NODES.has(node.name)) return;
        skipped.push([node.from, node.to]);
        return false;
      },
    });
    const text = state.doc.sliceString(from, to);
    for (const pattern of SKIP_PATTERNS) {
      pattern.lastIndex = 0;
      for (const match of text.matchAll(pattern)) {
        const start = from + (match.index ?? 0);
        skipped.push([start, start + match[0].length]);
      }
    }
    WORD.lastIndex = 0;
    for (const match of text.matchAll(WORD)) {
      const start = from + (match.index ?? 0);
      const end = start + match[0].length;
      if (skipped.some(([a, b]) => start < b && end > a)) continue;
      const before = text[(match.index ?? 0) - 1] ?? "";
      const after = text[(match.index ?? 0) + match[0].length] ?? "";
      if ((before && EDGE.test(before) && before !== ".") || (after && EDGE.test(after) && after !== ".")) continue;
      if (before === "." && /\p{L}/u.test(text[(match.index ?? 0) - 2] ?? "")) continue;
      if (skippable(match[0])) continue;
      found.push({ from: start, to: end, word: match[0] });
    }
  }
  return found;
}

function closeMenus(): void {
  document.querySelectorAll(".ot-spell-menu").forEach((menu) => menu.dispatchEvent(new Event("ot-close")));
}

function menuButton(label: string, className: string, run: () => void): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = `block w-full rounded-md px-3 py-1.5 text-left hover:bg-zinc-100 dark:hover:bg-zinc-800 ${className}`;
  button.textContent = label;
  button.setAttribute("role", "menuitem");
  button.addEventListener("mousedown", (event) => event.preventDefault());
  button.addEventListener("click", run);
  return button;
}

function openMenu(view: EditorView, config: SpellConfig, target: WordMatch, x: number, y: number): void {
  closeMenus();
  const menu = document.createElement("div");
  menu.className =
    "ot-spell-menu fixed z-[70] min-w-44 max-w-72 rounded-lg border border-zinc-200 bg-white p-1 text-sm text-zinc-800 shadow-xl dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100";
  menu.setAttribute("role", "menu");
  menu.dataset.testid = "spell-menu";
  const list = document.createElement("div");
  const status = document.createElement("p");
  status.className = "px-3 py-1.5 text-zinc-500";
  status.textContent = t("spell.loading");
  list.append(status);
  const divider = document.createElement("div");
  divider.className = "my-1 border-t border-zinc-200 dark:border-zinc-700";
  const close = () => {
    menu.remove();
    window.removeEventListener("pointerdown", outside, true);
    window.removeEventListener("keydown", escape, true);
    view.scrollDOM.removeEventListener("scroll", close);
    window.removeEventListener("resize", close);
  };
  const outside = (event: PointerEvent) => {
    if (!menu.contains(event.target as Node)) close();
  };
  const escape = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    close();
    view.focus();
  };
  const add = menuButton(t("spell.add", { word: target.word }), "text-zinc-600 dark:text-zinc-300", () => {
    close();
    config.onAdd(target.word);
    view.dispatch({ effects: refresh.of(null) });
    view.focus();
  });
  add.dataset.testid = "spell-add";
  menu.append(list, divider, add);
  menu.addEventListener("ot-close", close);
  document.body.append(menu);
  const width = menu.offsetWidth;
  const height = menu.offsetHeight + 120;
  menu.style.left = `${Math.max(8, Math.min(x, window.innerWidth - width - 8))}px`;
  menu.style.top = `${y + height > window.innerHeight ? Math.max(8, y - height) : y + 6}px`;
  window.addEventListener("pointerdown", outside, true);
  window.addEventListener("keydown", escape, true);
  view.scrollDOM.addEventListener("scroll", close, { passive: true });
  window.addEventListener("resize", close);
  void suggestSpelling(target.word, config.langs)
    .catch(() => [] as string[])
    .then((items) => {
      if (!menu.isConnected) return;
      list.replaceChildren();
      if (items.length === 0) {
        status.textContent = t("spell.none");
        list.append(status);
        return;
      }
      for (const item of items) {
        const button = menuButton(item, "font-medium", () => {
          close();
          if (view.state.sliceDoc(target.from, target.to) === target.word) {
            view.dispatch({
              changes: { from: target.from, to: target.to, insert: item },
              selection: { anchor: target.from + item.length },
              userEvent: "input.spell",
            });
          }
          view.focus();
        });
        button.dataset.testid = "spell-suggestion";
        list.append(button);
      }
    });
}

export function spellChecker(config: SpellConfig): Extension {
  const known = cacheFor(config.langs);

  const plugin = ViewPlugin.fromClass(
    class {
      decorations: DecorationSet = Decoration.none;
      timer: ReturnType<typeof setTimeout> | undefined;
      busy = false;
      again = false;

      constructor(readonly view: EditorView) {
        this.decorations = this.build();
        this.schedule(0);
      }

      update(update: ViewUpdate) {
        const refreshed = update.transactions.some((tr) => tr.effects.some((effect) => effect.is(refresh)));
        if (update.docChanged || update.viewportChanged) {
          this.decorations = this.decorations.map(update.changes);
          this.schedule(update.docChanged ? 400 : 150);
        }
        if (refreshed || update.selectionSet || update.focusChanged) this.decorations = this.build();
      }

      schedule(delay: number) {
        clearTimeout(this.timer);
        this.timer = setTimeout(() => void this.check(), delay);
      }

      async check() {
        if (this.busy) {
          this.again = true;
          return;
        }
        this.busy = true;
        try {
          const unknown = Array.from(new Set(scan(this.view).map((match) => match.word))).filter((word) => !known.has(word));
          for (let index = 0; index < unknown.length; index += MAX_BATCH) {
            const batch = unknown.slice(index, index + MAX_BATCH);
            const wrong = new Set(await checkSpelling(batch, config.langs));
            for (const word of batch) known.set(word, wrong.has(word));
          }
        } catch {
          this.busy = false;
          return;
        }
        this.busy = false;
        if (!this.view.dom.isConnected) return;
        this.view.dispatch({ effects: refresh.of(null) });
        if (this.again) {
          this.again = false;
          this.schedule(0);
        }
      }

      build(): DecorationSet {
        const ignored = new Set(config.ignored().map((word) => word.toLowerCase()));
        const head = this.view.state.selection.main;
        const focused = this.view.hasFocus;
        const ranges: Range<Decoration>[] = [];
        for (const match of scan(this.view)) {
          if (known.get(match.word) !== true) continue;
          if (ignored.has(match.word.toLowerCase())) continue;
          if (focused && head.empty && head.head >= match.from && head.head <= match.to) continue;
          ranges.push(mark.range(match.from, match.to));
        }
        return Decoration.set(ranges, true);
      }

      at(pos: number): WordMatch | null {
        let found: WordMatch | null = null;
        this.decorations.between(pos, pos, (from, to) => {
          found = { from, to, word: this.view.state.sliceDoc(from, to) };
          return false;
        });
        return found;
      }

      destroy() {
        clearTimeout(this.timer);
        closeMenus();
      }
    },
    { decorations: (value) => value.decorations },
  );

  const targetAt = (view: EditorView, x: number, y: number): WordMatch | null => {
    const pos = view.posAtCoords({ x, y });
    if (pos === null) return null;
    return view.plugin(plugin)?.at(pos) ?? null;
  };

  let touchStart: { x: number; y: number; time: number } | null = null;

  return [
    plugin,
    EditorView.domEventHandlers({
      contextmenu(event, view) {
        const target = targetAt(view, event.clientX, event.clientY);
        if (!target) return false;
        event.preventDefault();
        openMenu(view, config, target, event.clientX, event.clientY);
        return true;
      },
      pointerdown(event) {
        touchStart = event.pointerType === "touch" ? { x: event.clientX, y: event.clientY, time: Date.now() } : null;
        return false;
      },
      pointerup(event, view) {
        const start = touchStart;
        touchStart = null;
        if (!start || event.pointerType !== "touch") return false;
        if (Math.hypot(event.clientX - start.x, event.clientY - start.y) > 10 || Date.now() - start.time > 400) return false;
        const target = targetAt(view, event.clientX, event.clientY);
        if (!target) return false;
        const { clientX, clientY } = event;
        setTimeout(() => openMenu(view, config, target, clientX, clientY), 60);
        return false;
      },
    }),
    EditorView.baseTheme({
      ".cm-misspelled": {
        textDecoration: "underline wavy rgb(239 68 68 / 0.85)",
        textDecorationSkipInk: "none",
        textUnderlineOffset: "3px",
      },
    }),
  ];
}

import { autocompletion, type CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { HighlightStyle, indentOnInput, syntaxHighlighting } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { getSearchQuery, highlightSelectionMatches, search, searchKeymap, setSearchQuery } from "@codemirror/search";
import { Compartment, EditorState, Prec, Transaction, type Extension } from "@codemirror/state";
import {
  Decoration,
  drawSelection,
  dropCursor,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
  MatchDecorator,
  placeholder,
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view";
import { tags as t } from "@lezer/highlight";
import { untrack } from "svelte";
import type { NoteKind } from "../api/notes";
import { restartAndroidInput } from "../platform";
import { settings } from "../stores/settings.svelte";
import { formatKeymap } from "./commands";
import { createSearchPanel, openReplacePanel } from "./search.svelte";
import { spellChecker, type SpellConfig } from "./spell";

export interface EditorPhrases {
  placeholder: string;
  label: string;
}

export interface EditorConfig {
  kind: NoteKind;
  dark: boolean;
  lineNumbers: boolean;
  phrases: EditorPhrases;
  spell?: SpellConfig | null;
}

export interface LinkOption {
  label: string;
  detail: string;
  insert: string;
}

export interface EditorLinks {
  options: () => LinkOption[];
  follow: (target: string, heading: string) => void;
}

export interface EditorImages {
  save: (files: File[]) => Promise<string[]>;
}

export interface EditorCallbacks {
  links?: EditorLinks;
  images?: EditorImages;
  onChange: (text: string) => void;
  onCursor?: (line: number, column: number) => void;
  onScroll?: (ratio: number) => void;
}

const highlight = HighlightStyle.define([
  { tag: t.heading1, fontSize: "1.55em", fontWeight: "700", lineHeight: "1.4" },
  { tag: t.heading2, fontSize: "1.3em", fontWeight: "700", lineHeight: "1.4" },
  { tag: t.heading3, fontSize: "1.15em", fontWeight: "650" },
  { tag: [t.heading4, t.heading5, t.heading6], fontWeight: "650" },
  { tag: t.strong, fontWeight: "700" },
  { tag: t.emphasis, fontStyle: "italic" },
  { tag: t.strikethrough, textDecoration: "line-through" },
  { tag: t.link, color: "var(--ot-link)" },
  { tag: t.url, color: "var(--ot-link)", textDecoration: "underline" },
  { tag: t.monospace, color: "var(--ot-code)" },
  { tag: t.quote, color: "var(--ot-muted)", fontStyle: "italic" },
  { tag: [t.processingInstruction, t.contentSeparator, t.labelName], color: "var(--ot-mark)" },
  { tag: [t.keyword, t.modifier, t.controlKeyword, t.operatorKeyword], color: "var(--ot-tok-keyword)" },
  { tag: [t.string, t.special(t.string), t.inserted], color: "var(--ot-tok-string)" },
  { tag: [t.comment, t.meta], color: "var(--ot-tok-comment)", fontStyle: "italic" },
  { tag: [t.number, t.bool, t.atom, t.literal], color: "var(--ot-tok-number)" },
  { tag: [t.typeName, t.className, t.namespace], color: "var(--ot-tok-type)" },
  { tag: [t.propertyName, t.attributeName], color: "var(--ot-tok-property)" },
  { tag: [t.function(t.variableName), t.definition(t.variableName), t.macroName], color: "var(--ot-tok-function)" },
  { tag: [t.invalid, t.deleted], color: "var(--ot-tok-invalid)" },
]);

const baseTheme = EditorView.theme({
  "&": {
    height: "100%",
    fontSize: "var(--ot-font-size, 16px)",
    color: "var(--ot-fg)",
    backgroundColor: "transparent",
  },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": {
    fontFamily: "var(--ot-editor-font)",
    lineHeight: "1.7",
    overscrollBehavior: "contain",
  },
  ".cm-content": {
    padding: "1rem max(1rem, calc((100% - 48rem) / 2)) 40vh",
    caretColor: "var(--ot-caret)",
  },
  ".cm-line": { padding: "0" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--ot-caret)", borderLeftWidth: "2px" },
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection": {
    backgroundColor: "var(--ot-selection) !important",
  },
  ".cm-activeLine": { backgroundColor: "var(--ot-active-line)" },
  ".cm-gutters": {
    backgroundColor: "transparent",
    color: "var(--ot-mark)",
    border: "none",
    fontFamily: "var(--font-mono)",
    fontSize: "0.8em",
  },
  ".cm-activeLineGutter": { backgroundColor: "transparent", color: "var(--ot-muted)" },
  ".cm-placeholder": { color: "var(--ot-mark)" },
  ".cm-searchMatch": { backgroundColor: "rgb(250 204 21 / 0.35)" },
  ".cm-searchMatch-selected": { backgroundColor: "rgb(250 204 21 / 0.7)" },
  ".cm-selectionMatch": { backgroundColor: "var(--ot-selection)" },
  ".cm-panels": {
    backgroundColor: "var(--ot-panel)",
    color: "var(--ot-fg)",
    fontFamily: "var(--font-sans)",
    fontSize: "14px",
  },
  ".cm-panels-top": { borderBottom: "1px solid var(--ot-border)" },
  ".cm-wikilink": { color: "var(--ot-link)", textDecoration: "underline dotted", textUnderlineOffset: "3px" },
  ".cm-tooltip.cm-tooltip-autocomplete": {
    backgroundColor: "var(--ot-panel)",
    color: "var(--ot-fg)",
    border: "1px solid var(--ot-border)",
    borderRadius: "8px",
    overflow: "hidden",
    fontFamily: "var(--font-sans)",
    fontSize: "14px",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li": { padding: "4px 10px" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li[aria-selected]": {
    backgroundColor: "var(--ot-selection)",
    color: "var(--ot-fg)",
  },
  ".cm-completionDetail": { color: "var(--ot-muted)", fontStyle: "normal", marginLeft: "0.75em" },
  ".cm-panels-bottom": { borderTop: "1px solid var(--ot-border)" },
});

const WIKILINK = /\[\[([^[\]\n]+?)\]\]/g;

const wikilinkMarks = new MatchDecorator({
  regexp: WIKILINK,
  decoration: Decoration.mark({ class: "cm-wikilink" }),
});

const wikilinkHighlight = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = wikilinkMarks.createDeco(view);
    }
    update(update: ViewUpdate) {
      this.decorations = wikilinkMarks.updateDeco(update, this.decorations);
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

function wikilinkAt(view: EditorView, pos: number): { target: string; heading: string } | null {
  const line = view.state.doc.lineAt(pos);
  const offset = pos - line.from;
  for (const match of line.text.matchAll(WIKILINK)) {
    const start = match.index ?? 0;
    if (offset < start || offset > start + match[0].length) continue;
    const inner = match[1].split("|")[0];
    const hash = inner.indexOf("#");
    const target = (hash >= 0 ? inner.slice(0, hash) : inner).trim();
    if (!target) return null;
    return { target, heading: hash >= 0 ? inner.slice(hash + 1).trim() : "" };
  }
  return null;
}

function wikilinkSupport(links: EditorLinks): Extension {
  const source = (context: CompletionContext): CompletionResult | null => {
    const match = context.matchBefore(/\[\[[^[\]|#\n]*$/);
    if (!match) return null;
    const closed = context.state.sliceDoc(context.pos, context.pos + 2) === "]]";
    return {
      from: match.from + 2,
      options: links.options().map((option) => ({
        label: option.label,
        detail: option.detail,
        type: "text",
        apply: closed ? option.insert : `${option.insert}]]`,
      })),
      validFor: /^[^[\]|#\n]*$/,
    };
  };
  return [
    wikilinkHighlight,
    autocompletion({ override: [source], icons: false }),
    EditorView.domEventHandlers({
      mousedown(event, view) {
        if (!(event.ctrlKey || event.metaKey) || event.button !== 0) return false;
        const pos = view.posAtCoords({ x: event.clientX, y: event.clientY });
        if (pos === null) return false;
        const link = wikilinkAt(view, pos);
        if (!link) return false;
        event.preventDefault();
        links.follow(link.target, link.heading);
        return true;
      },
    }),
  ];
}

export function insertSnippets(view: EditorView, snippets: string[], from?: number, to?: number): void {
  if (snippets.length === 0) return;
  const length = view.state.doc.length;
  const start = Math.min(from ?? view.state.selection.main.from, length);
  const end = Math.max(start, Math.min(to ?? (from === undefined ? view.state.selection.main.to : start), length));
  const line = view.state.doc.lineAt(start);
  const lead = start > line.from && snippets.length > 1 ? "\n" : "";
  const text = lead + snippets.join("\n");
  view.dispatch({
    changes: { from: start, to: end, insert: text },
    selection: { anchor: start + text.length },
    userEvent: "input.paste",
    scrollIntoView: true,
  });
  view.focus();
}

function imageFiles(data: DataTransfer | null): File[] {
  if (!data) return [];
  return Array.from(data.files).filter((file) => file.type.startsWith("image/"));
}

function imageSupport(images: EditorImages): Extension {
  const run = (view: EditorView, files: File[], from: number, to: number) => {
    void images.save(files).then((snippets) => {
      if (view.dom.isConnected) insertSnippets(view, snippets, from, to);
    });
  };
  return EditorView.domEventHandlers({
    paste(event, view) {
      const files = imageFiles(event.clipboardData);
      if (files.length === 0) return false;
      event.preventDefault();
      const { from, to } = view.state.selection.main;
      run(view, files, from, to);
      return true;
    },
    drop(event, view) {
      const files = imageFiles(event.dataTransfer);
      if (files.length === 0) return false;
      event.preventDefault();
      const pos = view.posAtCoords({ x: event.clientX, y: event.clientY }) ?? view.state.selection.main.head;
      run(view, files, pos, pos);
      return true;
    },
  });
}

function languageFor(kind: NoteKind, links?: EditorLinks, images?: EditorImages): Extension {
  if (kind !== "md") return [];
  return [
    markdown({ base: markdownLanguage, codeLanguages: languages, addKeymap: true }),
    Prec.high(keymap.of(formatKeymap)),
    links ? wikilinkSupport(links) : [],
    images ? imageSupport(images) : [],
  ];
}

function gutterFor(enabled: boolean): Extension {
  return enabled ? [lineNumbers(), highlightActiveLineGutter()] : [];
}

function modeFor(dark: boolean): Extension {
  return EditorView.theme({}, { dark });
}

function phrasesFor(phrases: EditorPhrases): Extension {
  return [
    placeholder(phrases.placeholder),
    EditorView.contentAttributes.of({
      spellcheck: "false",
      autocorrect: "off",
      autocapitalize: "sentences",
      "aria-label": phrases.label,
    }),
  ];
}

function searchFor(): Extension {
  return untrack(() =>
    search({
      top: true,
      literal: true,
      caseSensitive: settings.searchCaseSensitive,
      wholeWord: settings.searchWholeWord,
      regexp: settings.searchRegexp,
      createPanel: createSearchPanel,
      scrollToMatch: (range) => EditorView.scrollIntoView(range, { y: "center" }),
    }),
  );
}

export class NoteEditor {
  readonly view: EditorView;
  #language = new Compartment();
  #gutter = new Compartment();
  #mode = new Compartment();
  #phrases = new Compartment();
  #spell = new Compartment();
  #config: EditorConfig;
  #callbacks: EditorCallbacks;

  constructor(parent: HTMLElement, doc: string, config: EditorConfig, callbacks: EditorCallbacks) {
    this.#config = { ...config, phrases: { ...config.phrases } };
    this.#callbacks = callbacks;
    this.view = new EditorView({ parent, state: this.#createState(doc) });
    this.view.scrollDOM.addEventListener("scroll", this.#handleScroll, { passive: true });
  }

  #handleScroll = () => {
    const el = this.view.scrollDOM;
    const max = el.scrollHeight - el.clientHeight;
    this.#callbacks.onScroll?.(max > 0 ? el.scrollTop / max : 0);
  };

  #createState(doc: string): EditorState {
    const { kind, dark, lineNumbers: numbers, phrases } = this.#config;
    return EditorState.create({
      doc,
      extensions: [
        history(),
        drawSelection(),
        dropCursor(),
        indentOnInput(),
        highlightActiveLine(),
        highlightSelectionMatches(),
        searchFor(),
        EditorView.lineWrapping,
        EditorState.tabSize.of(4),
        this.#phrases.of(phrasesFor(phrases)),
        keymap.of([
          indentWithTab,
          ...defaultKeymap,
          ...historyKeymap,
          ...searchKeymap,
          { key: "Mod-h", run: openReplacePanel, scope: "editor search-panel", preventDefault: true },
        ]),
        syntaxHighlighting(highlight),
        baseTheme,
        this.#language.of(languageFor(kind, this.#callbacks.links, this.#callbacks.images)),
        this.#gutter.of(gutterFor(numbers)),
        this.#mode.of(modeFor(dark)),
        this.#spell.of(this.#config.spell ? spellChecker(this.#config.spell) : []),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) this.#callbacks.onChange(update.state.doc.toString());
          if (update.docChanged || update.selectionSet) {
            const head = update.state.selection.main.head;
            const line = update.state.doc.lineAt(head);
            this.#callbacks.onCursor?.(line.number, head - line.from + 1);
          }
        }),
      ],
    });
  }

  load(doc: string, kind: NoteKind): void {
    const previous = getSearchQuery(this.view.state);
    this.#config.kind = kind;
    this.view.setState(this.#createState(doc));
    if (previous.search) this.view.dispatch({ effects: setSearchQuery.of(previous) });
    this.view.scrollDOM.scrollTop = 0;
    this.#callbacks.onCursor?.(1, 1);
  }

  replace(doc: string, keepHistory: boolean): void {
    const view = this.view;
    const current = view.state.doc.toString();
    if (current === doc) return;
    const limit = Math.min(current.length, doc.length);
    let start = 0;
    while (start < limit && current.charCodeAt(start) === doc.charCodeAt(start)) start++;
    let end = 0;
    while (
      end < limit - start &&
      current.charCodeAt(current.length - 1 - end) === doc.charCodeAt(doc.length - 1 - end)
    ) {
      end++;
    }
    const focused = view.hasFocus;
    view.dispatch({
      changes: { from: start, to: current.length - end, insert: doc.slice(start, doc.length - end) },
      annotations: [Transaction.remote.of(true), Transaction.addToHistory.of(keepHistory)],
      scrollIntoView: false,
    });
    if (focused) restartAndroidInput(view.contentDOM);
  }

  setPhrases(phrases: EditorPhrases): void {
    const current = this.#config.phrases;
    if (current.placeholder === phrases.placeholder && current.label === phrases.label) return;
    this.#config.phrases = { ...phrases };
    this.view.dispatch({ effects: this.#phrases.reconfigure(phrasesFor(phrases)) });
  }

  setKind(kind: NoteKind): void {
    if (this.#config.kind === kind) return;
    this.#config.kind = kind;
    this.view.dispatch({ effects: this.#language.reconfigure(languageFor(kind, this.#callbacks.links, this.#callbacks.images)) });
  }

  setDark(dark: boolean): void {
    if (this.#config.dark === dark) return;
    this.#config.dark = dark;
    this.view.dispatch({ effects: this.#mode.reconfigure(modeFor(dark)) });
  }

  setLineNumbers(enabled: boolean): void {
    if (this.#config.lineNumbers === enabled) return;
    this.#config.lineNumbers = enabled;
    this.view.dispatch({ effects: this.#gutter.reconfigure(gutterFor(enabled)) });
  }

  setSpell(spell: SpellConfig | null): void {
    const current = this.#config.spell;
    if (current === spell) return;
    if (current && spell && current.langs.join() === spell.langs.join()) {
      this.#config.spell = spell;
      return;
    }
    this.#config.spell = spell;
    this.view.dispatch({ effects: this.#spell.reconfigure(spell ? spellChecker(spell) : []) });
  }

  focus(): void {
    this.view.focus();
  }

  destroy(): void {
    this.view.scrollDOM.removeEventListener("scroll", this.#handleScroll);
    this.view.destroy();
  }
}

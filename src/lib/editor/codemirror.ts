import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { HighlightStyle, indentOnInput, syntaxHighlighting } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { highlightSelectionMatches, search, searchKeymap } from "@codemirror/search";
import { Compartment, EditorState, Prec, type Extension } from "@codemirror/state";
import {
  drawSelection,
  dropCursor,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
  placeholder,
} from "@codemirror/view";
import { tags as t } from "@lezer/highlight";
import type { NoteKind } from "../api/notes";
import { formatKeymap } from "./commands";

export interface EditorConfig {
  kind: NoteKind;
  dark: boolean;
  lineNumbers: boolean;
}

export interface EditorCallbacks {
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
  ".cm-panels-bottom": { borderTop: "1px solid var(--ot-border)" },
  ".cm-search": { padding: "8px 12px", display: "flex", flexWrap: "wrap", gap: "6px", alignItems: "center" },
  ".cm-search br": { display: "none" },
  ".cm-search label": { display: "inline-flex", alignItems: "center", gap: "4px", fontSize: "13px" },
  ".cm-textfield": {
    border: "1px solid var(--ot-border)",
    borderRadius: "6px",
    padding: "4px 8px",
    backgroundColor: "transparent",
    color: "inherit",
    fontSize: "14px",
  },
  ".cm-button": {
    backgroundImage: "none",
    backgroundColor: "transparent",
    border: "1px solid var(--ot-border)",
    borderRadius: "6px",
    padding: "4px 10px",
    color: "inherit",
    fontSize: "13px",
  },
  ".cm-panel.cm-search [name=close]": { fontSize: "20px", padding: "0 6px", color: "var(--ot-muted)" },
});

function languageFor(kind: NoteKind): Extension {
  if (kind !== "md") return [];
  return [
    markdown({ base: markdownLanguage, codeLanguages: languages, addKeymap: true }),
    Prec.high(keymap.of(formatKeymap)),
  ];
}

function gutterFor(enabled: boolean): Extension {
  return enabled ? [lineNumbers(), highlightActiveLineGutter()] : [];
}

function modeFor(dark: boolean): Extension {
  return EditorView.theme({}, { dark });
}

export class NoteEditor {
  readonly view: EditorView;
  #language = new Compartment();
  #gutter = new Compartment();
  #mode = new Compartment();
  #config: EditorConfig;
  #callbacks: EditorCallbacks;

  constructor(parent: HTMLElement, doc: string, config: EditorConfig, callbacks: EditorCallbacks) {
    this.#config = { ...config };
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
    const { kind, dark, lineNumbers: numbers } = this.#config;
    return EditorState.create({
      doc,
      extensions: [
        history(),
        drawSelection(),
        dropCursor(),
        indentOnInput(),
        highlightActiveLine(),
        highlightSelectionMatches(),
        search({ top: true }),
        EditorView.lineWrapping,
        EditorState.tabSize.of(4),
        placeholder("Mulai menulis..."),
        EditorView.contentAttributes.of({
          spellcheck: "false",
          autocorrect: "off",
          autocapitalize: "sentences",
          "aria-label": "Editor",
        }),
        keymap.of([indentWithTab, ...defaultKeymap, ...historyKeymap, ...searchKeymap]),
        syntaxHighlighting(highlight),
        baseTheme,
        this.#language.of(languageFor(kind)),
        this.#gutter.of(gutterFor(numbers)),
        this.#mode.of(modeFor(dark)),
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
    this.#config.kind = kind;
    this.view.setState(this.#createState(doc));
    this.view.scrollDOM.scrollTop = 0;
    this.#callbacks.onCursor?.(1, 1);
  }

  setKind(kind: NoteKind): void {
    if (this.#config.kind === kind) return;
    this.#config.kind = kind;
    this.view.dispatch({ effects: this.#language.reconfigure(languageFor(kind)) });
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

  focus(): void {
    this.view.focus();
  }

  destroy(): void {
    this.view.scrollDOM.removeEventListener("scroll", this.#handleScroll);
    this.view.destroy();
  }
}

import { redo, undo } from "@codemirror/commands";
import { openSearchPanel } from "@codemirror/search";
import { EditorSelection, type ChangeSpec, type EditorState } from "@codemirror/state";
import type { Command, EditorView, KeyBinding } from "@codemirror/view";

export type FormatAction =
  | "heading"
  | "bold"
  | "italic"
  | "strike"
  | "code"
  | "link"
  | "quote"
  | "bullet"
  | "ordered"
  | "task"
  | "undo"
  | "redo"
  | "search";

type BlockKind = "quote" | "bullet" | "ordered" | "task";

const BLOCK_PREFIX = /^(\s*)(> |[-*+] \[[ xX]\] |[-*+] |\d+[.)] )?/;
const HEADING_PREFIX = /^(#{1,6}) /;

function wrap(marker: string): Command {
  return (view) => {
    const { state } = view;
    const size = marker.length;
    view.dispatch(
      state.changeByRange((range) => {
        const before = state.sliceDoc(range.from - size, range.from);
        const after = state.sliceDoc(range.to, range.to + size);
        if (before === marker && after === marker) {
          return {
            changes: [
              { from: range.from - size, to: range.from },
              { from: range.to, to: range.to + size },
            ],
            range: EditorSelection.range(range.from - size, range.to - size),
          };
        }
        const text = state.sliceDoc(range.from, range.to);
        if (text.length >= size * 2 && text.startsWith(marker) && text.endsWith(marker)) {
          return {
            changes: { from: range.from, to: range.to, insert: text.slice(size, -size) },
            range: EditorSelection.range(range.from, range.to - size * 2),
          };
        }
        return {
          changes: [
            { from: range.from, insert: marker },
            { from: range.to, insert: marker },
          ],
          range: EditorSelection.range(range.from + size, range.to + size),
        };
      }),
      { userEvent: "input.format", scrollIntoView: true },
    );
    return true;
  };
}

function selectedLines(state: EditorState) {
  const seen = new Set<number>();
  const lines = [];
  for (const range of state.selection.ranges) {
    const first = state.doc.lineAt(range.from).number;
    const last = state.doc.lineAt(range.to).number;
    for (let n = first; n <= last; n++) {
      if (seen.has(n)) continue;
      seen.add(n);
      lines.push(state.doc.line(n));
    }
  }
  return lines;
}

function classify(prefix: string | undefined): BlockKind | null {
  if (!prefix) return null;
  if (prefix === "> ") return "quote";
  if (/^[-*+] \[[ xX]\] $/.test(prefix)) return "task";
  if (/^[-*+] $/.test(prefix)) return "bullet";
  return "ordered";
}

function block(kind: BlockKind): Command {
  return (view) => {
    const { state } = view;
    const lines = selectedLines(state);
    const targets = lines.filter((line) => line.text.trim() !== "" || lines.length === 1);
    const allMatch = targets.every((line) => classify(BLOCK_PREFIX.exec(line.text)?.[2]) === kind);
    const changes: ChangeSpec[] = [];
    let counter = 1;
    for (const line of targets) {
      const headingMatch = HEADING_PREFIX.exec(line.text);
      const match = BLOCK_PREFIX.exec(line.text)!;
      const from = headingMatch ? line.from : line.from + match[1].length;
      const to = headingMatch ? line.from + headingMatch[0].length : from + (match[2] ?? "").length;
      const insert = allMatch
        ? ""
        : kind === "quote"
          ? "> "
          : kind === "bullet"
            ? "- "
            : kind === "task"
              ? "- [ ] "
              : `${counter++}. `;
      changes.push({ from, to, insert });
    }
    view.dispatch({ changes, userEvent: "input.format", scrollIntoView: true });
    return true;
  };
}

const heading: Command = (view) => {
  const { state } = view;
  const changes: ChangeSpec[] = selectedLines(state).map((line) => {
    const current = HEADING_PREFIX.exec(line.text)?.[1].length ?? 0;
    const next = current >= 3 ? 0 : current + 1;
    const block = current ? null : BLOCK_PREFIX.exec(line.text);
    const removeLength = current ? current + 1 : block?.[2] ? block[0].length : 0;
    return {
      from: line.from,
      to: line.from + removeLength,
      insert: next ? `${"#".repeat(next)} ` : "",
    };
  });
  view.dispatch({ changes, userEvent: "input.format", scrollIntoView: true });
  return true;
};

const link: Command = (view) => {
  const { state } = view;
  view.dispatch(
    state.changeByRange((range) => {
      const text = state.sliceDoc(range.from, range.to);
      if (text) {
        const insert = `[${text}]()`;
        return {
          changes: { from: range.from, to: range.to, insert },
          range: EditorSelection.cursor(range.from + insert.length - 1),
        };
      }
      return {
        changes: { from: range.from, insert: "[]()" },
        range: EditorSelection.cursor(range.from + 1),
      };
    }),
    { userEvent: "input.format", scrollIntoView: true },
  );
  return true;
};

const actions: Record<FormatAction, Command> = {
  heading,
  bold: wrap("**"),
  italic: wrap("*"),
  strike: wrap("~~"),
  code: wrap("`"),
  link,
  quote: block("quote"),
  bullet: block("bullet"),
  ordered: block("ordered"),
  task: block("task"),
  undo,
  redo,
  search: openSearchPanel,
};

export function runFormat(view: EditorView, action: FormatAction): boolean {
  const result = actions[action](view);
  if (action !== "search") view.focus();
  return result;
}

export const formatKeymap: KeyBinding[] = [
  { key: "Mod-b", run: actions.bold },
  { key: "Mod-i", run: actions.italic },
  { key: "Mod-k", run: actions.link },
  { key: "Mod-Shift-x", run: actions.strike },
  { key: "Mod-`", run: actions.code },
];

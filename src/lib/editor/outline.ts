import { markdownLanguage } from "@codemirror/lang-markdown";
import { EditorView } from "@codemirror/view";
import { motionEnabled } from "../motion";
import { activeEditor, activePreview } from "./active";

export interface OutlineItem {
  level: number;
  text: string;
  from: number;
  index: number;
}

const ATX = /^ATXHeading([1-6])$/;
const SETEXT = /^SetextHeading([12])$/;

const ESCAPE_BASE = 0xe000;

export function cleanHeading(raw: string): string {
  return raw
    .replace(/\\([\\`*_{}[\]()#+\-.!|~<>])/g, (_, char: string) => String.fromCharCode(ESCAPE_BASE + char.charCodeAt(0)))
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/<[^>]+>/g, "")
    .replace(/(\*\*|__|~~|==)(.+?)\1/g, "$2")
    .replace(/(`+)(.+?)\1/g, "$2")
    .replace(/(^|[^\w*])([*_])(?!\s)(.+?)(?<!\s)\2(?![\w*])/g, "$1$3")
    .replace(/[\ue000-\ue07f]/g, (char) => String.fromCharCode(char.charCodeAt(0) - ESCAPE_BASE))
    .replace(/\s+/g, " ")
    .trim();
}

export function outlineOf(source: string): OutlineItem[] {
  const items: OutlineItem[] = [];
  if (!/#|\n[ \t]{0,3}(=+|-+)[ \t]*(\n|$)/.test(source)) return items;
  markdownLanguage.parser.parse(source).iterate({
    enter(node) {
      const match = ATX.exec(node.name) ?? SETEXT.exec(node.name);
      if (!match) return;
      let text = source.slice(node.from, node.to);
      if (node.name.startsWith("ATX")) {
        text = text.replace(/^[ \t]*#{1,6}/, "").replace(/(^|[ \t])#+[ \t]*$/, "");
      } else {
        text = text.replace(/\n[^\n]*$/, "");
      }
      items.push({ level: Number(match[1]), text: cleanHeading(text), from: node.from, index: items.length });
      return false;
    },
  });
  return items;
}

function normalize(text: string | null | undefined): string {
  return (text ?? "").replace(/\s+/g, " ").trim().toLowerCase();
}

export function scrollEditorTo(from: number, focus: boolean): void {
  const view = activeEditor();
  if (!view) return;
  const position = Math.min(from, view.state.doc.length);
  view.dispatch({
    selection: { anchor: position },
    effects: EditorView.scrollIntoView(position, { y: "start", yMargin: 16 }),
  });
  if (focus) view.focus();
}

export function scrollPreviewTo(item: OutlineItem, total: number, smooth: boolean): void {
  const container = activePreview();
  if (!container) return;
  const headings = Array.from(container.querySelectorAll<HTMLElement>("article :is(h1, h2, h3, h4, h5, h6)"));
  const target =
    (headings.length === total ? headings[item.index] : undefined) ??
    headings.find((heading) => normalize(heading.textContent) === normalize(item.text)) ??
    headings[Math.min(item.index, headings.length - 1)];
  if (!target) return;
  const top = Math.max(0, target.getBoundingClientRect().top - container.getBoundingClientRect().top + container.scrollTop - 12);
  const animate = smooth && motionEnabled();
  const delta = top - container.scrollTop;
  if (animate && Math.abs(delta) > container.clientHeight * 1.5) container.scrollTop = top - Math.sign(delta) * container.clientHeight;
  container.scrollTo({ top, behavior: animate ? "smooth" : "auto" });
}

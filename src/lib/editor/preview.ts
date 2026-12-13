import { convertFileSrc } from "@tauri-apps/api/core";
import { markdownLanguage } from "@codemirror/lang-markdown";
import { LanguageDescription } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { classHighlighter, highlightCode } from "@lezer/highlight";
import DOMPurify from "dompurify";
import { Marked } from "marked";
import { joinPath } from "../api/notes";
import { t } from "../i18n/i18n.svelte";

export interface RenderOptions {
  tasks?: boolean;
  eagerImages?: boolean;
  remoteImages?: boolean;
}

const marked = new Marked({
  gfm: true,
  breaks: false,
  renderer: {
    checkbox({ checked }) {
      return `<input ${checked ? 'checked="" ' : ""}disabled="" type="checkbox" data-task=""> `;
    },
  },
});
const SCHEME = /^[a-z][a-z0-9+.-]*:/i;

export function slugify(text: string): string {
  return text
    .toLowerCase()
    .trim()
    .replace(/[^\p{L}\p{N}\s-]/gu, "")
    .replace(/\s+/g, "-");
}

function assignHeadingIds(root: ParentNode): void {
  const used = new Map<string, number>();
  root.querySelectorAll("h1, h2, h3, h4, h5, h6").forEach((heading) => {
    const base = slugify(heading.textContent ?? "") || "bagian";
    const count = used.get(base) ?? 0;
    used.set(base, count + 1);
    heading.id = count ? `${base}-${count}` : base;
  });
}

function imagePlaceholder(label: string): HTMLSpanElement {
  const placeholder = document.createElement("span");
  placeholder.className = "ot-blocked-image";
  placeholder.textContent = label;
  return placeholder;
}

function resolveImages(root: ParentNode, dir: string | null, options: RenderOptions): void {
  root.querySelectorAll("img").forEach((img) => {
    const src = img.getAttribute("src") ?? "";
    const label = img.alt || src || t("preview.noSource");
    if (dir && src && !SCHEME.test(src) && !src.startsWith("/") && !src.startsWith("\\")) {
      let relative = src;
      try {
        relative = decodeURI(src);
      } catch {
        relative = src;
      }
      const path = joinPath(dir, relative.replace(/^\.\//, ""));
      img.addEventListener("error", () => img.replaceWith(imagePlaceholder(t("preview.imageMissing", { label }))), {
        once: true,
      });
      img.dataset.path = path;
      img.dataset.src = src;
      img.src = convertFileSrc(path);
      img.loading = options.eagerImages ? "eager" : "lazy";
      return;
    }
    if (options.remoteImages && /^https?:\/\//i.test(src)) {
      img.loading = "lazy";
      img.referrerPolicy = "no-referrer";
      return;
    }
    img.replaceWith(imagePlaceholder(t("preview.imageBlocked", { label })));
  });
}

function hardenInputs(root: ParentNode): void {
  root.querySelectorAll("input").forEach((input) => {
    if (input.type === "checkbox") input.disabled = true;
    else input.remove();
  });
}

export function taskPositions(source: string): number[] {
  const positions: number[] = [];
  if (!/\[[ xX]\]/.test(source)) return positions;
  markdownLanguage.parser.parse(source).iterate({
    enter(node) {
      if (node.name === "TaskMarker") positions.push(node.from);
    },
  });
  return positions;
}

function enableTasks(root: ParentNode, source: string): void {
  const boxes = Array.from(root.querySelectorAll<HTMLInputElement>("input[type='checkbox'][data-task]"));
  const positions = taskPositions(source);
  const aligned =
    boxes.length === positions.length &&
    boxes.every((box, index) => box.checked === (source[positions[index] + 1] !== " "));
  boxes.forEach((box, index) => {
    if (!aligned) {
      box.removeAttribute("data-task");
      return;
    }
    box.disabled = false;
    box.dataset.task = String(positions[index]);
    box.dataset.taskIndex = String(index);
  });
}

async function highlightBlocks(root: ParentNode): Promise<void> {
  const blocks = Array.from(root.querySelectorAll<HTMLElement>("pre > code[class*='language-']"));
  await Promise.all(
    blocks.map(async (code) => {
      const name = /language-([\w#+.-]+)/.exec(code.className)?.[1];
      if (!name) return;
      const description = LanguageDescription.matchLanguageName(languages, name, true);
      if (!description) return;
      try {
        const support = description.support ?? (await description.load());
        const text = code.textContent ?? "";
        const tree = support.language.parser.parse(text);
        const fragment = document.createDocumentFragment();
        highlightCode(
          text,
          tree,
          classHighlighter,
          (chunk, classes) => {
            if (!classes) {
              fragment.append(chunk);
              return;
            }
            const span = document.createElement("span");
            span.className = classes;
            span.textContent = chunk;
            fragment.append(span);
          },
          () => fragment.append("\n"),
        );
        code.replaceChildren(fragment);
      } catch {
        return;
      }
    }),
  );
}


export async function renderMarkdown(
  source: string,
  dir: string | null,
  options: RenderOptions = {},
): Promise<DocumentFragment> {
  const html = marked.parse(source, { async: false });
  const fragment =
    DOMPurify.sanitize(html, {
      RETURN_DOM_FRAGMENT: true,
      FORBID_TAGS: ["style", "form", "button", "textarea", "select", "iframe", "object", "embed"],
      FORBID_ATTR: ["style"],
    }) ?? document.createDocumentFragment();
  assignHeadingIds(fragment);
  resolveImages(fragment, dir, options);
  hardenInputs(fragment);
  if (options.tasks) enableTasks(fragment, source);
  await highlightBlocks(fragment);
  return fragment;
}

export function renderDocument(source: string): string {
  return DOMPurify.sanitize(marked.parse(source, { async: false }), { FORBID_ATTR: ["style"] });
}

export type LinkTarget =
  | { type: "anchor"; id: string }
  | { type: "note"; name: string }
  | { type: "external"; href: string }
  | { type: "unsupported"; href: string };

export function classifyLink(href: string): LinkTarget {
  if (href.startsWith("#")) {
    let id = href.slice(1);
    try {
      id = decodeURIComponent(id);
    } catch {
      return { type: "anchor", id };
    }
    return { type: "anchor", id };
  }
  if (SCHEME.test(href)) return { type: "external", href };
  const clean = href.split("#")[0].split("?")[0].replace(/^\.\//, "");
  let name = clean;
  try {
    name = decodeURIComponent(clean);
  } catch {
    name = clean;
  }
  if (/\.(md|txt)$/i.test(name) && !/[\\/]/.test(name)) return { type: "note", name };
  return { type: "unsupported", href };
}

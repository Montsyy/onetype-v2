import { save } from "@tauri-apps/plugin-dialog";
import { readFile, writeTextFile } from "@tauri-apps/plugin-fs";
import { splitName, type NoteEntry } from "./api/notes";
import { renderMarkdown } from "./editor/preview";
import { UserError } from "./errors";
import { t } from "./i18n/i18n.svelte";
import { androidBridge } from "./platform";

const IMAGE_TYPES: Record<string, string> = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  gif: "image/gif",
  webp: "image/webp",
  svg: "image/svg+xml",
  bmp: "image/bmp",
  avif: "image/avif",
  ico: "image/x-icon",
};

const EXPORT_CSS = `
:root { color-scheme: light dark; --fg: #18181b; --muted: #71717a; --bg: #ffffff; --panel: #f4f4f5; --border: #e4e4e7; --link: #0284c7; --code: #be185d;
  --keyword: #7c3aed; --string: #15803d; --number: #c2410c; --type: #0e7490; --property: #1d4ed8; --function: #b45309; --invalid: #dc2626; }
@media (prefers-color-scheme: dark) {
  :root { --fg: #f4f4f5; --muted: #a1a1aa; --bg: #09090b; --panel: #27272a; --border: #3f3f46; --link: #38bdf8; --code: #f472b6;
    --keyword: #c084fc; --string: #86efac; --number: #fdba74; --type: #67e8f9; --property: #93c5fd; --function: #fcd34d; --invalid: #f87171; }
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--fg); font: 16px/1.7 "Segoe UI", system-ui, -apple-system, Roboto, sans-serif; }
.doc { max-width: 48rem; margin: 0 auto; padding: 2.5rem 1.25rem 4rem; overflow-wrap: break-word; }
h1, h2, h3, h4, h5, h6 { line-height: 1.3; margin: 1.6em 0 0.6em; }
h1 { font-size: 2em; } h2 { font-size: 1.5em; border-bottom: 1px solid var(--border); padding-bottom: 0.25em; } h3 { font-size: 1.25em; }
h1:first-child, h2:first-child, h3:first-child { margin-top: 0; }
p, ul, ol, blockquote, pre, table { margin: 0 0 1em; }
a { color: var(--link); }
img { max-width: 100%; height: auto; border-radius: 8px; }
hr { border: 0; border-top: 1px solid var(--border); margin: 2em 0; }
blockquote { margin-left: 0; padding: 0.1em 1em; border-left: 4px solid var(--border); color: var(--muted); }
code, pre, kbd { font-family: "JetBrains Mono", "Cascadia Code", Consolas, "Roboto Mono", monospace; font-size: 0.9em; }
:not(pre) > code { background: var(--panel); color: var(--code); padding: 0.15em 0.35em; border-radius: 0.3em; }
pre { background: var(--panel); padding: 1em; border-radius: 8px; overflow-x: auto; line-height: 1.5; }
pre.plain { background: none; padding: 0; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 0.95em; }
table { border-collapse: collapse; display: block; overflow-x: auto; }
th, td { border: 1px solid var(--border); padding: 0.4em 0.75em; }
th { background: var(--panel); }
li:has(> input[type="checkbox"]), li:has(> p:first-child > input[type="checkbox"]:first-child) { list-style: none; margin-left: -1.25em; }
input[type="checkbox"] { margin: 0 0.5em 0 0; vertical-align: middle; }
.ot-blocked-image { display: inline-block; border: 1px dashed var(--border); border-radius: 4px; padding: 0.25em 0.5em; font-size: 0.8em; color: var(--muted); }
.tok-keyword, .tok-modifier, .tok-operatorKeyword, .tok-controlKeyword { color: var(--keyword); }
.tok-string, .tok-string2, .tok-inserted { color: var(--string); }
.tok-comment, .tok-meta { color: var(--muted); font-style: italic; }
.tok-number, .tok-bool, .tok-atom, .tok-literal { color: var(--number); }
.tok-typeName, .tok-className, .tok-namespace { color: var(--type); }
.tok-propertyName, .tok-attributeName { color: var(--property); }
.tok-variableName.tok-definition, .tok-macroName { color: var(--function); }
.tok-invalid, .tok-deleted { color: var(--invalid); }
@media print { body { background: #fff; color: #18181b; } .doc { max-width: none; padding: 0; } }
`;

function escapeHtml(text: string): string {
  return text.replace(/[&<>"']/g, (char) => `&#${char.charCodeAt(0)};`);
}

function toBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let index = 0; index < bytes.length; index += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(index, index + 0x8000));
  }
  return btoa(binary);
}

async function renderNote(
  note: NoteEntry,
  content: string,
  dir: string | null,
  remoteImages: boolean,
  fallbackDir: string | null = null,
): Promise<HTMLElement> {
  const article = document.createElement("article");
  if (note.kind === "md") {
    article.className = "ot-preview prose prose-zinc max-w-none";
    article.append(await renderMarkdown(content, dir, { eagerImages: true, remoteImages, fallbackDir }));
  } else {
    const pre = document.createElement("pre");
    pre.className = "plain ot-plain";
    pre.textContent = content;
    article.append(pre);
  }
  return article;
}

async function embedImages(root: HTMLElement): Promise<void> {
  const images = Array.from(root.querySelectorAll<HTMLImageElement>("img[data-path]"));
  await Promise.all(
    images.map(async (img) => {
      const path = img.dataset.path ?? "";
      const original = img.dataset.src ?? "";
      const fallback = img.dataset.fallback ?? "";
      img.removeAttribute("data-fallback");
      img.removeAttribute("data-path");
      img.removeAttribute("data-src");
      img.removeAttribute("loading");
      const type = IMAGE_TYPES[path.split(".").pop()?.toLowerCase() ?? ""];
      if (!type) {
        img.setAttribute("src", original);
        return;
      }
      for (const candidate of fallback ? [path, fallback] : [path]) {
        try {
          img.src = `data:${type};base64,${toBase64(await readFile(candidate))}`;
          return;
        } catch {
          continue;
        }
      }
      img.setAttribute("src", original);
    }),
  );
}

function waitForImages(root: HTMLElement, timeout = 5000): Promise<unknown> {
  const pending = Array.from(root.querySelectorAll("img"))
    .filter((img) => !img.complete)
    .map(
      (img) =>
        new Promise((resolve) => {
          img.addEventListener("load", resolve, { once: true });
          img.addEventListener("error", resolve, { once: true });
        }),
    );
  return Promise.race([Promise.all(pending), new Promise((resolve) => setTimeout(resolve, timeout))]);
}

export function standaloneHtml(title: string, body: string, lang: string): string {
  return [
    "<!doctype html>",
    `<html lang="${escapeHtml(lang)}">`,
    "<head>",
    '<meta charset="utf-8">',
    '<meta name="viewport" content="width=device-width, initial-scale=1">',
    '<meta name="generator" content="OneType">',
    `<title>${escapeHtml(title)}</title>`,
    `<style>${EXPORT_CSS}</style>`,
    "</head>",
    "<body>",
    `<main class="doc">${body}</main>`,
    "</body>",
    "</html>",
    "",
  ].join("\n");
}

export function exportLabel(target: string, fallback: string): string {
  if (!target.startsWith("content://")) return target;
  let segment = target.split("/").pop() ?? "";
  try {
    segment = decodeURIComponent(segment);
  } catch {
    return fallback;
  }
  const relative = segment.includes(":") ? segment.slice(segment.indexOf(":") + 1) : segment;
  return /\.html?$/i.test(relative) ? relative : fallback;
}

export async function exportHtml(
  note: NoteEntry,
  content: string,
  dir: string | null,
  lang: string,
  fallbackDir: string | null = null,
): Promise<string | null> {
  const base = splitName(note.name).base;
  const target = await save({ defaultPath: `${base}.html`, filters: [{ name: "HTML", extensions: ["html"] }] });
  if (!target) return null;
  const article = await renderNote(note, content, dir, true, fallbackDir);
  await embedImages(article);
  await writeTextFile(target, standaloneHtml(base, article.innerHTML, lang));
  return exportLabel(target, `${base}.html`);
}

export async function printNote(
  note: NoteEntry,
  content: string,
  dir: string | null,
  fallbackDir: string | null = null,
): Promise<void> {
  const article = await renderNote(note, content, dir, false, fallbackDir);
  let host = document.getElementById("ot-print");
  if (!host) {
    host = document.createElement("div");
    host.id = "ot-print";
    document.body.append(host);
  }
  host.replaceChildren(article);
  await waitForImages(article);
  const title = splitName(note.name).base;
  const bridge = androidBridge();
  if (bridge) {
    if (!bridge.printPage) throw new UserError(t("note.printUnsupported"));
    bridge.printPage(title);
    return;
  }
  const previous = document.title;
  const restore = () => {
    document.title = previous;
    window.removeEventListener("afterprint", restore);
  };
  document.title = title;
  window.addEventListener("afterprint", restore);
  window.print();
}

import type { EditorView } from "@codemirror/view";

let editor: EditorView | null = null;
let preview: HTMLElement | null = null;

export function registerEditor(view: EditorView): () => void {
  editor = view;
  return () => {
    if (editor === view) editor = null;
  };
}

export function activeEditor(): EditorView | null {
  return editor;
}

export function registerPreview(element: HTMLElement): () => void {
  preview = element;
  return () => {
    if (preview === element) preview = null;
  };
}

export function activePreview(): HTMLElement | null {
  return preview;
}

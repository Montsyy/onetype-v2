import { mount, unmount } from "svelte";
import { openSearchPanel, setSearchQuery, type SearchQuery } from "@codemirror/search";
import type { Command, EditorView, Panel, ViewUpdate } from "@codemirror/view";
import SearchPanel from "../components/SearchPanel.svelte";
import { animateIn } from "../motion";

export class SearchSignal {
  revision = $state(0);
  incoming = $state.raw<SearchQuery | null>(null);

  update(update: ViewUpdate): void {
    let changed = update.docChanged || update.selectionSet;
    for (const transaction of update.transactions) {
      for (const effect of transaction.effects) {
        if (effect.is(setSearchQuery)) {
          this.incoming = effect.value;
          changed = true;
        }
      }
    }
    if (changed) this.revision++;
  }
}

class SearchUi {
  showReplace = $state(false);
}

export const searchUi = new SearchUi();

export function createSearchPanel(view: EditorView): Panel {
  const dom = document.createElement("div");
  dom.className = "ot-search-panel";
  const signal = new SearchSignal();
  const component = mount(SearchPanel, { target: dom, props: { view, signal } });
  return {
    dom,
    top: true,
    mount() {
      const input = dom.querySelector<HTMLInputElement>("[main-field]");
      input?.focus();
      input?.select();
      animateIn(
        dom,
        [
          { opacity: 0, transform: "translateY(-6px)" },
          { opacity: 1, transform: "none" },
        ],
        180,
      );
    },
    update(update) {
      signal.update(update);
    },
    destroy() {
      void unmount(component);
    },
  };
}

export const openReplacePanel: Command = (view) => {
  searchUi.showReplace = true;
  return openSearchPanel(view);
};

let target: EditorView | null = null;

export function setSearchTarget(view: EditorView): void {
  target = view;
}

export function clearSearchTarget(view: EditorView): void {
  if (target === view) target = null;
}

export function openEditorSearch(replace: boolean): boolean {
  if (!target) return false;
  if (replace) return openReplacePanel(target);
  return openSearchPanel(target);
}

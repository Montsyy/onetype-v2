<script lang="ts">
  import { untrack } from "svelte";
  import { insertSnippets, NoteEditor } from "../editor/codemirror";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { importImagePaths, pickImages, saveImageFiles } from "../imageFlow";
  import { isImagePath } from "../api/images";
  import { runFormat, type FormatAction } from "../editor/commands";
  import { registerEditor } from "../editor/active";
  import { EditorSelection } from "@codemirror/state";
  import { EditorView } from "@codemirror/view";
  import { jump } from "../stores/jump.svelte";
  import { currentFolder, followWikilink } from "../linkFlow";
  import { noteRel, wikilinkText } from "../links";
  import { t, type MessageKey } from "../i18n/i18n.svelte";
  import { animateIn } from "../motion";
  import { settings } from "../stores/settings.svelte";
  import { themeState } from "../stores/theme.svelte";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  let { onscroll }: { onscroll?: (ratio: number) => void } = $props();

  type ToolbarItem = { action: FormatAction; icon: IconName; label: MessageKey } | "divider";

  const markdownTools: ToolbarItem[] = [
    { action: "heading", icon: "heading", label: "toolbar.heading" },
    { action: "bold", icon: "bold", label: "toolbar.bold" },
    { action: "italic", icon: "italic", label: "toolbar.italic" },
    { action: "strike", icon: "strike", label: "toolbar.strike" },
    { action: "code", icon: "code", label: "toolbar.code" },
    { action: "link", icon: "link", label: "toolbar.link" },
    "divider",
    { action: "bullet", icon: "list", label: "toolbar.bullet" },
    { action: "ordered", icon: "ordered", label: "toolbar.ordered" },
    { action: "task", icon: "task", label: "toolbar.task" },
    { action: "quote", icon: "quote", label: "toolbar.quote" },
    "divider",
  ];

  const commonTools: ToolbarItem[] = [
    { action: "undo", icon: "undo", label: "toolbar.undo" },
    { action: "redo", icon: "redo", label: "toolbar.redo" },
    { action: "search", icon: "search", label: "toolbar.search" },
  ];

  let host: HTMLDivElement;
  let editor = $state.raw<NoteEditor | null>(null);
  let line = $state(1);
  let column = $state(1);
  let loadedVersion = untrack(() => workspace.docVersion);
  let loadedPath = untrack(() => workspace.active?.path ?? null);

  const kind = $derived(workspace.active?.kind ?? "txt");
  const tools = $derived(kind === "md" ? [...markdownTools, ...commonTools] : commonTools);
  const words = $derived(workspace.content.match(/\S+/g)?.length ?? 0);
  const characters = $derived(workspace.content.length);
  const phrases = $derived({ placeholder: t("editor.placeholder"), label: t("editor.label") });
  const spellLangs = $derived(
    !settings.spellCheck ? null : settings.spellLanguages === "both" ? ["id", "en"] : [settings.spellLanguages],
  );
  const spell = $derived(spellLangs ? { langs: spellLangs, ignored: () => settings.spellWords, onAdd: addSpellWord } : null);

  function addSpellWord(word: string) {
    const lower = word.toLowerCase();
    if (!settings.spellWords.some((item) => item.toLowerCase() === lower)) {
      void settings.update("spellWords", [...settings.spellWords, word], true);
    }
    toasts.show(t("spell.added", { word }));
  }

  $effect(() => {
    const target = host;
    const instance = untrack(
      () =>
        new NoteEditor(
          target,
          workspace.content,
          { kind, dark: themeState.dark, lineNumbers: settings.lineNumbers, phrases, spell },
          {
            links: {
              options: () => {
                const from = currentFolder();
                const activePath = workspace.active?.path;
                return workspace.notes
                  .filter((note) => note.path !== activePath)
                  .map((note) => ({
                    label: note.name.replace(/\.(md|txt)$/i, ""),
                    detail: note.folder ? noteRel(note) : note.name,
                    insert: wikilinkText(note, from, workspace.notes),
                  }));
              },
              follow: (target, heading) => void followWikilink(target, heading),
            },
            images: { save: saveImageFiles },
            onChange: (text) => workspace.update(text),
            onCursor: (l, c) => {
              line = l;
              column = c;
            },
            onScroll: (ratio) => onscroll?.(ratio),
          },
        ),
    );
    editor = instance;
    const unregister = registerEditor(instance.view);
    return () => {
      unregister();
      instance.destroy();
      editor = null;
    };
  });

  $effect(() => {
    const version = workspace.docVersion;
    if (!editor || version === loadedVersion) return;
    loadedVersion = version;
    const current = editor;
    const path = untrack(() => workspace.active?.path ?? null);
    const reload = untrack(() => workspace.docReload);
    const samePath = path !== null && path === loadedPath;
    loadedPath = path;
    if (reload && samePath) {
      untrack(() => current.replace(workspace.content, reload === "restore"));
      return;
    }
    untrack(() => current.load(workspace.content, kind));
    animateIn(host, [
      { opacity: 0, transform: "translateY(6px)" },
      { opacity: 1, transform: "none" },
    ]);
  });

  $effect(() => {
    const request = jump.request;
    const path = workspace.active?.path;
    if (!editor || !request || !path || request.path !== path || workspace.docVersion !== loadedVersion) return;
    const taken = untrack(() => jump.take(path));
    if (!taken) return;
    const view = editor.view;
    const doc = view.state.doc;
    const target = doc.line(Math.min(Math.max(1, taken.line), doc.lines));
    const offset = Array.from(target.text).slice(0, Math.max(0, taken.column - 1)).join("").length;
    const from = Math.min(target.from + offset, target.to);
    const to = Math.min(from + taken.length, target.to);
    view.dispatch({
      selection: EditorSelection.single(from, to),
      effects: EditorView.scrollIntoView(from, { y: "center" }),
    });
    view.focus();
  });

  $effect(() => editor?.setKind(kind));
  $effect(() => editor?.setDark(themeState.dark));
  $effect(() => editor?.setLineNumbers(settings.lineNumbers));
  $effect(() => editor?.setPhrases(phrases));
  $effect(() => editor?.setSpell(spell));

  function run(action: FormatAction) {
    if (editor) runFormat(editor.view, action);
  }

  let dropActive = $state(false);
  let inserting = $state(false);

  async function insertImage() {
    if (!editor || inserting) return;
    inserting = true;
    const view = editor.view;
    const { from, to } = view.state.selection.main;
    try {
      const snippets = await pickImages();
      if (view.dom.isConnected) insertSnippets(view, snippets, from, to);
    } finally {
      inserting = false;
    }
  }

  $effect(() => {
    if (!editor || kind !== "md") return;
    const view = editor.view;
    let unlisten: (() => void) | null = null;
    let disposed = false;
    const pointAt = (position: { x: number; y: number }) => {
      const ratio = window.devicePixelRatio || 1;
      return { x: position.x / ratio, y: position.y / ratio };
    };
    try {
      getCurrentWebview()
        .onDragDropEvent((event) => {
          const payload = event.payload;
          if (payload.type === "enter") {
            dropActive = payload.paths.some(isImagePath);
          } else if (payload.type === "leave") {
            dropActive = false;
          } else if (payload.type === "drop") {
            const wanted = dropActive || payload.paths.some(isImagePath);
            dropActive = false;
            if (!wanted || !view.dom.isConnected) return;
            const point = pointAt(payload.position);
            const inside = view.dom.contains(document.elementFromPoint(point.x, point.y));
            const pos = inside ? view.posAtCoords(point) : null;
            const at = pos ?? view.state.selection.main.head;
            void importImagePaths(payload.paths).then((snippets) => {
              if (view.dom.isConnected) insertSnippets(view, snippets, at, at);
            });
          }
        })
        .then((stop) => {
          if (disposed) stop();
          else unlisten = stop;
        })
        .catch(() => undefined);
    } catch {
      return;
    }
    return () => {
      disposed = true;
      dropActive = false;
      unlisten?.();
    };
  });
</script>

<div class="flex h-full min-h-0 flex-col">
  <div
    class="order-last flex shrink-0 items-center gap-1 border-t border-zinc-200 bg-zinc-50/80 px-2 py-1 md:order-first md:border-t-0 md:border-b dark:border-zinc-800 dark:bg-zinc-900/60"
  >
    <div class="no-scrollbar flex min-w-0 flex-1 items-center gap-0.5 overflow-x-auto" role="toolbar" aria-label={t("toolbar.label")}>
      {#each tools as item, index (typeof item === "string" ? `divider-${index}` : item.action)}
        {#if item === "divider"}
          <span class="mx-1 h-5 w-px shrink-0 bg-zinc-300 dark:bg-zinc-700"></span>
        {:else}
          <button
            type="button"
            class="ot-press shrink-0 rounded-md p-2 text-zinc-600 hover:bg-zinc-200 active:bg-zinc-300 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:active:bg-zinc-700"
            title={t(item.label)}
            aria-label={t(item.label)}
            onpointerdown={(event) => event.preventDefault()}
            onclick={() => run(item.action)}
          >
            <Icon name={item.icon} class="h-[18px] w-[18px]" />
          </button>
        {/if}
      {/each}
      {#if kind === "md"}
        <button
          type="button"
          class="ot-press shrink-0 rounded-md p-2 text-zinc-600 hover:bg-zinc-200 active:bg-zinc-300 disabled:opacity-50 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:active:bg-zinc-700"
          title={t("toolbar.image")}
          aria-label={t("toolbar.image")}
          data-testid="insert-image"
          disabled={inserting}
          onpointerdown={(event) => event.preventDefault()}
          onclick={insertImage}
        >
          <Icon name="image" class="h-[18px] w-[18px]" />
        </button>
      {/if}
    </div>
    <span class="hidden shrink-0 px-2 text-xs text-zinc-500 tabular-nums sm:inline">
      {t("editor.status", { line, column, words, chars: characters })}
    </span>
    <span class="shrink-0 px-1 text-[11px] text-zinc-500 tabular-nums sm:hidden">{t("editor.words", { words })}</span>
  </div>
  <div class="relative min-h-0 flex-1">
    <div bind:this={host} class="h-full"></div>
    {#if dropActive}
      <div
        class="pointer-events-none absolute inset-2 flex items-center justify-center rounded-xl border-2 border-dashed border-sky-400 bg-sky-50/70 text-sm font-medium text-sky-700 dark:bg-sky-950/60 dark:text-sky-300"
        data-testid="image-drop"
      >
        <Icon name="image" class="mr-2 h-5 w-5" />
        {t("images.dropHere")}
      </div>
    {/if}
  </div>
</div>

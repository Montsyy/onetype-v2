<script lang="ts">
  import { activeEditor, registerPreview } from "../editor/active";
  import { classifyLink, renderMarkdown, slugify } from "../editor/preview";
  import { followWikilink, wikilinkExists } from "../linkFlow";
  import { jump } from "../stores/jump.svelte";
  import { t } from "../i18n/i18n.svelte";
  import { animateIn } from "../motion";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";

  let { source, scrollRatio = null }: { source: string; scrollRatio?: number | null } = $props();

  let container: HTMLDivElement;
  let article: HTMLElement;
  let renderId = 0;
  let rendered = $state(false);
  let shownVersion = -1;
  let shownSource: string | null = null;

  $effect(() => registerPreview(container));

  $effect(() => {
    const text = source;
    const dir = workspace.imageBase;
    const fallbackDir = workspace.imageRoot;
    const version = workspace.docVersion;
    void workspace.notes;
    void t("preview.noSource");
    const id = ++renderId;
    const timer = setTimeout(
      async () => {
        try {
          const fragment = await renderMarkdown(text, dir, { tasks: true, linkExists: wikilinkExists, fallbackDir });
          if (id !== renderId) return;
          const focused = document.activeElement;
          const focusTask =
            focused instanceof HTMLInputElement && article.contains(focused) ? focused.dataset.taskIndex : undefined;
          article.replaceChildren(fragment);
          shownSource = text;
          if (focusTask !== undefined) {
            article.querySelector<HTMLInputElement>(`input[data-task-index="${focusTask}"]`)?.focus({ preventScroll: true });
          }
          if (rendered && version !== shownVersion) {
            animateIn(article, [
              { opacity: 0, transform: "translateY(6px)" },
              { opacity: 1, transform: "none" },
            ]);
          }
          shownVersion = version;
          rendered = true;
          const path = workspace.active?.path;
          const heading = path ? jump.takeAnchor(path) : null;
          if (heading) {
            const id = slugify(heading);
            const target =
              article.querySelector(`[id="${CSS.escape(id)}"]`) ??
              Array.from(article.querySelectorAll("h1, h2, h3, h4, h5, h6")).find(
                (item) => item.textContent?.trim().toLowerCase() === heading.trim().toLowerCase(),
              );
            target?.scrollIntoView({ block: "start" });
          }
        } catch (error) {
          if (id === renderId) toasts.show(t("preview.failed", { error: String(error) }), "error");
        }
      },
      rendered && version === shownVersion ? 120 : 0,
    );
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (scrollRatio === null) return;
    const max = container.scrollHeight - container.clientHeight;
    container.scrollTop = Math.round(scrollRatio * max);
  });

  function toggleTask(box: HTMLInputElement, event: MouseEvent) {
    const position = Number(box.dataset.task);
    const view = activeEditor();
    const marker = view?.state.sliceDoc(position, position + 3) ?? "";
    if (!view || shownSource !== workspace.content || !/^\[[ xX]\]$/.test(marker)) {
      event.preventDefault();
      return;
    }
    if ((marker[1] !== " ") === box.checked) return;
    view.dispatch({
      changes: { from: position + 1, to: position + 2, insert: box.checked ? "x" : " " },
      userEvent: "input.toggle",
    });
    shownSource = workspace.content;
  }

  $effect(() => {
    const onClick = async (event: MouseEvent) => {
      const element = event.target as HTMLElement;
      if (element instanceof HTMLInputElement && element.dataset.task !== undefined) {
        toggleTask(element, event);
        return;
      }
      const anchor = element.closest("a");
      if (!anchor) return;
      event.preventDefault();
      if (anchor.dataset.tag !== undefined) {
        workspace.setTagFilter(anchor.dataset.tag);
        return;
      }
      if (anchor.dataset.wikilink !== undefined) {
        await followWikilink(anchor.dataset.wikilink, anchor.dataset.heading ?? "");
        return;
      }
      const href = anchor.getAttribute("href") ?? "";
      const target = classifyLink(href);
      if (target.type === "anchor") {
        article.querySelector(`[id="${CSS.escape(target.id)}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" });
      } else if (target.type === "note") {
        const note = workspace.notes.find((item) => item.name.toLowerCase() === target.name.toLowerCase());
        if (note) await workspace.open(note);
        else toasts.show(t("preview.noteMissing", { name: target.name }), "error");
      } else if (target.type === "external") {
        toasts.show(t("preview.external", { href: target.href }));
      } else {
        toasts.show(t("preview.unsupported", { href: target.href }));
      }
    };
    article.addEventListener("click", onClick);
    return () => article.removeEventListener("click", onClick);
  });
</script>

<div bind:this={container} class="h-full overflow-y-auto">
  {#if !source.trim()}
    <p class="px-6 py-10 text-center text-sm text-zinc-500">{t("preview.empty")}</p>
  {/if}
  <article
    bind:this={article}
    class="ot-preview prose prose-zinc dark:prose-invert prose-headings:scroll-mt-4 prose-a:text-sky-600 dark:prose-a:text-sky-400 prose-code:before:content-none prose-code:after:content-none prose-code:text-[var(--ot-code)] prose-img:rounded-lg mx-auto max-w-3xl px-4 pt-6 pb-24 md:px-8"
    style:font-size="var(--ot-font-size, 16px)"
  ></article>
</div>

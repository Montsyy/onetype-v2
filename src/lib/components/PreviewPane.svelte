<script lang="ts">
  import { classifyLink, renderMarkdown } from "../editor/preview";
  import { toasts } from "../stores/toast.svelte";
  import { workspace } from "../stores/workspace.svelte";

  let { source, scrollRatio = null }: { source: string; scrollRatio?: number | null } = $props();

  let container: HTMLDivElement;
  let article: HTMLElement;
  let renderId = 0;
  let rendered = $state(false);

  $effect(() => {
    const text = source;
    const dir = workspace.dir?.path ?? null;
    const id = ++renderId;
    const timer = setTimeout(
      async () => {
        try {
          const fragment = await renderMarkdown(text, dir);
          if (id !== renderId) return;
          article.replaceChildren(fragment);
          rendered = true;
        } catch (error) {
          if (id === renderId) toasts.show(`Preview gagal: ${String(error)}`, "error");
        }
      },
      rendered ? 120 : 0,
    );
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (scrollRatio === null) return;
    const max = container.scrollHeight - container.clientHeight;
    container.scrollTop = Math.round(scrollRatio * max);
  });

  $effect(() => {
    const onClick = async (event: MouseEvent) => {
      const anchor = (event.target as HTMLElement).closest("a");
      if (!anchor) return;
      event.preventDefault();
      const href = anchor.getAttribute("href") ?? "";
      const target = classifyLink(href);
      if (target.type === "anchor") {
        article.querySelector(`[id="${CSS.escape(target.id)}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" });
      } else if (target.type === "note") {
        const note = workspace.notes.find((item) => item.name.toLowerCase() === target.name.toLowerCase());
        if (note) await workspace.open(note);
        else toasts.show(`File "${target.name}" tidak ditemukan di folder ini.`, "error");
      } else if (target.type === "external") {
        toasts.show(`Tautan eksternal tidak dibuka (OneType berjalan offline): ${target.href}`);
      } else {
        toasts.show(`Tautan tidak didukung: ${target.href}`);
      }
    };
    article.addEventListener("click", onClick);
    return () => article.removeEventListener("click", onClick);
  });
</script>

<div bind:this={container} class="h-full overflow-y-auto">
  {#if !source.trim()}
    <p class="px-6 py-10 text-center text-sm text-zinc-500">Belum ada isi untuk ditampilkan.</p>
  {/if}
  <article
    bind:this={article}
    class="ot-preview prose prose-zinc dark:prose-invert prose-headings:scroll-mt-4 prose-a:text-sky-600 dark:prose-a:text-sky-400 prose-code:before:content-none prose-code:after:content-none prose-code:text-[var(--ot-code)] prose-img:rounded-lg mx-auto max-w-3xl px-4 pt-6 pb-24 md:px-8"
    style:font-size="var(--ot-font-size, 16px)"
  ></article>
</div>

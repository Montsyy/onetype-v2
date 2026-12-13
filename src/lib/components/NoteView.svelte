<script lang="ts">
  import { t } from "../i18n/i18n.svelte";
  import { fade } from "../motion";
  import type { ViewMode } from "../stores/settings.svelte";
  import { settings } from "../stores/settings.svelte";
  import { workspace } from "../stores/workspace.svelte";
  import EditorPane from "./EditorPane.svelte";
  import PreviewPane from "./PreviewPane.svelte";

  let { mode }: { mode: ViewMode } = $props();

  let ratio = $state<number | null>(null);
</script>

<div
  class="flex min-h-0 flex-1"
  style:--ot-font-size="{settings.fontSize}px"
  style:--ot-editor-font={settings.editorFont === "mono" ? "var(--font-mono)" : "var(--font-sans)"}
  in:fade={{ duration: 180 }}
>
  <section
    class="min-w-0 flex-1 {mode === 'preview' ? 'hidden' : 'flex'} flex-col {mode === 'split'
      ? 'border-r border-zinc-200 dark:border-zinc-800'
      : ''}"
    aria-label={t("view.editorRegion")}
  >
    <EditorPane onscroll={(value) => (ratio = mode === "split" ? value : null)} />
  </section>
  {#if mode !== "edit"}
    <section class="min-w-0 flex-1" aria-label={t("view.previewRegion")} in:fade={{ duration: 180 }}>
      <PreviewPane source={workspace.content} scrollRatio={mode === "split" ? ratio : null} />
    </section>
  {/if}
</div>

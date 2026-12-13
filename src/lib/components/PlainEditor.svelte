<script lang="ts">
  import { untrack } from "svelte";
  import { workspace } from "../stores/workspace.svelte";

  let textarea: HTMLTextAreaElement | undefined = $state();

  $effect(() => {
    void workspace.docVersion;
    if (!textarea) return;
    textarea.value = untrack(() => workspace.content);
    textarea.scrollTop = 0;
    textarea.setSelectionRange(0, 0);
  });
</script>

<textarea
  bind:this={textarea}
  class="h-full w-full resize-none bg-transparent px-4 py-4 font-mono text-[15px] leading-relaxed outline-none md:px-8"
  placeholder="Mulai menulis..."
  spellcheck="false"
  autocapitalize="sentences"
  oninput={(event) => workspace.update(event.currentTarget.value)}
></textarea>

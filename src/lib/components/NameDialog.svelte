<script lang="ts">
  import { tick, untrack } from "svelte";
  import { NOTE_KINDS, validateBaseName, type NoteKind } from "../api/notes";
  import { errorMessage } from "../errors";

  let {
    title,
    submitLabel,
    initialName = "",
    initialKind = "md",
    kindSelectable = true,
    nameLabel = "Nama file",
    subtitle,
    validator = validateBaseName,
    onsubmit,
    onclose,
  }: {
    title: string;
    submitLabel: string;
    initialName?: string;
    initialKind?: NoteKind;
    kindSelectable?: boolean;
    nameLabel?: string;
    subtitle?: string;
    validator?: (name: string) => string | null;
    onsubmit: (base: string, kind: NoteKind) => Promise<void>;
    onclose: () => void;
  } = $props();

  let name = $state(untrack(() => initialName));
  let kind = $state<NoteKind>(untrack(() => initialKind));
  let busy = $state(false);
  let serverError = $state<string | null>(null);
  let touched = $state(false);
  let input: HTMLInputElement | undefined = $state();

  const validation = $derived(validator(name));
  const shownError = $derived(serverError ?? (touched ? validation : null));

  $effect(() => {
    tick().then(() => {
      input?.focus();
      input?.select();
    });
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    touched = true;
    serverError = null;
    if (validation || busy) return;
    busy = true;
    try {
      await onsubmit(name.trim(), kind);
      onclose();
    } catch (error) {
      serverError = errorMessage(error);
    } finally {
      busy = false;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !busy) onclose();
  }
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-40 flex items-end justify-center bg-black/40 p-4 sm:items-center" role="presentation">
  <form
    class="w-full max-w-sm rounded-xl bg-white p-5 shadow-xl dark:bg-zinc-900"
    onsubmit={submit}
    aria-labelledby="name-dialog-title"
  >
    <h2 id="name-dialog-title" class="text-base font-semibold {subtitle ? '' : 'mb-4'}">{title}</h2>
    {#if subtitle}
      <p class="mt-0.5 mb-4 truncate text-xs text-zinc-500">{subtitle}</p>
    {/if}

    <label class="mb-1 block text-xs font-medium text-zinc-500" for="note-name">{nameLabel}</label>
    <div class="flex items-stretch overflow-hidden rounded-lg border border-zinc-300 focus-within:border-sky-500 dark:border-zinc-700">
      <input
        id="note-name"
        bind:this={input}
        bind:value={name}
        oninput={() => {
          touched = true;
          serverError = null;
        }}
        class="min-w-0 flex-1 bg-transparent px-3 py-2 text-sm outline-none"
        autocomplete="off"
        autocapitalize="sentences"
        spellcheck="false"
        disabled={busy}
      />
      {#if kindSelectable}
        <span class="flex items-center bg-zinc-100 px-3 text-sm text-zinc-500 dark:bg-zinc-800">.{kind}</span>
      {/if}
    </div>

    {#if kindSelectable}
    <div class="mt-3 flex gap-2" role="radiogroup" aria-label="Jenis file">
      {#each NOTE_KINDS as option (option)}
        <button
          type="button"
          role="radio"
          aria-checked={kind === option}
          class="flex-1 rounded-lg border px-3 py-2 text-sm transition {kind === option
            ? 'border-sky-500 bg-sky-50 text-sky-700 dark:bg-sky-950 dark:text-sky-300'
            : 'border-zinc-300 text-zinc-600 dark:border-zinc-700 dark:text-zinc-400'}"
          onclick={() => {
            kind = option;
            serverError = null;
          }}
          disabled={busy}
        >
          {option === "md" ? "Markdown (.md)" : "Teks (.txt)"}
        </button>
      {/each}
    </div>
    {/if}

    {#if shownError}
      <p class="mt-3 text-sm text-red-600 dark:text-red-400">{shownError}</p>
    {/if}

    <div class="mt-5 flex justify-end gap-2">
      <button
        type="button"
        class="rounded-lg px-4 py-2 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
        onclick={onclose}
        disabled={busy}
      >
        Batal
      </button>
      <button
        type="submit"
        class="rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
        disabled={busy || (touched && !!validation)}
      >
        {busy ? "Memproses..." : submitLabel}
      </button>
    </div>
  </form>
</div>

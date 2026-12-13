<script lang="ts">
  import { dismiss } from "../dismiss";
  import { tick, untrack } from "svelte";
  import { NOTE_KINDS, validateBaseName, type NoteKind } from "../api/notes";
  import { errorMessage } from "../errors";
  import { t } from "../i18n/i18n.svelte";
  import { fade, sheet, slide } from "../motion";
  import { workspace } from "../stores/workspace.svelte";
  import FolderPicker from "./FolderPicker.svelte";
  import Icon from "./Icon.svelte";

  let {
    title,
    submitLabel,
    initialName = "",
    initialKind = "md",
    kindSelectable = true,
    nameLabel,
    location,
    suggest,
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
    location?: string;
    suggest?: (folder: string) => string;
    validator?: (name: string) => string | null;
    onsubmit: (base: string, kind: NoteKind, folder: string) => Promise<void>;
    onclose: () => void;
  } = $props();

  const hasLocation = untrack(() => location !== undefined);
  let folder = $state(untrack(() => location ?? ""));
  let choosingFolder = $state(false);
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

  $effect(() => {
    const target = folder;
    untrack(() => {
      serverError = null;
      if (suggest && !touched) name = suggest(target);
    });
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    touched = true;
    serverError = null;
    if (validation || busy) return;
    busy = true;
    try {
      await onsubmit(name.trim(), kind, folder);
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

<div class="fixed inset-0 z-40 flex items-end justify-center bg-black/40 p-4 sm:items-center" role="presentation" use:dismiss={() => !busy && onclose()} transition:fade>
  <div
    class="w-full max-w-sm rounded-xl bg-white p-5 shadow-xl dark:bg-zinc-900"
    role="dialog"
    aria-modal="true"
    aria-labelledby="name-dialog-title"
    transition:sheet
  >
    <form onsubmit={submit}>
      <h2 id="name-dialog-title" class="mb-4 text-base font-semibold">{title}</h2>

      {#if hasLocation}
        <div class="mb-4 rounded-lg bg-zinc-100 px-3 py-2 text-xs dark:bg-zinc-800" data-testid="name-location">
          <div class="flex items-center gap-2">
            <Icon name="folderOpen" class="h-4 w-4 shrink-0 text-amber-500" />
            <span class="min-w-0 flex-1 truncate">
              {t("name.location")} <strong>{workspace.folderLabel(folder)}</strong>
            </span>
            <button
              type="button"
              class="shrink-0 font-medium text-sky-600 hover:underline"
              aria-expanded={choosingFolder}
              onclick={() => (choosingFolder = !choosingFolder)}
              disabled={busy}
            >
              {choosingFolder ? t("common.done") : t("common.change")}
            </button>
          </div>
          {#if choosingFolder}
            <div class="mt-2" transition:slide>
              <FolderPicker bind:value={folder} label={t("name.chooseLocation")} />
            </div>
          {/if}
        </div>
      {/if}

      <label class="mb-1 block text-xs font-medium text-zinc-500" for="note-name">{nameLabel ?? t("name.fileLabel")}</label>
      <div class="flex items-stretch overflow-hidden rounded-lg border border-zinc-300 transition-colors focus-within:border-sky-500 dark:border-zinc-700">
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
        <div class="mt-3 flex gap-2" role="radiogroup" aria-label={t("name.kindLabel")}>
          {#each NOTE_KINDS as option (option)}
            <button
              type="button"
              role="radio"
              aria-checked={kind === option}
              class="ot-press flex-1 rounded-lg border px-3 py-2 text-sm transition-colors {kind === option
                ? 'border-sky-500 bg-sky-50 text-sky-700 dark:bg-sky-950 dark:text-sky-300'
                : 'border-zinc-300 text-zinc-600 dark:border-zinc-700 dark:text-zinc-400'}"
              onclick={() => {
                kind = option;
                serverError = null;
              }}
              disabled={busy}
            >
              {option === "md" ? t("name.kindMd") : t("name.kindTxt")}
            </button>
          {/each}
        </div>
      {/if}

      {#if shownError}
        <p class="mt-3 text-sm text-red-600 dark:text-red-400" transition:slide={{ duration: 150 }}>{shownError}</p>
      {/if}

      <div class="mt-5 flex justify-end gap-2">
        <button
          type="button"
          class="ot-press rounded-lg px-4 py-2 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
          onclick={onclose}
          disabled={busy}
        >
          {t("common.cancel")}
        </button>
        <button
          type="submit"
          class="ot-press rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
          disabled={busy || (touched && !!validation)}
        >
          {busy ? t("common.processing") : submitLabel}
        </button>
      </div>
    </form>
  </div>
</div>

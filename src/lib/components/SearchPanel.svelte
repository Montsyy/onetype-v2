<script lang="ts">
  import { untrack } from "svelte";
  import {
    closeSearchPanel,
    findNext,
    findPrevious,
    getSearchQuery,
    replaceAll,
    replaceNext,
    SearchQuery,
    setSearchQuery,
  } from "@codemirror/search";
  import { EditorSelection } from "@codemirror/state";
  import { EditorView, runScopeHandlers, type Command } from "@codemirror/view";
  import { searchUi, type SearchSignal } from "../editor/search.svelte";
  import { t } from "../i18n/i18n.svelte";
  import { slide } from "../motion";
  import { settings } from "../stores/settings.svelte";
  import { toasts } from "../stores/toast.svelte";
  import Icon from "./Icon.svelte";

  let { view, signal }: { view: EditorView; signal: SearchSignal } = $props();

  const MAX_COUNT = 9999;
  const initial = untrack(() => getSearchQuery(view.state));

  let search = $state(initial.search);
  let replace = $state(initial.replace);
  let caseSensitive = $state(initial.caseSensitive);
  let wholeWord = $state(initial.wholeWord);
  let regexp = $state(initial.regexp);
  let searchInput: HTMLInputElement | undefined = $state();
  let replaceInput: HTMLInputElement | undefined = $state();

  function build(): SearchQuery {
    return new SearchQuery({ search, replace, caseSensitive, wholeWord, regexp, literal: !regexp });
  }

  function commit(): SearchQuery {
    const query = build();
    if (!query.eq(getSearchQuery(view.state))) view.dispatch({ effects: setSearchQuery.of(query) });
    return query;
  }

  $effect(() => {
    const incoming = signal.incoming;
    if (!incoming) return;
    untrack(() => {
      if (incoming.eq(build())) return;
      search = incoming.search;
      replace = incoming.replace;
      caseSensitive = incoming.caseSensitive;
      wholeWord = incoming.wholeWord;
      regexp = incoming.regexp;
    });
  });

  const stats = $derived.by(() => {
    void signal.revision;
    const query = build();
    if (!search) return { total: 0, current: 0, capped: false, invalid: false, empty: true };
    if (!query.valid) return { total: 0, current: 0, capped: false, invalid: true, empty: false };
    const state = untrack(() => view.state);
    const { from, to } = state.selection.main;
    let total = 0;
    let current = 0;
    const cursor = query.getCursor(state);
    for (let next = cursor.next(); !next.done; next = cursor.next()) {
      total++;
      if (next.value.from === from && next.value.to === to) current = total;
      if (total >= MAX_COUNT) return { total, current, capped: true, invalid: false, empty: false };
    }
    return { total, current, capped: false, invalid: false, empty: false };
  });

  const counter = $derived.by(() => {
    if (stats.empty) return "";
    if (stats.invalid) return t("search.invalid");
    if (stats.total === 0) return t("search.none");
    const total = stats.capped ? `${MAX_COUNT}+` : String(stats.total);
    if (stats.current > 0) return t("search.position", { current: stats.current, total });
    return t("search.total", { total, count: stats.total });
  });

  const failed = $derived(!stats.empty && (stats.invalid || stats.total === 0));

  function reveal(query: SearchQuery) {
    if (!query.valid) return;
    const state = view.state;
    const start = state.selection.main.from;
    let match = query.getCursor(state, start).next();
    if (match.done) match = query.getCursor(state).next();
    if (match.done) return;
    const { from, to } = match.value;
    const selection = state.selection.main;
    if (selection.from === from && selection.to === to) return;
    view.dispatch({
      selection: EditorSelection.single(from, to),
      effects: EditorView.scrollIntoView(from, { y: "center" }),
      userEvent: "select.search",
    });
  }

  function onsearchinput(event: Event & { currentTarget: HTMLInputElement }) {
    search = event.currentTarget.value;
    reveal(commit());
  }

  function onreplaceinput(event: Event & { currentTarget: HTMLInputElement }) {
    replace = event.currentTarget.value;
    commit();
  }

  function toggleCase() {
    caseSensitive = !caseSensitive;
    void settings.update("searchCaseSensitive", caseSensitive);
    reveal(commit());
  }

  function toggleWord() {
    wholeWord = !wholeWord;
    void settings.update("searchWholeWord", wholeWord);
    reveal(commit());
  }

  function toggleRegexp() {
    regexp = !regexp;
    void settings.update("searchRegexp", regexp);
    reveal(commit());
  }

  function navigate(command: Command) {
    if (!commit().valid) return;
    command(view);
    if (searchInput && document.activeElement === searchInput) {
      const end = searchInput.value.length;
      searchInput.setSelectionRange(end, end);
    }
  }

  function replaceOne() {
    if (!commit().valid) return;
    replaceNext(view);
  }

  function replaceEvery() {
    const query = commit();
    if (!query.valid) return;
    let count = 0;
    const cursor = query.getCursor(view.state);
    for (let next = cursor.next(); !next.done; next = cursor.next()) count++;
    if (replaceAll(view)) toasts.show(t("search.replaced", { count }), "success", 2200);
  }

  function close() {
    closeSearchPanel(view);
    view.focus();
  }

  function toggleReplace() {
    searchUi.showReplace = !searchUi.showReplace;
    if (searchUi.showReplace) queueMicrotask(() => replaceInput?.focus());
    else searchInput?.focus();
  }

  function onkeydown(event: KeyboardEvent, field: "search" | "replace") {
    if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      if (field === "search") navigate(event.shiftKey ? findPrevious : findNext);
      else if (event.ctrlKey || event.metaKey || event.altKey) replaceEvery();
      else replaceOne();
      return;
    }
    if (runScopeHandlers(view, event, "search-panel")) event.preventDefault();
  }

  const option = (active: boolean) =>
    `ot-press flex h-7 min-w-7 items-center justify-center rounded-md px-1.5 text-xs font-semibold transition-colors ${
      active
        ? "bg-sky-100 text-sky-700 ring-1 ring-sky-400 ring-inset dark:bg-sky-900/60 dark:text-sky-200 dark:ring-sky-600"
        : "text-zinc-500 hover:bg-zinc-200/80 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-white"
    }`;

  const iconButton =
    "ot-press flex h-7 w-7 items-center justify-center rounded-md text-zinc-500 hover:bg-zinc-200/80 hover:text-zinc-900 disabled:opacity-40 disabled:hover:bg-transparent dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-white";
</script>

<div class="px-2 py-1.5" role="search" aria-label={t("search.label")}>
  <div class="flex flex-wrap items-center gap-1">
    <button
      type="button"
      class="{iconButton} order-1"
      aria-label={t("search.toggleReplace")}
      aria-expanded={searchUi.showReplace}
      title={t("search.toggleReplace")}
      onclick={toggleReplace}
    >
      <Icon name="chevron" class="h-3.5 w-3.5 transition-transform duration-200 {searchUi.showReplace ? 'rotate-90' : ''}" />
    </button>

    <div class="relative order-2 min-w-0 flex-1 basis-40">
      <Icon name="search" class="pointer-events-none absolute top-1/2 left-2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-400" />
      <input
        bind:this={searchInput}
        {...{ "main-field": "true" }}
        value={search}
        oninput={onsearchinput}
        onkeydown={(event) => onkeydown(event, "search")}
        placeholder={t("search.find")}
        aria-label={t("search.find")}
        aria-invalid={failed}
        class="w-full rounded-md border bg-white py-1 pr-2 pl-7 text-sm outline-none transition-colors dark:bg-zinc-950 {failed
          ? 'border-red-400 focus:border-red-500 dark:border-red-800'
          : 'border-zinc-300 focus:border-sky-500 dark:border-zinc-700'}"
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        data-testid="search-input"
      />
    </div>

    <div class="order-3 flex items-center sm:order-5">
      <button
        type="button"
        class={iconButton}
        aria-label={t("search.previous")}
        title={t("search.previous")}
        disabled={stats.total === 0}
        onpointerdown={(event) => event.preventDefault()}
        onclick={() => navigate(findPrevious)}
      >
        <Icon name="arrowUp" class="h-4 w-4" />
      </button>
      <button
        type="button"
        class={iconButton}
        aria-label={t("search.next")}
        title={t("search.next")}
        disabled={stats.total === 0}
        onpointerdown={(event) => event.preventDefault()}
        onclick={() => navigate(findNext)}
      >
        <Icon name="arrowDown" class="h-4 w-4" />
      </button>
      <button type="button" class={iconButton} aria-label={t("search.close")} title={t("search.close")} onclick={close}>
        <Icon name="x" class="h-4 w-4" />
      </button>
    </div>

    <div class="order-4 basis-full sm:hidden"></div>

    <span
      class="order-5 min-w-0 flex-1 truncate pl-8 text-xs tabular-nums sm:order-3 sm:flex-none sm:pl-1 {failed
        ? 'text-red-600 dark:text-red-400'
        : 'text-zinc-500'}"
      aria-live="polite"
      data-testid="search-count">{counter}</span
    >

    <div class="order-6 flex items-center gap-0.5 sm:order-4">
      <button
        type="button"
        class={option(caseSensitive)}
        aria-pressed={caseSensitive}
        aria-label={t("search.matchCase")}
        title={t("search.matchCase")}
        onpointerdown={(event) => event.preventDefault()}
        onclick={toggleCase}
      >
        Aa
      </button>
      <button
        type="button"
        class={option(wholeWord)}
        aria-pressed={wholeWord}
        aria-label={t("search.wholeWord")}
        title={t("search.wholeWord")}
        onpointerdown={(event) => event.preventDefault()}
        onclick={toggleWord}
      >
        <span class="rounded-[3px] border-x-[1.5px] border-b-[1.5px] border-current px-0.5 leading-[1.1]">ab</span>
      </button>
      <button
        type="button"
        class="{option(regexp)} font-mono"
        aria-pressed={regexp}
        aria-label={t("search.regexp")}
        title={t("search.regexp")}
        onpointerdown={(event) => event.preventDefault()}
        onclick={toggleRegexp}
      >
        .*
      </button>
    </div>
  </div>

  {#if searchUi.showReplace}
    <div class="flex flex-wrap items-center gap-1 pt-1 pl-8" transition:slide={{ duration: 160 }}>
      <input
        bind:this={replaceInput}
        value={replace}
        oninput={onreplaceinput}
        onkeydown={(event) => onkeydown(event, "replace")}
        placeholder={t("search.replaceWith")}
        aria-label={t("search.replaceWith")}
        class="min-w-0 flex-1 basis-40 rounded-md border border-zinc-300 bg-white px-2 py-1 text-sm outline-none focus:border-sky-500 dark:border-zinc-700 dark:bg-zinc-950"
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        data-testid="replace-input"
      />
      <div class="flex items-center gap-1">
        <button
          type="button"
          class="ot-press rounded-md border border-zinc-300 px-2.5 py-1 text-xs font-medium hover:bg-zinc-100 disabled:opacity-40 dark:border-zinc-700 dark:hover:bg-zinc-800"
          disabled={stats.total === 0}
          title={t("search.replaceOneHint")}
          onpointerdown={(event) => event.preventDefault()}
          onclick={replaceOne}
        >
          {t("search.replaceOne")}
        </button>
        <button
          type="button"
          class="ot-press rounded-md border border-zinc-300 px-2.5 py-1 text-xs font-medium hover:bg-zinc-100 disabled:opacity-40 dark:border-zinc-700 dark:hover:bg-zinc-800"
          disabled={stats.total === 0}
          title={t("search.replaceAllHint")}
          onpointerdown={(event) => event.preventDefault()}
          onclick={replaceEvery}
        >
          {t("search.replaceAll")}
        </button>
      </div>
    </div>
  {/if}
</div>

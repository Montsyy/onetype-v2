<script lang="ts" module>
  export type AboutTab = "terms" | "license";
</script>

<script lang="ts">
  import { dismiss } from "../dismiss";
  import { onMount, untrack } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import licenseText from "../../../LICENSE?raw";
  import termsEn from "../../../TERMS.en.md?raw";
  import termsId from "../../../TERMS.md?raw";
  import appIcon from "../../../src-tauri/icons/128x128.png";
  import { renderDocument } from "../editor/preview";
  import { t } from "../i18n/i18n.svelte";
  import { fade, sheet } from "../motion";
  import { settings } from "../stores/settings.svelte";
  import { toasts } from "../stores/toast.svelte";
  import Icon from "./Icon.svelte";
  import Segmented from "./Segmented.svelte";

  let { initialTab = "terms", onclose }: { initialTab?: AboutTab; onclose: () => void } = $props();

  const components = [
    { name: "Tauri", license: "MIT / Apache-2.0" },
    { name: "Svelte", license: "MIT" },
    { name: "CodeMirror", license: "MIT" },
    { name: "marked", license: "MIT" },
    { name: "DOMPurify", license: "MPL-2.0 / Apache-2.0" },
    { name: "qrcode", license: "MIT" },
    { name: "jsQR", license: "Apache-2.0" },
    { name: "Tailwind CSS", license: "MIT" },
  ];

  const licenseParagraphs = licenseText
    .trim()
    .split(/\n\s*\n/)
    .map((paragraph) => paragraph.replace(/\s*\n\s*/g, " "));

  let tab = $state<AboutTab>(untrack(() => initialTab));
  let version = $state("");
  let panel: HTMLDivElement;
  let scroller: HTMLDivElement;

  const tabs = $derived<{ value: AboutTab; label: string }[]>([
    { value: "terms", label: t("about.terms") },
    { value: "license", label: t("about.license") },
  ]);

  const terms = $derived(renderDocument(settings.language === "en" ? termsEn : termsId));

  function show(next: AboutTab) {
    if (next === tab) return;
    tab = next;
    scroller.scrollTop = 0;
  }

  function onlink(event: MouseEvent) {
    const link = (event.target as HTMLElement).closest("a");
    if (!link) return;
    event.preventDefault();
    const href = link.getAttribute("href") ?? "";
    if (/(^|\/)LICENSE$/.test(href)) show("license");
    else if (/^https?:/i.test(href)) toasts.show(t("preview.external", { href }));
  }

  function links(node: HTMLElement) {
    node.addEventListener("click", onlink);
    return () => node.removeEventListener("click", onlink);
  }

  onMount(() => {
    panel.focus();
    getVersion()
      .then((value) => (version = value))
      .catch(() => undefined);
  });

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") onclose();
  }
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-40 flex items-end justify-center bg-black/40 p-4 sm:items-center" role="presentation" use:dismiss={onclose} transition:fade>
  <div
    bind:this={panel}
    class="flex max-h-[calc(100dvh-2rem)] w-full max-w-lg flex-col overflow-hidden rounded-xl bg-white shadow-xl outline-none sm:max-h-[min(44rem,calc(100dvh-4rem))] dark:bg-zinc-900"
    role="dialog"
    aria-modal="true"
    aria-labelledby="about-dialog-title"
    tabindex="-1"
    data-testid="about-dialog"
    transition:sheet
  >
    <div class="flex items-start gap-3 px-5 pt-5">
      <img src={appIcon} alt="" class="h-12 w-12 shrink-0 rounded-xl" />
      <div class="min-w-0 flex-1">
        <h2 id="about-dialog-title" class="text-base font-semibold">OneType</h2>
        <p class="h-4 text-xs text-zinc-500 tabular-nums">{version ? t("about.version", { version }) : ""}</p>
        <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-300">{t("about.tagline")}</p>
      </div>
      <button
        type="button"
        class="ot-press -mt-1 -mr-1 rounded-md p-1.5 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
        aria-label={t("common.close")}
        title={t("common.close")}
        onclick={onclose}
      >
        <Icon name="x" class="h-4 w-4" />
      </button>
    </div>

    <div class="px-5 pt-4 pb-3">
      <Segmented options={tabs} value={tab} onchange={show} label={t("about.tabs")} />
    </div>

    <div bind:this={scroller} class="min-h-0 flex-1 overflow-y-auto overscroll-contain border-t border-zinc-200 px-5 py-4 dark:border-zinc-800">
      {#key tab}
        <div in:fade={{ duration: 160 }}>
          {#if tab === "terms"}
            <article
              class="prose prose-sm prose-zinc dark:prose-invert prose-h1:mb-1 prose-h1:text-lg prose-h2:mt-5 prose-h2:mb-1.5 prose-h2:text-sm prose-a:text-sky-600 dark:prose-a:text-sky-400 prose-code:before:content-none prose-code:after:content-none max-w-none"
              {@attach links}
            >
              {@html terms}
            </article>
          {:else}
            <div class="space-y-4 text-sm">
              <p class="text-zinc-600 dark:text-zinc-300">{t("about.licenseNote")}</p>
              <div
                class="space-y-2 rounded-lg bg-zinc-100 p-3 text-xs leading-relaxed text-zinc-700 dark:bg-zinc-800/70 dark:text-zinc-300"
                lang="en"
              >
                {#each licenseParagraphs as paragraph, index}
                  <p class={index === 0 ? "font-semibold text-zinc-900 dark:text-zinc-100" : ""}>{paragraph}</p>
                {/each}
              </div>
              <div>
                <h3 class="font-semibold">{t("about.thirdParty")}</h3>
                <p class="mt-1 text-xs text-zinc-500">{t("about.thirdPartyNote")}</p>
                <ul
                  class="mt-2 divide-y divide-zinc-200 rounded-lg border border-zinc-200 dark:divide-zinc-800 dark:border-zinc-800"
                >
                  {#each components as component (component.name)}
                    <li class="flex items-center justify-between gap-3 px-3 py-2 text-xs">
                      <span class="font-medium">{component.name}</span>
                      <span class="text-zinc-500">{component.license}</span>
                    </li>
                  {/each}
                </ul>
              </div>
            </div>
          {/if}
        </div>
      {/key}
    </div>

    <div class="flex items-center justify-between gap-3 border-t border-zinc-200 px-5 py-3 dark:border-zinc-800">
      <span class="text-xs text-zinc-500">© 2026 Montsyy</span>
      <button
        type="button"
        class="ot-press rounded-lg px-4 py-2 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
        onclick={onclose}
      >
        {t("common.close")}
      </button>
    </div>
  </div>
</div>

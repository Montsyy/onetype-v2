<script lang="ts" module>
  import type { IconName } from "./Icon.svelte";

  export interface SegmentOption<V extends string> {
    value: V;
    label: string;
    icon?: IconName;
    title?: string;
    labelClass?: string;
    class?: string;
  }
</script>

<script lang="ts" generics="T extends string">
  import Icon from "./Icon.svelte";

  let {
    options,
    value,
    onchange,
    label,
    size = "md",
  }: {
    options: SegmentOption<T>[];
    value: T;
    onchange: (value: T) => void;
    label: string;
    size?: "sm" | "md";
  } = $props();

  let buttons: HTMLButtonElement[] = $state([]);
  let pill = $state({ x: 0, width: 0, visible: false });
  let animated = $state(false);

  $effect(() => {
    const index = options.findIndex((option) => option.value === value);
    const active = buttons[index];
    if (!active) {
      pill = { x: 0, width: 0, visible: false };
      return;
    }
    const measure = () => {
      pill = { x: active.offsetLeft, width: active.offsetWidth, visible: true };
    };
    measure();
    const frame = requestAnimationFrame(() => (animated = true));
    const observer = new ResizeObserver(measure);
    for (const button of buttons) if (button) observer.observe(button);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  });
</script>

<div class="relative flex gap-0.5 rounded-lg bg-zinc-100 p-0.5 dark:bg-zinc-800" role="group" aria-label={label}>
  <span
    class="pointer-events-none absolute top-0.5 bottom-0.5 left-0 rounded-md bg-white shadow-sm dark:bg-zinc-700 {animated
      ? 'ot-pill'
      : ''}"
    style:width="{pill.width}px"
    style:transform="translateX({pill.x}px)"
    style:opacity={pill.visible ? 1 : 0}
    aria-hidden="true"
  ></span>
  {#each options as option, index (option.value)}
    <button
      bind:this={buttons[index]}
      type="button"
      class="relative flex flex-1 items-center justify-center gap-1.5 rounded-md whitespace-nowrap transition-colors duration-200 {size === 'sm'
        ? 'px-2.5 py-1 text-xs'
        : 'px-2 py-1.5 text-xs'} {value === option.value
        ? 'text-zinc-900 dark:text-white'
        : 'text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-white'} {option.class ?? ''}"
      aria-pressed={value === option.value}
      title={option.title}
      onclick={() => onchange(option.value)}
    >
      {#if option.icon}
        <Icon name={option.icon} class="h-4 w-4 shrink-0" />
      {/if}
      <span class={option.labelClass ?? ""}>{option.label}</span>
    </button>
  {/each}
</div>

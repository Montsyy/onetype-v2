import { flushSync } from "svelte";
import { cubicOut } from "svelte/easing";
import {
  fade as baseFade,
  fly as baseFly,
  scale as baseScale,
  slide as baseSlide,
  type FadeParams,
  type FlyParams,
  type ScaleParams,
  type SlideParams,
  type TransitionConfig,
} from "svelte/transition";
import { settings } from "./stores/settings.svelte";

export function motionEnabled(): boolean {
  return settings.animations;
}

const instant: TransitionConfig = { duration: 0 };

export function fade(node: Element, params: FadeParams = {}): TransitionConfig {
  return motionEnabled() ? baseFade(node, { duration: 160, ...params }) : instant;
}

export function fly(node: Element, params: FlyParams = {}): TransitionConfig {
  return motionEnabled() ? baseFly(node, { duration: 220, easing: cubicOut, ...params }) : instant;
}

export function scale(node: Element, params: ScaleParams = {}): TransitionConfig {
  return motionEnabled() ? baseScale(node, { duration: 180, easing: cubicOut, ...params }) : instant;
}

export function slide(node: Element, params: SlideParams = {}): TransitionConfig {
  return motionEnabled() ? baseSlide(node, { duration: 200, easing: cubicOut, ...params }) : instant;
}

export function pop(node: Element, { duration = 150, y = -4, start = 0.96 } = {}): TransitionConfig {
  if (!motionEnabled()) return instant;
  return {
    duration,
    easing: cubicOut,
    css: (t, u) => `opacity: ${t}; transform: translateY(${u * y}px) scale(${start + (1 - start) * t})`,
  };
}

export function sheet(node: Element): TransitionConfig {
  if (!motionEnabled()) return instant;
  const desktop = window.matchMedia("(min-width: 640px)").matches;
  if (desktop) {
    return {
      duration: 190,
      easing: cubicOut,
      css: (t, u) => `opacity: ${t}; transform: translateY(${u * 10}px) scale(${0.96 + 0.04 * t})`,
    };
  }
  return {
    duration: 280,
    easing: cubicOut,
    css: (_t, u) => `transform: translateY(${u * 100}%)`,
  };
}

export function drawer(node: Element, { wide = false } = {}): TransitionConfig {
  if (!motionEnabled()) return instant;
  if (wide) return baseSlide(node, { axis: "x", duration: 220, easing: cubicOut });
  return {
    duration: 260,
    easing: cubicOut,
    css: (_t, u) => `transform: translateX(${-u * 100}%)`,
  };
}

export function animateIn(node: Element | null | undefined, keyframes: Keyframe[], duration = 200): void {
  if (!node || !motionEnabled() || typeof node.animate !== "function") return;
  node.animate(keyframes, { duration, easing: "cubic-bezier(0.22, 1, 0.36, 1)" });
}

export function withViewTransition(update: () => void): void {
  const doc = document as Document & { startViewTransition?: (callback: () => void) => unknown };
  if (!motionEnabled() || typeof doc.startViewTransition !== "function") {
    update();
    return;
  }
  doc.startViewTransition(() => {
    update();
    flushSync();
  });
}

import { androidBridge } from "../platform";
import { settings } from "./settings.svelte";

class ThemeState {
  systemDark = $state(false);
  dark = $derived(settings.theme === "dark" || (settings.theme === "system" && this.systemDark));

  init(): () => void {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => (this.systemDark = media.matches);
    onChange();
    media.addEventListener("change", onChange);
    const stop = $effect.root(() => {
      $effect(() => {
        const dark = this.dark;
        document.documentElement.classList.toggle("dark", dark);
        document.documentElement.style.colorScheme = dark ? "dark" : "light";
        androidBridge()?.setDarkTheme(dark);
      });
    });
    return () => {
      media.removeEventListener("change", onChange);
      stop();
    };
  }
}

export const themeState = new ThemeState();

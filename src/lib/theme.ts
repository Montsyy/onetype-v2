import { androidBridge } from "./platform";

export function initTheme(): () => void {
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  const apply = () => {
    const dark = media.matches;
    document.documentElement.classList.toggle("dark", dark);
    androidBridge()?.setDarkTheme(dark);
  };
  apply();
  media.addEventListener("change", apply);
  return () => media.removeEventListener("change", apply);
}

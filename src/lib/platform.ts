export interface AndroidBridge {
  hasAllFilesAccess(): boolean;
  requestAllFilesAccess(): void;
  storageRoot(): string;
  documentsDir(): string;
  pickFolder(): void;
  setMulticastLock(enabled: boolean): boolean;
  setDarkTheme(dark: boolean): void;
  deviceName(): string;
  openAppSettings(): void;
  haptic?(): void;
  printPage?(title: string): void;
  takeOpenRequests?(): string;
  pickNotes?(): void;
  takeIncomingFiles?(): string;
  startFileDrag?(path: string): void;
  restartInput?(): void;
  setBackgroundService?(enabled: boolean, title: string, text: string): void;
}

export interface AndroidOpenRequest {
  name?: string;
  mime?: string;
  path?: string;
  text?: string;
  shared?: boolean;
  error?: "tooLarge" | "unreadable" | "binary";
}

declare global {
  interface Window {
    OneTypeAndroid?: AndroidBridge;
  }
}

export const isAndroid = /android/i.test(navigator.userAgent);

export function androidBridge(): AndroidBridge | null {
  return isAndroid ? (window.OneTypeAndroid ?? null) : null;
}

export function onAndroidEvent<T>(name: string, handler: (detail: T) => void): () => void {
  const listener = (event: Event) => handler((event as CustomEvent<T>).detail);
  window.addEventListener(name, listener);
  return () => window.removeEventListener(name, listener);
}

export function pickAndroidFolder(): Promise<string | null> {
  const bridge = androidBridge();
  if (!bridge) return Promise.resolve(null);
  return new Promise((resolve) => {
    const off = onAndroidEvent<string | null>("onetype:folder-picked", (path) => {
      off();
      resolve(path ?? null);
    });
    bridge.pickFolder();
  });
}

export function hasAllFilesAccess(): boolean {
  const bridge = androidBridge();
  return bridge ? bridge.hasAllFilesAccess() : true;
}

export function takeAndroidOpenRequests(): AndroidOpenRequest[] {
  const raw = androidBridge()?.takeOpenRequests?.();
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as AndroidOpenRequest[]) : [];
  } catch {
    return [];
  }
}

export function restartAndroidInput(target: HTMLElement): void {
  if (!isAndroid) return;
  const bridge = androidBridge();
  requestAnimationFrame(() => {
    if (!target.isConnected || document.activeElement !== target) return;
    if (bridge?.restartInput) {
      try {
        bridge.restartInput();
        return;
      } catch {
        return;
      }
    }
    target.blur();
    target.focus({ preventScroll: true });
  });
}

export function setAndroidBackgroundService(enabled: boolean, title: string, text: string): void {
  try {
    androidBridge()?.setBackgroundService?.(enabled, title, text);
  } catch {
    return;
  }
}

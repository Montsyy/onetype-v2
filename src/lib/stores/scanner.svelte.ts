type Validator = (text: string) => boolean;

interface PendingScan {
  marker: number;
  promise: Promise<string | null>;
  resolve: (value: string | null) => void;
  reject: (error: unknown) => void;
  validate: Validator;
}

class ScannerState {
  active = $state(false);
  #pending: PendingScan | null = null;

  open(validate: Validator = () => true): Promise<string | null> {
    if (this.#pending) return this.#pending.promise;
    let resolve!: (value: string | null) => void;
    let reject!: (error: unknown) => void;
    const promise = new Promise<string | null>((ok, fail) => {
      resolve = ok;
      reject = fail;
    });
    const marker = Date.now();
    this.#pending = { marker, promise, resolve, reject, validate };
    history.pushState({ ...(history.state ?? {}), otScanner: marker }, "");
    window.addEventListener("popstate", this.#onPopState);
    this.active = true;
    return promise;
  }

  accepts(text: string): boolean {
    return this.#pending?.validate(text) ?? false;
  }

  finish(text: string) {
    this.#settle((pending) => pending.resolve(text), true);
  }

  fail(error: unknown) {
    this.#settle((pending) => pending.reject(error), true);
  }

  cancel() {
    this.#settle((pending) => pending.resolve(null), true);
  }

  #onPopState = () => {
    this.#settle((pending) => pending.resolve(null), false);
  };

  #settle(action: (pending: PendingScan) => void, rewind: boolean) {
    const pending = this.#pending;
    if (!pending) return;
    this.#pending = null;
    this.active = false;
    window.removeEventListener("popstate", this.#onPopState);
    if (rewind && history.state?.otScanner === pending.marker) history.back();
    action(pending);
  }
}

export const scanner = new ScannerState();

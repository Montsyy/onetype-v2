export type ToastTone = "info" | "success" | "error";

export interface Toast {
  id: number;
  message: string;
  tone: ToastTone;
}

class Toasts {
  items = $state<Toast[]>([]);
  #next = 1;

  show(message: string, tone: ToastTone = "info", duration = 3500): void {
    const id = this.#next++;
    this.items = [...this.items, { id, message, tone }];
    setTimeout(() => this.dismiss(id), duration);
  }

  dismiss(id: number): void {
    this.items = this.items.filter((toast) => toast.id !== id);
  }
}

export const toasts = new Toasts();

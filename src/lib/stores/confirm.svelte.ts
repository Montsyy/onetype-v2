export interface ConfirmRequest {
  title: string;
  message: string;
  confirmLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
}

interface PendingConfirm extends ConfirmRequest {
  resolve: (confirmed: boolean) => void;
}

class ConfirmState {
  current = $state<PendingConfirm | null>(null);

  ask(request: ConfirmRequest): Promise<boolean> {
    this.current?.resolve(false);
    return new Promise((resolve) => {
      this.current = { ...request, resolve };
    });
  }

  answer(confirmed: boolean) {
    const pending = this.current;
    if (!pending) return;
    this.current = null;
    pending.resolve(confirmed);
  }
}

export const confirmation = new ConfirmState();

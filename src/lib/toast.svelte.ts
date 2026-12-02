export type ToastKind = 'info' | 'success' | 'error';

export interface Toast {
  id: number;
  message: string;
  kind: ToastKind;
}

let nextId = 1;

class ToastStore {
  items = $state<Toast[]>([]);

  push(message: string, kind: ToastKind = 'success') {
    const id = nextId++;
    this.items.push({ id, message, kind });
    setTimeout(() => this.dismiss(id), kind === 'error' ? 6000 : 3800);
  }

  success(message: string) {
    this.push(message, 'success');
  }

  error(message: string) {
    this.push(message, 'error');
  }

  info(message: string) {
    this.push(message, 'info');
  }

  dismiss(id: number) {
    this.items = this.items.filter((item) => item.id !== id);
  }
}

export const toasts = new ToastStore();

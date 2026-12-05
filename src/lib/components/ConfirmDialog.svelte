<script lang="ts">
  import Button from './Button.svelte';
  import Modal from './Modal.svelte';

  interface Props {
    open?: boolean;
    title?: string;
    message?: string;
    confirmLabel?: string;
    danger?: boolean;
    onConfirm?: () => void;
    onClose: () => void;
  }

  let {
    open = false,
    title = 'Are you sure?',
    message = '',
    confirmLabel = 'Confirm',
    danger = true,
    onConfirm,
    onClose,
  }: Props = $props();
</script>

<Modal {open} {title} {onClose} width="max-w-md">
  <p class="text-[0.8125rem] leading-relaxed text-mist-300">{message}</p>
  <div class="mt-6 flex justify-end gap-2">
    <Button variant="ghost" onclick={onClose}>Cancel</Button>
    <Button
      variant={danger ? 'danger' : 'primary'}
      onclick={() => {
        onConfirm?.();
      }}>{confirmLabel}</Button
    >
  </div>
</Modal>

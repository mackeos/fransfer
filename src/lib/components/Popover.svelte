<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    open?: boolean;
    button: Snippet;
    content: Snippet;
    align?: 'left' | 'right';
    onClose?: () => void;
  }

  let { open = $bindable(false), button, content, align = 'right', onClose }: Props = $props();

  function close() {
    open = false;
    onClose?.();
  }
</script>

<div class="relative">
  {@render button()}
  {#if open}
    <button
      class="fixed inset-0 z-40 cursor-default"
      onclick={close}
      aria-label="Close menu"
    ></button>
    <div
      class="absolute z-50 mt-1.5 min-w-[196px] rounded-xl border border-white/[0.09] bg-[#17171d] p-1.5 shadow-[0_18px_50px_rgba(0,0,0,0.55)] rise {align === 'right'
        ? 'right-0'
        : 'left-0'}"
    >
      {@render content()}
    </div>
  {/if}
</div>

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

  let anchor = $state<HTMLElement | null>(null);
  let menu = $state<HTMLElement | null>(null);
  let coords = $state({ left: -9999, top: -9999, ready: false });

  function close() {
    open = false;
    onClose?.();
  }

  // Menus are rendered at the body level so rounded cards and scroll containers
  // can never clip them. Fixed coordinates are computed from the trigger.
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  function place() {
    if (!anchor || !menu) return;
    const anchorRect = anchor.getBoundingClientRect();
    const menuRect = menu.getBoundingClientRect();
    const gap = 6;
    const margin = 8;

    let left = align === 'right' ? anchorRect.right - menuRect.width : anchorRect.left;
    left = Math.min(Math.max(margin, left), window.innerWidth - menuRect.width - margin);

    let top = anchorRect.bottom + gap;
    if (top + menuRect.height > window.innerHeight - margin) {
      top = anchorRect.top - menuRect.height - gap;
    }
    top = Math.min(Math.max(margin, top), window.innerHeight - menuRect.height - margin);

    coords = { left, top, ready: true };
  }

  $effect(() => {
    if (!open || !anchor || !menu) return;
    coords = { left: -9999, top: -9999, ready: false };
    const frame = requestAnimationFrame(place);
    const onScroll = () => place();
    const onResize = () => place();
    window.addEventListener('scroll', onScroll, true);
    window.addEventListener('resize', onResize);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener('scroll', onScroll, true);
      window.removeEventListener('resize', onResize);
    };
  });

  function onKeydown(event: KeyboardEvent) {
    if (open && event.key === 'Escape') close();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="relative" bind:this={anchor}>
  {@render button()}
</div>

{#if open}
  <button
    class="fixed inset-0 z-[70] cursor-default"
    onclick={close}
    aria-label="Close menu"
  ></button>
  <div
    bind:this={menu}
    use:portal
    class="fixed z-[80] min-w-[196px] rounded-xl border border-white/[0.09] bg-[#17171d] p-1.5 shadow-[0_18px_50px_rgba(0,0,0,0.55)] rise"
    style="left: {coords.left}px; top: {coords.top}px; visibility: {coords.ready
      ? 'visible'
      : 'hidden'};"
    role="menu"
  >
    {@render content()}
  </div>
{/if}

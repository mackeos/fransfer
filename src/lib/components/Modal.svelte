<script lang="ts">
  import { fade, scale } from 'svelte/transition';
  import type { Snippet } from 'svelte';
  import { motionDuration } from '../motion';
  import Icon from './Icon.svelte';

  interface Props {
    open: boolean;
    title: string;
    description?: string;
    onClose: () => void;
    children: Snippet;
    footer?: Snippet;
    width?: string;
  }

  let { open, title, description = '', onClose, children, footer, width = 'max-w-lg' }: Props = $props();
</script>

<svelte:window
  onkeydown={(event) => {
    if (open && event.key === 'Escape') onClose();
  }}
/>

{#if open}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-5">
    <button
      transition:fade={{ duration: motionDuration(140) }}
      class="absolute inset-0 bg-black/60 backdrop-blur-sm"
      onclick={onClose}
      aria-label="Close dialog"
    ></button>
    <div
      transition:scale={{ duration: motionDuration(180), start: motionDuration(180) ? 0.97 : 1 }}
      class="relative flex max-h-[86vh] w-full {width} flex-col overflow-hidden rounded-2xl border border-white/[0.09] bg-[#131318] shadow-[0_30px_90px_rgba(0,0,0,0.65)]"
    >
      <header class="flex items-start justify-between gap-4 border-b border-white/[0.06] px-6 pb-4 pt-5">
        <div>
          <h2 class="text-[0.9375rem] font-medium tracking-[-0.01em] text-mist-100">{title}</h2>
          {#if description}
            <p class="mt-1 text-[0.75rem] leading-relaxed text-mist-400">{description}</p>
          {/if}
        </div>
        <button
          class="rounded-lg p-1 text-mist-500 transition-colors hover:bg-white/[0.06] hover:text-mist-200"
          onclick={onClose}
          aria-label="Close"
        >
          <Icon name="close" size={15} />
        </button>
      </header>
      <div class="overflow-y-auto px-6 py-5">
        {@render children()}
      </div>
      {#if footer}
        <div class="border-t border-white/[0.06] bg-[#131318] px-6 py-4">
          {@render footer()}
        </div>
      {/if}
    </div>
  </div>
{/if}

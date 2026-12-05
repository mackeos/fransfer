<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    title: string;
    subtitle?: string;
    actions?: Snippet;
  }

  let { title, subtitle = '', actions }: Props = $props();
</script>

<div class="flex flex-wrap items-end justify-between gap-x-6 gap-y-4">
  <div class="min-w-0">
    <h1 class="text-[1.625rem] font-medium tracking-[-0.03em] text-mist-100">{title}</h1>
    {#if subtitle}
      <p class="mt-1 max-w-[560px] text-[0.8125rem] leading-relaxed text-mist-400">{subtitle}</p>
    {/if}
  </div>
  {#if actions}
    <div class="flex flex-none flex-wrap items-center gap-2">{@render actions()}</div>
  {/if}
</div>

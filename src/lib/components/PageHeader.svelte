<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    title: string;
    subtitle?: string;
    actions?: Snippet;
  }

  let { title, subtitle = '', actions }: Props = $props();
</script>

<div class="flex items-end justify-between gap-6">
  <div>
    <h1 class="text-[26px] font-medium tracking-[-0.03em] text-mist-100">{title}</h1>
    {#if subtitle}
      <p class="mt-1 text-[13px] text-mist-400">{subtitle}</p>
    {/if}
  </div>
  {#if actions}
    <div class="flex flex-none items-center gap-2">{@render actions()}</div>
  {/if}
</div>

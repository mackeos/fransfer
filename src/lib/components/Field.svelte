<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    label: string;
    hint?: string;
    error?: string;
    class?: string;
    children: Snippet;
  }

  let { label, hint = '', error = '', class: className = '', children }: Props = $props();
</script>

<div class="space-y-1.5 {className}">
  <div class="text-[12px] font-medium text-mist-300">{label}</div>
  {@render children()}
  {#if error}
    <p class="text-[11px] text-danger-400">{error}</p>
  {:else if hint}
    <p class="text-[11px] leading-relaxed text-mist-500">{hint}</p>
  {/if}
</div>

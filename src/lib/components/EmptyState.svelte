<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  interface Props {
    icon?: string;
    title: string;
    description: string;
    action?: Snippet;
  }

  let { icon = 'folder', title, description, action }: Props = $props();
</script>

<div class="flex flex-col items-center justify-center px-6 py-20 text-center">
  <div
    class="flex h-14 w-14 items-center justify-center rounded-2xl border border-accent-400/15 bg-accent-400/[0.08] text-accent-300"
  >
    <Icon name={icon} size={24} strokeWidth={1.5} />
  </div>
  <h3 class="mt-5 text-[0.9375rem] font-medium text-mist-100">{title}</h3>
  <p class="mt-1.5 max-w-[380px] text-[0.7812rem] leading-relaxed text-mist-400">
    {description}
  </p>
  {#if action}
    <div class="mt-6">{@render action()}</div>
  {/if}
</div>

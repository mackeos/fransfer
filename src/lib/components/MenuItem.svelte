<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  interface Props {
    icon?: string;
    danger?: boolean;
    disabled?: boolean;
    onclick?: () => void;
    children: Snippet;
  }

  let { icon, danger = false, disabled = false, onclick, children }: Props = $props();
</script>

<button
  {disabled}
  {onclick}
  class="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[0.7812rem] transition-colors {danger
    ? 'text-danger-400 hover:bg-danger-400/10'
    : 'text-mist-300 hover:bg-white/[0.05] hover:text-mist-100'} disabled:pointer-events-none disabled:opacity-40"
>
  {#if icon}
    <Icon name={icon} size={15} />
  {/if}
  <span>{@render children()}</span>
</button>

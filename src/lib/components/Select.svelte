<script lang="ts">
  import type { HTMLSelectAttributes } from 'svelte/elements';
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  interface Props extends HTMLSelectAttributes {
    class?: string;
    children: Snippet;
  }

  let { value = $bindable(''), class: className = '', children, onchange, ...rest }: Props = $props();
</script>

<div class="relative">
  <select bind:value {onchange} {...rest} class="field-input select-input {className}">
    {@render children()}
  </select>
  <Icon
    name="chevron-down"
    size={14}
    class="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-mist-500"
  />
</div>

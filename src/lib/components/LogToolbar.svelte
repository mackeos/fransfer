<script lang="ts">
  import { LEVEL_FILTERS, type LevelFilter } from '../logs';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    query?: string;
    level?: LevelFilter;
    count?: number;
    total?: number;
    exportLabel?: string;
    onExport: () => void;
    class?: string;
  }

  let {
    query = $bindable(''),
    level = $bindable('all'),
    count = 0,
    total = 0,
    exportLabel = 'Export CSV',
    onExport,
    class: className = '',
  }: Props = $props();
</script>

<div class="flex flex-wrap items-center gap-2 {className}">
  <div class="relative min-w-[200px] flex-1">
    <Icon
      name="search"
      size={13}
      class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-mist-600"
    />
    <input
      bind:value={query}
      class="field-input pl-9"
      placeholder="Search messages, servers, users…"
      spellcheck="false"
      aria-label="Search logs"
    />
    {#if query}
      <span class="absolute right-3 top-1/2 -translate-y-1/2 text-[0.625rem] text-mist-600 tabular">
        {count}/{total}
      </span>
    {/if}
  </div>

  <div class="flex items-center gap-0.5 rounded-[10px] border border-white/[0.08] bg-white/[0.03] p-0.5">
    {#each LEVEL_FILTERS as filter (filter.id)}
      {@const selected = level === filter.id}
      <button
        class="rounded-lg px-2.5 py-1 text-[0.6875rem] transition-colors {selected
          ? 'bg-accent-400/[0.18] text-accent-300'
          : 'text-mist-400 hover:bg-white/[0.05] hover:text-mist-200'}"
        onclick={() => (level = filter.id)}
        aria-pressed={selected}
      >
        {filter.label}
      </button>
    {/each}
  </div>

  <Button variant="default" size="sm" onclick={onExport}>
    <Icon name="download" size={13} />
    {exportLabel}
  </Button>
</div>

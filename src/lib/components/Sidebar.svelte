<script lang="ts">
  import { app } from '../store.svelte';
  import Icon from './Icon.svelte';

  const items = [
    { id: 'servers', label: 'Servers', icon: 'servers' },
    { id: 'activity', label: 'Activity', icon: 'activity' },
    { id: 'settings', label: 'Settings', icon: 'settings' },
  ];

  const running = $derived(app.servers.filter((server) => server.state === 'running').length);

  function active(id: string): boolean {
    if (id === 'servers') {
      return app.route.name === 'servers' || app.route.name === 'server';
    }
    return app.route.name === id;
  }

  function navigate(id: string) {
    if (id === 'servers') app.navigate({ name: 'servers' });
    else if (id === 'activity') app.navigate({ name: 'activity' });
    else app.navigate({ name: 'settings' });
  }
</script>

<aside
  class="flex w-[214px] flex-none flex-col border-r border-white/[0.05] bg-black/10 px-3 pb-4 pt-3"
>
  <div class="px-3 pb-3 text-[10px] font-medium uppercase tracking-[0.16em] text-mist-600">
    Workspace
  </div>
  <nav class="flex flex-col gap-0.5">
    {#each items as item (item.id)}
      {@const isActive = active(item.id)}
      <button
        class="group relative flex items-center gap-2.5 rounded-lg px-3 py-2 text-left text-[13px] transition-colors duration-150 {isActive
          ? 'bg-white/[0.055] text-mist-100'
          : 'text-mist-400 hover:bg-white/[0.03] hover:text-mist-200'}"
        onclick={() => navigate(item.id)}
      >
        {#if isActive}
          <span class="absolute -left-3 top-1/2 h-3.5 w-[2px] -translate-y-1/2 rounded-full bg-accent-400"></span>
        {/if}
        <Icon name={item.icon} size={17} class={isActive ? 'text-accent-300' : ''} />
        <span>{item.label}</span>
        {#if item.id === 'servers' && app.servers.length > 0}
          <span class="ml-auto text-[11px] text-mist-600 tabular">{app.servers.length}</span>
        {/if}
      </button>
    {/each}
  </nav>

  <div class="mt-auto px-3 pt-4">
    <div class="flex items-center gap-2 text-[11px] text-mist-500">
      <span class="relative flex h-1.5 w-1.5">
        {#if running > 0}
          <span class="absolute inline-flex h-full w-full rounded-full bg-ok-400 status-pulse"></span>
        {/if}
        <span class="relative inline-flex h-1.5 w-1.5 rounded-full {running > 0 ? 'bg-ok-400' : 'bg-mist-600'}"></span>
      </span>
      <span>{running} running</span>
    </div>
    <div class="mt-1.5 text-[10px] tracking-wide text-mist-600">Fransfer 1.0.0</div>
  </div>
</aside>

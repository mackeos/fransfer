<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../store.svelte';
  import Icon from './Icon.svelte';

  const items = [
    { id: 'servers', label: 'Servers', icon: 'servers' },
    { id: 'activity', label: 'Activity', icon: 'activity' },
    { id: 'settings', label: 'Settings', icon: 'settings' },
  ];

  let collapsed = $state(false);

  const running = $derived(app.servers.filter((server) => server.state === 'running').length);

  onMount(() => {
    try {
      collapsed = localStorage.getItem('fransfer.sidebar') === 'collapsed';
    } catch {
      /* storage unavailable */
    }
  });

  function toggleCollapsed() {
    collapsed = !collapsed;
    try {
      localStorage.setItem('fransfer.sidebar', collapsed ? 'collapsed' : 'expanded');
    } catch {
      /* storage unavailable */
    }
  }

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

  function onKeydown(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'b') {
      event.preventDefault();
      toggleCollapsed();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<aside
  class="flex flex-none flex-col border-r border-white/[0.05] bg-black/10 px-3 pb-4 pt-3 transition-[width] duration-200 ease-out {collapsed
    ? 'w-[64px]'
    : 'w-[214px]'}"
>
  <div class="flex h-8 items-center {collapsed ? 'justify-center' : 'justify-between gap-2'} px-1">
    {#if !collapsed}
      <div class="truncate text-[0.625rem] font-medium uppercase tracking-[0.16em] text-mist-600">
        Workspace
      </div>
    {/if}
    <button
      class="flex h-7 w-7 flex-none items-center justify-center rounded-lg text-mist-500 transition-colors hover:bg-white/[0.06] hover:text-mist-200"
      onclick={toggleCollapsed}
      title={collapsed ? 'Expand sidebar (Ctrl+B)' : 'Collapse sidebar (Ctrl+B)'}
      aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
      aria-expanded={!collapsed}
    >
      <Icon name={collapsed ? 'chevron-right' : 'chevron-left'} size={15} />
    </button>
  </div>

  <nav class="mt-1 flex flex-col gap-0.5">
    {#each items as item (item.id)}
      {@const isActive = active(item.id)}
      <button
        class="group relative flex items-center rounded-lg py-2 text-left text-[0.8125rem] transition-colors duration-150 {collapsed
          ? 'justify-center'
          : 'gap-2.5 px-3'} {isActive
          ? 'bg-accent-400/[0.14] text-mist-100'
          : 'text-mist-400 hover:bg-white/[0.03] hover:text-mist-200'}"
        onclick={() => navigate(item.id)}
        title={collapsed ? item.label : undefined}
        aria-label={item.label}
      >
        {#if isActive}
          <span class="absolute -left-3 top-1/2 h-3.5 w-[2px] -translate-y-1/2 rounded-full bg-accent-400"></span>
        {/if}
        <Icon name={item.icon} size={17} class={isActive ? 'text-accent-300' : ''} />
        {#if !collapsed}
          <span>{item.label}</span>
          {#if item.id === 'servers' && app.servers.length > 0}
            <span class="ml-auto text-[0.6875rem] text-mist-600 tabular">{app.servers.length}</span>
          {/if}
        {/if}
      </button>
    {/each}
  </nav>

  <div class="mt-auto {collapsed ? 'flex justify-center' : 'px-3'} pt-4">
    <div
      class="flex items-center {collapsed ? 'justify-center' : 'gap-2'} text-[0.6875rem] text-mist-500"
      title="{running} running"
    >
      <span class="relative flex h-1.5 w-1.5">
        {#if running > 0}
          <span class="absolute inline-flex h-full w-full rounded-full bg-ok-400 status-pulse"></span>
        {/if}
        <span class="relative inline-flex h-1.5 w-1.5 rounded-full {running > 0 ? 'bg-ok-400' : 'bg-mist-600'}"></span>
      </span>
      {#if !collapsed}
        <span>{running} running</span>
      {/if}
    </div>
    {#if !collapsed}
      <div class="font-display mt-1.5 text-[0.625rem] font-semibold tracking-wide text-mist-600">Fransfer {app.version || '1.1.0'}</div>
    {/if}
  </div>
</aside>

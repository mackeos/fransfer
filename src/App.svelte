<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import Activity from './lib/pages/Activity.svelte';
  import CommandPalette from './lib/components/CommandPalette.svelte';
  import Servers from './lib/pages/Servers.svelte';
  import ServerDetail from './lib/pages/ServerDetail.svelte';
  import Settings from './lib/pages/Settings.svelte';
  import { app } from './lib/store.svelte';
  import type { Overview } from './lib/types';
  import Logo from './lib/components/Logo.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import Titlebar from './lib/components/Titlebar.svelte';
  import Toasts from './lib/components/Toasts.svelte';

  function onKeydown(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
      event.preventDefault();
      if (app.paletteOpen) app.closePalette();
      else app.openPalette();
    }
  }

  onMount(() => {
    let unlisten: (() => void) | undefined;
    let poll: ReturnType<typeof setInterval> | undefined;
    (async () => {
      await app.init();
      if (app.isTauri) {
        unlisten = await listen<Overview>('monitor://snapshot', (event) => {
          app.applyOverview(event.payload);
        });
      } else {
        // Browser preview has no monitor event; poll the mock overview so the
        // throughput sparkline still moves.
        poll = setInterval(() => {
          app.refreshOverview().catch(() => {});
        }, 1000);
      }
    })();
    return () => {
      unlisten?.();
      if (poll) clearInterval(poll);
    };
  });
</script>

<svelte:window onkeydown={onKeydown} />

<div
  class="app-shell"
  data-bg={app.settings?.background ?? 'graphite'}
  class:opaque={app.settings?.reduceTransparency ?? false}
  class:maximized={app.maximized}
>
  <div class="ambient"></div>
  <Titlebar />
  <div class="relative flex min-h-0 flex-1">
    <Sidebar />
    <main class="relative min-w-0 flex-1 overflow-y-auto">
      {#if !app.loaded}
        <div class="flex h-full items-center justify-center">
          <div class="flex flex-col items-center gap-3">
            <Logo size={30} />
            <span class="text-[0.6875rem] tracking-wide text-mist-500">Loading Fransfer…</span>
          </div>
        </div>
      {:else}
        {#key JSON.stringify(app.route)}
          <div class="rise">
            {#if app.route.name === 'servers'}
              <Servers />
            {:else if app.route.name === 'server'}
              <ServerDetail serverId={app.route.serverId} />
            {:else if app.route.name === 'activity'}
              <Activity serverId={app.route.serverId ?? null} />
            {:else}
              <Settings />
            {/if}
          </div>
        {/key}
      {/if}
    </main>
  </div>
  <Toasts />
  <CommandPalette open={app.paletteOpen} onClose={() => app.closePalette()} />
</div>

<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { isTauri } from '../api';
  import { app } from '../store.svelte';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';

  const appWindow = isTauri ? getCurrentWindow() : null;
  let maximized = $state(false);

  onMount(() => {
    let unlisten: (() => void) | undefined;
    (async () => {
      if (!appWindow) return;
      const sync = async () => {
        maximized = await appWindow.isMaximized();
        app.maximized = maximized || (await appWindow.isFullscreen());
      };
      await sync();
      unlisten = await appWindow.onResized(sync);
    })();
    return () => unlisten?.();
  });
</script>

<header class="titlebar">
  <div class="flex items-center gap-2.5 pl-4" data-tauri-drag-region>
    <Logo size={19} />
    <span
      class="font-display text-[0.7812rem] font-semibold tracking-[0.02em] text-mist-200"
      data-tauri-drag-region
    >
      Fransfer
    </span>
  </div>
  <div class="h-full flex-1" data-tauri-drag-region></div>
  <button
    class="mr-2 hidden items-center gap-1.5 rounded-lg border border-white/[0.06] bg-white/[0.03] px-2.5 py-1 text-[0.6562rem] text-mist-500 transition-colors hover:bg-white/[0.06] hover:text-mist-200 sm:flex"
    onclick={() => app.openPalette()}
    title="Command palette (Ctrl+K)"
  >
    <Icon name="search" size={12} />
    <span>Search</span>
    <kbd class="rounded border border-white/[0.08] px-1 py-px font-mono text-[0.5625rem] text-mist-600">Ctrl K</kbd>
  </button>
  <div class="flex items-center gap-0.5 pr-1.5">
    <button class="window-btn" onclick={() => appWindow?.minimize()} title="Minimize">
      <Icon name="minus" size={14} />
    </button>
    <button
      class="window-btn"
      onclick={() => appWindow?.toggleMaximize()}
      title={maximized ? 'Restore' : 'Maximize'}
    >
      <Icon name={maximized ? 'restore' : 'square'} size={11} strokeWidth={1.5} />
    </button>
    <button class="window-btn close" onclick={() => appWindow?.close()} title="Close">
      <Icon name="close" size={14} />
    </button>
  </div>
</header>

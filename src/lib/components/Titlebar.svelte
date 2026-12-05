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

<script lang="ts">
  import { tick } from 'svelte';
  import { fade, scale } from 'svelte/transition';
  import { api } from '../api';
  import { motionDuration } from '../motion';
  import { app } from '../store.svelte';
  import { toasts } from '../toast.svelte';
  import type { ServerView } from '../types';
  import Icon from './Icon.svelte';

  interface Command {
    id: string;
    group: string;
    label: string;
    hint?: string;
    icon: string;
    keywords?: string;
    action: () => void | Promise<void>;
  }

  let { open, onClose }: { open: boolean; onClose: () => void } = $props();

  let query = $state('');
  let activeIndex = $state(0);
  let inputEl: HTMLInputElement | undefined = $state();

  async function toggleServer(server: ServerView) {
    try {
      const updated =
        server.state === 'running' || server.state === 'starting'
          ? await api.stopServer(server.id)
          : await api.startServer(server.id);
      app.upsertServer(updated);
      toasts.success(
        server.state === 'running' ? `${server.name} stopped` : `${server.name} started`,
      );
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
      await app.refreshServers();
    }
  }

  async function restartServer(server: ServerView) {
    try {
      const updated = await api.restartServer(server.id);
      app.upsertServer(updated);
      toasts.success(`${server.name} restarted`);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    }
  }

  function go(route: Parameters<typeof app.navigate>[0]) {
    app.navigate(route);
  }

  const commands = $derived.by((): Command[] => {
    const navigation: Command[] = [
      {
        id: 'nav-servers',
        group: 'Navigate',
        label: 'Go to Servers',
        hint: 'All servers',
        icon: 'servers',
        keywords: 'home servers navigate',
        action: () => go({ name: 'servers' }),
      },
      {
        id: 'nav-activity',
        group: 'Navigate',
        label: 'Go to Activity',
        hint: 'Live connections and logs',
        icon: 'activity',
        keywords: 'logs activity connections',
        action: () => go({ name: 'activity' }),
      },
      {
        id: 'nav-settings',
        group: 'Navigate',
        label: 'Open Settings',
        hint: 'Appearance, behaviour, data',
        icon: 'settings',
        keywords: 'preferences settings appearance notifications',
        action: () => go({ name: 'settings' }),
      },
      {
        id: 'new-server',
        group: 'Navigate',
        label: 'New server',
        hint: 'Create an FTP, FTPS or SFTP server',
        icon: 'plus',
        keywords: 'create add server new',
        action: () => {
          app.newServerRequested = true;
          go({ name: 'servers' });
        },
      },
    ];

    const serverCommands: Command[] = [];
    for (const server of app.servers) {
      const running = server.state === 'running' || server.state === 'starting';
      serverCommands.push(
        {
          id: `open-${server.id}`,
          group: 'Servers',
          label: `Open ${server.name}`,
          hint: `${server.protocol.toUpperCase()} · ${server.bindAddress}:${server.port}`,
          icon: 'servers',
          keywords: `${server.name} ${server.protocol} ${server.bindAddress} ${server.port} open`,
          action: () => go({ name: 'server', serverId: server.id }),
        },
        {
          id: `toggle-${server.id}`,
          group: 'Servers',
          label: `${running ? 'Stop' : 'Start'} ${server.name}`,
          hint: running ? 'Stop the listener' : 'Bring the server online',
          icon: running ? 'stop' : 'play',
          keywords: `${server.name} ${running ? 'stop' : 'start'} server`,
          action: () => toggleServer(server),
        },
      );
      if (server.state === 'running') {
        serverCommands.push({
          id: `restart-${server.id}`,
          group: 'Servers',
          label: `Restart ${server.name}`,
          hint: 'Restart the listener',
          icon: 'restart',
          keywords: `${server.name} restart server`,
          action: () => restartServer(server),
        });
      }
    }

    return [...navigation, ...serverCommands];
  });

  const filtered = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return commands;
    return commands
      .map((command) => {
        const label = command.label.toLowerCase();
        const haystack = `${label} ${command.hint ?? ''} ${command.keywords ?? ''}`.toLowerCase();
        let score = -1;
        if (label.startsWith(needle)) score = 0;
        else if (label.includes(needle)) score = 1;
        else if (haystack.includes(needle)) score = 2;
        return { command, score };
      })
      .filter((item) => item.score >= 0)
      .sort((a, b) => a.score - b.score)
      .map((item) => item.command);
  });

  const selectedIndex = $derived(
    filtered.length ? Math.min(activeIndex, filtered.length - 1) : 0,
  );
  const active = $derived(filtered[selectedIndex]);

  $effect(() => {
    query;
    activeIndex = 0;
  });

  $effect(() => {
    if (!open) return;
    query = '';
    activeIndex = 0;
    void tick().then(() => inputEl?.focus());
  });

  async function execute(command: Command | undefined) {
    if (!command) return;
    onClose();
    await command.action();
  }

  function onKeydown(event: KeyboardEvent) {
    if (!open) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      onClose();
      return;
    }
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      activeIndex = filtered.length ? (activeIndex + 1) % filtered.length : 0;
      return;
    }
    if (event.key === 'ArrowUp') {
      event.preventDefault();
      activeIndex = filtered.length
        ? (activeIndex - 1 + filtered.length) % filtered.length
        : 0;
      return;
    }
    if (event.key === 'Enter') {
      event.preventDefault();
      void execute(active);
    }
  }

  function groupBreak(index: number): boolean {
    if (index === 0) return true;
    return filtered[index - 1].group !== filtered[index].group;
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if open}
  <div class="fixed inset-0 z-[60] flex items-start justify-center px-5 pt-[12vh]">
    <button
      transition:fade={{ duration: motionDuration(140) }}
      class="absolute inset-0 bg-black/55 backdrop-blur-sm"
      onclick={onClose}
      aria-label="Close command palette"
    ></button>
    <div
      transition:scale={{ duration: motionDuration(160), start: motionDuration(160) ? 0.98 : 1 }}
      class="relative flex w-full max-w-[560px] flex-col overflow-hidden rounded-2xl border border-white/[0.1] bg-[#131318]/95 shadow-[0_30px_100px_rgba(0,0,0,0.7)] backdrop-blur-xl"
      role="dialog"
      aria-modal="true"
      aria-label="Command palette"
    >
      <div class="flex items-center gap-3 border-b border-white/[0.06] px-4 py-3.5">
        <Icon name="search" size={17} class="flex-none text-mist-500" />
        <input
          bind:this={inputEl}
          bind:value={query}
          class="min-w-0 flex-1 bg-transparent text-[0.875rem] text-mist-100 outline-none placeholder:text-mist-600"
          placeholder="Search servers, actions and pages…"
          spellcheck="false"
          aria-label="Search commands"
        />
        <kbd
          class="flex-none rounded-md border border-white/[0.08] bg-white/[0.04] px-1.5 py-0.5 font-mono text-[0.5938rem] text-mist-500"
        >
          esc
        </kbd>
      </div>

      <div class="max-h-[360px] overflow-y-auto py-1.5">
        {#each filtered as command, index (command.id)}
          {#if groupBreak(index)}
            <div class="px-4 pb-1.5 pt-3 text-[0.5938rem] font-medium uppercase tracking-[0.14em] text-mist-600 first:pt-2">
              {command.group}
            </div>
          {/if}
          <button
            class="group mx-1.5 flex w-[calc(100%-12px)] items-center gap-3 rounded-lg px-2.5 py-2 text-left transition-colors {index ===
            selectedIndex
              ? 'bg-accent-400/[0.13] text-mist-100'
              : 'text-mist-300 hover:bg-white/[0.04]'}"
            onclick={() => void execute(command)}
            onmouseenter={() => (activeIndex = index)}
          >
            <span
              class="flex h-7 w-7 flex-none items-center justify-center rounded-md border border-white/[0.06] bg-white/[0.03] {index ===
              selectedIndex
                ? 'text-accent-300'
                : 'text-mist-500'}"
            >
              <Icon name={command.icon} size={14} />
            </span>
            <span class="min-w-0 flex-1">
              <span class="block truncate text-[0.8125rem]">{command.label}</span>
              {#if command.hint}
                <span class="mt-0.5 block truncate text-[0.625rem] text-mist-600">
                  {command.hint}
                </span>
              {/if}
            </span>
            <Icon
              name="arrow-right"
              size={13}
              class="flex-none text-mist-700 opacity-0 transition-opacity group-hover:opacity-100"
            />
          </button>
        {:else}
          <div class="px-5 py-10 text-center">
            <p class="text-[0.8125rem] text-mist-400">No matching commands.</p>
            <p class="mt-1 text-[0.6875rem] text-mist-600">
              Try a server name, “settings” or “start”.
            </p>
          </div>
        {/each}
      </div>

      <div class="flex items-center justify-between border-t border-white/[0.06] bg-black/20 px-4 py-2.5 text-[0.625rem] text-mist-600">
        <div class="flex items-center gap-3">
          <span class="inline-flex items-center gap-1.5">
            <kbd class="rounded border border-white/[0.08] px-1 py-0.5 font-mono">↑</kbd>
            <kbd class="rounded border border-white/[0.08] px-1 py-0.5 font-mono">↓</kbd>
            navigate
          </span>
          <span class="inline-flex items-center gap-1.5">
            <kbd class="rounded border border-white/[0.08] px-1 py-0.5 font-mono">↵</kbd>
            select
          </span>
        </div>
        <span>{filtered.length} commands</span>
      </div>
    </div>
  </div>
{/if}

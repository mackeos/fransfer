<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { api, isTauri } from '../api';
  import { formatBytes, formatClock, formatDuration, protocolLabel, timeAgo } from '../format';
  import { app } from '../store.svelte';
  import { filterActivity, type LevelFilter } from '../logs';
  import { toasts } from '../toast.svelte';
  import type { ActivityEvent, ConnectionInfo, LogLevel, TransferRecord } from '../types';
  import Badge from '../components/Badge.svelte';
  import Button from '../components/Button.svelte';
  import Icon from '../components/Icon.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import LogToolbar from '../components/LogToolbar.svelte';
  import ThroughputPanel from '../components/ThroughputPanel.svelte';

  let { serverId = null }: { serverId?: string | null } = $props();

  let activity = $state<ActivityEvent[]>([]);
  let transfers = $state<TransferRecord[]>([]);
  let connections = $state<ConnectionInfo[]>([]);
  let query = $state('');
  let level = $state<LevelFilter>('all');

  const filteredServer = $derived(app.server(serverId));
  const filteredActivity = $derived(filterActivity(activity, query, level));
  const totals = $derived(
    app.overview?.totals ?? { bytesIn: 0, bytesOut: 0, activeConnections: 0, transfers: 0 },
  );

  function levelColor(level: LogLevel): string {
    if (level === 'error') return 'bg-danger-400';
    if (level === 'warning') return 'bg-warn-400';
    return 'bg-mist-600';
  }

  async function clearActivity() {
    try {
      await api.clearActivity(serverId);
      activity = [];
      toasts.success('Activity cleared');
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    }
  }

  function fileStamp(): string {
    const now = new Date();
    return `${now.getFullYear()}${String(now.getMonth() + 1).padStart(2, '0')}${String(
      now.getDate(),
    ).padStart(2, '0')}`;
  }

  async function exportLogs() {
    if (!isTauri) {
      toasts.info('Log export is available in the desktop app.');
      return;
    }
    try {
      const path = await save({
        defaultPath: `fransfer-activity-${fileStamp()}.csv`,
        filters: [{ name: 'CSV', extensions: ['csv'] }],
      });
      if (!path) return;
      const count = await api.exportActivity(serverId, path);
      toasts.success(`Exported ${count} events`);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    }
  }

  async function clearTransfers() {
    try {
      await api.clearTransfers(serverId);
      transfers = [];
      toasts.success('Transfer history cleared');
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    }
  }

  $effect(() => {
    let cancelled = false;
    const load = async () => {
      try {
        const [events, history, live] = await Promise.all([
          api.getActivity(serverId, 120),
          api.getTransfers(serverId, 80),
          api.getConnections(),
        ]);
        if (!cancelled) {
          activity = events;
          transfers = history;
          connections = live;
        }
      } catch {
        /* keep previous data */
      }
    };
    load();
    const timer = setInterval(load, 3000);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  });
</script>

<div class="page rise">
  <PageHeader title="Activity" subtitle="Connections, transfers and events across your servers.">
    {#snippet actions()}
      {#if filteredServer}
        <button
          class="inline-flex items-center gap-1.5 rounded-full border border-accent-400/20 bg-accent-400/10 px-2.5 py-1 text-[0.6562rem] text-accent-300 transition-colors hover:bg-accent-400/15"
          onclick={() => app.navigate({ name: 'activity' })}
        >
          {filteredServer.name}
          <Icon name="close" size={10} />
        </button>
      {/if}
    {/snippet}
  </PageHeader>

  <div class="mt-7 grid grid-cols-2 gap-y-4 rounded-2xl border border-white/[0.06] bg-white/[0.02] py-5 md:grid-cols-4 md:gap-y-0 md:divide-x md:divide-white/[0.06]">
    <div class="px-6">
      <div class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">Uploaded</div>
      <div class="mt-1.5 text-[1.0625rem] font-medium text-mist-100 tabular">
        {formatBytes(totals.bytesIn)}
      </div>
    </div>
    <div class="px-6">
      <div class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">Downloaded</div>
      <div class="mt-1.5 text-[1.0625rem] font-medium text-mist-100 tabular">
        {formatBytes(totals.bytesOut)}
      </div>
    </div>
    <div class="px-6">
      <div class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">Connections</div>
      <div class="mt-1.5 text-[1.0625rem] font-medium text-mist-100 tabular">
        {totals.activeConnections}
      </div>
    </div>
    <div class="px-6">
      <div class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">Transfers</div>
      <div class="mt-1.5 text-[1.0625rem] font-medium text-mist-100 tabular">
        {totals.transfers}
      </div>
    </div>
  </div>

  <ThroughputPanel
    class="mt-4"
    serverId={serverId}
    subtitle={filteredServer
      ? `Uploads and downloads through ${filteredServer.name}, sampled every second.`
      : 'Uploads and downloads across every server, sampled every second.'}
  />

  <LogToolbar
    class="mt-4"
    bind:query
    bind:level
    count={filteredActivity.length}
    total={activity.length}
    onExport={exportLogs}
  />

  <div class="mt-4 grid grid-cols-12 gap-4">
    <section class="col-span-12 overflow-hidden rounded-2xl border border-white/[0.06] bg-white/[0.02] lg:col-span-7">
      <header class="flex items-center justify-between border-b border-white/[0.06] px-5 py-4">
        <h3 class="text-[0.75rem] font-medium text-mist-200">Live connections</h3>
        <span class="text-[0.6562rem] text-mist-600">{connections.length} active</span>
      </header>
      <div class="overflow-x-auto">
        <table class="w-full text-left">
          <thead>
            <tr class="text-[0.5938rem] uppercase tracking-[0.1em] text-mist-600">
              <th class="px-5 py-2.5 font-medium">Server</th>
              <th class="px-4 py-2.5 font-medium">User</th>
              <th class="px-4 py-2.5 font-medium">Protocol</th>
              <th class="px-4 py-2.5 font-medium">Traffic</th>
              <th class="px-5 py-2.5 text-right font-medium">State</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-white/[0.04]">
            {#each connections as connection (connection.id)}
              <tr class="transition-colors hover:bg-white/[0.02]">
                <td class="px-5 py-3">
                  <div class="text-[0.75rem] text-mist-200">{connection.serverName}</div>
                  <div class="mt-0.5 font-mono text-[0.625rem] text-mist-600">
                    {connection.remoteAddr}
                  </div>
                </td>
                <td class="px-4 py-3 text-[0.7188rem] text-mist-400">
                  {connection.username ?? '—'}
                </td>
                <td class="px-4 py-3">
                  <Badge tone="neutral">{protocolLabel(connection.protocol)}</Badge>
                </td>
                <td class="px-4 py-3 font-mono text-[0.6562rem] leading-relaxed text-mist-500 tabular">
                  <div class="whitespace-nowrap">↓ {formatBytes(connection.bytesOut)}</div>
                  <div class="whitespace-nowrap text-mist-600">↑ {formatBytes(connection.bytesIn)}</div>
                </td>
                <td class="px-5 py-3 text-right text-[0.6562rem] text-mist-500">
                  {connection.state}
                </td>
              </tr>
            {:else}
              <tr>
                <td colspan="5" class="px-5 py-10 text-center text-[0.7188rem] text-mist-600">
                  No active connections.
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>

    <section class="col-span-12 overflow-hidden rounded-2xl border border-white/[0.06] bg-white/[0.02] lg:col-span-5">
      <header class="flex items-center justify-between border-b border-white/[0.06] px-5 py-4">
        <h3 class="text-[0.75rem] font-medium text-mist-200">Event stream</h3>
        <button
          class="text-[0.6875rem] text-mist-500 transition-colors hover:text-mist-200"
          onclick={clearActivity}
          disabled={activity.length === 0}
        >
          Clear
        </button>
      </header>
      <div class="max-h-[368px] divide-y divide-white/[0.04] overflow-y-auto">
        {#each filteredActivity as event (event.id)}
          <div class="flex items-start gap-2.5 px-5 py-3">
            <span class="mt-1.5 h-1.5 w-1.5 flex-none rounded-full {levelColor(event.level)}"></span>
            <div class="min-w-0 flex-1">
              <p class="text-[0.7188rem] leading-relaxed text-mist-300">{event.message}</p>
              {#if event.serverName && !filteredServer}
                <p class="mt-0.5 text-[0.625rem] text-mist-600">{event.serverName}</p>
              {/if}
            </div>
            <span class="flex-none text-[0.625rem] text-mist-600 tabular">
              {timeAgo(event.createdAt)}
            </span>
          </div>
        {:else}
          <div class="px-5 py-10 text-center text-[0.7188rem] text-mist-600">
            {activity.length === 0 ? 'No events recorded yet.' : 'No events match these filters.'}
          </div>
        {/each}
      </div>
    </section>
  </div>

  <section class="mt-4 overflow-hidden rounded-2xl border border-white/[0.06] bg-white/[0.02]">
    <header class="flex items-center justify-between border-b border-white/[0.06] px-5 py-4">
      <div>
        <h3 class="text-[0.75rem] font-medium text-mist-200">Transfer history</h3>
        <p class="mt-0.5 text-[0.6562rem] text-mist-600">Recent uploads and downloads.</p>
      </div>
      <button
        class="text-[0.6875rem] text-mist-500 transition-colors hover:text-mist-200"
        onclick={clearTransfers}
        disabled={transfers.length === 0}
      >
        Clear
      </button>
    </header>
    <div class="overflow-x-auto">
      <table class="w-full text-left">
        <thead>
          <tr class="text-[0.5938rem] uppercase tracking-[0.1em] text-mist-600">
            <th class="px-5 py-2.5 font-medium">Time</th>
            <th class="px-4 py-2.5 font-medium">Server</th>
            <th class="px-4 py-2.5 font-medium">User</th>
            <th class="px-4 py-2.5 font-medium">Direction</th>
            <th class="px-4 py-2.5 font-medium">Path</th>
            <th class="px-4 py-2.5 text-right font-medium">Size</th>
            <th class="px-5 py-2.5 text-right font-medium">Duration</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-white/[0.04]">
          {#each transfers as transfer (transfer.id)}
            <tr class="transition-colors hover:bg-white/[0.02]">
              <td class="px-5 py-3 font-mono text-[0.625rem] text-mist-600 tabular">
                {formatClock(transfer.createdAt)}
              </td>
              <td class="px-4 py-3 text-[0.7188rem] text-mist-300">
                {transfer.serverName ?? '—'}
              </td>
              <td class="px-4 py-3 text-[0.7188rem] text-mist-400">
                {transfer.username ?? '—'}
              </td>
              <td class="px-4 py-3">
                <span
                  class="inline-flex items-center gap-1 text-[0.6562rem] {transfer.direction === 'upload'
                    ? 'text-accent-300'
                    : 'text-mist-400'}"
                >
                  <Icon name={transfer.direction === 'upload' ? 'upload' : 'download'} size={11} />
                  {transfer.direction}
                </span>
              </td>
              <td class="max-w-[280px] px-4 py-3">
                <div class="flex items-center gap-1.5">
                  <span class="truncate font-mono text-[0.6562rem] text-mist-400">
                    {transfer.path}
                  </span>
                  {#if transfer.status === 'failed'}
                    <span class="h-1.5 w-1.5 flex-none rounded-full bg-danger-400"></span>
                  {/if}
                </div>
              </td>
              <td class="px-4 py-3 text-right font-mono text-[0.6562rem] text-mist-400 tabular">
                {formatBytes(transfer.bytes)}
              </td>
              <td class="px-5 py-3 text-right text-[0.6562rem] text-mist-500 tabular">
                {formatDuration(transfer.durationMs)}
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="7" class="px-5 py-10 text-center text-[0.7188rem] text-mist-600">
                No transfers recorded yet.
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>
</div>

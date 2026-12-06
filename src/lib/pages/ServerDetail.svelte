<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { api, isTauri } from '../api';
  import {
    endpoint,
    formatBytes,
    formatDateTime,
    formatDuration,
    formatUptime,
    initials,
    permissionSummary,
    protocolLabel,
    serverStatus,
    timeAgo,
  } from '../format';
  import { app } from '../store.svelte';
  import { filterActivity, type LevelFilter } from '../logs';
  import { toasts } from '../toast.svelte';
  import type { ActivityEvent, FolderMapping, LogLevel, ServerView, UserView } from '../types';
  import Badge from '../components/Badge.svelte';
  import Button from '../components/Button.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import FolderForm from '../components/FolderForm.svelte';
  import Icon from '../components/Icon.svelte';
  import MenuItem from '../components/MenuItem.svelte';
  import Popover from '../components/Popover.svelte';
  import Select from '../components/Select.svelte';
  import ServerForm from '../components/ServerForm.svelte';
  import StatusDot from '../components/StatusDot.svelte';
  import LogToolbar from '../components/LogToolbar.svelte';
  import ThroughputPanel from '../components/ThroughputPanel.svelte';
  import Toggle from '../components/Toggle.svelte';
  import UserForm from '../components/UserForm.svelte';

  let { serverId }: { serverId: string } = $props();

  type Tab = 'overview' | 'configuration' | 'users' | 'folders' | 'logs';

  let tab = $state<Tab>('overview');
  let busy = $state(false);
  let menuOpen = $state(false);
  let menuUser = $state<string | null>(null);
  let menuFolder = $state<string | null>(null);
  let removing = $state(false);
  let removingUser = $state<UserView | null>(null);
  let removingFolder = $state<FolderMapping | null>(null);
  let addingUser = $state(false);
  let editingUser = $state<UserView | null>(null);
  let addingFolder = $state(false);
  let editingFolder = $state<FolderMapping | null>(null);
  let selectedUser = $state('');
  let overviewActivity = $state<ActivityEvent[]>([]);
  let logs = $state<ActivityEvent[]>([]);
  let logQuery = $state('');
  let logLevel = $state<LevelFilter>('all');

  const server = $derived(app.server(serverId));
  const filteredLogs = $derived(filterActivity(logs, logQuery, logLevel));
  const assignedUsers = $derived(
    app.users.filter((user) => user.serverIds.includes(serverId)),
  );
  const activeUserId = $derived(
    selectedUser && assignedUsers.some((user) => user.id === selectedUser)
      ? selectedUser
      : (assignedUsers[0]?.id ?? ''),
  );
  const userFolders = $derived(app.folders.filter((folder) => folder.userId === activeUserId));
  const host = $derived(
    server
      ? server.bindAddress === '0.0.0.0' || server.bindAddress === '::' || server.bindAddress === '[::]'
        ? 'localhost'
        : server.bindAddress
      : '',
  );
  const connectUser = $derived(assignedUsers[0]?.username ?? 'username');
  const connectCommands = $derived.by(() => {
    if (!server) return [];
    const urlHost = host.includes(':') ? `[${host}]` : host;
    const curl = [
      'curl -T <local-file>',
      `${server.protocol}://${urlHost}:${server.port}/`,
      '--user',
      `${connectUser}:<password>`,
    ];
    if (server.protocol === 'ftps') curl.push('--insecure');
    return [
      { label: 'File manager', value: `${server.protocol}://${connectUser}@${urlHost}:${server.port}/` },
      { label: 'curl upload', value: curl.join(' ') },
    ];
  });

  const tabs: { id: Tab; label: string }[] = [
    { id: 'overview', label: 'Overview' },
    { id: 'configuration', label: 'Configuration' },
    { id: 'users', label: 'Users' },
    { id: 'folders', label: 'Folders' },
    { id: 'logs', label: 'Logs' },
  ];

  function levelColor(level: LogLevel): string {
    if (level === 'error') return 'bg-danger-400';
    if (level === 'warning') return 'bg-warn-400';
    return 'bg-mist-600';
  }

  async function toggle() {
    if (!server) return;
    busy = true;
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
    } finally {
      busy = false;
    }
  }

  async function restart() {
    if (!server) return;
    busy = true;
    try {
      const updated = await api.restartServer(server.id);
      app.upsertServer(updated);
      toasts.success(`${server.name} restarted`);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      busy = false;
    }
  }

  async function regenerate() {
    if (!server) return;
    menuOpen = false;
    busy = true;
    try {
      const updated =
        server.protocol === 'ftps'
          ? await api.generateCertificate(server.id)
          : await api.generateHostKey(server.id);
      app.upsertServer(updated);
      toasts.success(
        server.protocol === 'ftps' ? 'TLS certificate regenerated' : 'SSH host key regenerated',
      );
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      busy = false;
    }
  }

  async function confirmRemove() {
    if (!server) return;
    try {
      await api.deleteServer(server.id);
      app.removeServer(server.id);
      toasts.success(`${server.name} removed`);
      app.navigate({ name: 'servers' });
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      removing = false;
    }
  }

  async function copyText(text: string, label: string) {
    try {
      await navigator.clipboard.writeText(text);
      toasts.success(`${label} copied`);
    } catch {
      toasts.error('Clipboard is not available');
    }
  }

  async function copyEndpoint() {
    if (!server) return;
    await copyText(endpoint(server), 'Endpoint');
  }

  async function toggleUserEnabled(user: UserView, enabled: boolean) {
    try {
      await api.updateUser(user.id, {
        username: user.username,
        password: null,
        sshPublicKeys: user.sshPublicKeys,
        permissions: user.permissions,
        enabled,
        serverIds: user.serverIds,
      });
      await app.refreshUsers();
      toasts.success(enabled ? `${user.username} enabled` : `${user.username} disabled`);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    }
  }

  async function confirmRemoveUser() {
    if (!removingUser) return;
    try {
      await api.deleteUser(removingUser.id);
      await app.refreshUsers();
      await app.refreshFolders();
      toasts.success(`${removingUser.username} removed`);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      removingUser = null;
    }
  }

  async function confirmRemoveFolder() {
    if (!removingFolder) return;
    try {
      await api.deleteFolder(removingFolder.id);
      await app.refreshFolders();
      toasts.success('Folder mapping removed');
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      removingFolder = null;
    }
  }

  function fileStamp(): string {
    const now = new Date();
    return `${now.getFullYear()}${String(now.getMonth() + 1).padStart(2, '0')}${String(
      now.getDate(),
    ).padStart(2, '0')}`;
  }

  async function exportServerLogs() {
    if (!isTauri) {
      toasts.info('Log export is available in the desktop app.');
      return;
    }
    try {
      const path = await save({
        defaultPath: `fransfer-${server?.name ?? 'server'}-${fileStamp()}.csv`.replace(
          /\s+/g,
          '-',
        ),
        filters: [{ name: 'CSV', extensions: ['csv'] }],
      });
      if (!path) return;
      const count = await api.exportActivity(serverId, path);
      toasts.success(`Exported ${count} events`);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    }
  }

  async function clearLogs() {
    try {
      await api.clearActivity(serverId);
      logs = [];
      toasts.success('Activity cleared');
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    }
  }

  $effect(() => {
    if (assignedUsers.length === 0) return;
    if (!assignedUsers.some((user) => user.id === selectedUser)) {
      selectedUser = assignedUsers[0].id;
    }
  });

  $effect(() => {
    if (!server || tab !== 'overview') return;
    let cancelled = false;
    const load = async () => {
      try {
        const items = await api.getActivity(serverId, 6);
        if (!cancelled) overviewActivity = items;
      } catch {
        /* keep previous */
      }
    };
    load();
    const timer = setInterval(load, 5000);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  });

  $effect(() => {
    if (!server || tab !== 'logs') return;
    let cancelled = false;
    const load = async () => {
      try {
        const items = await api.getActivity(serverId, 200);
        if (!cancelled) logs = items;
      } catch {
        /* keep previous */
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

{#if !server}
  <div class="page rise">
    <EmptyState
      icon="alert"
      title="Server not found"
      description="It may have been removed. Go back to the server list."
    >
      {#snippet action()}
        <Button variant="default" onclick={() => app.navigate({ name: 'servers' })}>
          All servers
        </Button>
      {/snippet}
    </EmptyState>
  </div>
{:else}
  {@const status = serverStatus(server)}
  <div class="page rise">
    <button
      class="mb-4 inline-flex items-center gap-1.5 text-[0.75rem] text-mist-500 transition-colors hover:text-mist-200"
      onclick={() => app.navigate({ name: 'servers' })}
    >
      <Icon name="chevron-left" size={14} />
      All servers
    </button>

    <div class="flex flex-wrap items-start justify-between gap-x-6 gap-y-4">
      <div class="flex min-w-0 items-start gap-3.5">
        <div class="mt-1.5 flex-none"><StatusDot state={server.state} /></div>
        <div class="min-w-0">
          <div class="flex flex-wrap items-center gap-2.5">
            <h1 class="truncate text-[1.5rem] font-medium tracking-[-0.03em] text-mist-100">
              {server.name}
            </h1>
            <Badge tone={status.tone === 'muted' ? 'neutral' : status.tone}>{status.label}</Badge>
          </div>
          <div class="mt-1.5 flex items-center gap-2 font-mono text-[0.7188rem] text-mist-500">
            <span>{endpoint(server)}</span>
            <button
              class="text-mist-600 transition-colors hover:text-mist-200"
              onclick={copyEndpoint}
              title="Copy endpoint"
            >
              <Icon name="copy" size={12} />
            </button>
          </div>
          {#if server.state === 'error' && server.message}
            <p class="mt-1.5 max-w-[520px] text-[0.7188rem] leading-relaxed text-danger-400">
              {server.message}
            </p>
          {/if}
        </div>
      </div>

      <div class="flex flex-none items-center gap-2">
        <Button
          variant={server.state === 'running' ? 'default' : 'primary'}
          onclick={toggle}
          disabled={busy || server.state === 'starting'}
        >
          {#if server.state === 'running'}
            <Icon name="stop" size={13} />
            Stop
          {:else}
            <Icon name="play" size={13} />
            Start
          {/if}
        </Button>
        <Button variant="ghost" size="icon" onclick={restart} disabled={busy} title="Restart">
          <Icon name="restart" size={16} />
        </Button>
        <Popover open={menuOpen} onClose={() => (menuOpen = false)}>
          {#snippet button()}
            <button
              class="flex h-8 w-8 items-center justify-center rounded-lg text-mist-500 transition-colors hover:bg-white/[0.06] hover:text-mist-200"
              onclick={() => (menuOpen = true)}
              aria-label="Server actions"
            >
              <Icon name="dots" size={16} />
            </button>
          {/snippet}
          {#snippet content()}
            <MenuItem
              icon="edit"
              onclick={() => {
                menuOpen = false;
                tab = 'configuration';
              }}
            >
              Edit settings
            </MenuItem>
            {#if server.protocol === 'ftps' || server.protocol === 'sftp'}
              <MenuItem
                icon={server.protocol === 'ftps' ? 'shield' : 'key'}
                onclick={regenerate}
              >
                {server.protocol === 'ftps' ? 'Regenerate certificate' : 'Regenerate host key'}
              </MenuItem>
            {/if}
            <div class="my-1 border-t border-white/[0.06]"></div>
            <MenuItem
              icon="trash"
              danger
              onclick={() => {
                menuOpen = false;
                removing = true;
              }}
            >
              Remove server
            </MenuItem>
          {/snippet}
        </Popover>
      </div>
    </div>

    <div class="tab-scroll mt-7 flex items-center gap-5 overflow-x-auto border-b border-white/[0.06]">
      {#each tabs as item (item.id)}
        <button
          class="relative shrink-0 whitespace-nowrap pb-3 text-[0.7812rem] transition-colors {tab === item.id
            ? 'text-accent-300'
            : 'text-mist-500 hover:text-mist-300'}"
          onclick={() => (tab = item.id)}
        >
          {item.label}
          {#if tab === item.id}
            <span class="absolute inset-x-0 -bottom-px h-[1.5px] rounded-full bg-accent-400"></span>
          {/if}
        </button>
      {/each}
    </div>

    {#key tab}
      <div class="rise">
        {#if tab === 'overview'}
          <div class="mt-6 grid grid-cols-2 gap-y-4 rounded-2xl border border-white/[0.06] bg-white/[0.02] py-5 md:grid-cols-4 md:gap-y-0 md:divide-x md:divide-white/[0.06]">
            <div class="px-6">
              <div class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">Status</div>
              <div class="mt-1.5 text-[1.0625rem] font-medium text-mist-100">{status.label}</div>
            </div>
            <div class="px-6">
              <div class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">Uptime</div>
              <div class="mt-1.5 text-[1.0625rem] font-medium text-mist-100 tabular">
                {formatUptime(server.uptimeSecs)}
              </div>
            </div>
            <div class="px-6">
              <div class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">Connections</div>
              <div class="mt-1.5 text-[1.0625rem] font-medium text-mist-100 tabular">
                {server.activeConnections}
              </div>
            </div>
            <div class="px-6">
              <div class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">Data moved</div>
              <div class="mt-1.5 text-[1.0625rem] font-medium text-mist-100 tabular">
                {formatBytes(server.bytesIn + server.bytesOut)}
              </div>
            </div>
          </div>

          <ThroughputPanel
            class="mt-5"
            {serverId}
            subtitle={`Uploads and downloads through ${server.name}, sampled every second.`}
          />

          <div class="mt-5 grid grid-cols-12 gap-4">
            <div class="col-span-12 rounded-2xl border border-white/[0.06] bg-white/[0.02] lg:col-span-7">
              <div class="flex items-center justify-between border-b border-white/[0.06] px-5 py-4">
                <h3 class="text-[0.75rem] font-medium text-mist-200">Connection details</h3>
                <span class="text-[0.6562rem] text-mist-600">{protocolLabel(server.protocol)}</span>
              </div>
              <dl class="grid grid-cols-[108px_1fr] gap-y-3.5 px-5 py-4 text-[0.75rem]">
                <dt class="text-mist-500">Host</dt>
                <dd class="font-mono text-[0.7188rem] text-mist-200">{host}</dd>
                <dt class="text-mist-500">Port</dt>
                <dd class="font-mono text-[0.7188rem] text-mist-200">{server.port}</dd>
                <dt class="text-mist-500">Passive mode</dt>
                <dd class="text-mist-300">
                  {#if server.passivePortStart && server.passivePortEnd}
                    <span class="font-mono text-[0.7188rem]">
                      {server.passivePortStart}–{server.passivePortEnd}
                    </span>
                  {:else}
                    Automatic
                  {/if}
                </dd>
                <dt class="text-mist-500">Accounts</dt>
                <dd class="text-mist-300">
                  {assignedUsers.length}
                  {assignedUsers.length === 1 ? 'user' : 'users'} with access
                </dd>
                <dt class="text-mist-500">Network</dt>
                <dd class="text-mist-300">
                  {#if server.allowedIps.length > 0}
                    {server.allowedIps.length}
                    {server.allowedIps.length === 1 ? 'restriction' : 'restrictions'}
                  {:else}
                    All addresses allowed
                  {/if}
                </dd>
                <dt class="text-mist-500">TLS</dt>
                <dd class="text-mist-300">
                  {#if server.protocol === 'ftps'}
                    {server.implicitTls ? 'Implicit' : 'Explicit (AUTH TLS)'}
                  {:else if server.protocol === 'sftp'}
                    SSH transport
                  {:else}
                    Not encrypted
                  {/if}
                </dd>
              </dl>
              <div class="border-t border-white/[0.06] px-5 py-4">
                <div class="flex items-center justify-between gap-3">
                  <h4 class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">
                    Connect commands
                  </h4>
                  {#if assignedUsers.length > 0}
                    <span class="text-[0.6562rem] text-mist-600">as {connectUser}</span>
                  {/if}
                </div>
                <div class="mt-3 space-y-2">
                  {#each connectCommands as command (command.label)}
                    <div
                      class="flex items-center gap-3 rounded-lg border border-white/[0.05] bg-white/[0.02] px-3 py-2"
                    >
                      <span class="w-[104px] flex-none text-[0.6562rem] text-mist-500">
                        {command.label}
                      </span>
                      <code
                        class="min-w-0 flex-1 truncate font-mono text-[0.6875rem] text-mist-300"
                        title={command.value}
                      >
                        {command.value}
                      </code>
                      <button
                        class="flex-none text-mist-600 transition-colors hover:text-mist-200"
                        title="Copy to clipboard"
                        onclick={() => copyText(command.value, command.label)}
                      >
                        <Icon name="copy" size={13} />
                      </button>
                    </div>
                  {/each}
                </div>
                <p class="mt-3 text-[0.6875rem] leading-relaxed text-mist-500">
                  Replace
                  <span class="font-mono text-mist-300">&lt;local-file&gt;</span>
                  and
                  <span class="font-mono text-mist-300">&lt;password&gt;</span>
                  with your own values — Fransfer stores only a password hash.
                </p>
                {#if server.protocol === 'ftps'}
                  <p class="mt-1 text-[0.6562rem] leading-relaxed text-mist-600">
                    The bundled TLS certificate is self-signed, which is why the curl command
                    includes --insecure.
                  </p>
                {/if}
              </div>
            </div>

            <div class="col-span-12 overflow-hidden rounded-2xl border border-white/[0.06] bg-white/[0.02] lg:col-span-5">
              <div class="flex items-center justify-between border-b border-white/[0.06] px-5 py-4">
                <h3 class="text-[0.75rem] font-medium text-mist-200">Recent activity</h3>
                <button
                  class="text-[0.6875rem] text-accent-300 transition-colors hover:text-accent-200"
                  onclick={() => (tab = 'logs')}
                >
                  View all
                </button>
              </div>
              <div class="divide-y divide-white/[0.04]">
                {#each overviewActivity as event (event.id)}
                  <div class="flex items-start gap-2.5 px-5 py-3">
                    <span class="mt-1.5 h-1.5 w-1.5 flex-none rounded-full {levelColor(event.level)}"></span>
                    <p class="min-w-0 flex-1 text-[0.7188rem] leading-relaxed text-mist-300">
                      {event.message}
                    </p>
                    <span class="flex-none text-[0.625rem] text-mist-600 tabular">
                      {timeAgo(event.createdAt)}
                    </span>
                  </div>
                {:else}
                  <div class="px-5 py-10 text-center text-[0.7188rem] text-mist-600">
                    No activity yet. Start the server to see events here.
                  </div>
                {/each}
              </div>
            </div>
          </div>
        {:else if tab === 'configuration'}
          <div class="mt-6">
            {#key server.id}
              <ServerForm inline server={server} onSaved={() => app.refreshServers()} />
            {/key}
          </div>

          {#if server.protocol === 'ftps'}
            <div class="mt-6 flex items-center justify-between gap-6 rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-3.5">
              <div class="flex min-w-0 items-center gap-2.5">
                <Icon name="shield" size={15} class="flex-none text-mist-500" />
                <div class="min-w-0">
                  <div class="text-[0.75rem] text-mist-200">TLS certificate</div>
                  <div class="mt-0.5 truncate font-mono text-[0.625rem] text-mist-600">
                    {server.tlsCertPath ?? 'Not generated'}
                  </div>
                </div>
              </div>
              <Button variant="default" size="sm" onclick={regenerate} disabled={busy}>
                Regenerate
              </Button>
            </div>
          {:else if server.protocol === 'sftp'}
            <div class="mt-6 flex items-center justify-between gap-6 rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-3.5">
              <div class="flex min-w-0 items-center gap-2.5">
                <Icon name="key" size={15} class="flex-none text-mist-500" />
                <div class="min-w-0">
                  <div class="text-[0.75rem] text-mist-200">SSH host key</div>
                  <div class="mt-0.5 truncate font-mono text-[0.625rem] text-mist-600">
                    {server.sshHostKeyPath ?? 'Not generated'}
                  </div>
                </div>
              </div>
              <Button variant="default" size="sm" onclick={regenerate} disabled={busy}>
                Regenerate
              </Button>
            </div>
          {/if}

          <div class="mt-8 flex items-start justify-between gap-6 rounded-2xl border border-danger-400/15 bg-danger-400/[0.04] px-5 py-4">
            <div>
              <div class="text-[0.8125rem] text-mist-100">Remove this server</div>
              <p class="mt-1 max-w-[520px] text-[0.7188rem] leading-relaxed text-mist-500">
                Stops the listener and deletes its configuration, generated certificate and host
                key. Files on disk are not touched.
              </p>
            </div>
            <Button variant="danger" size="sm" onclick={() => (removing = true)}>
              Remove
            </Button>
          </div>
        {:else if tab === 'users'}
          <div class="mt-6 flex items-center justify-between gap-4">
            <div>
              <h2 class="text-[0.8125rem] font-medium text-mist-100">Accounts with access</h2>
              <p class="mt-0.5 text-[0.6875rem] text-mist-500">
                Each account can be assigned to any of your servers.
              </p>
            </div>
            <Button variant="default" size="sm" onclick={() => (addingUser = true)}>
              <Icon name="plus" size={14} />
              Add user
            </Button>
          </div>

          {#if assignedUsers.length === 0}
            <div class="mt-4 rounded-2xl border border-white/[0.05] bg-white/[0.015]">
              <EmptyState
                icon="users"
                title="No accounts yet"
                description="Create an account and assign folder mappings so clients can sign in."
              >
                {#snippet action()}
                  <Button variant="primary" onclick={() => (addingUser = true)}>
                    <Icon name="plus" size={15} />
                    Create user
                  </Button>
                {/snippet}
              </EmptyState>
            </div>
          {:else}
            <div class="mt-4 divide-y divide-white/[0.05] overflow-hidden rounded-2xl border border-white/[0.06] bg-white/[0.02]">
              {#each assignedUsers as user (user.id)}
                <div class="flex items-center gap-3 px-5 py-3.5">
                  <div
                    class="flex h-8 w-8 flex-none items-center justify-center rounded-full border border-white/[0.08] bg-white/[0.04] text-[0.6562rem] font-medium text-mist-300"
                  >
                    {initials(user.username)}
                  </div>
                  <div class="min-w-0 flex-1">
                    <div class="flex items-center gap-1.5">
                      <span class="truncate text-[0.7812rem] text-mist-100">{user.username}</span>
                      {#if user.hasPassword}
                        <Icon name="lock" size={12} class="text-mist-500" />
                      {/if}
                      {#if user.sshPublicKeys.length > 0}
                        <Icon name="key" size={12} class="text-mist-500" />
                      {/if}
                    </div>
                    <div class="mt-0.5 truncate text-[0.6562rem] text-mist-500">
                      {permissionSummary(user.permissions)}
                    </div>
                  </div>
                  <Toggle
                    checked={user.enabled}
                    label={`Enable ${user.username}`}
                    onchange={(value) => toggleUserEnabled(user, value)}
                  />
                  <Popover
                    open={menuUser === user.id}
                    onClose={() => (menuUser = null)}
                    align="right"
                  >
                    {#snippet button()}
                      <button
                        class="flex h-8 w-8 items-center justify-center rounded-lg text-mist-500 transition-colors hover:bg-white/[0.06] hover:text-mist-200"
                        onclick={() => (menuUser = user.id)}
                        aria-label="User actions"
                      >
                        <Icon name="dots" size={16} />
                      </button>
                    {/snippet}
                    {#snippet content()}
                      <MenuItem
                        icon="edit"
                        onclick={() => {
                          menuUser = null;
                          editingUser = user;
                        }}
                      >
                        Edit user
                      </MenuItem>
                      <MenuItem
                        icon="trash"
                        danger
                        onclick={() => {
                          menuUser = null;
                          removingUser = user;
                        }}
                      >
                        Remove user
                      </MenuItem>
                    {/snippet}
                  </Popover>
                </div>
              {/each}
            </div>
          {/if}
        {:else if tab === 'folders'}
          <div class="mt-6 flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 class="text-[0.8125rem] font-medium text-mist-100">Folder mappings</h2>
              <p class="mt-0.5 text-[0.6875rem] text-mist-500">
                Expose physical directories to a user at a virtual path.
              </p>
            </div>
            <div class="flex items-center gap-2">
              {#if assignedUsers.length > 0}
                <div class="w-[160px]">
                  <Select bind:value={selectedUser}>
                    {#each assignedUsers as user (user.id)}
                      <option value={user.id}>{user.username}</option>
                    {/each}
                  </Select>
                </div>
                <Button variant="default" size="sm" onclick={() => (addingFolder = true)}>
                  <Icon name="plus" size={14} />
                  Map folder
                </Button>
              {/if}
            </div>
          </div>

          {#if assignedUsers.length === 0}
            <div class="mt-4 rounded-2xl border border-white/[0.05] bg-white/[0.015]">
              <EmptyState
                icon="users"
                title="Create a user first"
                description="Folder mappings belong to a user account. Add one to start sharing directories."
              >
                {#snippet action()}
                  <Button variant="primary" onclick={() => (addingUser = true)}>
                    <Icon name="plus" size={15} />
                    Create user
                  </Button>
                {/snippet}
              </EmptyState>
            </div>
          {:else if userFolders.length === 0}
            <div class="mt-4 rounded-2xl border border-white/[0.05] bg-white/[0.015]">
              <EmptyState
                icon="folder"
                title="No folders mapped"
                description="Map a directory for this user. They will only ever see the folders you assign."
              >
                {#snippet action()}
                  <Button variant="primary" onclick={() => (addingFolder = true)}>
                    <Icon name="plus" size={15} />
                    Map a folder
                  </Button>
                {/snippet}
              </EmptyState>
            </div>
          {:else}
            <div class="mt-4 divide-y divide-white/[0.05] overflow-hidden rounded-2xl border border-white/[0.06] bg-white/[0.02]">
              {#each userFolders as folder (folder.id)}
                <div class="flex items-center gap-4 px-5 py-3.5">
                  <div
                    class="flex h-8 w-8 flex-none items-center justify-center rounded-lg border border-white/[0.07] bg-white/[0.03] text-mist-500"
                  >
                    <Icon name="folder" size={15} />
                  </div>
                  <div class="min-w-0 flex-1">
                    <div class="flex items-center gap-1.5 font-mono text-[0.7188rem] text-mist-200">
                      <span class="truncate">{folder.virtualPath}</span>
                      <Icon name="arrow-right" size={11} class="flex-none text-mist-600" />
                      <span class="truncate text-mist-500">{folder.physicalPath}</span>
                    </div>
                    <div class="mt-0.5 text-[0.6562rem] text-mist-600">
                      {permissionSummary(folder.permissions)}
                    </div>
                  </div>
                  <Popover
                    open={menuFolder === folder.id}
                    onClose={() => (menuFolder = null)}
                    align="right"
                  >
                    {#snippet button()}
                      <button
                        class="flex h-8 w-8 items-center justify-center rounded-lg text-mist-500 transition-colors hover:bg-white/[0.06] hover:text-mist-200"
                        onclick={() => (menuFolder = folder.id)}
                        aria-label="Folder actions"
                      >
                        <Icon name="dots" size={16} />
                      </button>
                    {/snippet}
                    {#snippet content()}
                      <MenuItem
                        icon="edit"
                        onclick={() => {
                          menuFolder = null;
                          editingFolder = folder;
                        }}
                      >
                        Edit mapping
                      </MenuItem>
                      <MenuItem
                        icon="trash"
                        danger
                        onclick={() => {
                          menuFolder = null;
                          removingFolder = folder;
                        }}
                      >
                        Remove mapping
                      </MenuItem>
                    {/snippet}
                  </Popover>
                </div>
              {/each}
            </div>
          {/if}
        {:else if tab === 'logs'}
          <div class="mt-6 flex items-center justify-between gap-4">
            <div>
              <h2 class="text-[0.8125rem] font-medium text-mist-100">Activity</h2>
              <p class="mt-0.5 text-[0.6875rem] text-mist-500">
                Authentication, transfers and errors for {server.name}.
              </p>
            </div>
            <Button variant="ghost" size="sm" onclick={clearLogs} disabled={logs.length === 0}>
              Clear
            </Button>
          </div>

          <LogToolbar
            class="mt-4"
            bind:query={logQuery}
            bind:level={logLevel}
            count={filteredLogs.length}
            total={logs.length}
            onExport={exportServerLogs}
          />

          {#if logs.length === 0}
            <div class="mt-4 rounded-2xl border border-white/[0.05] bg-white/[0.015]">
              <EmptyState
                icon="terminal"
                title="Nothing in the log yet"
                description="Events appear here as clients connect, authenticate and transfer files."
              />
            </div>
          {:else}
            <div class="mt-4 max-h-[540px] overflow-y-auto rounded-2xl border border-white/[0.06] bg-black/20">
              <div class="divide-y divide-white/[0.04]">
                {#each filteredLogs as event (event.id)}
                  <div class="flex items-start gap-3 px-4 py-3">
                    <span class="mt-1.5 flex-none font-mono text-[0.625rem] text-mist-600 tabular">
                      {formatDateTime(event.createdAt)}
                    </span>
                    <span class="mt-1.5 h-1.5 w-1.5 flex-none rounded-full {levelColor(event.level)}"></span>
                    <p class="min-w-0 flex-1 text-[0.7188rem] leading-relaxed text-mist-300">
                      {event.message}
                    </p>
                  </div>
                {:else}
                  <div class="px-4 py-10 text-center text-[0.7188rem] text-mist-600">
                    No events match these filters.
                  </div>
                {/each}
              </div>
            </div>
          {/if}
        {/if}
      </div>
    {/key}
  </div>

  {#if addingUser}
    <UserForm
      serverId={server.id}
      onClose={() => (addingUser = false)}
      onSaved={() => (addingUser = false)}
    />
  {/if}
  {#if editingUser}
    <UserForm user={editingUser} onClose={() => (editingUser = null)} />
  {/if}
  {#if addingFolder}
    <FolderForm
      userId={activeUserId || null}
      onClose={() => (addingFolder = false)}
      onSaved={() => (addingFolder = false)}
    />
  {/if}
  {#if editingFolder}
    <FolderForm folder={editingFolder} onClose={() => (editingFolder = null)} />
  {/if}

  <ConfirmDialog
    open={removing}
    title="Remove server?"
    message={`This removes “${server.name}”, its configuration and generated keys. Shared files stay on disk.`}
    confirmLabel="Remove server"
    onConfirm={confirmRemove}
    onClose={() => (removing = false)}
  />
  <ConfirmDialog
    open={removingUser !== null}
    title="Remove user?"
    message={`“${removingUser?.username ?? ''}” loses access immediately. Folder mappings for this account are deleted.`}
    confirmLabel="Remove user"
    onConfirm={confirmRemoveUser}
    onClose={() => (removingUser = null)}
  />
  <ConfirmDialog
    open={removingFolder !== null}
    title="Remove folder mapping?"
    message={`“${removingFolder?.virtualPath ?? ''}” will no longer be visible to the user. Files on disk are not touched.`}
    confirmLabel="Remove mapping"
    onConfirm={confirmRemoveFolder}
    onClose={() => (removingFolder = null)}
  />
{/if}

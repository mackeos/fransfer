<script lang="ts">
  import { api } from '../api';
  import { endpoint, formatUptime, serverStatus } from '../format';
  import { app } from '../store.svelte';
  import { toasts } from '../toast.svelte';
  import type { ServerView } from '../types';
  import Badge from '../components/Badge.svelte';
  import Button from '../components/Button.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import Icon from '../components/Icon.svelte';
  import MenuItem from '../components/MenuItem.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Popover from '../components/Popover.svelte';
  import ServerForm from '../components/ServerForm.svelte';
  import StatusDot from '../components/StatusDot.svelte';
  import Toggle from '../components/Toggle.svelte';

  let creating = $state(false);
  let editing = $state<ServerView | null>(null);
  let removing = $state<ServerView | null>(null);
  let menuFor = $state<string | null>(null);
  let busy = $state<string | null>(null);

  $effect(() => {
    if (app.newServerRequested) {
      app.newServerRequested = false;
      creating = true;
    }
  });

  async function toggle(server: ServerView) {
    busy = server.id;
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
    } finally {
      busy = null;
    }
  }

  async function restart(server: ServerView) {
    busy = server.id;
    try {
      const updated = await api.restartServer(server.id);
      app.upsertServer(updated);
      toasts.success(`${server.name} restarted`);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      busy = null;
    }
  }

  async function regenerate(server: ServerView) {
    menuFor = null;
    busy = server.id;
    try {
      const updated =
        server.protocol === 'ftps'
          ? await api.generateCertificate(server.id)
          : await api.generateHostKey(server.id);
      app.upsertServer(updated);
      toasts.success(
        server.protocol === 'ftps'
          ? 'TLS certificate regenerated'
          : 'SSH host key regenerated',
      );
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      busy = null;
    }
  }

  async function confirmRemove() {
    if (!removing) return;
    try {
      await api.deleteServer(removing.id);
      app.removeServer(removing.id);
      toasts.success(`${removing.name} removed`);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      removing = null;
    }
  }
</script>

<div class="page rise">
  <PageHeader title="Servers" subtitle="Run file servers straight from your desktop.">
    {#snippet actions()}
      <Button variant="primary" onclick={() => (creating = true)}>
        <Icon name="plus" size={15} />
        New server
      </Button>
    {/snippet}
  </PageHeader>

  {#if app.servers.length === 0}
    <div class="mt-10 rounded-2xl border border-white/[0.05] bg-white/[0.015]">
      <EmptyState
        icon="servers"
        title="Your files, your server."
        description="Create an FTP, FTPS or SFTP server in seconds. No administrator rights, no clutter."
      >
        {#snippet action()}
          <Button variant="primary" onclick={() => (creating = true)}>
            <Icon name="plus" size={15} />
            Create your first server
          </Button>
        {/snippet}
      </EmptyState>
    </div>
  {:else}
    <div class="mt-8 divide-y divide-white/[0.05] overflow-hidden rounded-2xl border border-white/[0.06] bg-white/[0.02]">
      {#each app.servers as server (server.id)}
        {@const status = serverStatus(server)}
        <div
          class="group flex cursor-pointer items-center gap-4 px-5 py-4 transition-colors hover:bg-white/[0.025]"
          role="button"
          tabindex="0"
          onclick={() => app.navigate({ name: 'server', serverId: server.id })}
          onkeydown={(event) => {
            if (event.key === 'Enter' || event.key === ' ') {
              event.preventDefault();
              app.navigate({ name: 'server', serverId: server.id });
            }
          }}
        >
          <StatusDot state={server.state} />
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-2">
              <span class="truncate text-[0.8438rem] font-medium text-mist-100">{server.name}</span>
              <Badge tone="neutral">{server.protocol.toUpperCase()}</Badge>
              {#if server.state === 'running' && server.activeConnections > 0}
                <span class="hidden text-[0.6562rem] text-mist-500 sm:inline">
                  {server.activeConnections} connected
                </span>
              {/if}
            </div>
            <div class="mt-1 flex items-center gap-2 font-mono text-[0.6875rem] text-mist-500">
              <span>{endpoint(server)}</span>
              <span class="text-mist-700">·</span>
              <span>{server.bindAddress}</span>
              {#if server.allowedIps.length > 0}
                <span class="text-mist-700">·</span>
                <span class="text-accent-300/80">IP restricted</span>
              {/if}
            </div>
            {#if server.state === 'error' && server.message}
              <p class="mt-1 text-[0.6875rem] text-danger-400">{server.message}</p>
            {/if}
          </div>

          <div class="w-[78px] text-right">
            <div class="text-[0.6875rem] {status.tone === 'ok' ? 'text-ok-400' : status.tone === 'danger' ? 'text-danger-400' : 'text-mist-500'}">
              {status.label}
            </div>
            {#if server.state === 'running'}
              <div class="mt-0.5 text-[0.625rem] text-mist-600 tabular">
                {formatUptime(server.uptimeSecs)}
              </div>
            {/if}
          </div>

          <div
            class="flex items-center gap-1.5"
            role="presentation"
            onclick={(event) => event.stopPropagation()}
            onkeydown={(event) => event.stopPropagation()}
          >
            <Toggle
              checked={server.state === 'running'}
              disabled={busy === server.id || server.state === 'starting'}
              label={server.state === 'running' ? `Stop ${server.name}` : `Start ${server.name}`}
              onchange={() => toggle(server)}
            />
            <Popover
              open={menuFor === server.id}
              onClose={() => (menuFor = null)}
              align="right"
            >
              {#snippet button()}
                <button
                  class="flex h-8 w-8 items-center justify-center rounded-lg text-mist-500 transition-colors hover:bg-white/[0.06] hover:text-mist-200"
                  onclick={() => (menuFor = server.id)}
                  aria-label="Server actions"
                >
                  <Icon name="dots" size={16} />
                </button>
              {/snippet}
              {#snippet content()}
                <MenuItem
                  icon={server.state === 'running' ? 'stop' : 'play'}
                  onclick={() => {
                    menuFor = null;
                    toggle(server);
                  }}
                >
                  {server.state === 'running' ? 'Stop' : 'Start'}
                </MenuItem>
                <MenuItem
                  icon="restart"
                  onclick={() => {
                    menuFor = null;
                    restart(server);
                  }}
                >
                  Restart
                </MenuItem>
                <MenuItem
                  icon="edit"
                  onclick={() => {
                    menuFor = null;
                    editing = server;
                  }}
                >
                  Edit settings
                </MenuItem>
                {#if server.protocol === 'ftps' || server.protocol === 'sftp'}
                  <MenuItem
                    icon={server.protocol === 'ftps' ? 'shield' : 'key'}
                    onclick={() => regenerate(server)}
                  >
                    {server.protocol === 'ftps' ? 'Regenerate certificate' : 'Regenerate host key'}
                  </MenuItem>
                {/if}
                <div class="my-1 border-t border-white/[0.06]"></div>
                <MenuItem
                  icon="trash"
                  danger
                  onclick={() => {
                    menuFor = null;
                    removing = server;
                  }}
                >
                  Remove server
                </MenuItem>
              {/snippet}
            </Popover>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

{#if creating}
  <ServerForm onClose={() => (creating = false)} onSaved={() => (creating = false)} />
{/if}
{#if editing}
  <ServerForm server={editing} onClose={() => (editing = null)} onSaved={() => (editing = null)} />
{/if}

<ConfirmDialog
  open={removing !== null}
  title="Remove server?"
  message={`This removes “${removing?.name ?? ''}”, its configuration and any generated TLS or SSH keys. Files on disk are not touched.`}
  confirmLabel="Remove server"
  onConfirm={confirmRemove}
  onClose={() => (removing = null)}
/>

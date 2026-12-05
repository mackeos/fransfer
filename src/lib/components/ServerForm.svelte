<script lang="ts">
  import { api } from '../api';
  import { defaultPort } from '../format';
  import { app } from '../store.svelte';
  import { toasts } from '../toast.svelte';
  import type { Protocol, ServerInput, ServerView } from '../types';
  import Button from './Button.svelte';
  import Field from './Field.svelte';
  import Icon from './Icon.svelte';
  import Input from './Input.svelte';
  import Modal from './Modal.svelte';
  import Textarea from './Textarea.svelte';
  import Toggle from './Toggle.svelte';

  interface Props {
    server?: ServerView | null;
    inline?: boolean;
    onClose?: () => void;
    onSaved?: (server: ServerView) => void;
  }

  let { server = null, inline = false, onClose, onSaved }: Props = $props();

  let name = $state(server?.name ?? 'My server');
  let protocol = $state<Protocol>(server?.protocol ?? 'ftp');
  let bindAddress = $state(server?.bindAddress ?? '0.0.0.0');
  let port = $state(String(server?.port ?? 2121));
  let passiveStart = $state(
    server?.passivePortStart != null ? String(server.passivePortStart) : '50000',
  );
  let passiveEnd = $state(
    server?.passivePortEnd != null ? String(server.passivePortEnd) : '50100',
  );
  let implicitTls = $state(server?.implicitTls ?? false);
  let maxConnections = $state(String(server?.maxConnections ?? 50));
  let allowedIps = $state(server?.allowedIps.join('\n') ?? '');
  let autoStart = $state(server?.autoStart ?? false);
  let saving = $state(false);
  let error = $state('');

  const protocols: { id: Protocol; label: string; hint: string }[] = [
    { id: 'ftp', label: 'FTP', hint: 'Plain, fastest' },
    { id: 'ftps', label: 'FTPS', hint: 'TLS encrypted' },
    { id: 'sftp', label: 'SFTP', hint: 'Over SSH' },
  ];

  function setProtocol(next: Protocol) {
    if (port === String(defaultPort(protocol))) port = String(defaultPort(next));
    protocol = next;
    if (next !== 'ftps') implicitTls = false;
  }

  function parseOptional(value: string): number | null {
    const trimmed = value.trim();
    if (!trimmed) return null;
    const parsed = Number(trimmed);
    return Number.isFinite(parsed) ? parsed : null;
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    const portNumber = Number(port);
    const maxNumber = Number(maxConnections);
    const start = parseOptional(passiveStart);
    const end = parseOptional(passiveEnd);

    if (!name.trim()) {
      error = 'Give the server a name.';
      return;
    }
    if (!Number.isInteger(portNumber) || portNumber < 1 || portNumber > 65535) {
      error = 'Port must be between 1 and 65535.';
      return;
    }
    if (!Number.isInteger(maxNumber) || maxNumber < 1 || maxNumber > 10000) {
      error = 'Connection limit must be between 1 and 10000.';
      return;
    }
    if ((start === null) !== (end === null) || (start !== null && end !== null && start > end)) {
      error = 'Enter a valid passive port range, or leave both fields empty.';
      return;
    }

    const input: ServerInput = {
      name: name.trim(),
      protocol,
      bindAddress: bindAddress.trim() || '0.0.0.0',
      port: portNumber,
      passivePortStart: protocol === 'sftp' ? null : start,
      passivePortEnd: protocol === 'sftp' ? null : end,
      implicitTls: protocol === 'ftps' ? implicitTls : false,
      maxConnections: maxNumber,
      allowedIps: allowedIps
        .split('\n')
        .map((line) => line.trim())
        .filter(Boolean),
      autoStart,
    };

    saving = true;
    try {
      const saved = server
        ? await api.updateServer(server.id, input)
        : await api.createServer(input);
      app.upsertServer(saved);
      await app.refreshServers();
      toasts.success(server ? 'Server updated' : 'Server created');
      onSaved?.(saved);
      onClose?.();
    } catch (err) {
      error = String(err).replace(/^Error:\s*/, '');
    } finally {
      saving = false;
    }
  }
</script>

{#snippet form()}
    <form id="server-form" class="space-y-6" onsubmit={submit}>
      <Field label="Name">
        <Input bind:value={name} placeholder="e.g. Studio Share" maxlength={64} />
      </Field>

      <Field label="Protocol">
        <div class="grid grid-cols-3 gap-1 rounded-xl border border-white/[0.06] bg-black/20 p-1">
          {#each protocols as option (option.id)}
            <button
              type="button"
              class="flex flex-col items-center rounded-lg px-2 py-2 transition-colors {protocol === option.id
                ? 'bg-white/[0.08] text-mist-100 shadow-sm'
                : 'text-mist-400 hover:text-mist-200'}"
              onclick={() => setProtocol(option.id)}
            >
              <span class="text-[0.75rem] font-medium tracking-wide">{option.label}</span>
              <span class="mt-0.5 text-[0.625rem] {protocol === option.id ? 'text-mist-300' : 'text-mist-600'}">
                {option.hint}
              </span>
            </button>
          {/each}
        </div>
      </Field>

      {#if protocol === 'ftps'}
        <div class="flex items-start gap-2.5 rounded-xl border border-accent-400/15 bg-accent-400/[0.07] px-3.5 py-3">
          <Icon name="shield" size={16} class="mt-0.5 flex-none text-accent-300" />
          <p class="text-[0.7188rem] leading-relaxed text-mist-300">
            A self-signed TLS certificate is generated automatically. Replace it from the server
            settings if you already have one.
          </p>
        </div>
      {:else if protocol === 'sftp'}
        <div class="flex items-start gap-2.5 rounded-xl border border-accent-400/15 bg-accent-400/[0.07] px-3.5 py-3">
          <Icon name="key" size={16} class="mt-0.5 flex-none text-accent-300" />
          <p class="text-[0.7188rem] leading-relaxed text-mist-300">
            An Ed25519 host key is generated automatically. Users can authenticate with a password
            or an SSH public key.
          </p>
        </div>
      {/if}

      <div class="grid grid-cols-2 gap-4">
        <Field label="Bind address" hint="0.0.0.0 listens on every interface.">
          <Input bind:value={bindAddress} placeholder="0.0.0.0" />
        </Field>
        <Field label="Port" hint="Ports below 1024 usually need elevated privileges.">
          <Input bind:value={port} inputmode="numeric" />
        </Field>
      </div>

      {#if protocol !== 'sftp'}
        <div class="grid grid-cols-2 gap-4">
          <Field label="Passive port start">
            <Input bind:value={passiveStart} inputmode="numeric" placeholder="50000" />
          </Field>
          <Field label="Passive port end">
            <Input bind:value={passiveEnd} inputmode="numeric" placeholder="50100" />
          </Field>
        </div>
      {/if}

      <Field label="Connection limit">
        <Input bind:value={maxConnections} inputmode="numeric" />
      </Field>

      <Field label="Allowed IPs" hint="One address or CIDR per line. Empty allows everyone.">
        <Textarea bind:value={allowedIps} placeholder={'192.168.1.0/24\n10.0.0.5'} rows={3} />
      </Field>

      <div class="space-y-3 border-t border-white/[0.06] pt-4">
        {#if protocol === 'ftps'}
          <div class="flex items-start justify-between gap-6">
            <div>
              <div class="text-[0.7812rem] text-mist-200">Implicit TLS</div>
              <div class="mt-0.5 text-[0.6875rem] text-mist-500">
                Encrypt the whole session from the first byte (usually port 990).
              </div>
            </div>
            <Toggle bind:checked={implicitTls} label="Implicit TLS" />
          </div>
        {/if}
        <div class="flex items-start justify-between gap-6">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Start automatically</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              Launch this server whenever Fransfer starts.
            </div>
          </div>
          <Toggle bind:checked={autoStart} label="Start automatically" />
        </div>
      </div>

      {#if error}
        <div class="flex items-start gap-2 rounded-lg border border-danger-400/20 bg-danger-400/[0.08] px-3 py-2.5">
          <Icon name="alert" size={14} class="mt-0.5 flex-none text-danger-400" />
          <p class="text-[0.7188rem] leading-relaxed text-danger-400">{error}</p>
        </div>
      {/if}

    </form>
  {/snippet}

  {#snippet actions()}
    <div class="flex items-center justify-end gap-2 {inline ? 'pt-1' : ''}">
      {#if !inline}
        <Button variant="ghost" onclick={onClose}>Cancel</Button>
      {/if}
      <Button type="submit" form="server-form" variant="primary" disabled={saving}>
        {#if saving}
          <Icon name="refresh" size={14} class="animate-spin" />
          Saving…
        {:else}
          {server ? 'Save changes' : 'Create server'}
        {/if}
      </Button>
    </div>
  {/snippet}

{#if inline}
  {@render form()}
  {@render actions()}
{:else}
  <Modal
    open
    title={server ? 'Edit server' : 'New server'}
    description={server
      ? 'Changes to the listener require a restart.'
      : 'A local file server, ready in a few seconds.'}
    onClose={() => onClose?.()}
    width="max-w-xl"
  >
    {@render form()}
    {#snippet footer()}
      {@render actions()}
    {/snippet}
  </Modal>
{/if}

<script lang="ts">
  import { api } from '../api';
  import { app } from '../store.svelte';
  import { toasts } from '../toast.svelte';
  import type { UserInput, UserView } from '../types';
  import { ALL_PERMISSIONS } from '../types';
  import Button from './Button.svelte';
  import Field from './Field.svelte';
  import Icon from './Icon.svelte';
  import Input from './Input.svelte';
  import Modal from './Modal.svelte';
  import PermissionPicker from './PermissionPicker.svelte';
  import Textarea from './Textarea.svelte';
  import Toggle from './Toggle.svelte';

  interface Props {
    user?: UserView | null;
    serverId?: string | null;
    inline?: boolean;
    onClose?: () => void;
    onSaved?: (user: UserView) => void;
  }

  let { user = null, serverId = null, inline = false, onClose, onSaved }: Props = $props();

  let username = $state(user?.username ?? '');
  let password = $state('');
  let clearPassword = $state(false);
  let sshKeys = $state(user?.sshPublicKeys.join('\n') ?? '');
  let permissions = $state(user?.permissions ?? ALL_PERMISSIONS);
  let enabled = $state(user?.enabled ?? true);
  let serverIds = $state<string[]>(
    user ? [...user.serverIds] : serverId ? [serverId] : [],
  );
  let saving = $state(false);
  let error = $state('');

  function toggleServer(id: string) {
    serverIds = serverIds.includes(id)
      ? serverIds.filter((item) => item !== id)
      : [...serverIds, id];
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    const keys = sshKeys
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean);

    if (!username.trim()) {
      error = 'Username is required.';
      return;
    }
    if (!user && !password.trim() && keys.length === 0) {
      error = 'Add a password or at least one SSH public key.';
      return;
    }
    if (password.trim() && password.trim().length < 4) {
      error = 'Password must be at least 4 characters.';
      return;
    }

    const input: UserInput = {
      username: username.trim(),
      password: clearPassword ? '' : password.trim() ? password : null,
      sshPublicKeys: keys,
      permissions,
      enabled,
      serverIds,
    };

    saving = true;
    try {
      const saved = user ? await api.updateUser(user.id, input) : await api.createUser(input);
      await app.refreshUsers();
      await app.refreshFolders();
      toasts.success(user ? 'User updated' : 'User created');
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
  <form id="user-form" class="space-y-5" onsubmit={submit}>
    <div class="grid grid-cols-2 gap-4">
      <Field label="Username">
        <Input bind:value={username} placeholder="alex" autocomplete="off" />
      </Field>
      <Field
        label="Password"
        hint={user?.hasPassword
          ? 'Leave blank to keep the current password.'
          : 'At least 4 characters.'}
      >
        <Input
          bind:value={password}
          type="password"
          placeholder={user?.hasPassword ? '••••••••' : 'Set a password'}
          disabled={clearPassword}
          autocomplete="new-password"
        />
      </Field>
    </div>

    {#if user?.hasPassword}
      <button
        type="button"
        class="-mt-2 text-[0.6562rem] transition-colors {clearPassword
          ? 'text-accent-300'
          : 'text-mist-600 hover:text-danger-400'}"
        onclick={() => (clearPassword = !clearPassword)}
      >
        {clearPassword ? 'Keep current password' : 'Remove password'}
      </button>
    {/if}

    <Field
      label="SSH public keys"
      hint="One OpenSSH public key per line. Used for SFTP authentication."
    >
      <Textarea
        bind:value={sshKeys}
        placeholder={'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA... alex@studio'}
        rows={3}
        class="font-mono text-[0.7188rem]"
      />
    </Field>

    <Field label="Server access" hint="Choose which servers this account can sign in to.">
      <div class="space-y-1.5">
        {#if app.servers.length === 0}
          <p class="rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-2.5 text-[0.7188rem] text-mist-500">
            Create a server first, then assign it to this user.
          </p>
        {:else}
          {#each app.servers as server (server.id)}
            {@const selected = serverIds.includes(server.id)}
            <button
              type="button"
              class="flex w-full items-center gap-2.5 rounded-lg border px-3 py-2 text-left transition-colors {selected
                ? 'border-accent-400/25 bg-accent-400/[0.07]'
                : 'border-white/[0.06] bg-white/[0.02] hover:border-white/[0.1]'}"
              onclick={() => toggleServer(server.id)}
            >
              <span class="checkbox" data-checked={selected}>
                {#if selected}<Icon name="check" size={11} strokeWidth={3} />{/if}
              </span>
              <span class="min-w-0 flex-1">
                <span class="block truncate text-[0.7812rem] text-mist-200">{server.name}</span>
                <span class="block text-[0.6562rem] text-mist-600">
                  {server.protocol.toUpperCase()} · {server.bindAddress}:{server.port}
                </span>
              </span>
            </button>
          {/each}
        {/if}
      </div>
    </Field>

    <Field label="Permissions">
      <PermissionPicker bind:value={permissions} />
    </Field>

    <div class="flex items-start justify-between gap-6 border-t border-white/[0.06] pt-4">
      <div>
        <div class="text-[0.7812rem] text-mist-200">Account enabled</div>
        <div class="mt-0.5 text-[0.6875rem] text-mist-500">Disabled accounts cannot sign in.</div>
      </div>
      <Toggle bind:checked={enabled} label="Account enabled" />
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
    <Button type="submit" form="user-form" variant="primary" disabled={saving}>
      {#if saving}
        <Icon name="refresh" size={14} class="animate-spin" />
        Saving…
      {:else}
        {user ? 'Save changes' : 'Create user'}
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
    title={user ? 'Edit user' : 'New user'}
    description="Accounts are shared across servers. Assign folder mappings next."
    onClose={() => onClose?.()}
    width="max-w-xl"
  >
    {@render form()}
    {#snippet footer()}
      {@render actions()}
    {/snippet}
  </Modal>
{/if}

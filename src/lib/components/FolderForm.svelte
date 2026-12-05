<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { api, isTauri } from '../api';
  import { app } from '../store.svelte';
  import { toasts } from '../toast.svelte';
  import type { FolderMapping } from '../types';
  import { ALL_PERMISSIONS } from '../types';
  import Button from './Button.svelte';
  import Field from './Field.svelte';
  import Icon from './Icon.svelte';
  import Input from './Input.svelte';
  import Modal from './Modal.svelte';
  import PermissionPicker from './PermissionPicker.svelte';
  import Select from './Select.svelte';

  interface Props {
    folder?: FolderMapping | null;
    userId?: string | null;
    inline?: boolean;
    onClose?: () => void;
    onSaved?: (folder: FolderMapping) => void;
  }

  let { folder = null, userId = null, inline = false, onClose, onSaved }: Props = $props();

  let selectedUser = $state(folder?.userId ?? userId ?? app.users[0]?.id ?? '');
  let virtualPath = $state(folder?.virtualPath ?? '/');
  let physicalPath = $state(folder?.physicalPath ?? '');
  let permissions = $state(folder?.permissions ?? ALL_PERMISSIONS);
  let saving = $state(false);
  let error = $state('');

  async function chooseFolder() {
    if (!isTauri) {
      toasts.info('The folder picker is available in the desktop app.');
      return;
    }
    const selection = await open({
      directory: true,
      multiple: false,
      title: 'Choose a folder to share',
    });
    if (typeof selection === 'string' && selection) {
      physicalPath = selection;
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    if (!selectedUser) {
      error = 'Choose which user this folder belongs to.';
      return;
    }
    if (!virtualPath.trim()) {
      error = 'A virtual path is required.';
      return;
    }
    if (!physicalPath.trim()) {
      error = 'Choose a physical folder.';
      return;
    }

    saving = true;
    try {
      const saved = await api.saveFolder({
        id: folder?.id ?? null,
        userId: selectedUser,
        virtualPath: virtualPath.trim(),
        physicalPath: physicalPath.trim(),
        permissions,
      });
      await app.refreshFolders();
      toasts.success(folder ? 'Folder updated' : 'Folder mapped');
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
  <form id="folder-form" class="space-y-5" onsubmit={submit}>
    <Field label="User">
      <Select bind:value={selectedUser}>
        {#if app.users.length === 0}
          <option value="">No users yet</option>
        {/if}
        {#each app.users as user (user.id)}
          <option value={user.id}>{user.username}</option>
        {/each}
      </Select>
    </Field>

    <Field
      label="Virtual path"
      hint="The path users see. Use / to mount a folder at the root."
    >
      <Input bind:value={virtualPath} placeholder="/" />
    </Field>

    <Field label="Physical folder" hint="The directory on this machine. Must already exist.">
      <div class="flex gap-2">
        <Input bind:value={physicalPath} placeholder="/home/you/Shares/studio" class="flex-1" />
        <Button variant="default" size="md" onclick={chooseFolder} class="flex-none">
          <Icon name="folder" size={14} />
          Browse
        </Button>
      </div>
    </Field>

    <Field label="Permissions for this folder">
      <PermissionPicker bind:value={permissions} />
    </Field>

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
    <Button type="submit" form="folder-form" variant="primary" disabled={saving}>
      {#if saving}
        <Icon name="refresh" size={14} class="animate-spin" />
        Saving…
      {:else}
        {folder ? 'Save changes' : 'Map folder'}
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
    title={folder ? 'Edit folder mapping' : 'Map a folder'}
    description="Expose a directory to a user at a virtual path."
    onClose={() => onClose?.()}
    width="max-w-xl"
  >
    {@render form()}
    {#snippet footer()}
      {@render actions()}
    {/snippet}
  </Modal>
{/if}

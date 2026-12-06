<script lang="ts">
  import { onMount } from 'svelte';
  import { open, save as saveDialog } from '@tauri-apps/plugin-dialog';
  import { api, isTauri, openExternal } from '../api';
  import { app } from '../store.svelte';
  import { toasts } from '../toast.svelte';
  import type { AppSettings, BackgroundTheme } from '../types';
  import { BACKGROUNDS, UI_SCALES } from '../types';
  import {
    cacheIsFresh,
    fetchLatestRelease,
    isNewer,
    readCachedCheck,
    writeCachedCheck,
    type ReleaseInfo,
  } from '../update';
  import Badge from '../components/Badge.svelte';
  import Button from '../components/Button.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import Icon from '../components/Icon.svelte';
  import Logo from '../components/Logo.svelte';
  import Modal from '../components/Modal.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import Select from '../components/Select.svelte';
  import Toggle from '../components/Toggle.svelte';

  const DEFAULTS: AppSettings = {
    closeAction: 'hideToTray',
    minimizeAction: 'hideToTray',
    launchAtLogin: false,
    startServersOnLaunch: true,
    reduceTransparency: false,
    accent: '#a78bfa',
    background: 'graphite',
    uiScale: 100,
    notifyServerEvents: false,
    notifySignins: false,
    notifyFailures: false,
    notifyTransfers: false,
  };

  const accents = [
    '#a78bfa',
    '#f472b6',
    '#38bdf8',
    '#22d3ee',
    '#34d399',
    '#fbbf24',
    '#fb923c',
    '#f87171',
  ];

  let draft = $state<AppSettings>({ ...DEFAULTS });
  let saving = $state(false);
  let customHex = $state(DEFAULTS.accent);

  const bgSwatches: Record<BackgroundTheme, string> = {
    graphite: '#0a0a0c',
    charcoal: '#17171c',
    obsidian: '#030304',
    midnight: '#080c16',
    plum: '#0f0916',
  };
  let systemdStatus = $state('');
  let systemdBusy = $state(false);
  let dataDir = $state('');
  let version = $state('');
  let licensesOpen = $state(false);
  let importPath = $state<string | null>(null);
  let importing = $state(false);
  let updateChecking = $state(false);
  let updateAvailable = $state<ReleaseInfo | null>(null);
  let updateCheckedAt = $state(0);
  let updateError = $state('');

  const licenses = [
    { name: 'Tauri', license: 'MIT OR Apache-2.0', note: 'Desktop application framework' },
    { name: 'Rust', license: 'MIT OR Apache-2.0', note: 'Language and toolchain' },
    { name: 'Svelte', license: 'MIT', note: 'Frontend framework' },
    { name: 'Tailwind CSS', license: 'MIT', note: 'Utility-first CSS' },
    { name: 'Vite', license: 'MIT', note: 'Frontend build tool' },
    { name: 'Tokio', license: 'MIT', note: 'Async runtime' },
    { name: 'russh / russh-sftp', license: 'Apache-2.0', note: 'SSH and SFTP server' },
    { name: 'rustls', license: 'Apache-2.0 OR ISC OR MIT', note: 'TLS implementation' },
    { name: 'rusqlite', license: 'MIT', note: 'SQLite bindings' },
    { name: 'SQLite', license: 'Public domain', note: 'Embedded database' },
    { name: 'Argon2', license: 'MIT OR Apache-2.0', note: 'Password hashing' },
    { name: 'rcgen', license: 'MIT OR Apache-2.0', note: 'Self-signed certificate generation' },
    { name: 'WebKitGTK', license: 'LGPL-2.1+', note: 'Linux rendering engine' },
    { name: 'GTK', license: 'LGPL-2.1+', note: 'Linux windowing toolkit' },
    { name: 'Inter', license: 'SIL OFL 1.1', note: 'Typeface' },
  ];

  async function external(url: string) {
    try {
      await openExternal(url);
    } catch {
      toasts.error('Could not open the link');
    }
  }

  $effect(() => {
    if (app.settings) {
      draft = { ...app.settings };
      customHex = app.settings.accent;
    }
  });

  onMount(async () => {
    try {
      const [status, dir, appVersion] = await Promise.all([
        api.getSystemdStatus(),
        api.getDataDir(),
        api.getVersion(),
      ]);
      systemdStatus = status;
      dataDir = dir;
      version = appVersion;
      void checkUpdate();
    } catch {
      /* non-fatal */
    }
  });

  async function save(patch: Partial<AppSettings>) {
    const next = { ...draft, ...patch };
    draft = next;
    saving = true;
    try {
      const saved = await api.saveSettings(next);
      app.settings = saved;
      app.applyAccent();
      app.applyUiScale();
      toasts.success('Settings saved');
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      saving = false;
    }
  }

  function applyCustomAccent() {
    const hex = customHex.trim().toLowerCase();
    if (/^#[0-9a-f]{6}$/.test(hex)) {
      if (hex !== draft.accent) save({ accent: hex });
    } else {
      toasts.error('Use a hex color like #a78bfa');
      customHex = draft.accent;
    }
  }

  async function installService() {
    systemdBusy = true;
    try {
      const message = await api.installSystemdService();
      systemdStatus = await api.getSystemdStatus();
      toasts.success(message);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      systemdBusy = false;
    }
  }

  async function removeService() {
    systemdBusy = true;
    try {
      const message = await api.removeSystemdService();
      systemdStatus = await api.getSystemdStatus();
      toasts.success(message);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      systemdBusy = false;
    }
  }

  async function copyDataDir() {
    try {
      await navigator.clipboard.writeText(dataDir);
      toasts.success('Path copied');
    } catch {
      toasts.error('Clipboard is not available');
    }
  }

  async function checkUpdate(force = false) {
    if (updateChecking) return;
    const cached = readCachedCheck();
    if (!force && cached && cacheIsFresh(cached.at)) {
      updateCheckedAt = cached.at;
      updateAvailable =
        cached.release && isNewer(cached.release.tag, version || app.version)
          ? cached.release
          : null;
      return;
    }
    updateChecking = true;
    updateError = '';
    try {
      const release = await fetchLatestRelease();
      updateAvailable =
        release && isNewer(release.tag, version || app.version) ? release : null;
      updateCheckedAt = Date.now();
      writeCachedCheck(updateAvailable);
    } catch (error) {
      if (force) {
        updateError = error instanceof Error ? error.message : 'Could not reach GitHub';
      }
    } finally {
      updateChecking = false;
    }
  }

  async function testNotification() {
    try {
      await api.sendTestNotification();
      toasts.info('Test notification sent');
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

  async function exportBackup() {
    if (!isTauri) {
      toasts.info('Backup export is available in the desktop app.');
      return;
    }
    try {
      const path = await saveDialog({
        defaultPath: `fransfer-backup-${fileStamp()}.json`,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      });
      if (!path) return;
      const count = await api.exportConfig(path);
      toasts.success(`Backup saved (${count} items)`);
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    }
  }

  async function chooseImport() {
    if (!isTauri) {
      toasts.info('Backup import is available in the desktop app.');
      return;
    }
    try {
      const selection = await open({
        multiple: false,
        filters: [{ name: 'Fransfer backup', extensions: ['json'] }],
      });
      if (typeof selection === 'string' && selection) {
        importPath = selection;
      }
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    }
  }

  async function confirmImport() {
    if (!importPath) return;
    importing = true;
    try {
      const summary = await api.importConfig(importPath);
      await Promise.all([
        app.refreshServers(),
        app.refreshUsers(),
        app.refreshFolders(),
      ]);
      toasts.success(
        `Imported ${summary.servers} servers, ${summary.users} users, ${summary.folders} folders`,
      );
      importPath = null;
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      importing = false;
    }
  }
</script>

<div class="page rise max-w-[860px]">
  <PageHeader title="Settings" subtitle="Appearance, background behaviour and system integration." />

  <div class="mt-8">
    <section>
      <h2 class="text-[0.8125rem] font-medium text-mist-100">Appearance</h2>
      <p class="mt-1 text-[0.7188rem] text-mist-500">
        Quiet by default. One accent, no visual noise.
      </p>
      <div class="mt-5 space-y-4">
        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Accent color</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              Paints active states, highlights and the ambient glow.
            </div>
          </div>
          <div class="flex flex-wrap items-center gap-2.5">
            {#each accents as color (color)}
              <button
                class="h-6 w-6 rounded-full transition-transform duration-150 hover:scale-110 {draft.accent === color
                  ? 'shadow-[0_0_0_2px_#0b0b0e,0_0_0_3.5px_rgba(255,255,255,0.75)]'
                  : 'ring-1 ring-white/10'}"
                style="background: {color}"
                aria-label={`Accent ${color}`}
                title={color}
                onclick={() => save({ accent: color })}
              ></button>
            {/each}
            <span class="mx-1 hidden h-5 w-px bg-white/[0.08] sm:block"></span>
            <span
              class="h-6 w-6 flex-none rounded-full ring-1 ring-white/15"
              style="background: {draft.accent}"
              aria-hidden="true"
            ></span>
            <input
              class="field-input font-mono text-[0.75rem]"
              style="width: 112px"
              bind:value={customHex}
              onchange={applyCustomAccent}
              onkeydown={(event) => {
                if (event.key === 'Enter') applyCustomAccent();
              }}
              spellcheck="false"
              aria-label="Custom accent hex color"
              placeholder="#a78bfa"
            />
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 border-t border-white/[0.05] py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Background</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              The window surface tint, from quiet grey to true black.
            </div>
          </div>
          <div class="flex flex-wrap items-start gap-3">
            {#each BACKGROUNDS as bg (bg.id)}
              {@const selected = draft.background === bg.id}
              <button
                class="group flex w-[56px] flex-col items-center gap-1.5 rounded-lg pb-0.5 pt-1 transition-colors"
                onclick={() => save({ background: bg.id })}
                title={bg.hint}
                aria-label={`Background ${bg.label}`}
                aria-pressed={selected}
              >
                <span
                  class="flex h-[30px] w-[46px] items-end justify-start overflow-hidden rounded-md border transition-colors {selected
                    ? 'border-accent-400/80 shadow-[0_0_0_1px_rgba(255,255,255,0.12)]'
                    : 'border-white/[0.12] group-hover:border-white/[0.3]'}"
                  style="background: {bgSwatches[bg.id]}"
                >
                  <span class="mb-1 ml-1 h-2 w-3 rounded-[3px] bg-white/[0.16]"></span>
                </span>
                <span
                  class="text-[0.625rem] transition-colors {selected
                    ? 'text-accent-300'
                    : 'text-mist-500 group-hover:text-mist-300'}"
                >
                  {bg.label}
                </span>
              </button>
            {/each}
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 border-t border-white/[0.05] py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Text size</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              Scales text, spacing and icons across the whole app.
            </div>
          </div>
          <div class="flex items-center gap-1 rounded-[10px] border border-white/[0.08] bg-white/[0.03] p-1">
            {#each UI_SCALES as scale (scale)}
              {@const selected = draft.uiScale === scale}
              <button
                class="rounded-lg px-2.5 py-1 text-[0.75rem] transition-colors {selected
                  ? 'bg-accent-400/[0.18] text-accent-300'
                  : 'text-mist-400 hover:bg-white/[0.05] hover:text-mist-200'}"
                onclick={() => save({ uiScale: scale })}
                aria-pressed={selected}
              >
                {scale}%
              </button>
            {/each}
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 border-t border-white/[0.05] py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Reduce transparency</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              Use the solid version of your background instead of the blurred desktop.
            </div>
          </div>
          <Toggle
            checked={draft.reduceTransparency}
            label="Reduce transparency"
            onchange={(value) => save({ reduceTransparency: value })}
          />
        </div>
      </div>
    </section>

    <section class="mt-8 border-t border-white/[0.06] pt-7">
      <h2 class="text-[0.8125rem] font-medium text-mist-100">Behavior</h2>
      <p class="mt-1 text-[0.7188rem] text-mist-500">
        What happens when the window is closed or the app starts.
      </p>
      <div class="mt-4 divide-y divide-white/[0.05]">
        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Close button</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              Hide keeps servers running in the background.
            </div>
          </div>
          <div class="w-[190px]">
            <Select
              bind:value={draft.closeAction}
              onchange={() => save({ closeAction: draft.closeAction })}
            >
              <option value="hideToTray">Hide to tray</option>
              <option value="exit">Quit Fransfer</option>
            </Select>
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Minimize button</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              Keep the desktop clear while servers keep running.
            </div>
          </div>
          <div class="w-[190px]">
            <Select
              bind:value={draft.minimizeAction}
              onchange={() => save({ minimizeAction: draft.minimizeAction })}
            >
              <option value="hideToTray">Hide to tray</option>
              <option value="minimize">Minimize</option>
            </Select>
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Start servers on launch</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              Servers marked “Start automatically” start with the app.
            </div>
          </div>
          <Toggle
            checked={draft.startServersOnLaunch}
            label="Start servers on launch"
            onchange={(value) => save({ startServersOnLaunch: value })}
          />
        </div>

        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Launch Fransfer at login</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              Starts hidden in the tray. Uses your desktop's startup mechanism.
            </div>
          </div>
          <Toggle
            checked={draft.launchAtLogin}
            label="Launch at login"
            onchange={(value) => save({ launchAtLogin: value })}
          />
        </div>
      </div>
    </section>

    <section class="mt-8 border-t border-white/[0.06] pt-7">
      <h2 class="text-[0.8125rem] font-medium text-mist-100">Notifications</h2>
      <p class="mt-1 text-[0.7188rem] text-mist-500">
        Desktop alerts for the events you care about. Every category is opt-in.
      </p>
      <div class="mt-4 divide-y divide-white/[0.05]">
        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Server started and stopped</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              Know when a listener comes online or goes down.
            </div>
          </div>
          <Toggle
            checked={draft.notifyServerEvents}
            label="Notify about server lifecycle"
            onchange={(value) => save({ notifyServerEvents: value })}
          />
        </div>
        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Successful sign-in</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              A user logged in with a password or an SSH key.
            </div>
          </div>
          <Toggle
            checked={draft.notifySignins}
            label="Notify about successful sign-ins"
            onchange={(value) => save({ notifySignins: value })}
          />
        </div>
        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Failed sign-in and connection errors</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              Bad passwords, rejected IPs and TLS handshake failures.
            </div>
          </div>
          <Toggle
            checked={draft.notifyFailures}
            label="Notify about failed sign-ins"
            onchange={(value) => save({ notifyFailures: value })}
          />
        </div>
        <div class="flex flex-wrap items-center justify-between gap-x-8 gap-y-3 py-3.5">
          <div>
            <div class="text-[0.7812rem] text-mist-200">Transfer failures</div>
            <div class="mt-0.5 text-[0.6875rem] text-mist-500">
              An upload or download was interrupted.
            </div>
          </div>
          <Toggle
            checked={draft.notifyTransfers}
            label="Notify about transfer failures"
            onchange={(value) => save({ notifyTransfers: value })}
          />
        </div>
      </div>
      <div class="mt-3 flex justify-end">
        <Button variant="ghost" size="sm" onclick={testNotification}>
          <Icon name="zap" size={13} />
          Send test notification
        </Button>
      </div>
    </section>

    <section class="mt-8 border-t border-white/[0.06] pt-7">
      <h2 class="text-[0.8125rem] font-medium text-mist-100">Background service</h2>
      <p class="mt-1 text-[0.7188rem] text-mist-500">
        Keep servers running without the desktop window. No administrator rights required.
      </p>
      <div class="mt-4 rounded-2xl border border-white/[0.06] bg-white/[0.02] px-5 py-4">
        <div class="flex items-start justify-between gap-6">
          <div class="flex min-w-0 items-start gap-2.5">
            <Icon name="terminal" size={16} class="mt-0.5 flex-none text-mist-500" />
            <div class="min-w-0">
              <div class="flex items-center gap-2">
                <span class="text-[0.7812rem] text-mist-200">systemd user service</span>
                {#if systemdStatus === 'enabled'}
                  <Badge tone="ok">Installed</Badge>
                {:else if systemdStatus === 'unavailable'}
                  <Badge tone="neutral">Unavailable</Badge>
                {:else}
                  <Badge tone="warn">Not installed</Badge>
                {/if}
              </div>
              <p class="mt-1 max-w-[520px] text-[0.6875rem] leading-relaxed text-mist-500">
                Runs <span class="font-mono text-mist-400">fransfer-server</span> as your user.
                Servers marked “Start automatically” come up with the service and survive logout.
              </p>
            </div>
          </div>
          {#if systemdStatus !== 'unavailable'}
            {#if systemdStatus === 'enabled'}
              <Button variant="danger" size="sm" onclick={removeService} disabled={systemdBusy}>
                Remove
              </Button>
            {:else}
              <Button variant="default" size="sm" onclick={installService} disabled={systemdBusy}>
                {systemdBusy ? 'Installing…' : 'Install'}
              </Button>
            {/if}
          {/if}
        </div>
        {#if systemdStatus === 'unavailable'}
          <p class="mt-3 text-[0.6562rem] text-mist-600">
            systemd user services were not detected on this system.
          </p>
        {/if}
      </div>
    </section>

    <section class="mt-8 border-t border-white/[0.06] pt-7">
      <h2 class="text-[0.8125rem] font-medium text-mist-100">Data</h2>
      <p class="mt-1 text-[0.7188rem] text-mist-500">
        Configuration, credentials and generated keys live here.
      </p>
      <div class="mt-4 flex items-center justify-between gap-4 rounded-2xl border border-white/[0.06] bg-white/[0.02] px-5 py-4">
        <div class="min-w-0">
          <div class="text-[0.7812rem] text-mist-200">Data directory</div>
          <div class="mt-1 truncate font-mono text-[0.6562rem] text-mist-500">{dataDir || '—'}</div>
          <p class="mt-1.5 text-[0.6562rem] text-mist-600">
            Passwords are stored as Argon2id hashes. TLS keys and SSH host keys use file
            permissions restricted to your user.
          </p>
        </div>
        <Button variant="ghost" size="sm" onclick={copyDataDir} disabled={!dataDir}>
          <Icon name="copy" size={13} />
          Copy
        </Button>
      </div>

      <div class="mt-4 flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-white/[0.06] bg-white/[0.02] px-5 py-4">
        <div class="min-w-0">
          <div class="text-[0.7812rem] text-mist-200">Configuration backup</div>
          <p class="mt-1 max-w-[520px] text-[0.6562rem] leading-relaxed text-mist-600">
            Export servers, users, folder mappings and password hashes to a JSON file. The file
            contains sensitive credentials — store it somewhere safe. Importing replaces the
            current configuration.
          </p>
        </div>
        <div class="flex flex-none items-center gap-2">
          <Button variant="default" size="sm" onclick={exportBackup}>
            <Icon name="download" size={13} />
            Export
          </Button>
          <Button variant="ghost" size="sm" onclick={chooseImport}>
            <Icon name="upload" size={13} />
            Import
          </Button>
        </div>
      </div>
    </section>

    <section class="mt-8 border-t border-white/[0.06] pt-7 pb-4">
      <h2 class="text-[0.8125rem] font-medium text-mist-100">About</h2>
      <div class="mt-4 rounded-2xl border border-white/[0.06] bg-white/[0.02] p-5">
        <div class="flex flex-wrap items-center gap-4">
          <div class="flex h-12 w-12 flex-none items-center justify-center rounded-2xl border border-accent-400/20 bg-accent-400/10">
            <Logo size={36} />
          </div>
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-2">
              <span class="font-display text-[1.0625rem] font-semibold tracking-[-0.01em] text-mist-100">Fransfer</span>
              <span class="inline-flex items-center rounded-md border border-white/[0.07] bg-white/[0.04] px-1.5 py-[3px] text-[0.625rem] font-medium leading-none tracking-[0.1em] text-mist-300">v{version || app.version || '1.2.0'}</span>
              {#if updateAvailable}
                <button
                  class="inline-flex items-center gap-1 rounded-md border border-ok-400/25 bg-ok-400/10 px-1.5 py-[3px] text-[0.625rem] font-medium leading-none tracking-[0.04em] text-ok-400 transition-colors hover:bg-ok-400/15"
                  onclick={() => {
                    if (updateAvailable) external(updateAvailable.htmlUrl);
                  }}
                  title={updateAvailable?.name ?? ''}
                >
                  <Icon name="zap" size={10} />
                  Update available · {updateAvailable.tag}
                </button>
              {/if}
              <Badge tone="ok">MIT</Badge>
            </div>
            <div class="mt-1 text-[0.7188rem] text-mist-500">
              FTP, FTPS and SFTP server manager for the desktop.
            </div>
            <div class="mt-1 font-mono text-[0.625rem] text-mist-600">com.mackeos.fransfer</div>
            <div class="mt-2 flex flex-wrap items-center gap-3">
              <button
                class="text-[0.6562rem] text-mist-500 transition-colors hover:text-mist-200 disabled:opacity-50"
                onclick={() => checkUpdate(true)}
                disabled={updateChecking}
              >
                {updateChecking ? 'Checking…' : 'Check for updates'}
              </button>
              {#if updateError}
                <span class="text-[0.625rem] text-danger-400">{updateError}</span>
              {:else if updateAvailable}
                <span class="text-[0.625rem] text-ok-400">
                  New version available · released
                  {new Date(updateAvailable.publishedAt).toLocaleDateString()}
                </span>
              {:else if updateCheckedAt}
                <span class="text-[0.625rem] text-mist-600">
                  Up to date · checked {new Date(updateCheckedAt).toLocaleTimeString()}
                </span>
              {/if}
            </div>
          </div>
        </div>

        <p class="mt-4 max-w-[620px] text-[0.7188rem] leading-relaxed text-mist-400">
          Designed and developed by
          <button
            class="mx-1 inline-flex items-center gap-1 text-mist-200 underline decoration-white/20 underline-offset-2 transition-colors hover:text-mist-100 hover:decoration-white/50"
            onclick={() => external('https://github.com/mackeos')}
          >
            Mackeos
            <Icon name="external-link" size={11} />
          </button>
          as an independent open-source project.
        </p>

        <div class="mt-5 grid gap-2 md:grid-cols-2">
          <button
            class="group flex items-center gap-3 rounded-xl border border-white/[0.06] bg-black/20 px-3.5 py-3 text-left transition-colors hover:border-white/[0.12] hover:bg-white/[0.03]"
            onclick={() => external('https://github.com/mackeos')}
          >
            <Icon name="github" size={17} class="flex-none text-mist-500 transition-colors group-hover:text-mist-200" />
            <span class="min-w-0">
              <span class="block text-[0.75rem] text-mist-200">GitHub profile</span>
              <span class="block truncate text-[0.625rem] text-mist-600">github.com/mackeos</span>
            </span>
            <Icon name="external-link" size={12} class="ml-auto flex-none text-mist-600" />
          </button>

          <button
            class="group flex items-center gap-3 rounded-xl border border-white/[0.06] bg-black/20 px-3.5 py-3 text-left transition-colors hover:border-white/[0.12] hover:bg-white/[0.03]"
            onclick={() => external('https://github.com/mackeos/fransfer')}
          >
            <Icon name="code" size={17} class="flex-none text-mist-500 transition-colors group-hover:text-mist-200" />
            <span class="min-w-0">
              <span class="block text-[0.75rem] text-mist-200">Source code</span>
              <span class="block truncate text-[0.625rem] text-mist-600">github.com/mackeos/fransfer</span>
            </span>
            <Icon name="external-link" size={12} class="ml-auto flex-none text-mist-600" />
          </button>

          <button
            class="group flex items-center gap-3 rounded-xl border border-white/[0.06] bg-black/20 px-3.5 py-3 text-left transition-colors hover:border-white/[0.12] hover:bg-white/[0.03]"
            onclick={() => external('https://fransfer.mackeos.com')}
          >
            <Icon name="globe" size={17} class="flex-none text-mist-500 transition-colors group-hover:text-mist-200" />
            <span class="min-w-0">
              <span class="block text-[0.75rem] text-mist-200">Website</span>
              <span class="block truncate text-[0.625rem] text-mist-600">fransfer.mackeos.com</span>
            </span>
            <Icon name="external-link" size={12} class="ml-auto flex-none text-mist-600" />
          </button>

          <button
            class="group flex items-center gap-3 rounded-xl border border-white/[0.06] bg-black/20 px-3.5 py-3 text-left transition-colors hover:border-white/[0.12] hover:bg-white/[0.03]"
            onclick={() => (licensesOpen = true)}
          >
            <Icon name="file-text" size={17} class="flex-none text-mist-500 transition-colors group-hover:text-mist-200" />
            <span class="min-w-0">
              <span class="block text-[0.75rem] text-mist-200">Open source licenses</span>
              <span class="block truncate text-[0.625rem] text-mist-600">Fransfer and its dependencies</span>
            </span>
            <Icon name="chevron-right" size={12} class="ml-auto flex-none text-mist-600" />
          </button>
        </div>

        <p class="mt-4 text-[0.6562rem] leading-relaxed text-mist-600">
          Built with Tauri, Rust and Svelte. Designed for Linux (Arch Linux with Hyprland and
          Wayland) with Windows support. The server core is independent of the desktop shell and
          can run headlessly as a systemd user service. Thank you to the open-source community.
        </p>
      </div>
    </section>
  </div>
</div>

<ConfirmDialog
  open={importPath !== null}
  title="Replace configuration?"
  message={`This stops every running server and replaces servers, users and folder mappings with the selected backup${importPath ? ` (${importPath})` : ''}. This cannot be undone.`}
  confirmLabel="Replace configuration"
  onConfirm={confirmImport}
  onClose={() => (importPath = null)}
/>

<Modal
  open={licensesOpen}
  title="Open source licenses"
  description="Fransfer is released under the MIT license. It is built with these open-source components."
  onClose={() => (licensesOpen = false)}
  width="max-w-2xl"
>
  <div class="space-y-5">
    <section>
      <h3 class="text-[0.7812rem] font-medium text-mist-100">Fransfer</h3>
      <p class="mt-1 text-[0.6875rem] text-mist-500">Copyright (c) 2026 Mackeos</p>
      <pre class="mt-3 max-h-[220px] overflow-y-auto whitespace-pre-wrap rounded-xl border border-white/[0.06] bg-black/25 p-4 font-mono text-[0.625rem] leading-relaxed text-mist-400">{`MIT License

Copyright (c) 2026 Mackeos

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`}</pre>
    </section>

    <section>
      <h3 class="text-[0.7812rem] font-medium text-mist-100">Third-party components</h3>
      <p class="mt-1 text-[0.6875rem] text-mist-500">
        License texts are shipped with each package. Full source and license details are available
        in the project repository.
      </p>
      <div class="mt-3 overflow-hidden rounded-xl border border-white/[0.06]">
        {#each licenses as item (item.name)}
          <div class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 border-b border-white/[0.05] px-4 py-2.5 last:border-b-0">
            <div class="min-w-0">
              <span class="text-[0.7188rem] text-mist-200">{item.name}</span>
              <span class="ml-2 text-[0.625rem] text-mist-600">{item.note}</span>
            </div>
            <span class="font-mono text-[0.625rem] text-mist-400">{item.license}</span>
          </div>
        {/each}
      </div>
    </section>
  </div>
</Modal>

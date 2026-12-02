<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../api';
  import { app } from '../store.svelte';
  import { toasts } from '../toast.svelte';
  import type { AppSettings } from '../types';
  import Badge from '../components/Badge.svelte';
  import Button from '../components/Button.svelte';
  import Icon from '../components/Icon.svelte';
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
  };

  const accents = ['#a78bfa', '#f472b6', '#38bdf8', '#34d399', '#fbbf24', '#f87171'];

  let draft = $state<AppSettings>({ ...DEFAULTS });
  let saving = $state(false);
  let systemdStatus = $state('');
  let systemdBusy = $state(false);
  let dataDir = $state('');
  let version = $state('');

  $effect(() => {
    if (app.settings) draft = { ...app.settings };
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
      toasts.success('Settings saved');
    } catch (error) {
      toasts.error(String(error).replace(/^Error:\s*/, ''));
    } finally {
      saving = false;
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
</script>

<div class="page rise max-w-[860px]">
  <PageHeader title="Settings" subtitle="Appearance, background behaviour and system integration." />

  <div class="mt-8">
    <section>
      <h2 class="text-[13px] font-medium text-mist-100">Appearance</h2>
      <p class="mt-1 text-[11.5px] text-mist-500">
        Quiet by default. One accent, no visual noise.
      </p>
      <div class="mt-5 space-y-4">
        <div class="flex items-center justify-between gap-8">
          <div>
            <div class="text-[12.5px] text-mist-200">Accent color</div>
            <div class="mt-0.5 text-[11px] text-mist-500">Used for highlights and active states.</div>
          </div>
          <div class="flex items-center gap-2.5">
            {#each accents as color (color)}
              <button
                class="h-6 w-6 rounded-full transition-transform duration-150 hover:scale-110 {draft.accent === color
                  ? 'shadow-[0_0_0_2px_#0b0b0e,0_0_0_3.5px_rgba(255,255,255,0.75)]'
                  : 'ring-1 ring-white/10'}"
                style="background: {color}"
                aria-label={`Accent ${color}`}
                onclick={() => save({ accent: color })}
              ></button>
            {/each}
          </div>
        </div>

        <div class="flex items-center justify-between gap-8 border-t border-white/[0.05] py-3.5">
          <div>
            <div class="text-[12.5px] text-mist-200">Reduce transparency</div>
            <div class="mt-0.5 text-[11px] text-mist-500">
              Use a solid window background instead of the blurred desktop.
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
      <h2 class="text-[13px] font-medium text-mist-100">Behavior</h2>
      <p class="mt-1 text-[11.5px] text-mist-500">
        What happens when the window is closed or the app starts.
      </p>
      <div class="mt-4 divide-y divide-white/[0.05]">
        <div class="flex items-center justify-between gap-8 py-3.5">
          <div>
            <div class="text-[12.5px] text-mist-200">Close button</div>
            <div class="mt-0.5 text-[11px] text-mist-500">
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

        <div class="flex items-center justify-between gap-8 py-3.5">
          <div>
            <div class="text-[12.5px] text-mist-200">Minimize button</div>
            <div class="mt-0.5 text-[11px] text-mist-500">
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

        <div class="flex items-center justify-between gap-8 py-3.5">
          <div>
            <div class="text-[12.5px] text-mist-200">Start servers on launch</div>
            <div class="mt-0.5 text-[11px] text-mist-500">
              Servers marked “Start automatically” start with the app.
            </div>
          </div>
          <Toggle
            checked={draft.startServersOnLaunch}
            label="Start servers on launch"
            onchange={(value) => save({ startServersOnLaunch: value })}
          />
        </div>

        <div class="flex items-center justify-between gap-8 py-3.5">
          <div>
            <div class="text-[12.5px] text-mist-200">Launch Fransfer at login</div>
            <div class="mt-0.5 text-[11px] text-mist-500">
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
      <h2 class="text-[13px] font-medium text-mist-100">Background service</h2>
      <p class="mt-1 text-[11.5px] text-mist-500">
        Keep servers running without the desktop window. No administrator rights required.
      </p>
      <div class="mt-4 rounded-2xl border border-white/[0.06] bg-white/[0.02] px-5 py-4">
        <div class="flex items-start justify-between gap-6">
          <div class="flex min-w-0 items-start gap-2.5">
            <Icon name="terminal" size={16} class="mt-0.5 flex-none text-mist-500" />
            <div class="min-w-0">
              <div class="flex items-center gap-2">
                <span class="text-[12.5px] text-mist-200">systemd user service</span>
                {#if systemdStatus === 'enabled'}
                  <Badge tone="ok">Installed</Badge>
                {:else if systemdStatus === 'unavailable'}
                  <Badge tone="neutral">Unavailable</Badge>
                {:else}
                  <Badge tone="warn">Not installed</Badge>
                {/if}
              </div>
              <p class="mt-1 max-w-[520px] text-[11px] leading-relaxed text-mist-500">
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
          <p class="mt-3 text-[10.5px] text-mist-600">
            systemd user services were not detected on this system.
          </p>
        {/if}
      </div>
    </section>

    <section class="mt-8 border-t border-white/[0.06] pt-7">
      <h2 class="text-[13px] font-medium text-mist-100">Data</h2>
      <p class="mt-1 text-[11.5px] text-mist-500">
        Configuration, credentials and generated keys live here.
      </p>
      <div class="mt-4 flex items-center justify-between gap-4 rounded-2xl border border-white/[0.06] bg-white/[0.02] px-5 py-4">
        <div class="min-w-0">
          <div class="text-[12.5px] text-mist-200">Data directory</div>
          <div class="mt-1 truncate font-mono text-[10.5px] text-mist-500">{dataDir || '—'}</div>
          <p class="mt-1.5 text-[10.5px] text-mist-600">
            Passwords are stored as Argon2id hashes. TLS keys and SSH host keys use file
            permissions restricted to your user.
          </p>
        </div>
        <Button variant="ghost" size="sm" onclick={copyDataDir} disabled={!dataDir}>
          <Icon name="copy" size={13} />
          Copy
        </Button>
      </div>
    </section>

    <section class="mt-8 border-t border-white/[0.06] pt-7 pb-4">
      <h2 class="text-[13px] font-medium text-mist-100">About</h2>
      <div class="mt-3 flex items-center gap-3">
        <div class="flex h-9 w-9 items-center justify-center rounded-xl border border-accent-400/20 bg-accent-400/10 text-accent-300">
          <Icon name="zap" size={17} />
        </div>
        <div>
          <div class="text-[12.5px] text-mist-200">Fransfer {version || '1.0.0'}</div>
          <div class="mt-0.5 text-[11px] text-mist-500">
            FTP, FTPS and SFTP server manager for the desktop.
          </div>
        </div>
      </div>
      <p class="mt-3 max-w-[620px] text-[11px] leading-relaxed text-mist-600">
        Built with Tauri, Rust and Svelte. Designed for Linux (Arch Linux with Hyprland and
        Wayland) with Windows support. The server core is independent of the desktop shell and can
        run headlessly as a systemd user service.
      </p>
    </section>
  </div>
</div>

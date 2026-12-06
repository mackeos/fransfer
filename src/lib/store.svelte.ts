import { api, isTauri } from './api';
import type {
  ActivityEvent,
  AppSettings,
  FolderMapping,
  Overview,
  Route,
  ServerView,
  UserView,
} from './types';
import { throughput } from './throughput.svelte';
import { toasts } from './toast.svelte';

function mix(hex: string, target: string, amount: number): string {
  const parse = (value: string) => {
    const clean = value.replace('#', '');
    return [
      parseInt(clean.slice(0, 2), 16),
      parseInt(clean.slice(2, 4), 16),
      parseInt(clean.slice(4, 6), 16),
    ];
  };
  const source = parse(hex);
  const destination = parse(target);
  const channel = source.map((value, index) =>
    Math.round(value + (destination[index] - value) * amount),
  );
  return `#${channel.map((value) => value.toString(16).padStart(2, '0')).join('')}`;
}

class AppStore {
  servers = $state<ServerView[]>([]);
  users = $state<UserView[]>([]);
  folders = $state<FolderMapping[]>([]);
  settings = $state<AppSettings | null>(null);
  overview = $state<Overview | null>(null);
  route = $state<Route>({ name: 'servers' });
  loaded = $state(false);
  maximized = $state(false);
  version = $state('');
  paletteOpen = $state(false);
  newServerRequested = $state(false);
  readonly isTauri = isTauri;

  async init() {
    try {
      await Promise.all([
        this.refreshServers(),
        this.refreshUsers(),
        this.refreshFolders(),
        this.refreshSettings(),
        this.refreshVersion(),
      ]);
      await this.refreshOverview();
    } catch (error) {
      toasts.error(`Could not load configuration: ${String(error)}`);
    }
    this.loaded = true;
  }

  async refreshServers() {
    this.servers = await api.listServers();
  }

  async refreshUsers() {
    this.users = await api.listUsers();
  }

  async refreshFolders() {
    this.folders = await api.listFolders();
  }

  async refreshSettings() {
    this.settings = await api.getSettings();
    this.applyAccent();
    this.applyUiScale();
    this.applyTransparency();
  }

  async refreshVersion() {
    this.version = await api.getVersion();
  }

  async refreshOverview() {
    const overview = await api.getOverview();
    this.overview = overview;
    this.mergeOverview(overview);
    throughput.ingest(overview);
  }

  applyOverview(overview: Overview) {
    this.overview = overview;
    this.mergeOverview(overview);
    throughput.ingest(overview);
  }

  private mergeOverview(overview: Overview) {
    for (const status of overview.servers) {
      const server = this.servers.find((item) => item.id === status.id);
      if (!server) continue;
      server.state = status.state;
      server.message = status.message;
      server.startedAt = status.startedAt;
      server.uptimeSecs = status.uptimeSecs;
      server.activeConnections = status.activeConnections;
      server.bytesIn = status.bytesIn;
      server.bytesOut = status.bytesOut;
    }
  }

  upsertServer(server: ServerView) {
    const index = this.servers.findIndex((item) => item.id === server.id);
    if (index >= 0) {
      this.servers[index] = server;
    } else {
      this.servers.push(server);
    }
  }

  removeServer(id: string) {
    this.servers = this.servers.filter((server) => server.id !== id);
  }

  server(id?: string | null): ServerView | undefined {
    if (!id) return undefined;
    return this.servers.find((server) => server.id === id);
  }

  navigate(route: Route) {
    this.route = route;
  }

  openPalette() {
    this.paletteOpen = true;
  }

  closePalette() {
    this.paletteOpen = false;
  }

  applyAccent() {
    if (!this.settings) return;
    const accent = this.settings.accent || '#a78bfa';
    const root = document.documentElement;
    root.style.setProperty('--color-accent-300', mix(accent, '#ffffff', 0.32));
    root.style.setProperty('--color-accent-400', accent);
    root.style.setProperty('--color-accent-500', mix(accent, '#000000', 0.18));
  }

  uiScale(): number {
    const scale = this.settings?.uiScale ?? 100;
    return Math.min(130, Math.max(90, scale));
  }

  applyUiScale() {
    document.documentElement.style.fontSize = `${this.uiScale()}%`;
  }

  applyTransparency() {
    // Handled by the reactive class binding in App.svelte.
  }
}

export const app = new AppStore();
export const refreshActivity = async (): Promise<ActivityEvent[]> => api.getActivity(null, 300);

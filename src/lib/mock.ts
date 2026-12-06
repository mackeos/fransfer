import type {
  ActivityEvent,
  AppSettings,
  ConnectionInfo,
  FolderInput,
  FolderMapping,
  Overview,
  ServerInput,
  ServerView,
  TransferRecord,
  UserInput,
  UserView,
} from './types';
import { ALL_PERMISSIONS } from './types';

const now = Date.now();
const hour = 3_600_000;

let servers: ServerView[] = [
  {
    id: 'srv-studio',
    name: 'Studio Share',
    protocol: 'ftp',
    bindAddress: '0.0.0.0',
    port: 2121,
    passivePortStart: 50000,
    passivePortEnd: 50100,
    implicitTls: false,
    tlsCertPath: null,
    tlsKeyPath: null,
    sshHostKeyPath: null,
    maxConnections: 50,
    allowedIps: [],
    autoStart: true,
    createdAt: now - 12 * 24 * hour,
    state: 'running',
    message: null,
    startedAt: now - 3 * hour,
    uptimeSecs: 3 * 3600 + 12 * 60,
    activeConnections: 2,
    bytesIn: 1.42e9,
    bytesOut: 4.87e9,
  },
  {
    id: 'srv-vault',
    name: 'Backup Vault',
    protocol: 'sftp',
    bindAddress: '0.0.0.0',
    port: 2222,
    passivePortStart: null,
    passivePortEnd: null,
    implicitTls: false,
    tlsCertPath: null,
    tlsKeyPath: null,
    sshHostKeyPath: '/home/z/.local/share/fransfer/keys/srv-vault.pem',
    maxConnections: 20,
    allowedIps: [],
    autoStart: true,
    createdAt: now - 30 * 24 * hour,
    state: 'running',
    message: null,
    startedAt: now - 26 * hour,
    uptimeSecs: 26 * 3600,
    activeConnections: 1,
    bytesIn: 8.2e9,
    bytesOut: 1.1e9,
  },
  {
    id: 'srv-drop',
    name: 'Client Drop',
    protocol: 'ftps',
    bindAddress: '127.0.0.1',
    port: 2122,
    passivePortStart: 50110,
    passivePortEnd: 50120,
    implicitTls: true,
    tlsCertPath: '/home/z/.local/share/fransfer/certs/srv-drop/cert.pem',
    tlsKeyPath: '/home/z/.local/share/fransfer/certs/srv-drop/key.pem',
    sshHostKeyPath: null,
    maxConnections: 10,
    allowedIps: ['192.168.1.0/24'],
    autoStart: false,
    createdAt: now - 2 * 24 * hour,
    state: 'stopped',
    message: null,
    startedAt: null,
    uptimeSecs: null,
    activeConnections: 0,
    bytesIn: 0,
    bytesOut: 0,
  },
];

let users: UserView[] = [
  {
    id: 'usr-alex',
    username: 'alex',
    enabled: true,
    permissions: ALL_PERMISSIONS,
    serverIds: ['srv-studio', 'srv-vault'],
    sshPublicKeys: ['ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMockKeyForAlex alex@studio'],
    hasPassword: true,
    createdAt: now - 30 * 24 * hour,
  },
  {
    id: 'usr-client',
    username: 'client',
    enabled: true,
    permissions: 32 | 1 | 2,
    serverIds: ['srv-drop'],
    sshPublicKeys: [],
    hasPassword: true,
    createdAt: now - 2 * 24 * hour,
  },
];

let folders: FolderMapping[] = [
  {
    id: 'fld-studio-root',
    userId: 'usr-alex',
    virtualPath: '/',
    physicalPath: '/home/z/Shares/Studio',
    permissions: ALL_PERMISSIONS,
    createdAt: now - 30 * 24 * hour,
  },
  {
    id: 'fld-studio-projects',
    userId: 'usr-alex',
    virtualPath: '/projects',
    physicalPath: '/home/z/Projects',
    permissions: 32 | 1 | 2,
    createdAt: now - 20 * 24 * hour,
  },
  {
    id: 'fld-drop-root',
    userId: 'usr-client',
    virtualPath: '/',
    physicalPath: '/home/z/Shares/client-drop',
    permissions: 32 | 1 | 2,
    createdAt: now - 2 * 24 * hour,
  },
];

let settings: AppSettings = {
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

let activity: ActivityEvent[] = [
  { id: 12, serverId: 'srv-studio', serverName: 'Studio Share', level: 'info', message: 'user alex logged in from 192.168.1.24', createdAt: now - 2 * 60_000 },
  { id: 11, serverId: 'srv-vault', serverName: 'Backup Vault', level: 'info', message: 'SFTP session opened for alex', createdAt: now - 8 * 60_000 },
  { id: 10, serverId: 'srv-studio', serverName: 'Studio Share', level: 'info', message: 'download of /renders/final_cut.mov completed (1.2 GB)', createdAt: now - 14 * 60_000 },
  { id: 9, serverId: 'srv-drop', serverName: 'Client Drop', level: 'warning', message: 'TLS handshake with 192.168.1.66 failed: certificate expired', createdAt: now - 22 * 60_000 },
  { id: 8, serverId: 'srv-vault', serverName: 'Backup Vault', level: 'info', message: 'user alex authenticated over SSH (public key)', createdAt: now - 26 * 60_000 },
  { id: 7, serverId: 'srv-studio', serverName: 'Studio Share', level: 'info', message: 'FTP server listening on 0.0.0.0:2121', createdAt: now - 3 * hour },
  { id: 6, serverId: 'srv-vault', serverName: 'Backup Vault', level: 'info', message: 'SFTP server listening on 0.0.0.0:2222', createdAt: now - 26 * hour },
  { id: 5, serverId: 'srv-drop', serverName: 'Client Drop', level: 'error', message: 'cannot bind 127.0.0.1:990: address already in use', createdAt: now - 2 * 24 * hour },
  { id: 4, serverId: null, serverName: null, level: 'info', message: 'self-signed TLS certificate generated for Client Drop', createdAt: now - 2 * 24 * hour },
  { id: 3, serverId: 'srv-vault', serverName: 'Backup Vault', level: 'info', message: 'user client denied: not assigned to this server', createdAt: now - 3 * 24 * hour },
  { id: 2, serverId: 'srv-studio', serverName: 'Studio Share', level: 'info', message: 'server stopped by request', createdAt: now - 3 * 24 * hour },
  { id: 1, serverId: null, serverName: null, level: 'info', message: 'Fransfer started', createdAt: now - 30 * 24 * hour },
];

let transfers: TransferRecord[] = [
  { id: 8, serverId: 'srv-studio', serverName: 'Studio Share', username: 'alex', path: '/renders/final_cut.mov', direction: 'download', bytes: 1.21e9, durationMs: 84_000, status: 'complete', createdAt: now - 14 * 60_000 },
  { id: 7, serverId: 'srv-studio', serverName: 'Studio Share', username: 'alex', path: '/audio/mix_v3.wav', direction: 'upload', bytes: 184e6, durationMs: 12_000, status: 'complete', createdAt: now - 31 * 60_000 },
  { id: 6, serverId: 'srv-vault', serverName: 'Backup Vault', username: 'alex', path: '/backups/2026-11-30.tar.zst', direction: 'upload', bytes: 6.4e9, durationMs: 412_000, status: 'complete', createdAt: now - 2 * hour },
  { id: 5, serverId: 'srv-vault', serverName: 'Backup Vault', username: 'alex', path: '/backups/2026-11-29.tar.zst', direction: 'upload', bytes: 6.1e9, durationMs: 398_000, status: 'complete', createdAt: now - 26 * hour },
  { id: 4, serverId: 'srv-studio', serverName: 'Studio Share', username: 'alex', path: '/renders/preview.mp4', direction: 'download', bytes: 96e6, durationMs: 7_200, status: 'complete', createdAt: now - 4 * hour },
  { id: 3, serverId: 'srv-drop', serverName: 'Client Drop', username: 'client', path: '/assets/logo_final.svg', direction: 'upload', bytes: 48_200, durationMs: 900, status: 'complete', createdAt: now - 6 * hour },
  { id: 2, serverId: 'srv-studio', serverName: 'Studio Share', username: 'alex', path: '/renders/broken.mov', direction: 'download', bytes: 12e6, durationMs: 2_400, status: 'failed', createdAt: now - 9 * hour },
  { id: 1, serverId: 'srv-vault', serverName: 'Backup Vault', username: 'alex', path: '/backups/2026-11-28.tar.zst', direction: 'upload', bytes: 5.9e9, durationMs: 371_000, status: 'complete', createdAt: now - 50 * hour },
];

const connections: ConnectionInfo[] = [
  {
    id: 42,
    serverId: 'srv-studio',
    serverName: 'Studio Share',
    protocol: 'ftp',
    remoteAddr: '192.168.1.24:51422',
    username: 'alex',
    connectedAt: now - 12 * 60_000,
    bytesIn: 184e6,
    bytesOut: 1.21e9,
    state: 'authenticated',
  },
  {
    id: 43,
    serverId: 'srv-vault',
    serverName: 'Backup Vault',
    protocol: 'sftp',
    remoteAddr: '10.0.0.8:40211',
    username: 'alex',
    connectedAt: now - 8 * 60_000,
    bytesIn: 0,
    bytesOut: 42e6,
    state: 'sftp',
  },
];

function simulateTraffic(): void {
  for (const server of servers) {
    if (server.state !== 'running') continue;
    const active = Math.random() > 0.22;
    server.bytesIn += active ? Math.round(160_000 + Math.random() * 820_000) : 0;
    server.bytesOut += active ? Math.round(420_000 + Math.random() * 1_900_000) : 0;
    server.uptimeSecs = (server.uptimeSecs ?? 0) + 1;
  }
}

function overview(): Overview {
  simulateTraffic();
  return {
    servers: servers.map((server) => ({
      id: server.id,
      state: server.state,
      message: server.message,
      startedAt: server.startedAt,
      uptimeSecs: server.uptimeSecs,
      activeConnections: server.activeConnections,
      bytesIn: server.bytesIn,
      bytesOut: server.bytesOut,
    })),
    connections: [...connections],
    totals: {
      bytesIn: servers.reduce((sum, server) => sum + server.bytesIn, 0),
      bytesOut: servers.reduce((sum, server) => sum + server.bytesOut, 0),
      activeConnections: connections.length,
      transfers: 128,
    },
    generatedAt: Date.now(),
  };
}

function serverFromInput(input: ServerInput): ServerView {
  const created = Date.now();
  return {
    id: `srv-${created}`,
    name: input.name.trim(),
    protocol: input.protocol,
    bindAddress: input.bindAddress,
    port: input.port,
    passivePortStart: input.passivePortStart ?? null,
    passivePortEnd: input.passivePortEnd ?? null,
    implicitTls: input.implicitTls ?? false,
    tlsCertPath:
      input.protocol === 'ftps'
        ? `/home/z/.local/share/fransfer/certs/srv-${created}/cert.pem`
        : null,
    tlsKeyPath:
      input.protocol === 'ftps'
        ? `/home/z/.local/share/fransfer/certs/srv-${created}/key.pem`
        : null,
    sshHostKeyPath:
      input.protocol === 'sftp'
        ? `/home/z/.local/share/fransfer/keys/srv-${created}.pem`
        : null,
    maxConnections: input.maxConnections ?? 50,
    allowedIps: input.allowedIps ?? [],
    autoStart: input.autoStart ?? false,
    createdAt: created,
    state: input.autoStart ? 'running' : 'stopped',
    message: null,
    startedAt: input.autoStart ? created : null,
    uptimeSecs: input.autoStart ? 0 : null,
    activeConnections: 0,
    bytesIn: 0,
    bytesOut: 0,
  };
}

export async function mockCall<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  const id = args?.id as string | undefined;
  switch (command) {
    case 'list_servers':
      return [...servers] as T;
    case 'get_server': {
      const server = servers.find((item) => item.id === id);
      if (!server) throw new Error('server not found');
      return { ...server } as T;
    }
    case 'create_server': {
      const server = serverFromInput(args?.input as ServerInput);
      servers.push(server);
      return { ...server } as T;
    }
    case 'update_server': {
      const index = servers.findIndex((item) => item.id === id);
      if (index < 0) throw new Error('server not found');
      const input = args?.input as ServerInput;
      servers[index] = {
        ...servers[index],
        ...serverFromInput({ ...input, autoStart: input.autoStart ?? servers[index].autoStart }),
        id: servers[index].id,
        createdAt: servers[index].createdAt,
        state: servers[index].state,
        startedAt: servers[index].startedAt,
        uptimeSecs: servers[index].uptimeSecs,
        activeConnections: servers[index].activeConnections,
        bytesIn: servers[index].bytesIn,
        bytesOut: servers[index].bytesOut,
      };
      return { ...servers[index] } as T;
    }
    case 'delete_server':
      servers = servers.filter((item) => item.id !== id);
      return undefined as T;
    case 'start_server': {
      const server = servers.find((item) => item.id === id);
      if (!server) throw new Error('server not found');
      server.state = 'running';
      server.startedAt = Date.now();
      server.uptimeSecs = 0;
      return { ...server } as T;
    }
    case 'stop_server': {
      const server = servers.find((item) => item.id === id);
      if (!server) throw new Error('server not found');
      server.state = 'stopped';
      server.startedAt = null;
      server.uptimeSecs = null;
      server.activeConnections = 0;
      return { ...server } as T;
    }
    case 'restart_server': {
      const server = servers.find((item) => item.id === id);
      if (!server) throw new Error('server not found');
      server.state = 'running';
      server.startedAt = Date.now();
      server.uptimeSecs = 0;
      return { ...server } as T;
    }
    case 'generate_certificate':
    case 'generate_host_key': {
      const server = servers.find((item) => item.id === id);
      if (!server) throw new Error('server not found');
      return { ...server } as T;
    }
    case 'list_users':
      return [...users] as T;
    case 'create_user': {
      const input = args?.input as UserInput;
      const user: UserView = {
        id: `usr-${Date.now()}`,
        username: input.username,
        enabled: input.enabled,
        permissions: input.permissions,
        serverIds: input.serverIds,
        sshPublicKeys: input.sshPublicKeys,
        hasPassword: Boolean(input.password),
        createdAt: Date.now(),
      };
      users.push(user);
      return { ...user } as T;
    }
    case 'update_user': {
      const index = users.findIndex((item) => item.id === id);
      if (index < 0) throw new Error('user not found');
      const input = args?.input as UserInput;
      users[index] = {
        ...users[index],
        username: input.username,
        enabled: input.enabled,
        permissions: input.permissions,
        serverIds: input.serverIds,
        sshPublicKeys: input.sshPublicKeys,
        hasPassword: input.password ? true : users[index].hasPassword,
      };
      return { ...users[index] } as T;
    }
    case 'delete_user':
      users = users.filter((item) => item.id !== id);
      folders = folders.filter((folder) => folder.userId !== id);
      return undefined as T;
    case 'list_folders':
      return [...folders] as T;
    case 'save_folder': {
      const input = args?.input as FolderInput;
      if (input.id) {
        const index = folders.findIndex((item) => item.id === input.id);
        if (index < 0) throw new Error('folder not found');
        folders[index] = {
          ...folders[index],
          userId: input.userId,
          virtualPath: input.virtualPath || '/',
          physicalPath: input.physicalPath,
          permissions: input.permissions,
        };
        return { ...folders[index] } as T;
      }
      const folder: FolderMapping = {
        id: `fld-${Date.now()}`,
        userId: input.userId,
        virtualPath: input.virtualPath || '/',
        physicalPath: input.physicalPath,
        permissions: input.permissions,
        createdAt: Date.now(),
      };
      folders.push(folder);
      return { ...folder } as T;
    }
    case 'delete_folder':
      folders = folders.filter((item) => item.id !== id);
      return undefined as T;
    case 'get_settings':
      return { ...settings } as T;
    case 'save_settings':
      settings = { ...(args?.settings as AppSettings) };
      return { ...settings } as T;
    case 'get_activity': {
      const serverId = args?.serverId as string | null | undefined;
      const limit = (args?.limit as number | undefined) ?? 300;
      const list = serverId ? activity.filter((item) => item.serverId === serverId) : activity;
      return list.slice(0, limit) as T;
    }
    case 'clear_activity': {
      const serverId = args?.serverId as string | null | undefined;
      activity = serverId ? activity.filter((item) => item.serverId !== serverId) : [];
      return undefined as T;
    }
    case 'get_transfers': {
      const serverId = args?.serverId as string | null | undefined;
      const limit = (args?.limit as number | undefined) ?? 100;
      const list = serverId ? transfers.filter((item) => item.serverId === serverId) : transfers;
      return list.slice(0, limit) as T;
    }
    case 'clear_transfers': {
      const serverId = args?.serverId as string | null | undefined;
      transfers = serverId ? transfers.filter((item) => item.serverId !== serverId) : [];
      return undefined as T;
    }
    case 'get_connections':
      return [...connections] as T;
    case 'get_overview':
      return overview() as T;
    case 'get_data_dir':
      return '/home/z/.local/share/fransfer' as T;
    case 'get_version':
      return '1.2.0' as T;
    case 'send_test_notification':
      return undefined as T;
    case 'export_config':
      return (servers.length + users.length + folders.length) as T;
    case 'import_config':
      return { servers: 3, users: 2, folders: 3 } as T;
    case 'export_activity': {
      const serverId = args?.serverId as string | null | undefined;
      return (serverId
        ? activity.filter((item) => item.serverId === serverId)
        : activity
      ).length as T;
    }
    case 'get_systemd_status':
      return 'enabled' as T;
    case 'install_systemd_service':
      return 'systemd user service installed at ~/.config/systemd/user/fransfer.service' as T;
    case 'remove_systemd_service':
      return 'systemd user service removed' as T;
    default:
      throw new Error(`mock handler not implemented: ${command}`);
  }
}

export type Protocol = 'ftp' | 'ftps' | 'sftp';
export type ServerState = 'stopped' | 'starting' | 'running' | 'error';
export type LogLevel = 'info' | 'warning' | 'error';
export type TransferStatus = 'complete' | 'failed';
export type CloseAction = 'hideToTray' | 'exit';
export type MinimizeAction = 'hideToTray' | 'minimize';
export type BackgroundTheme = 'graphite' | 'charcoal' | 'obsidian' | 'midnight' | 'plum';

export const BACKGROUNDS: { id: BackgroundTheme; label: string; hint: string }[] = [
  { id: 'graphite', label: 'Graphite', hint: 'The default quiet dark grey' },
  { id: 'charcoal', label: 'Charcoal', hint: 'A softer, warmer grey' },
  { id: 'obsidian', label: 'Obsidian', hint: 'The deepest black' },
  { id: 'midnight', label: 'Midnight', hint: 'A blue-tinted night shade' },
  { id: 'plum', label: 'Plum', hint: 'A violet-tinted shade that follows the accent' },
];

export const UI_SCALES = [90, 100, 110, 120, 130] as const;

export interface ServerView {
  id: string;
  name: string;
  protocol: Protocol;
  bindAddress: string;
  port: number;
  passivePortStart: number | null;
  passivePortEnd: number | null;
  implicitTls: boolean;
  tlsCertPath: string | null;
  tlsKeyPath: string | null;
  sshHostKeyPath: string | null;
  maxConnections: number;
  allowedIps: string[];
  autoStart: boolean;
  createdAt: number;
  state: ServerState;
  message: string | null;
  startedAt: number | null;
  uptimeSecs: number | null;
  activeConnections: number;
  bytesIn: number;
  bytesOut: number;
}

export interface ServerRuntimeStatus {
  id: string;
  state: ServerState;
  message: string | null;
  startedAt: number | null;
  uptimeSecs: number | null;
  activeConnections: number;
  bytesIn: number;
  bytesOut: number;
}

export interface ServerInput {
  name: string;
  protocol: Protocol;
  bindAddress: string;
  port: number;
  passivePortStart?: number | null;
  passivePortEnd?: number | null;
  implicitTls?: boolean;
  maxConnections?: number;
  allowedIps?: string[];
  autoStart?: boolean;
}

export interface UserView {
  id: string;
  username: string;
  enabled: boolean;
  permissions: number;
  serverIds: string[];
  sshPublicKeys: string[];
  hasPassword: boolean;
  createdAt: number;
}

export interface UserInput {
  username: string;
  password?: string | null;
  sshPublicKeys: string[];
  permissions: number;
  enabled: boolean;
  serverIds: string[];
}

export interface FolderMapping {
  id: string;
  userId: string;
  virtualPath: string;
  physicalPath: string;
  permissions: number;
  createdAt: number;
}

export interface FolderInput {
  id?: string | null;
  userId: string;
  virtualPath: string;
  physicalPath: string;
  permissions: number;
}

export interface AppSettings {
  closeAction: CloseAction;
  minimizeAction: MinimizeAction;
  launchAtLogin: boolean;
  startServersOnLaunch: boolean;
  reduceTransparency: boolean;
  accent: string;
  background: BackgroundTheme;
  uiScale: number;
  notifyServerEvents: boolean;
  notifySignins: boolean;
  notifyFailures: boolean;
  notifyTransfers: boolean;
}

export interface ActivityEvent {
  id: number;
  serverId: string | null;
  serverName: string | null;
  level: LogLevel;
  message: string;
  createdAt: number;
}

export interface TransferRecord {
  id: number;
  serverId: string | null;
  serverName: string | null;
  username: string | null;
  path: string;
  direction: 'upload' | 'download';
  bytes: number;
  durationMs: number;
  status: TransferStatus;
  createdAt: number;
}

export interface ConnectionInfo {
  id: number;
  serverId: string;
  serverName: string;
  protocol: Protocol;
  remoteAddr: string;
  username: string | null;
  connectedAt: number;
  bytesIn: number;
  bytesOut: number;
  state: string;
}

export interface Totals {
  bytesIn: number;
  bytesOut: number;
  activeConnections: number;
  transfers: number;
}

export interface ImportSummary {
  servers: number;
  users: number;
  folders: number;
}

export interface Overview {
  servers: ServerRuntimeStatus[];
  connections: ConnectionInfo[];
  totals: Totals;
  generatedAt: number;
}

export type Route =
  | { name: 'servers' }
  | { name: 'server'; serverId: string }
  | { name: 'activity'; serverId?: string }
  | { name: 'settings' };

export const PERMISSIONS = [
  { bit: 32, label: 'List folders', hint: 'Browse directory contents' },
  { bit: 1, label: 'Download', hint: 'Read and retrieve files' },
  { bit: 2, label: 'Upload', hint: 'Write and overwrite files' },
  { bit: 4, label: 'Delete', hint: 'Remove files and folders' },
  { bit: 8, label: 'Rename', hint: 'Move and rename items' },
  { bit: 16, label: 'Create folders', hint: 'Make new directories' },
] as const;

export const ALL_PERMISSIONS = PERMISSIONS.reduce((acc, item) => acc | item.bit, 0);

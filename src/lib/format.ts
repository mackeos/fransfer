import { PERMISSIONS, type Protocol, type ServerView } from './types';

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB'];
  const exponent = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / 1024 ** exponent;
  const digits = value >= 100 || exponent === 0 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(digits)} ${units[exponent]}`;
}

export function formatUptime(seconds: number | null): string {
  if (!seconds || seconds <= 0) return '—';
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${minutes}m`;
  if (minutes > 0) return `${minutes}m ${Math.floor(seconds % 60)}s`;
  return `${Math.floor(seconds)}s`;
}

export function formatDuration(ms: number): string {
  if (ms < 1000) return `${Math.max(0, Math.round(ms))} ms`;
  if (ms < 60_000) return `${(ms / 1000).toFixed(ms < 10_000 ? 1 : 0)} s`;
  return `${Math.floor(ms / 60_000)}m ${Math.round((ms % 60_000) / 1000)}s`;
}

export function formatClock(timestamp: number): string {
  return new Intl.DateTimeFormat(undefined, {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
  }).format(timestamp);
}

export function formatDateTime(timestamp: number): string {
  return new Intl.DateTimeFormat(undefined, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  }).format(timestamp);
}

export function timeAgo(timestamp: number): string {
  const delta = Math.max(0, Date.now() - timestamp) / 1000;
  if (delta < 5) return 'just now';
  if (delta < 60) return `${Math.floor(delta)}s ago`;
  if (delta < 3600) return `${Math.floor(delta / 60)}m ago`;
  if (delta < 86400) return `${Math.floor(delta / 3600)}h ago`;
  return `${Math.floor(delta / 86400)}d ago`;
}

export function protocolLabel(protocol: Protocol): string {
  return protocol.toUpperCase();
}

export function defaultPort(protocol: Protocol): number {
  if (protocol === 'sftp') return 2222;
  return 2121;
}

export function endpoint(server: {
  protocol: Protocol;
  bindAddress: string;
  port: number;
}): string {
  const host =
    server.bindAddress === '0.0.0.0' || server.bindAddress === '::' || server.bindAddress === '[::]'
      ? 'localhost'
      : server.bindAddress;
  const displayHost = host.includes(':') ? `[${host}]` : host;
  return `${server.protocol}://${displayHost}:${server.port}`;
}

export function permissionNames(bits: number): string[] {
  return PERMISSIONS.filter((item) => (bits & item.bit) !== 0).map((item) => item.label);
}

export function permissionSummary(bits: number): string {
  const names = permissionNames(bits);
  if (names.length === 0) return 'No access';
  if (names.length === PERMISSIONS.length) return 'Full access';
  if (names.length <= 2) return names.join(' · ');
  return `${names[0]} +${names.length - 1}`;
}

export function initials(name: string): string {
  return name
    .split(/[\s_-]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? '')
    .join('');
}

export function serverStatus(server: ServerView): {
  label: string;
  tone: 'ok' | 'warn' | 'danger' | 'muted';
} {
  switch (server.state) {
    case 'running':
      return { label: 'Running', tone: 'ok' };
    case 'starting':
      return { label: 'Starting', tone: 'warn' };
    case 'error':
      return { label: 'Error', tone: 'danger' };
    default:
      return { label: 'Stopped', tone: 'muted' };
  }
}

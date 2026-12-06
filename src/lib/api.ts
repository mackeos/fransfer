import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import {
  mockCall,
} from './mock';
import type {
  ActivityEvent,
  AppSettings,
  ConnectionInfo,
  FolderInput,
  FolderMapping,
  ImportSummary,
  Overview,
  ServerInput,
  ServerView,
  TransferRecord,
  UserInput,
  UserView,
} from './types';

export const isTauri =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export async function openExternal(url: string): Promise<void> {
  if (!isTauri) {
    window.open(url, '_blank', 'noopener,noreferrer');
    return;
  }
  await openUrl(url);
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri) {
    return mockCall<T>(command, args);
  }
  return invoke<T>(command, args);
}

export const api = {
  listServers: () => call<ServerView[]>('list_servers'),
  getServer: (id: string) => call<ServerView>('get_server', { id }),
  createServer: (input: ServerInput) => call<ServerView>('create_server', { input }),
  updateServer: (id: string, input: ServerInput) =>
    call<ServerView>('update_server', { id, input }),
  deleteServer: (id: string) => call<void>('delete_server', { id }),
  startServer: (id: string) => call<ServerView>('start_server', { id }),
  stopServer: (id: string) => call<ServerView>('stop_server', { id }),
  restartServer: (id: string) => call<ServerView>('restart_server', { id }),

  listUsers: () => call<UserView[]>('list_users'),
  createUser: (input: UserInput) => call<UserView>('create_user', { input }),
  updateUser: (id: string, input: UserInput) =>
    call<UserView>('update_user', { id, input }),
  deleteUser: (id: string) => call<void>('delete_user', { id }),

  listFolders: () => call<FolderMapping[]>('list_folders'),
  saveFolder: (input: FolderInput) => call<FolderMapping>('save_folder', { input }),
  deleteFolder: (id: string) => call<void>('delete_folder', { id }),

  getSettings: () => call<AppSettings>('get_settings'),
  saveSettings: (settings: AppSettings) =>
    call<AppSettings>('save_settings', { settings }),

  getActivity: (serverId?: string | null, limit = 300) =>
    call<ActivityEvent[]>('get_activity', { serverId: serverId ?? null, limit }),
  clearActivity: (serverId?: string | null) =>
    call<void>('clear_activity', { serverId: serverId ?? null }),
  getTransfers: (serverId?: string | null, limit = 100) =>
    call<TransferRecord[]>('get_transfers', { serverId: serverId ?? null, limit }),
  clearTransfers: (serverId?: string | null) =>
    call<void>('clear_transfers', { serverId: serverId ?? null }),
  getConnections: () => call<ConnectionInfo[]>('get_connections'),
  getOverview: () => call<Overview>('get_overview'),

  getDataDir: () => call<string>('get_data_dir'),
  getVersion: () => call<string>('get_version'),
  generateCertificate: (id: string) => call<ServerView>('generate_certificate', { id }),
  generateHostKey: (id: string) => call<ServerView>('generate_host_key', { id }),

  installSystemdService: () => call<string>('install_systemd_service'),
  removeSystemdService: () => call<string>('remove_systemd_service'),
  getSystemdStatus: () => call<string>('get_systemd_status'),

  sendTestNotification: () => call<void>('send_test_notification'),
  exportActivity: (serverId: string | null, path: string) =>
    call<number>('export_activity', { serverId: serverId ?? null, path }),
  exportConfig: (path: string) => call<number>('export_config', { path }),
  importConfig: (path: string) => call<ImportSummary>('import_config', { path }),
};

# Architecture

## Overview

```mermaid
flowchart LR
  UI[Svelte 5 UI] -->|invoke commands| Shell[Tauri 2 shell]
  Shell -->|events every second| UI
  Shell --> Manager[ServerManager]
  Manager --> FTP[FTP / FTPS server]
  Manager --> SFTP[SFTP server]
  FTP --> VFS[Virtual filesystem]
  SFTP --> VFS
  VFS --> FS[(Physical directories)]
  FTP --> DB[(SQLite)]
  SFTP --> DB
  Manager --> DB
  Shell --> Tray[System tray]
  Shell --> Autostart[OS autostart]
  Shell --> Systemd[systemd user service]
```

The desktop shell is a thin orchestration layer. All protocol, filesystem, authentication and
configuration logic lives in `server-core`, a plain Rust crate with no Tauri dependency.

## Crate layout

### `server-core`

| Module | Responsibility |
| --- | --- |
| `models.rs` | Shared data types and permission bitflags. |
| `store.rs` | SQLite schema, migrations, CRUD, settings, activity and transfer history. |
| `auth.rs` | Argon2id password hashing, OpenSSH public key parsing and validation. |
| `vfs.rs` | Virtual path normalization, mapping, canonicalization, permission intersection, directory listing with virtual overlays. |
| `tls.rs` | rustls server configuration and self-signed certificate generation. |
| `ftp.rs` | Passive-only FTP server with explicit and implicit TLS, LIST/MLSD/NLST, RETR/STOR/APPE, REST, SIZE/MDTM, IP policy and connection limits. |
| `sftp.rs` | russh SSH server, password/public-key authentication, SFTP subsystem handler with per-request permission checks. |
| `manager.rs` | Binds listeners, starts/stops protocol tasks, tracks runtime status, generates TLS/SSH material, restarts servers. |
| `metrics.rs` | Live connection registry, per-server byte counters, activity ring buffer, transfer records. |
| `headless.rs` | Headless entry point used by `fransfer-server` and `fransfer --headless`. |
| `paths.rs` | Platform data and config directories. |

### `src-tauri`

| Module | Responsibility |
| --- | --- |
| `state.rs` | Shared `AppState`: store, metrics, manager, data directory. |
| `commands.rs` | Typed Tauri commands and validation for servers, users, folders, settings, monitoring and service management. |
| `tray.rs` | System tray menu, left-click window toggle, show/hide behavior. |
| `autostart.rs` | Syncs the "launch at login" setting with the OS startup mechanism. |
| `systemd.rs` | Installs/removes a systemd **user** service and reports its status. |
| `monitor.rs` | Emits a `monitor://snapshot` event once per second with connections and totals. |
| `lib.rs` | Tauri setup, plugin registration, close/minimize behavior, startup orchestration. |

### `src`

Svelte 5 + TypeScript + Tailwind CSS 4. The UI uses a small rune-based store (`store.svelte.ts`)
and typed `invoke` wrappers (`api.ts`). Outside Tauri (for example `npm run dev` in a browser),
`api.ts` falls back to an in-memory mock so the interface can be previewed without a backend.

## Data model

```text
servers
  id, name, protocol, bind_address, port
  passive_start/end, implicit_tls
  tls_cert_path, tls_key_path, ssh_host_key_path
  max_connections, allowed_ips (JSON), auto_start, created_at

users
  id, username, password_hash, ssh_public_keys (JSON)
  permissions (bitmask), enabled, server_ids (JSON), created_at

folders
  id, user_id, virtual_path, physical_path
  permissions (bitmask), created_at
  UNIQUE(user_id, virtual_path)

settings
  key = 'app', value = JSON(AppSettings)

activity
  id, server_id, server_name, level, message, created_at

transfers
  id, server_id, server_name, username, path, direction
  bytes, duration_ms, status, created_at
```

Passwords are Argon2id PHC strings. The `password_hash` column is never serialized to the UI;
`UserView` exposes only `has_password`.

## Permission model

`Permission` is a bitmask:

| Bit | Name | Meaning |
| --- | --- | --- |
| 1 | READ | Retrieve/download files |
| 2 | WRITE | Upload/overwrite files |
| 4 | DELETE | Delete files and directories |
| 8 | RENAME | Rename/move |
| 16 | MKDIR | Create directories |
| 32 | LIST | Browse directory contents |

The effective permission for an operation is:

```text
user.permissions & folder_mapping.permissions
```

A mapping can only reduce what the account may do. `vfs::Resolved::require` enforces the check
at every call site.

## Filesystem isolation

1. Normalize the virtual path: collapse `.` and `..`, reject null bytes and backslashes.
2. Find the longest mapping whose virtual prefix matches on a path-component boundary.
3. Join the remainder onto the canonical physical root.
4. If the target exists, canonicalize it and require `starts_with(root)`.
5. If it does not exist, canonicalize the nearest existing ancestor, check the boundary, then
   append the remaining components.
6. For listings, overlay mappings mounted directly under the current virtual directory.

This prevents `..` traversal and symlink escapes. A symlink that points outside the root is
rejected rather than followed.

## Server lifecycle

`ServerManager::start` performs, in order:

1. Mark the server `Starting`.
2. Ensure TLS material (FTPS) or an SSH host key (SFTP), generating and persisting it if needed.
3. Bind the TCP listener. Binding happens before spawning so errors are reported synchronously.
4. Build the TLS acceptor or load the host key.
5. Spawn the protocol task with a `CancellationToken`.
6. Record `Running` and the start timestamp.

`stop` cancels the token, waits up to three seconds for a graceful shutdown, then aborts the
task. `restart` stops and starts from the persisted configuration. Unexpected task termination
is recorded as `Error` with the message shown in the UI.

## Background operation

There are three distinct levels:

| Level | Mechanism | Scope |
| --- | --- | --- |
| Window hidden | Tauri close/minimize interception | Servers keep running in the desktop process |
| Launch at login | `tauri-plugin-autostart` (XDG autostart on Linux, user startup on Windows) | App starts hidden; servers with auto-start start |
| systemd user service | `fransfer-server` or `fransfer --headless` | Servers keep running without the desktop process |
| systemd system service (manual) | Same binary with `User=`/`Group=` | Optional machine-wide service, documented in the README |

The systemd adapter is Linux-only and guarded by runtime checks. It writes
`~/.config/systemd/user/fransfer.service`, runs `daemon-reload`, then `enable --now`. No root
privileges are required. The generated unit uses `Restart=on-failure`.

## IPC surface

Commands are registered in `src-tauri/src/lib.rs` and implemented in `commands.rs`. The frontend
calls them through `src/lib/api.ts` with camelCase argument names.

Monitoring uses one event:

```text
monitor://snapshot  ->  Overview { servers, connections, totals, generatedAt }
```

The event is emitted once per second by `monitor.rs`. The UI also polls activity and transfer
history when the corresponding page is open, because those lists are persisted and can be
filtered per server.

## Platform adapters

- **Window controls**: custom title bar; `decorations: false`, `transparent: true` on Linux.
- **Transparency**: `backdrop-filter` where WebKitGTK supports it; the "Reduce transparency"
  setting switches to a solid background.
- **Autostart**: Tauri plugin; the app is launched with `--hidden` so it starts in the tray.
- **System service**: systemd user service on Linux; Windows uses the user startup mechanism.
- **Permissions**: `0600` on TLS keys and SSH host keys via `std::os::unix::fs::PermissionsExt`
  under `#[cfg(unix)]`.

## Testing

- Unit tests: path normalization, mapping, symlink escapes, IP policy, FTP command parsing.
- Integration tests (`server-core/tests/integration.rs`): start a real server through
  `ServerManager` and exercise it with:
  - a raw FTP client: login, PASV, LIST, RETR, STOR, QUIT;
  - an explicit FTPS client: AUTH TLS, PBSZ, PROT P, TLS-protected LIST;
  - a russh SFTP client: password auth, subsystem negotiation, read directory, read and write.

The integration tests bind `127.0.0.1` on fixed high ports and use temporary directories, so
they are safe to run in CI.

# Fransfer

A minimalist desktop application for running FTP, FTPS and SFTP servers on your own machine.

![Fransfer screenshot](docs/screenshot.png)

Fransfer is built around one idea: running a file server should feel as quiet and native as
opening a well-designed desktop app. No admin panels, no dashboard clutter, no terminal
witchcraft. Create a server, assign users and folders, and share files.

The Rust server core is independent of the desktop shell. It can run headlessly as a systemd
user service on Linux, or as a background process on Windows.

## Highlights

- **Three protocols**: FTP, explicit FTPS (AUTH TLS) and implicit FTPS, plus SFTP over SSH.
- **Multiple servers**: independent ports, bind addresses, passive ranges and limits.
- **Accounts and permissions**: password and SSH public key authentication, per-account
  permissions, per-folder permissions and per-server access.
- **Virtual folders**: map any physical directory to a virtual path for a user, with strict
  filesystem isolation and symlink escape prevention.
- **Security first**: Argon2id password hashes, self-signed TLS certificates, Ed25519 SSH host
  keys, IP allowlists, connection limits, no active mode, SFTP-only SSH subsystem.
- **Live monitoring**: active connections, traffic counters, per-second throughput sparklines,
  transfer history, searchable activity log and per-server status.
- **Fast control**: a Ctrl+K command palette for jumping to servers, starting and stopping
  listeners, restarting, and opening settings without leaving the keyboard.
- **Desktop notifications**: opt-in alerts for server lifecycle events, successful sign-ins,
  failed sign-ins and transfer failures.
- **Portable configuration**: export and import a JSON backup of servers, users and folder
  mappings, with password hashes included for a complete restore.
- **Log export**: search the activity stream, filter by level and export CSV from Activity or a
  server's Logs tab.
- **Update checker**: the About panel checks GitHub Releases and deep-links to the latest
  release when a newer version is published.
- **Background operation**: close to tray, minimize to tray, launch at login, start servers on
  launch, and a systemd user service that keeps servers running without the window.
- **Zen-inspired interface**: dark-first, frameless window with custom controls, translucent
  surfaces, subtle borders, one accent color and no visual noise.
- **Personal appearance**: pick your accent color (presets or any hex), choose a window
  background tint (Graphite, Charcoal, Obsidian, Midnight or Plum), and scale text from 90%
  to 130% if the default type feels small.

## Design

The interface takes its cues from Zen Browser: extremely restrained, spacious and dark. It uses
a custom title bar with minimal window controls, a narrow navigation rail, hairline borders and
a single accent color. There are no card grids or admin-panel widgets; information is grouped
into quiet panels and rows.

On Linux the window can be transparent with a blurred backdrop where the compositor supports it
(Arch Linux with Hyprland and Wayland is the primary target). The background tint is chosen in
**Settings > Appearance > Background**; enabling **Reduce transparency** uses the solid version
of the same tint.

## Architecture

```text
fransfer/
├── server-core/          Rust crate, no desktop dependencies
│   ├── src/ftp.rs        FTP + explicit/implicit FTPS server
│   ├── src/sftp.rs       SSH + SFTP server (russh)
│   ├── src/vfs.rs        Virtual filesystem, permissions, isolation
│   ├── src/store.rs      SQLite configuration and history
│   ├── src/manager.rs    Server lifecycle and runtime status
│   ├── src/metrics.rs    Connections, traffic, activity
│   └── src/bin/fransfer-server.rs   Headless entry point
├── src-tauri/            Tauri 2 desktop shell
│   ├── src/commands.rs   Typed IPC commands
│   ├── src/tray.rs       System tray and window controls
│   ├── src/systemd.rs    systemd user service integration
│   └── src/lib.rs        App setup, autostart, close behavior
└── src/                  Svelte 5 + TypeScript frontend
```

The server core is deliberately independent of Tauri. `server-core` can be embedded in another
process, run as the `fransfer-server` binary, or started by the systemd user service. The desktop
shell only orchestrates it and renders state.

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the full module map, data flow and
background-service design, and [SECURITY.md](SECURITY.md) for the threat model.

## Getting started

### Prerequisites

- Node.js 22 or newer
- Rust 1.85 or newer (stable)
- Tauri 2 platform requirements

Linux (Debian/Ubuntu):

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev \
  javascriptcoregtk-4.1-dev librsvg2-dev libxdo-dev build-essential
```

Arch Linux:

```bash
sudo pacman -S webkit2gtk-4.1 gtk3 libsoup3 javascriptcoregtk-4.1 \
  librsvg libxdo base-devel
```

Windows 10/11 requires WebView2 (included in current Windows installations).

### Run in development

```bash
npm install
npm run tauri dev
```

### Build a package

```bash
npm run tauri build
```

This produces a `.deb`, `.AppImage` and `.rpm` on Linux, and an `NSIS`/`MSI` installer on
Windows. The bundled binary is `fransfer`; the headless server binary is
`server-core/src/bin/fransfer-server.rs`.

### Verify

```bash
npm run check                              # Svelte + TypeScript
cargo test -p fransfer-core                # unit tests
cargo test -p fransfer-core --test integration   # real FTP/FTPS/SFTP clients
cargo check -p fransfer                    # desktop shell type-check
```

## Headless and background operation

Fransfer distinguishes two things that are often conflated:

- **Application startup** — whether Fransfer launches when you log in (Settings > Launch Fransfer
  at login).
- **Server startup** — whether individual servers start automatically when Fransfer starts (the
  "Start automatically" option on each server).

The desktop app keeps servers running when the window is hidden or closed to the tray. For a
server that survives logout and does not need the desktop window, install the systemd user
service from **Settings > Background service**. It runs `fransfer-server` (or `fransfer
--headless`) as your user, with no root privileges, and starts every server marked "Start
automatically".

Manual headless run:

```bash
cargo run -p fransfer-core --bin fransfer-server -- \
  --data-dir "$HOME/.local/share/fransfer"
```

Manual systemd unit (what the settings page installs):

```ini
[Unit]
Description=Fransfer file servers
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
ExecStart=/path/to/fransfer-server --data-dir "/home/you/.local/share/fransfer"
Restart=on-failure
RestartSec=3

[Install]
WantedBy=default.target
```

Then:

```bash
systemctl --user daemon-reload
systemctl --user enable --now fransfer.service
```

### System-wide service (optional)

The desktop app installs a **user** service, which is enough for personal servers and needs no
administrator rights. If you need a machine-wide service, install the same unit manually with
`User=` and `Group=` set to the account that owns the shares:

```ini
[Unit]
Description=Fransfer file servers
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=youruser
Group=youruser
Environment=HOME=/home/youruser
ExecStart=/usr/local/bin/fransfer-server --data-dir /home/youruser/.local/share/fransfer
Restart=on-failure
RestartSec=3

[Install]
WantedBy=multi-user.target
```

```bash
sudo cp fransfer.service /etc/systemd/system/fransfer.service
sudo systemctl daemon-reload
sudo systemctl enable --now fransfer.service
```

On Windows, the same settings page uses the current user's startup mechanism (no administrator
rights required). The app also accepts `--hidden` to start minimized to the tray.

## Data and secrets

- Linux data directory: `~/.local/share/fransfer`
- Windows data directory: `%APPDATA%\fransfer`
- Configuration and history: `fransfer.db` (SQLite)
- TLS certificates and private keys: `certs/<server-id>/`
- SSH host keys: `keys/<server-id>.pem`

Passwords are stored as Argon2id hashes, never as plaintext. TLS private keys and SSH host keys
are written with `0600` permissions and are only referenced by path from the database. Shared
files are never modified by Fransfer beyond the operations explicitly permitted for a user.

## Default ports

Personal servers do not need administrator privileges. Fransfer defaults to **2121** for FTP and
FTPS and **2222** for SFTP. If you want the standard ports 21 and 22, either run the server with
the appropriate capability (for example `setcap cap_net_bind_service=+ep` on the binary) or put
it behind a systemd socket or a reverse proxy. This is a deliberate choice: ordinary personal
server configuration should never require root.

## Platform notes

### Linux

- Primary target: Arch Linux with Hyprland and Wayland.
- Transparent window and blur depend on the compositor. On compositors without background blur,
  the app falls back to a translucent dark surface; use "Reduce transparency" for a solid one.
- X11 is supported; window decorations are disabled and custom controls are drawn by the app.
- System tray integration uses the freedesktop StatusNotifier protocol via Tauri.

### Windows

- Uses WebView2 and the standard Windows startup mechanism.
- Window transparency is best-effort; the interface remains fully usable with a solid background.
- The Rust core and Tauri shell contain no Linux-only code paths except for the systemd adapter,
  which is guarded by runtime checks.

## Versioning

Releases use `vX.Y.Z+n`, where `n` is the build number. Current version: `v1.0.0+1`.

## License

MIT. See [LICENSE](LICENSE).

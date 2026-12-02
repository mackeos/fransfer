# Security Policy

## Supported versions

Fransfer is a young project. Security fixes are applied to the latest `master` and to the most
recent tagged release.

| Version | Supported |
| --- | --- |
| latest `master` | yes |
| `v1.0.0+1` | yes |
| older releases | no |

## Reporting a vulnerability

Please use GitHub's private vulnerability reporting on this repository. Include a description,
the affected version, the platform and a minimal reproduction. Do not open a public issue for a
vulnerability that could be used to read or write files outside a user's mapped folders.

## Threat model

Fransfer is a personal file server that runs with the privileges of the logged-in user. It is
designed to be safe on a single-user machine and on a small trusted network. It is not a
multi-tenant hosting platform.

Protected assets:

- files inside the physical directories explicitly mapped to users;
- account credentials and SSH private keys;
- the configuration database and generated TLS/SSH material.

Trust boundaries:

- The desktop shell (Tauri) is trusted. It talks to the server core in-process.
- Network clients are untrusted. They are authenticated before any filesystem operation.
- The filesystem is untrusted in the sense that users may create symlinks inside a share; every
  path is resolved and checked against the mapped root before use.

## Controls

- **Passwords** are hashed with Argon2id (PHC string format). The database never stores a
  plaintext password.
- **SSH public keys** are parsed as OpenSSH keys and compared against the key presented by the
  client. Shell, exec and PTY requests are rejected; only the `sftp` subsystem is allowed.
- **Filesystem isolation** is enforced in `server-core/src/vfs.rs`. Virtual paths are normalized,
  mapped to a physical root, canonicalized, and checked with `starts_with(root)`. Symlinks that
  escape the root are rejected. Create and rename destinations resolve the nearest existing
  ancestor and re-check the boundary.
- **Permissions** are the intersection of the user's permissions and the folder mapping's
  permissions. A mapping cannot grant more than the account allows.
- **TLS** uses rustls. Certificates are self-signed by default and can be regenerated. Private
  keys are written with mode `0600`.
- **IP restrictions** accept exact addresses and CIDR blocks. The list is evaluated before the
  control connection is accepted (FTP) and before authentication (SSH).
- **Connection limits** are enforced with a semaphore on FTP and a live counter on SSH.
- **FTP** is passive-only (PASV/EPSV). Active mode is refused. Data connections must come from
  the same IP as the control connection.
- **TLS data protection** is explicit: `PROT P` is required for encrypted data on explicit FTPS;
  implicit FTPS encrypts both channels from the start.

## Known limitations

- FTP without TLS is plaintext by design. Use FTPS or SFTP on untrusted networks.
- The server does not implement FTP `SITE` commands, `MLST`/`MLSD` beyond basic facts, or
  active mode.
- There is no quota or bandwidth shaping.
- The systemd user service runs as your user. It inherits your user's filesystem permissions.
- The desktop app does not provide a full audit log of every FTP command; it records
  authentication, lifecycle, transfer and error events.

## Hardening checklist

- Prefer SFTP or FTPS for anything beyond a trusted LAN.
- Map only the directories a user needs. Avoid mapping `$HOME` or `/`.
- Give each user the smallest permission set that works; do not grant Delete/Rename by default.
- Use the IP allowlist on laptops that move between networks.
- Set a passive port range that is allowed by your firewall.
- Keep Fransfer updated and regenerate TLS/SSH keys if a host key is exposed.

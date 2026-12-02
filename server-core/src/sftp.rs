//! SFTP server built on `russh` and `russh-sftp`.
//!
//! Only the `sftp` subsystem is allowed: shell, exec and PTY requests are
//! rejected. Authentication supports passwords and OpenSSH public keys.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use russh::keys::ssh_key;
use russh::server::{Auth, ChannelOpenHandle, Msg, Server as _, Session};
use russh::{Channel, ChannelId};
use russh_sftp::protocol::{
    Attrs, Data, File, FileAttributes, Handle, Name, OpenFlags, Status, StatusCode, Version,
};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::auth;
use crate::error::{CoreError, CoreResult};
use crate::ftp::ip_allowed;
use crate::metrics::{ConnectionHandle, Metrics};
use crate::models::{LogLevel, Permission, Protocol, ServerConfig, TransferStatus};
use crate::store::ConfigStore;
use crate::vfs::{Resolved, Vfs};

pub struct SshRuntime {
    pub server: ServerConfig,
    pub store: Arc<ConfigStore>,
    pub metrics: Arc<Metrics>,
}

#[derive(Clone)]
struct AuthenticatedUser {
    username: String,
    perms: Permission,
    vfs: Arc<Vfs>,
}

pub async fn serve(
    listener: TcpListener,
    server: ServerConfig,
    store: Arc<ConfigStore>,
    metrics: Arc<Metrics>,
    host_key: russh::keys::PrivateKey,
    shutdown: CancellationToken,
) -> CoreResult<()> {
    let config = russh::server::Config {
        keys: vec![host_key],
        auth_rejection_time: Duration::from_secs(1),
        max_auth_attempts: 5,
        inactivity_timeout: Some(Duration::from_secs(1800)),
        ..Default::default()
    };
    let runtime = Arc::new(SshRuntime {
        server: server.clone(),
        store,
        metrics: metrics.clone(),
    });
    metrics.log(
        Some(&server.id),
        LogLevel::Info,
        format!(
            "SFTP server listening on {}:{}",
            server.bind_address, server.port
        ),
    );

    let mut ssh = SshServer {
        runtime: runtime.clone(),
    };
    let running = ssh.run_on_socket(Arc::new(config), &listener);
    tokio::pin!(running);
    let shutdown = shutdown;
    tokio::select! {
        _ = shutdown.cancelled() => {}
        result = &mut running => {
            if let Err(err) = result {
                metrics.log(
                    Some(&server.id),
                    LogLevel::Error,
                    format!("SFTP server stopped with an error: {err}"),
                );
            }
        }
    }

    metrics.log(Some(&server.id), LogLevel::Info, "SFTP server stopped");
    Ok(())
}

// ------------------------------------------------------------------ SSH layer

struct SshServer {
    runtime: Arc<SshRuntime>,
}

impl russh::server::Server for SshServer {
    type Handler = SshSession;

    fn new_client(&mut self, peer_addr: Option<std::net::SocketAddr>) -> Self::Handler {
        let server = &self.runtime.server;
        let peer = peer_addr
            .map(|addr| addr.ip().to_string())
            .unwrap_or_else(|| "unknown".to_string());
        let allowed = peer_addr
            .map(|addr| ip_allowed(addr.ip(), &server.allowed_ips))
            .unwrap_or(true);
        if !allowed {
            self.runtime.metrics.log(
                Some(&server.id),
                LogLevel::Warning,
                format!("SSH connection from {peer} rejected by IP policy"),
            );
        }
        let conn =
            self.runtime
                .metrics
                .open_connection(&server.id, &server.name, Protocol::Sftp, peer);
        SshSession {
            runtime: self.runtime.clone(),
            user: None,
            channels: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            conn,
            ip_allowed: allowed,
        }
    }
}

struct SshSession {
    runtime: Arc<SshRuntime>,
    user: Option<AuthenticatedUser>,
    channels: Arc<tokio::sync::Mutex<HashMap<ChannelId, Channel<Msg>>>>,
    conn: Arc<ConnectionHandle>,
    ip_allowed: bool,
}

impl SshSession {
    async fn authenticate(
        &mut self,
        username: &str,
        password: Option<&str>,
        public_key: Option<&ssh_key::PublicKey>,
    ) -> Result<Auth, anyhow::Error> {
        let server = &self.runtime.server;
        if !self.ip_allowed {
            return Ok(Auth::reject());
        }
        if self.runtime.metrics.active_connections(Some(&server.id))
            >= server.max_connections.max(1) as usize
        {
            self.runtime.metrics.log(
                Some(&server.id),
                LogLevel::Warning,
                format!("SSH connection limit reached for {username:?}"),
            );
            return Ok(Auth::reject());
        }
        let user = match self.runtime.store.get_user_by_username(username)? {
            Some(user) => user,
            None => {
                self.runtime.metrics.log(
                    Some(&server.id),
                    LogLevel::Warning,
                    format!("SSH login failed for unknown user {username:?}"),
                );
                return Ok(Auth::reject());
            }
        };
        let allowed = user.enabled && user.server_ids.iter().any(|id| id == &server.id);
        let verified = if allowed {
            match (password, public_key) {
                (Some(password), _) => {
                    let hash = user.password_hash.clone().unwrap_or_default();
                    let password = password.to_string();
                    tokio::task::spawn_blocking(move || auth::verify_password(&hash, &password))
                        .await
                        .unwrap_or(false)
                }
                (None, Some(key)) => auth::key_authorized(&user.ssh_public_keys, key),
                _ => false,
            }
        } else {
            false
        };

        if !verified {
            self.runtime.metrics.log(
                Some(&server.id),
                LogLevel::Warning,
                format!("SSH login failed for {username:?}"),
            );
            return Ok(Auth::reject());
        }

        let folders = self.runtime.store.list_folders_for_user(&user.id)?;
        let vfs = Vfs::new(folders.into_iter().map(|folder| {
            (
                folder.virtual_path,
                PathBuf::from(folder.physical_path),
                folder.permissions,
            )
        }))?;
        self.user = Some(AuthenticatedUser {
            username: user.username.clone(),
            perms: Permission::from_bits_lossy(user.permissions),
            vfs: Arc::new(vfs),
        });
        self.conn.set_username(&user.username);
        self.conn.set_state("authenticated");
        self.runtime.metrics.log(
            Some(&server.id),
            LogLevel::Info,
            format!(
                "user {} authenticated over SSH{}",
                user.username,
                if public_key.is_some() {
                    " (public key)"
                } else {
                    ""
                }
            ),
        );
        Ok(Auth::Accept)
    }
}

impl russh::server::Handler for SshSession {
    type Error = anyhow::Error;

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        self.authenticate(user, Some(password), None).await
    }

    async fn auth_publickey(
        &mut self,
        user: &str,
        public_key: &ssh_key::PublicKey,
    ) -> Result<Auth, Self::Error> {
        self.authenticate(user, None, Some(public_key)).await
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.user.is_none() {
            reply
                .reject(russh::ChannelOpenFailure::AdministrativelyProhibited)
                .await;
            return Ok(());
        }
        self.channels.lock().await.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    async fn channel_eof(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.close(channel)?;
        Ok(())
    }

    async fn channel_close(
        &mut self,
        channel: ChannelId,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channels.lock().await.remove(&channel);
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        channel_id: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if name != "sftp" {
            session.channel_failure(channel_id)?;
            return Ok(());
        }
        let Some(user) = self.user.clone() else {
            session.channel_failure(channel_id)?;
            return Ok(());
        };
        let Some(channel) = self.channels.lock().await.remove(&channel_id) else {
            session.channel_failure(channel_id)?;
            return Ok(());
        };
        session.channel_success(channel_id)?;
        self.conn.set_state("sftp");
        self.runtime.metrics.log(
            Some(&self.runtime.server.id),
            LogLevel::Info,
            format!("SFTP session opened for {}", user.username),
        );
        let handler = SftpHandler::new(self.runtime.clone(), user, self.conn.clone());
        russh_sftp::server::run(channel.into_stream(), handler).await;
        Ok(())
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_failure(channel)?;
        Ok(())
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        _data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_failure(channel)?;
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        _term: &str,
        _col_width: u32,
        _row_height: u32,
        _pix_width: u32,
        _pix_height: u32,
        _modes: &[(russh::Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_failure(channel)?;
        Ok(())
    }
}

// ----------------------------------------------------------------- SFTP layer

enum SftpHandle {
    File {
        file: tokio::fs::File,
        readable: bool,
        writable: bool,
        path: String,
        read_bytes: u64,
        written_bytes: u64,
        opened_at: std::time::Instant,
    },
    Dir {
        entries: Vec<File>,
        cursor: usize,
    },
}

struct SftpHandler {
    runtime: Arc<SshRuntime>,
    user: AuthenticatedUser,
    conn: Arc<ConnectionHandle>,
    handles: HashMap<String, SftpHandle>,
    next_handle: u64,
}

impl SftpHandler {
    fn new(runtime: Arc<SshRuntime>, user: AuthenticatedUser, conn: Arc<ConnectionHandle>) -> Self {
        Self {
            runtime,
            user,
            conn,
            handles: HashMap::new(),
            next_handle: 1,
        }
    }

    fn alloc_handle(&mut self) -> String {
        let handle = format!("h{}", self.next_handle);
        self.next_handle += 1;
        handle
    }

    fn resolve(&self, path: &str) -> CoreResult<Resolved> {
        let path = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };
        self.user.vfs.resolve(&path, self.user.perms)
    }

    fn resolve_write(&self, path: &str) -> CoreResult<Resolved> {
        let path = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };
        self.user.vfs.resolve_for_write(&path, self.user.perms)
    }

    fn record(
        &self,
        path: &str,
        direction: &str,
        bytes: u64,
        duration_ms: i64,
        status: TransferStatus,
    ) {
        self.runtime.metrics.record_transfer(
            &self.runtime.server.id,
            &self.runtime.server.name,
            &self.user.username,
            path,
            direction,
            bytes,
            duration_ms,
            status,
        );
    }
}

fn ok_status(id: u32) -> Status {
    Status {
        id,
        status_code: StatusCode::Ok,
        error_message: "Ok".to_string(),
        language_tag: "en-US".to_string(),
    }
}

fn io_status(error: &std::io::Error) -> StatusCode {
    match error.kind() {
        std::io::ErrorKind::NotFound => StatusCode::NoSuchFile,
        std::io::ErrorKind::PermissionDenied => StatusCode::PermissionDenied,
        _ => StatusCode::Failure,
    }
}

fn core_status(error: CoreError) -> StatusCode {
    match error {
        CoreError::Auth(_) => StatusCode::PermissionDenied,
        CoreError::NotFound(_) => StatusCode::NoSuchFile,
        _ => StatusCode::Failure,
    }
}

impl russh_sftp::server::Handler for SftpHandler {
    type Error = StatusCode;

    fn unimplemented(&self) -> Self::Error {
        StatusCode::OpUnsupported
    }

    async fn init(
        &mut self,
        _version: u32,
        _extensions: HashMap<String, String>,
    ) -> Result<Version, Self::Error> {
        Ok(Version::new())
    }

    async fn open(
        &mut self,
        id: u32,
        filename: String,
        pflags: OpenFlags,
        _attrs: FileAttributes,
    ) -> Result<Handle, Self::Error> {
        let wants_read = pflags.contains(OpenFlags::READ);
        let wants_write = pflags.intersects(
            OpenFlags::WRITE | OpenFlags::APPEND | OpenFlags::CREATE | OpenFlags::TRUNCATE,
        );
        if !wants_read && !wants_write {
            return Err(StatusCode::Failure);
        }
        let resolved = if wants_write {
            self.resolve_write(&filename)
        } else {
            self.resolve(&filename)
        }
        .map_err(core_status)?;
        if wants_read {
            resolved.require(Permission::READ).map_err(core_status)?;
        }
        if wants_write {
            resolved.require(Permission::WRITE).map_err(core_status)?;
        }

        let mut options = tokio::fs::OpenOptions::new();
        options.read(wants_read);
        options.write(wants_write);
        if pflags.contains(OpenFlags::APPEND) {
            options.append(true);
        }
        if pflags.contains(OpenFlags::TRUNCATE) {
            options.truncate(true);
        }
        if pflags.contains(OpenFlags::CREATE) {
            options.create(true);
        }
        if pflags.contains(OpenFlags::EXCLUDE) {
            options.create_new(true);
        }
        let file = options
            .open(&resolved.physical)
            .await
            .map_err(|e| io_status(&e))?;
        let handle = self.alloc_handle();
        self.handles.insert(
            handle.clone(),
            SftpHandle::File {
                file,
                readable: wants_read,
                writable: wants_write,
                path: resolved.virtual_path.clone(),
                read_bytes: 0,
                written_bytes: 0,
                opened_at: std::time::Instant::now(),
            },
        );
        self.conn.set_state("file");
        Ok(Handle { id, handle })
    }

    async fn close(&mut self, id: u32, handle: String) -> Result<Status, Self::Error> {
        if let Some(SftpHandle::File {
            path,
            read_bytes,
            written_bytes,
            opened_at,
            ..
        }) = self.handles.remove(&handle)
        {
            let duration = opened_at.elapsed().as_millis() as i64;
            if read_bytes > 0 {
                self.record(
                    &path,
                    "download",
                    read_bytes,
                    duration,
                    TransferStatus::Complete,
                );
            }
            if written_bytes > 0 {
                self.record(
                    &path,
                    "upload",
                    written_bytes,
                    duration,
                    TransferStatus::Complete,
                );
            }
        }
        self.conn.set_state("sftp");
        Ok(ok_status(id))
    }

    async fn read(
        &mut self,
        id: u32,
        handle: String,
        offset: u64,
        len: u32,
    ) -> Result<Data, Self::Error> {
        let conn = self.conn.clone();
        let entry = self.handles.get_mut(&handle).ok_or(StatusCode::Failure)?;
        let SftpHandle::File {
            file,
            readable,
            read_bytes,
            ..
        } = entry
        else {
            return Err(StatusCode::Failure);
        };
        if !*readable {
            return Err(StatusCode::PermissionDenied);
        }
        file.seek(std::io::SeekFrom::Start(offset))
            .await
            .map_err(|e| io_status(&e))?;
        let mut buffer = vec![0u8; len.min(1024 * 1024) as usize];
        let n = file.read(&mut buffer).await.map_err(|e| io_status(&e))?;
        buffer.truncate(n);
        conn.add_out(n as u64);
        *read_bytes += n as u64;
        Ok(Data { id, data: buffer })
    }

    async fn write(
        &mut self,
        id: u32,
        handle: String,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<Status, Self::Error> {
        let conn = self.conn.clone();
        let entry = self.handles.get_mut(&handle).ok_or(StatusCode::Failure)?;
        let SftpHandle::File {
            file,
            writable,
            written_bytes,
            ..
        } = entry
        else {
            return Err(StatusCode::Failure);
        };
        if !*writable {
            return Err(StatusCode::PermissionDenied);
        }
        file.seek(std::io::SeekFrom::Start(offset))
            .await
            .map_err(|e| io_status(&e))?;
        file.write_all(&data).await.map_err(|e| io_status(&e))?;
        conn.add_in(data.len() as u64);
        *written_bytes += data.len() as u64;
        Ok(ok_status(id))
    }

    async fn opendir(&mut self, id: u32, path: String) -> Result<Handle, Self::Error> {
        let resolved = self.resolve(&path).map_err(core_status)?;
        resolved.require(Permission::LIST).map_err(core_status)?;
        let entries = self
            .user
            .vfs
            .list_dir(&resolved.virtual_path, self.user.perms)
            .map_err(core_status)?;
        let files = entries
            .into_iter()
            .map(|entry| {
                let attrs = match entry.metadata {
                    Some(meta) => FileAttributes::from(&meta),
                    None => FileAttributes::dummy(),
                };
                File::new(entry.name, attrs)
            })
            .collect();
        let handle = self.alloc_handle();
        self.handles.insert(
            handle.clone(),
            SftpHandle::Dir {
                entries: files,
                cursor: 0,
            },
        );
        self.conn.set_state("listing");
        Ok(Handle { id, handle })
    }

    async fn readdir(&mut self, id: u32, handle: String) -> Result<Name, Self::Error> {
        let entry = self.handles.get_mut(&handle).ok_or(StatusCode::Failure)?;
        let SftpHandle::Dir {
            entries, cursor, ..
        } = entry
        else {
            return Err(StatusCode::Failure);
        };
        if *cursor >= entries.len() {
            return Err(StatusCode::Eof);
        }
        let files = entries[*cursor..].to_vec();
        *cursor = entries.len();
        self.conn.set_state("sftp");
        Ok(Name { id, files })
    }

    async fn remove(&mut self, id: u32, filename: String) -> Result<Status, Self::Error> {
        let resolved = self.resolve(&filename).map_err(core_status)?;
        resolved.require(Permission::DELETE).map_err(core_status)?;
        tokio::fs::remove_file(&resolved.physical)
            .await
            .map_err(|e| io_status(&e))?;
        Ok(ok_status(id))
    }

    async fn mkdir(
        &mut self,
        id: u32,
        path: String,
        _attrs: FileAttributes,
    ) -> Result<Status, Self::Error> {
        let resolved = self.resolve_write(&path).map_err(core_status)?;
        resolved.require(Permission::MKDIR).map_err(core_status)?;
        tokio::fs::create_dir(&resolved.physical)
            .await
            .map_err(|e| io_status(&e))?;
        Ok(ok_status(id))
    }

    async fn rmdir(&mut self, id: u32, path: String) -> Result<Status, Self::Error> {
        let resolved = self.resolve(&path).map_err(core_status)?;
        resolved.require(Permission::DELETE).map_err(core_status)?;
        tokio::fs::remove_dir(&resolved.physical)
            .await
            .map_err(|e| io_status(&e))?;
        Ok(ok_status(id))
    }

    async fn realpath(&mut self, id: u32, path: String) -> Result<Name, Self::Error> {
        let path = if path.starts_with('/') {
            path
        } else {
            format!("/{path}")
        };
        let normalized = crate::vfs::normalize(&path).map_err(core_status)?;
        Ok(Name {
            id,
            files: vec![File::dummy(normalized)],
        })
    }

    async fn stat(&mut self, id: u32, path: String) -> Result<Attrs, Self::Error> {
        let resolved = self.resolve(&path).map_err(core_status)?;
        resolved.require(Permission::LIST).map_err(core_status)?;
        let meta = tokio::fs::metadata(&resolved.physical)
            .await
            .map_err(|e| io_status(&e))?;
        Ok(Attrs {
            id,
            attrs: FileAttributes::from(&meta),
        })
    }

    async fn lstat(&mut self, id: u32, path: String) -> Result<Attrs, Self::Error> {
        let resolved = self.resolve(&path).map_err(core_status)?;
        resolved.require(Permission::LIST).map_err(core_status)?;
        let meta = tokio::fs::symlink_metadata(&resolved.physical)
            .await
            .map_err(|e| io_status(&e))?;
        Ok(Attrs {
            id,
            attrs: FileAttributes::from(&meta),
        })
    }

    async fn fstat(&mut self, id: u32, handle: String) -> Result<Attrs, Self::Error> {
        let entry = self.handles.get(&handle).ok_or(StatusCode::Failure)?;
        let SftpHandle::File { file, .. } = entry else {
            return Err(StatusCode::Failure);
        };
        let meta = file.metadata().await.map_err(|e| io_status(&e))?;
        Ok(Attrs {
            id,
            attrs: FileAttributes::from(&meta),
        })
    }

    async fn setstat(
        &mut self,
        id: u32,
        path: String,
        attrs: FileAttributes,
    ) -> Result<Status, Self::Error> {
        let resolved = self.resolve_write(&path).map_err(core_status)?;
        resolved.require(Permission::WRITE).map_err(core_status)?;
        if let Some(size) = attrs.size {
            let file = tokio::fs::OpenOptions::new()
                .write(true)
                .open(&resolved.physical)
                .await
                .map_err(|e| io_status(&e))?;
            file.set_len(size).await.map_err(|e| io_status(&e))?;
        }
        Ok(ok_status(id))
    }

    async fn fsetstat(
        &mut self,
        id: u32,
        _handle: String,
        _attrs: FileAttributes,
    ) -> Result<Status, Self::Error> {
        Ok(ok_status(id))
    }

    async fn rename(
        &mut self,
        id: u32,
        oldpath: String,
        newpath: String,
    ) -> Result<Status, Self::Error> {
        let from = self.resolve(&oldpath).map_err(core_status)?;
        from.require(Permission::RENAME).map_err(core_status)?;
        let to = self.resolve_write(&newpath).map_err(core_status)?;
        to.require(Permission::RENAME).map_err(core_status)?;
        tokio::fs::rename(&from.physical, &to.physical)
            .await
            .map_err(|e| io_status(&e))?;
        Ok(ok_status(id))
    }

    async fn readlink(&mut self, _id: u32, _path: String) -> Result<Name, Self::Error> {
        Err(StatusCode::PermissionDenied)
    }

    async fn symlink(
        &mut self,
        _id: u32,
        _linkpath: String,
        _targetpath: String,
    ) -> Result<Status, Self::Error> {
        Err(StatusCode::PermissionDenied)
    }

    async fn extended(
        &mut self,
        _id: u32,
        _request: String,
        _data: Vec<u8>,
    ) -> Result<russh_sftp::protocol::Packet, Self::Error> {
        Err(StatusCode::OpUnsupported)
    }
}

// --------------------------------------------------------------- host keys

/// Load the configured host key or generate a new Ed25519 key and persist the
/// path on the server configuration.
pub fn ensure_host_key(
    server: &mut ServerConfig,
    data_dir: &Path,
    store: &ConfigStore,
) -> CoreResult<russh::keys::PrivateKey> {
    if let Some(path) = server.ssh_host_key_path.as_deref() {
        let path = Path::new(path);
        if path.exists() {
            return russh::keys::load_secret_key(path, None)
                .map_err(|e| CoreError::Other(format!("host key: {e}")));
        }
    }

    let directory = data_dir.join("keys");
    std::fs::create_dir_all(&directory)?;
    let path = directory.join(format!("{}.pem", server.id));
    let mut rng = russh::keys::ssh_key::rand_core::UnwrapErr(getrandom::SysRng);
    let key = russh::keys::PrivateKey::random(&mut rng, russh::keys::Algorithm::Ed25519)
        .map_err(|e| CoreError::Other(format!("host key generation: {e}")))?;
    let pem = key
        .to_openssh(ssh_key::LineEnding::LF)
        .map_err(|e| CoreError::Other(format!("host key encoding: {e}")))?;
    std::fs::write(&path, pem.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    server.ssh_host_key_path = Some(path.to_string_lossy().to_string());
    store.update_server(server)?;
    Ok(key)
}

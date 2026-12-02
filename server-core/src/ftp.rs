//! A focused FTP and FTPS server implementation.
//!
//! Supported: passive mode (PASV/EPSV), explicit and implicit TLS, binary and
//! ASCII mode, LIST/MLSD/NLST, RETR/STOR/APPE, REST, SIZE/MDTM and the usual
//! directory commands. Active mode is deliberately not supported.

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio_rustls::server::TlsStream;
use tokio_rustls::TlsAcceptor;
use tokio_util::sync::CancellationToken;

use crate::auth;
use crate::error::{CoreError, CoreResult};
use crate::metrics::{ConnectionHandle, Metrics};
use crate::models::{LogLevel, Permission, ServerConfig};
use crate::store::ConfigStore;
use crate::vfs::{self, ListedEntry, Vfs};

const IDLE_TIMEOUT: Duration = Duration::from_secs(900);
const DATA_TIMEOUT: Duration = Duration::from_secs(30);

pub enum SecureStream {
    Plain(TcpStream),
    Tls(TlsStream<TcpStream>),
}

impl AsyncRead for SecureStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match &mut *self {
            SecureStream::Plain(stream) => Pin::new(stream).poll_read(cx, buf),
            SecureStream::Tls(stream) => Pin::new(stream).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for SecureStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match &mut *self {
            SecureStream::Plain(stream) => Pin::new(stream).poll_write(cx, buf),
            SecureStream::Tls(stream) => Pin::new(stream).poll_write(cx, buf),
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut *self {
            SecureStream::Plain(stream) => Pin::new(stream).poll_flush(cx),
            SecureStream::Tls(stream) => Pin::new(stream).poll_flush(cx),
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut *self {
            SecureStream::Plain(stream) => Pin::new(stream).poll_shutdown(cx),
            SecureStream::Tls(stream) => Pin::new(stream).poll_shutdown(cx),
        }
    }
}

impl SecureStream {
    fn local_addr(&self) -> io::Result<SocketAddr> {
        match self {
            SecureStream::Plain(stream) => stream.local_addr(),
            SecureStream::Tls(stream) => stream.get_ref().0.local_addr(),
        }
    }
}

struct LineReader {
    stream: SecureStream,
    buffer: Vec<u8>,
}

impl LineReader {
    fn new(stream: SecureStream) -> Self {
        Self {
            stream,
            buffer: Vec::with_capacity(1024),
        }
    }

    async fn read_line(&mut self) -> io::Result<Option<String>> {
        loop {
            if let Some(pos) = self.buffer.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buffer.drain(..=pos).collect();
                return Ok(Some(
                    String::from_utf8_lossy(&line)
                        .trim_end_matches(['\r', '\n'])
                        .to_string(),
                ));
            }
            let mut chunk = [0u8; 4096];
            let n = self.stream.read(&mut chunk).await?;
            if n == 0 {
                if self.buffer.is_empty() {
                    return Ok(None);
                }
                let line = String::from_utf8_lossy(&self.buffer)
                    .trim_end_matches(['\r', '\n'])
                    .to_string();
                self.buffer.clear();
                return Ok(Some(line));
            }
            self.buffer.extend_from_slice(&chunk[..n]);
            if self.buffer.len() > 64 * 1024 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "control line too long",
                ));
            }
        }
    }

    fn stream_mut(&mut self) -> &mut SecureStream {
        &mut self.stream
    }

    fn into_inner(self) -> SecureStream {
        self.stream
    }
}

#[derive(Clone)]
struct AuthenticatedUser {
    username: String,
    perms: Permission,
    vfs: Arc<Vfs>,
}

struct PassiveListener {
    listener: TcpListener,
}

struct Session {
    server: ServerConfig,
    store: Arc<ConfigStore>,
    metrics: Arc<Metrics>,
    conn: Arc<ConnectionHandle>,
    reader: Option<LineReader>,
    tls_acceptor: Option<TlsAcceptor>,
    control_tls: bool,
    data_tls: bool,
    user: Option<AuthenticatedUser>,
    pending_user: Option<String>,
    cwd: String,
    passive: Option<PassiveListener>,
    restart_offset: u64,
    rename_from: Option<PathBuf>,
    remote_ip: IpAddr,
    shutdown: CancellationToken,
}

pub async fn serve(
    listener: TcpListener,
    server: ServerConfig,
    store: Arc<ConfigStore>,
    metrics: Arc<Metrics>,
    tls_acceptor: Option<TlsAcceptor>,
    shutdown: CancellationToken,
) -> CoreResult<()> {
    let max = server.max_connections.max(1) as usize;
    let permits = Arc::new(Semaphore::new(max));
    let mut tasks = tokio::task::JoinSet::new();

    metrics.log(
        Some(&server.id),
        LogLevel::Info,
        format!(
            "{} server listening on {}:{}",
            server.protocol.label(),
            server.bind_address,
            server.port
        ),
    );

    loop {
        tokio::select! {
            _ = shutdown.cancelled() => break,
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, peer)) => {
                        if !ip_allowed(peer.ip(), &server.allowed_ips) {
                            metrics.log(
                                Some(&server.id),
                                LogLevel::Warning,
                                format!("connection from {} rejected by IP policy", peer.ip()),
                            );
                            drop(stream);
                            continue;
                        }
                        let permit = match Arc::clone(&permits).try_acquire_owned() {
                            Ok(permit) => permit,
                            Err(_) => {
                                let _ = write_greeting_refusal(stream).await;
                                metrics.log(
                                    Some(&server.id),
                                    LogLevel::Warning,
                                    format!("connection limit reached, refused {}", peer.ip()),
                                );
                                continue;
                            }
                        };
                        let server = server.clone();
                        let store = store.clone();
                        let metrics = metrics.clone();
                        let tls = tls_acceptor.clone();
                        let shutdown = shutdown.clone();
                        tasks.spawn(async move {
                            let _permit = permit;
                            if let Err(err) = handle_connection(stream, peer, server, store, metrics, tls, shutdown).await {
                                tracing::debug!("ftp connection ended: {err}");
                            }
                        });
                    }
                    Err(err) => {
                        metrics.log(
                            Some(&server.id),
                            LogLevel::Warning,
                            format!("accept failed: {err}"),
                        );
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
            }
        }
    }

    tasks.abort_all();
    metrics.log(
        Some(&server.id),
        LogLevel::Info,
        format!("{} server stopped", server.protocol.label()),
    );
    Ok(())
}

async fn write_greeting_refusal(mut stream: TcpStream) -> io::Result<()> {
    stream.write_all(b"421 Too many connections.\r\n").await?;
    stream.flush().await
}

async fn handle_connection(
    stream: TcpStream,
    peer: SocketAddr,
    server: ServerConfig,
    store: Arc<ConfigStore>,
    metrics: Arc<Metrics>,
    tls_acceptor: Option<TlsAcceptor>,
    shutdown: CancellationToken,
) -> CoreResult<()> {
    let conn = metrics.open_connection(
        &server.id,
        &server.name,
        server.protocol,
        peer.ip().to_string(),
    );
    let mut secure = SecureStream::Plain(stream);
    if server.implicit_tls {
        let acceptor = tls_acceptor
            .clone()
            .ok_or_else(|| CoreError::Tls("implicit TLS requires a certificate".into()))?;
        let stream = match secure {
            SecureStream::Plain(stream) => stream,
            SecureStream::Tls(_) => unreachable!(),
        };
        match acceptor.accept(stream).await {
            Ok(tls) => secure = SecureStream::Tls(tls),
            Err(err) => {
                metrics.log(
                    Some(&server.id),
                    LogLevel::Warning,
                    format!("TLS handshake with {} failed: {err}", peer.ip()),
                );
                return Ok(());
            }
        }
    }

    let mut session = Session {
        server,
        store,
        metrics,
        conn,
        reader: Some(LineReader::new(secure)),
        tls_acceptor,
        control_tls: false,
        data_tls: false,
        user: None,
        pending_user: None,
        cwd: "/".to_string(),
        passive: None,
        restart_offset: 0,
        rename_from: None,
        remote_ip: peer.ip(),
        shutdown,
    };
    session.control_tls = session.server.implicit_tls;
    session.data_tls = session.server.implicit_tls;

    session
        .reply(
            220,
            &format!("Fransfer {} server ready", session.server.protocol.label()),
        )
        .await?;

    loop {
        if session.shutdown.is_cancelled() {
            break;
        }
        let line = match tokio::time::timeout(IDLE_TIMEOUT, session.reader_mut().read_line()).await
        {
            Ok(Ok(Some(line))) => line,
            Ok(Ok(None)) => break,
            Ok(Err(err)) => {
                tracing::debug!("control read error: {err}");
                break;
            }
            Err(_) => {
                let _ = session
                    .reply(421, "Idle timeout, closing control connection.")
                    .await;
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let (command, argument) = split_command(&line);
        let keep_going = match session.command(command, argument).await {
            Ok(keep) => keep,
            Err(err) => {
                tracing::error!(server = %session.server.id, "ftp command failed: {err}");
                let _ = session.reply(451, "Internal server error.").await;
                true
            }
        };
        if !keep_going {
            break;
        }
    }

    session.conn.set_state("disconnected");
    Ok(())
}

fn split_command(line: &str) -> (&str, &str) {
    match line.find(' ') {
        Some(idx) => (&line[..idx], line[idx + 1..].trim()),
        None => (line.trim(), ""),
    }
}

impl Session {
    fn reader_mut(&mut self) -> &mut LineReader {
        self.reader.as_mut().expect("control reader")
    }

    async fn reply(&mut self, code: u16, text: &str) -> CoreResult<()> {
        let line = format!("{code} {text}\r\n");
        let writer = self.reader_mut().stream_mut();
        writer.write_all(line.as_bytes()).await?;
        writer.flush().await?;
        Ok(())
    }

    async fn reply_multiline(&mut self, code: u16, lines: &[&str]) -> CoreResult<()> {
        let mut out = String::new();
        for (index, line) in lines.iter().enumerate() {
            if index == lines.len() - 1 {
                out.push_str(&format!("{code} {line}\r\n"));
            } else {
                out.push_str(&format!("{code}-{line}\r\n"));
            }
        }
        let writer = self.reader_mut().stream_mut();
        writer.write_all(out.as_bytes()).await?;
        writer.flush().await?;
        Ok(())
    }

    async fn command(&mut self, command: &str, argument: &str) -> CoreResult<bool> {
        match command {
            "USER" => {
                self.pending_user = Some(argument.to_string());
                self.reply(331, "Password required.").await?;
            }
            "PASS" => {
                let username = self.pending_user.clone().unwrap_or_default();
                self.authenticate(&username, argument).await?;
            }
            "AUTH" => self.auth_tls(argument).await?,
            "PBSZ" => {
                self.reply(200, "PBSZ=0").await?;
            }
            "PROT" => match argument.to_ascii_uppercase().as_str() {
                "P" => {
                    self.data_tls = true;
                    self.reply(200, "Protection set to Private").await?;
                }
                "C" => {
                    self.data_tls = false;
                    self.reply(200, "Protection set to Clear").await?;
                }
                _ => {
                    self.reply(504, "Only PROT C or PROT P is supported.")
                        .await?
                }
            },
            "SYST" => {
                self.reply(215, "UNIX Type: L8").await?;
            }
            "FEAT" => {
                self.reply_multiline(
                    211,
                    &[
                        "Features:",
                        " AUTH TLS",
                        " PBSZ",
                        " PROT",
                        " EPSV",
                        " SIZE",
                        " MDTM",
                        " REST STREAM",
                        " UTF8",
                        " MLST type*;size*;modify*;",
                        " MLSD",
                        "End",
                    ],
                )
                .await?;
            }
            "OPTS" => {
                let upper = argument.to_ascii_uppercase();
                if upper.starts_with("UTF8") || upper.starts_with("MLST") {
                    self.reply(200, "Option accepted.").await?;
                } else {
                    self.reply(501, "Option not supported.").await?;
                }
            }
            "PWD" => {
                self.reply(
                    257,
                    &format!("\"{}\" is the current directory.", quote_path(&self.cwd)),
                )
                .await?;
            }
            "CWD" => self.cwd(argument).await?,
            "CDUP" => self.cwd("..").await?,
            "TYPE" => match argument.to_ascii_uppercase().as_str() {
                "A" | "I" | "L 8" | "L8" => {
                    self.reply(200, "Type set.").await?;
                }
                _ => self.reply(504, "Type not supported.").await?,
            },
            "MODE" => {
                if argument.eq_ignore_ascii_case("S") {
                    self.reply(200, "Mode set to Stream.").await?;
                } else {
                    self.reply(504, "Only stream mode is supported.").await?;
                }
            }
            "STRU" => {
                if argument.eq_ignore_ascii_case("F") {
                    self.reply(200, "Structure set to File.").await?;
                } else {
                    self.reply(504, "Only file structure is supported.").await?;
                }
            }
            "PASV" => self.pasv().await?,
            "EPSV" => self.epsv(argument).await?,
            "EPRT" => {
                self.reply(501, "Active mode is not supported; use passive mode.")
                    .await?;
            }
            "LIST" => self.list(argument, false, false).await?,
            "NLST" => self.list(argument, false, true).await?,
            "MLSD" => self.list(argument, true, false).await?,
            "RETR" => self.retr(argument).await?,
            "STOR" => self.stor(argument, false).await?,
            "APPE" => self.stor(argument, true).await?,
            "DELE" => self.dele(argument).await?,
            "MKD" | "XMKD" => self.mkd(argument).await?,
            "RMD" | "XRMD" => self.rmd(argument).await?,
            "RNFR" => self.rnfr(argument).await?,
            "RNTO" => self.rnto(argument).await?,
            "SIZE" => self.size(argument).await?,
            "MDTM" => self.mdtm(argument).await?,
            "REST" => match argument.parse::<u64>() {
                Ok(offset) => {
                    self.restart_offset = offset;
                    self.reply(350, "Restarting position accepted.").await?;
                }
                Err(_) => self.reply(501, "Invalid restart offset.").await?,
            },
            "NOOP" => {
                self.reply(200, "NOOP ok.").await?;
            }
            "ABOR" => {
                self.restart_offset = 0;
                self.reply(226, "No transfer in progress.").await?;
            }
            "STAT" => {
                self.reply_multiline(
                    211,
                    &[
                        &format!("Fransfer {} server", self.server.protocol.label()),
                        &format!("Connected from {}", self.remote_ip),
                        "UNIX Type: L8",
                        "End",
                    ],
                )
                .await?;
            }
            "CLNT" => {
                self.reply(200, "Client information recorded.").await?;
            }
            "HELP" => {
                self.reply_multiline(
                    214,
                    &[
                        "USER PASS AUTH PBSZ PROT SYST FEAT PWD CWD CDUP TYPE",
                        "MODE STRU PASV EPSV LIST NLST MLSD RETR STOR APPE",
                        "DELE MKD RMD RNFR RNTO SIZE MDTM REST NOOP ABOR QUIT",
                        "End",
                    ],
                )
                .await?;
            }
            "SITE" => {
                self.reply(502, "SITE commands are not supported.").await?;
            }
            "QUIT" => {
                self.reply(221, "Goodbye.").await?;
                return Ok(false);
            }
            _ => {
                self.reply(502, "Command not implemented.").await?;
            }
        }
        Ok(true)
    }

    async fn authenticate(&mut self, username: &str, password: &str) -> CoreResult<()> {
        self.conn.set_state("authenticating");
        let user = match self.store.get_user_by_username(username) {
            Ok(Some(user)) => user,
            Ok(None) => {
                self.metrics.log(
                    Some(&self.server.id),
                    LogLevel::Warning,
                    format!(
                        "failed login for unknown user {username:?} from {}",
                        self.remote_ip
                    ),
                );
                self.reply(530, "Login incorrect.").await?;
                return Ok(());
            }
            Err(err) => return Err(err),
        };

        let allowed = user.enabled
            && user.server_ids.iter().any(|id| id == &self.server.id)
            && user.password_hash.is_some();
        let verified = if allowed {
            let hash = user.password_hash.clone().unwrap_or_default();
            let password = password.to_string();
            tokio::task::spawn_blocking(move || auth::verify_password(&hash, &password))
                .await
                .unwrap_or(false)
        } else {
            false
        };

        if !verified {
            self.metrics.log(
                Some(&self.server.id),
                LogLevel::Warning,
                format!("failed login for {username:?} from {}", self.remote_ip),
            );
            self.reply(530, "Login incorrect.").await?;
            return Ok(());
        }

        let folders = self.store.list_folders_for_user(&user.id)?;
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
        self.cwd = "/".to_string();
        self.metrics.log(
            Some(&self.server.id),
            LogLevel::Info,
            format!("user {} logged in from {}", user.username, self.remote_ip),
        );
        self.reply(230, &format!("Welcome, {}.", user.username))
            .await?;
        Ok(())
    }

    async fn auth_tls(&mut self, argument: &str) -> CoreResult<()> {
        let argument = argument.to_ascii_uppercase();
        if !argument.contains("TLS") && !argument.contains("SSL") {
            self.reply(504, "Only AUTH TLS is supported.").await?;
            return Ok(());
        }
        if self.control_tls {
            self.reply(503, "Already using TLS.").await?;
            return Ok(());
        }
        let Some(acceptor) = self.tls_acceptor.clone() else {
            self.reply(502, "TLS is not configured on this server.")
                .await?;
            return Ok(());
        };
        self.reply(234, "AUTH TLS successful.").await?;
        let reader = self.reader.take().expect("control reader");
        let plain = match reader.into_inner() {
            SecureStream::Plain(stream) => stream,
            SecureStream::Tls(_) => {
                return Err(CoreError::Tls(
                    "control channel is already encrypted".into(),
                ));
            }
        };
        let tls = acceptor
            .accept(plain)
            .await
            .map_err(|err| CoreError::Tls(format!("TLS upgrade failed: {err}")))?;
        self.reader = Some(LineReader::new(SecureStream::Tls(tls)));
        self.control_tls = true;
        self.metrics.log(
            Some(&self.server.id),
            LogLevel::Info,
            format!("control connection upgraded to TLS ({})", self.remote_ip),
        );
        Ok(())
    }

    async fn cwd(&mut self, argument: &str) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let path = if argument.is_empty() {
            "/".to_string()
        } else {
            match vfs::join_virtual(&self.cwd, argument) {
                Ok(path) => path,
                Err(err) => return self.deny(err).await,
            }
        };
        let resolved = match user.vfs.resolve(&path, user.perms) {
            Ok(resolved) => resolved,
            Err(err) => return self.deny(err).await,
        };
        if let Err(err) = resolved.require(Permission::LIST) {
            return self.deny(err).await;
        }
        match tokio::fs::metadata(&resolved.physical).await {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return self.deny(CoreError::invalid("not a directory")).await,
            Err(err) => return self.deny(CoreError::from(err)).await,
        }
        self.cwd = resolved.virtual_path;
        self.reply(250, &format!("Directory changed to {}.", self.cwd))
            .await?;
        Ok(())
    }

    async fn pasv(&mut self) -> CoreResult<()> {
        let local = match self.reader_mut().stream_mut().local_addr() {
            Ok(addr) => addr,
            Err(err) => return self.deny(CoreError::from(err)).await,
        };
        let IpAddr::V4(ip) = local.ip() else {
            self.reply(425, "Use EPSV for IPv6 connections.").await?;
            return Ok(());
        };
        let (listener, port) = match bind_passive(local.ip(), &self.server).await {
            Ok(value) => value,
            Err(err) => return self.deny(CoreError::from(err)).await,
        };
        self.passive = Some(PassiveListener { listener });
        let [a, b, c, d] = ip.octets();
        self.reply(
            227,
            &format!(
                "Entering Passive Mode ({a},{b},{c},{d},{},{})",
                port / 256,
                port % 256
            ),
        )
        .await?;
        Ok(())
    }

    async fn epsv(&mut self, argument: &str) -> CoreResult<()> {
        if argument.eq_ignore_ascii_case("ALL") {
            self.reply(200, "EPSV ALL accepted.").await?;
            return Ok(());
        }
        let local = match self.reader_mut().stream_mut().local_addr() {
            Ok(addr) => addr,
            Err(err) => return self.deny(CoreError::from(err)).await,
        };
        let (listener, port) = match bind_passive(local.ip(), &self.server).await {
            Ok(value) => value,
            Err(err) => return self.deny(CoreError::from(err)).await,
        };
        self.passive = Some(PassiveListener { listener });
        self.reply(229, &format!("Entering Extended Passive Mode (|||{port}|)"))
            .await?;
        Ok(())
    }

    async fn open_data(&mut self) -> CoreResult<SecureStream> {
        let passive = self
            .passive
            .take()
            .ok_or_else(|| CoreError::invalid("no passive data connection"))?;
        let accepted = tokio::time::timeout(DATA_TIMEOUT, passive.listener.accept())
            .await
            .map_err(|_| CoreError::Other("data connection timed out".into()))?
            .map_err(CoreError::from)?;
        let (stream, peer) = accepted;
        if peer.ip() != self.remote_ip {
            self.metrics.log(
                Some(&self.server.id),
                LogLevel::Warning,
                format!("data connection from {peer} rejected: peer mismatch"),
            );
            return Err(CoreError::Auth("data connection peer mismatch".to_string()));
        }
        let _ = stream.set_nodelay(true);
        if self.data_tls {
            let acceptor = self
                .tls_acceptor
                .clone()
                .ok_or_else(|| CoreError::Tls("TLS is not configured".into()))?;
            let tls = acceptor
                .accept(stream)
                .await
                .map_err(|err| CoreError::Tls(format!("data TLS failed: {err}")))?;
            Ok(SecureStream::Tls(tls))
        } else {
            Ok(SecureStream::Plain(stream))
        }
    }

    async fn list(&mut self, argument: &str, machine: bool, names_only: bool) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let target = strip_list_options(argument);
        let path = match vfs::join_virtual(&self.cwd, target) {
            Ok(path) => path,
            Err(err) => return self.deny(err).await,
        };
        let entries = match user.vfs.list_dir(&path, user.perms) {
            Ok(entries) => entries,
            Err(err) => return self.deny(err).await,
        };

        let mut data = match self.open_data().await {
            Ok(data) => data,
            Err(err) => return self.deny(err).await,
        };
        self.reply(150, "Opening data connection.").await?;
        self.conn.set_state("listing");

        let mut out = String::new();
        for entry in entries {
            if names_only {
                out.push_str(&entry.virtual_path);
                out.push_str("\r\n");
            } else if machine {
                out.push_str(&mlsd_line(&entry));
            } else {
                out.push_str(&list_line(&entry));
            }
        }
        let result = data.write_all(out.as_bytes()).await;
        let flushed = match result {
            Ok(_) => data.flush().await,
            Err(err) => Err(err),
        };
        let _ = data.shutdown().await;
        if let Err(err) = flushed {
            self.conn.set_state("authenticated");
            self.metrics.log(
                Some(&self.server.id),
                LogLevel::Warning,
                format!("directory listing failed: {err}"),
            );
            self.reply(426, "Connection closed; transfer aborted.")
                .await?;
            return Ok(());
        }
        self.conn.set_state("authenticated");
        self.reply(226, "Transfer complete.").await?;
        Ok(())
    }

    async fn retr(&mut self, argument: &str) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let path = match vfs::join_virtual(&self.cwd, argument) {
            Ok(path) => path,
            Err(err) => return self.deny(err).await,
        };
        let resolved = match user.vfs.resolve(&path, user.perms) {
            Ok(resolved) => resolved,
            Err(err) => return self.deny(err).await,
        };
        if let Err(err) = resolved.require(Permission::READ) {
            return self.deny(err).await;
        }
        let mut file = match tokio::fs::File::open(&resolved.physical).await {
            Ok(file) => file,
            Err(err) => return self.deny(CoreError::from(err)).await,
        };
        let offset = self.restart_offset;
        self.restart_offset = 0;
        if offset > 0 {
            use tokio::io::AsyncSeekExt;
            if let Err(err) = file.seek(std::io::SeekFrom::Start(offset)).await {
                return self.deny(CoreError::from(err)).await;
            }
        }

        let mut data = match self.open_data().await {
            Ok(data) => data,
            Err(err) => return self.deny(err).await,
        };
        self.reply(150, "Opening data connection.").await?;
        self.conn.set_state("downloading");
        let started = Instant::now();
        let conn = self.conn.clone();
        let result = pump(&mut file, &mut data, move |bytes| conn.add_out(bytes)).await;
        let duration = started.elapsed().as_millis() as i64;
        let _ = data.shutdown().await;
        let bytes = result.as_ref().copied().unwrap_or(0);
        self.conn.set_state("authenticated");

        match result {
            Ok(bytes) => {
                self.metrics.record_transfer(
                    &self.server.id,
                    &self.server.name,
                    &user.username,
                    &resolved.virtual_path,
                    "download",
                    bytes,
                    duration,
                    crate::models::TransferStatus::Complete,
                );
                self.reply(226, "Transfer complete.").await?;
            }
            Err(err) => {
                self.metrics.record_transfer(
                    &self.server.id,
                    &self.server.name,
                    &user.username,
                    &resolved.virtual_path,
                    "download",
                    bytes,
                    duration,
                    crate::models::TransferStatus::Failed,
                );
                self.metrics.log(
                    Some(&self.server.id),
                    LogLevel::Warning,
                    format!("download of {} failed: {err}", resolved.virtual_path),
                );
                self.reply(426, "Connection closed; transfer aborted.")
                    .await?;
            }
        }
        Ok(())
    }

    async fn stor(&mut self, argument: &str, append: bool) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let path = match vfs::join_virtual(&self.cwd, argument) {
            Ok(path) => path,
            Err(err) => return self.deny(err).await,
        };
        let resolved = match user.vfs.resolve_for_write(&path, user.perms) {
            Ok(resolved) => resolved,
            Err(err) => return self.deny(err).await,
        };
        if let Err(err) = resolved.require(Permission::WRITE) {
            return self.deny(err).await;
        }
        let mut options = tokio::fs::OpenOptions::new();
        options.write(true).create(true);
        if append {
            options.append(true);
        } else {
            options.truncate(true);
        }
        let mut file = match options.open(&resolved.physical).await {
            Ok(file) => file,
            Err(err) => return self.deny(CoreError::from(err)).await,
        };
        if self.restart_offset > 0 {
            use tokio::io::AsyncSeekExt;
            if let Err(err) = file
                .seek(std::io::SeekFrom::Start(self.restart_offset))
                .await
            {
                self.restart_offset = 0;
                return self.deny(CoreError::from(err)).await;
            }
            self.restart_offset = 0;
        }

        let mut data = match self.open_data().await {
            Ok(data) => data,
            Err(err) => return self.deny(err).await,
        };
        self.reply(150, "Opening data connection.").await?;
        self.conn.set_state("uploading");
        let started = Instant::now();
        let conn = self.conn.clone();
        let result = pump(&mut data, &mut file, move |bytes| conn.add_in(bytes)).await;
        let duration = started.elapsed().as_millis() as i64;
        let _ = data.shutdown().await;
        let bytes = result.as_ref().copied().unwrap_or(0);
        self.conn.set_state("authenticated");

        match result {
            Ok(bytes) => {
                self.metrics.record_transfer(
                    &self.server.id,
                    &self.server.name,
                    &user.username,
                    &resolved.virtual_path,
                    "upload",
                    bytes,
                    duration,
                    crate::models::TransferStatus::Complete,
                );
                self.reply(226, "Transfer complete.").await?;
            }
            Err(err) => {
                self.metrics.record_transfer(
                    &self.server.id,
                    &self.server.name,
                    &user.username,
                    &resolved.virtual_path,
                    "upload",
                    bytes,
                    duration,
                    crate::models::TransferStatus::Failed,
                );
                self.metrics.log(
                    Some(&self.server.id),
                    LogLevel::Warning,
                    format!("upload to {} failed: {err}", resolved.virtual_path),
                );
                self.reply(426, "Connection closed; transfer aborted.")
                    .await?;
            }
        }
        Ok(())
    }

    async fn dele(&mut self, argument: &str) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let resolved = match self.resolve(&user, argument) {
            Ok(resolved) => resolved,
            Err(err) => return self.deny(err).await,
        };
        if let Err(err) = resolved.require(Permission::DELETE) {
            return self.deny(err).await;
        }
        match tokio::fs::remove_file(&resolved.physical).await {
            Ok(_) => {
                self.reply(250, "File deleted.").await?;
            }
            Err(err) => self.deny(CoreError::from(err)).await?,
        }
        Ok(())
    }

    async fn mkd(&mut self, argument: &str) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let resolved = match self.resolve_for_write(&user, argument) {
            Ok(resolved) => resolved,
            Err(err) => return self.deny(err).await,
        };
        if let Err(err) = resolved.require(Permission::MKDIR) {
            return self.deny(err).await;
        }
        match tokio::fs::create_dir(&resolved.physical).await {
            Ok(_) => {
                self.reply(
                    257,
                    &format!("\"{}\" created.", quote_path(&resolved.virtual_path)),
                )
                .await?;
            }
            Err(err) => self.deny(CoreError::from(err)).await?,
        }
        Ok(())
    }

    async fn rmd(&mut self, argument: &str) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let resolved = match self.resolve(&user, argument) {
            Ok(resolved) => resolved,
            Err(err) => return self.deny(err).await,
        };
        if let Err(err) = resolved.require(Permission::DELETE) {
            return self.deny(err).await;
        }
        match tokio::fs::remove_dir(&resolved.physical).await {
            Ok(_) => {
                self.reply(250, "Directory removed.").await?;
            }
            Err(err) => self.deny(CoreError::from(err)).await?,
        }
        Ok(())
    }

    async fn rnfr(&mut self, argument: &str) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let resolved = match self.resolve(&user, argument) {
            Ok(resolved) => resolved,
            Err(err) => return self.deny(err).await,
        };
        if let Err(err) = resolved.require(Permission::RENAME) {
            return self.deny(err).await;
        }
        self.rename_from = Some(resolved.physical);
        self.reply(350, "Ready for RNTO.").await?;
        Ok(())
    }

    async fn rnto(&mut self, argument: &str) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let Some(from) = self.rename_from.clone() else {
            self.reply(503, "RNFR required before RNTO.").await?;
            return Ok(());
        };
        self.rename_from = None;
        let resolved = match self.resolve_for_write(&user, argument) {
            Ok(resolved) => resolved,
            Err(err) => return self.deny(err).await,
        };
        if let Err(err) = resolved.require(Permission::RENAME) {
            return self.deny(err).await;
        }
        match tokio::fs::rename(&from, &resolved.physical).await {
            Ok(_) => {
                self.reply(250, "Rename successful.").await?;
            }
            Err(err) => self.deny(CoreError::from(err)).await?,
        }
        Ok(())
    }

    async fn size(&mut self, argument: &str) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let resolved = match self.resolve(&user, argument) {
            Ok(resolved) => resolved,
            Err(err) => return self.deny(err).await,
        };
        if let Err(err) = resolved.require(Permission::READ) {
            return self.deny(err).await;
        }
        match tokio::fs::metadata(&resolved.physical).await {
            Ok(meta) => {
                self.reply(213, &meta.len().to_string()).await?;
            }
            Err(err) => self.deny(CoreError::from(err)).await?,
        }
        Ok(())
    }

    async fn mdtm(&mut self, argument: &str) -> CoreResult<()> {
        let Some(user) = self.user.clone() else {
            self.reply(530, "Please log in with USER and PASS.").await?;
            return Ok(());
        };
        let resolved = match self.resolve(&user, argument) {
            Ok(resolved) => resolved,
            Err(err) => return self.deny(err).await,
        };
        if let Err(err) = resolved.require(Permission::READ) {
            return self.deny(err).await;
        }
        match tokio::fs::metadata(&resolved.physical).await {
            Ok(meta) => {
                let timestamp = meta
                    .modified()
                    .ok()
                    .map(|time| DateTime::<Utc>::from(time).timestamp())
                    .unwrap_or(0);
                let formatted = DateTime::<Utc>::from_timestamp(timestamp, 0)
                    .map(|dt| dt.format("%Y%m%d%H%M%S").to_string())
                    .unwrap_or_default();
                self.reply(213, &formatted).await?;
            }
            Err(err) => self.deny(CoreError::from(err)).await?,
        }
        Ok(())
    }

    fn resolve(
        &self,
        user: &AuthenticatedUser,
        argument: &str,
    ) -> CoreResult<crate::vfs::Resolved> {
        let path = vfs::join_virtual(&self.cwd, argument)?;
        user.vfs.resolve(&path, user.perms)
    }

    fn resolve_for_write(
        &self,
        user: &AuthenticatedUser,
        argument: &str,
    ) -> CoreResult<crate::vfs::Resolved> {
        let path = vfs::join_virtual(&self.cwd, argument)?;
        user.vfs.resolve_for_write(&path, user.perms)
    }

    async fn deny(&mut self, err: CoreError) -> CoreResult<()> {
        let _ = self.reply(550, &err.to_string()).await;
        Ok(())
    }
}

async fn pump<R, W, F>(reader: &mut R, writer: &mut W, mut on_chunk: F) -> io::Result<u64>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
    F: FnMut(u64),
{
    let mut buffer = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buffer).await?;
        if n == 0 {
            break;
        }
        writer.write_all(&buffer[..n]).await?;
        total += n as u64;
        on_chunk(n as u64);
    }
    writer.flush().await?;
    Ok(total)
}

async fn bind_passive(ip: IpAddr, server: &ServerConfig) -> io::Result<(TcpListener, u16)> {
    if let (Some(start), Some(end)) = (server.passive_port_start, server.passive_port_end) {
        if start <= end {
            for port in start..=end {
                if let Ok(listener) = TcpListener::bind((ip, port)).await {
                    return Ok((listener, port));
                }
            }
        }
    }
    let listener = TcpListener::bind((ip, 0)).await?;
    let port = listener.local_addr()?.port();
    Ok((listener, port))
}

pub(crate) fn ip_allowed(ip: IpAddr, rules: &[String]) -> bool {
    if rules.is_empty() {
        return true;
    }
    for rule in rules {
        let rule = rule.trim();
        if rule.is_empty() {
            continue;
        }
        if let Ok(net) = rule.parse::<ipnet::IpNet>() {
            if net.contains(&ip) {
                return true;
            }
            continue;
        }
        if let Ok(addr) = rule.parse::<IpAddr>() {
            if addr == ip {
                return true;
            }
        }
    }
    false
}

fn strip_list_options(argument: &str) -> &str {
    let mut rest = argument.trim();
    while rest.starts_with('-') {
        match rest.find(' ') {
            Some(idx) => rest = rest[idx + 1..].trim_start(),
            None => return "",
        }
    }
    rest
}

fn quote_path(path: &str) -> String {
    path.replace('"', "\"\"")
}

fn list_line(entry: &ListedEntry) -> String {
    let name = &entry.name;
    let (kind, mode) = match &entry.metadata {
        Some(meta) => {
            let kind = if meta.file_type().is_symlink() {
                "l"
            } else if meta.is_dir() {
                "d"
            } else {
                "-"
            };
            (kind, mode_string(meta))
        }
        None => ("-", "rwxr-xr-x".to_string()),
    };
    let (owner, group, size, date) = match &entry.metadata {
        Some(meta) => {
            #[cfg(unix)]
            let (owner, group) = {
                use std::os::unix::fs::MetadataExt;
                (meta.uid().to_string(), meta.gid().to_string())
            };
            #[cfg(not(unix))]
            let (owner, group) = ("owner".to_string(), "group".to_string());
            let date = meta
                .modified()
                .ok()
                .map(|time| DateTime::<Utc>::from(time).timestamp())
                .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
                .map(|dt| dt.format("%b %d %Y").to_string())
                .unwrap_or_else(|| "Jan 01 1970".to_string());
            (owner, group, meta.len().to_string(), date)
        }
        None => (
            "owner".to_string(),
            "group".to_string(),
            "0".to_string(),
            "Jan 01 1970".to_string(),
        ),
    };
    format!("{kind}{mode} 1 {owner} {group} {size} {date} {name}\r\n")
}

#[cfg(unix)]
fn mode_string(meta: &std::fs::Metadata) -> String {
    use std::os::unix::fs::PermissionsExt;
    let bits = meta.permissions().mode() & 0o777;
    let char_at = |mask: u32, yes: char| if bits & mask != 0 { yes } else { '-' };
    format!(
        "{}{}{}{}{}{}{}{}{}",
        char_at(0o400, 'r'),
        char_at(0o200, 'w'),
        char_at(0o100, 'x'),
        char_at(0o040, 'r'),
        char_at(0o020, 'w'),
        char_at(0o010, 'x'),
        char_at(0o004, 'r'),
        char_at(0o002, 'w'),
        char_at(0o001, 'x'),
    )
}

#[cfg(not(unix))]
fn mode_string(meta: &std::fs::Metadata) -> String {
    if meta.permissions().readonly() {
        "r--r--r--".to_string()
    } else {
        "rw-rw-rw-".to_string()
    }
}

fn mlsd_line(entry: &ListedEntry) -> String {
    let kind = if entry.is_dir { "dir" } else { "file" };
    let size = entry.metadata.as_ref().map(|meta| meta.len()).unwrap_or(0);
    let modify = entry
        .metadata
        .as_ref()
        .and_then(|meta| meta.modified().ok())
        .map(|time| DateTime::<Utc>::from(time).timestamp())
        .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
        .map(|dt| dt.format("%Y%m%d%H%M%S").to_string())
        .unwrap_or_else(|| "19700101000000".to_string());
    format!(
        "type={kind};size={size};modify={modify}; {name}\r\n",
        name = entry.name
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_commands() {
        assert_eq!(split_command("LIST /tmp"), ("LIST", "/tmp"));
        assert_eq!(split_command("PWD"), ("PWD", ""));
    }

    #[test]
    fn strips_list_flags() {
        assert_eq!(strip_list_options("-la /tmp"), "/tmp");
        assert_eq!(strip_list_options("-la"), "");
        assert_eq!(strip_list_options("/tmp"), "/tmp");
    }

    #[test]
    fn ip_policy() {
        let rules = vec!["127.0.0.1".to_string(), "10.0.0.0/8".to_string()];
        assert!(ip_allowed("127.0.0.1".parse().unwrap(), &rules));
        assert!(ip_allowed("10.1.2.3".parse().unwrap(), &rules));
        assert!(!ip_allowed("192.168.1.1".parse().unwrap(), &rules));
        assert!(ip_allowed("192.168.1.1".parse().unwrap(), &[]));
    }
}

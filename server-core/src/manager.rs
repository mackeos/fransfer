//! Server lifecycle management: start, stop, restart and runtime status.

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::error::CoreResult;
use crate::ftp;
use crate::metrics::Metrics;
use crate::models::*;
use crate::sftp;
use crate::store::ConfigStore;
use crate::tls;

struct Running {
    token: CancellationToken,
    handle: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

#[derive(Clone)]
struct RuntimeState {
    state: ServerState,
    message: Option<String>,
    started_at: Option<i64>,
}

pub struct ServerManager {
    store: Arc<ConfigStore>,
    metrics: Arc<Metrics>,
    data_dir: PathBuf,
    running: Mutex<HashMap<String, Running>>,
    statuses: Mutex<HashMap<String, RuntimeState>>,
}

impl ServerManager {
    pub fn new(store: Arc<ConfigStore>, metrics: Arc<Metrics>, data_dir: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            store,
            metrics,
            data_dir,
            running: Mutex::new(HashMap::new()),
            statuses: Mutex::new(HashMap::new()),
        })
    }

    pub fn store(&self) -> Arc<ConfigStore> {
        self.store.clone()
    }

    pub fn metrics(&self) -> Arc<Metrics> {
        self.metrics.clone()
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub async fn start(self: &Arc<Self>, server: ServerConfig) -> Result<(), String> {
        let id = server.id.clone();
        if self.running.lock().contains_key(&id) {
            return Ok(());
        }
        self.set_status(&id, ServerState::Starting, None);
        match self.start_inner(server).await {
            Ok(()) => Ok(()),
            Err(err) => {
                self.set_status(&id, ServerState::Error, Some(err.clone()));
                Err(err)
            }
        }
    }

    async fn start_inner(self: &Arc<Self>, mut server: ServerConfig) -> Result<(), String> {
        if server.protocol == Protocol::Ftps {
            let has_material = server
                .tls_cert_path
                .as_deref()
                .zip(server.tls_key_path.as_deref())
                .is_some_and(|(cert, key)| Path::new(cert).exists() && Path::new(key).exists());
            if !has_material {
                let directory = self.data_dir.join("certs").join(&server.id);
                let extra: Vec<IpAddr> = server
                    .bind_address
                    .parse::<IpAddr>()
                    .ok()
                    .filter(|ip| !ip.is_unspecified())
                    .into_iter()
                    .collect();
                let (cert, key) = tls::generate_self_signed(&directory, &server.name, &extra)
                    .map_err(|e| e.to_string())?;
                server.tls_cert_path = Some(cert.to_string_lossy().to_string());
                server.tls_key_path = Some(key.to_string_lossy().to_string());
                self.store
                    .update_server(&server)
                    .map_err(|e| e.to_string())?;
                self.metrics.log(
                    Some(&server.id),
                    LogLevel::Info,
                    format!(
                        "generated self-signed TLS certificate in {}",
                        directory.display()
                    ),
                );
            }
        }

        if server.protocol == Protocol::Sftp {
            sftp::ensure_host_key(&mut server, &self.data_dir, &self.store)
                .map_err(|e| e.to_string())?;
        }

        let ip: IpAddr = server
            .bind_address
            .parse()
            .map_err(|_| format!("invalid bind address: {}", server.bind_address))?;
        let listener = TcpListener::bind((ip, server.port))
            .await
            .map_err(|err| format!("cannot bind {}:{}: {err}", server.bind_address, server.port))?;

        let acceptor = if server.protocol == Protocol::Ftps {
            let cert = server
                .tls_cert_path
                .as_deref()
                .ok_or("missing TLS certificate")?;
            let key = server
                .tls_key_path
                .as_deref()
                .ok_or("missing TLS private key")?;
            Some(
                tls::load_acceptor(Path::new(cert), Path::new(key))
                    .map_err(|e| format!("TLS material: {e}"))?,
            )
        } else {
            None
        };
        let host_key = if server.protocol == Protocol::Sftp {
            let path = server
                .ssh_host_key_path
                .as_deref()
                .ok_or("missing SSH host key")?;
            Some(
                russh::keys::load_secret_key(path, None)
                    .map_err(|e| format!("SSH host key: {e}"))?,
            )
        } else {
            None
        };

        let token = CancellationToken::new();
        let task_server = server.clone();
        let task_store = self.store.clone();
        let task_metrics = self.metrics.clone();
        let task_token = token.clone();
        let manager = self.clone();
        let handle = tokio::spawn(async move {
            let result = match task_server.protocol {
                Protocol::Ftp | Protocol::Ftps => {
                    ftp::serve(
                        listener,
                        task_server.clone(),
                        task_store,
                        task_metrics.clone(),
                        acceptor,
                        task_token,
                    )
                    .await
                }
                Protocol::Sftp => {
                    sftp::serve(
                        listener,
                        task_server.clone(),
                        task_store,
                        task_metrics.clone(),
                        host_key.expect("host key"),
                        task_token,
                    )
                    .await
                }
            };
            manager.on_task_end(&task_server.id, result);
        });

        self.running.lock().insert(
            server.id.clone(),
            Running {
                token,
                handle: Mutex::new(Some(handle)),
            },
        );
        self.set_status(&server.id, ServerState::Running, None);
        self.metrics.log(
            Some(&server.id),
            LogLevel::Info,
            format!(
                "{} server started on {}:{}",
                server.protocol.label(),
                server.bind_address,
                server.port
            ),
        );
        Ok(())
    }

    pub async fn stop(&self, id: &str) -> Result<(), String> {
        let running = self.running.lock().remove(id);
        if let Some(running) = running {
            running.token.cancel();
            let handle = running.handle.lock().take();
            if let Some(mut handle) = handle {
                if tokio::time::timeout(Duration::from_secs(3), &mut handle)
                    .await
                    .is_err()
                {
                    handle.abort();
                    let _ = handle.await;
                }
            }
            self.metrics
                .log(Some(id), LogLevel::Info, "server stopped by request");
        }
        self.set_status(id, ServerState::Stopped, None);
        Ok(())
    }

    pub async fn restart(self: &Arc<Self>, id: &str) -> Result<(), String> {
        self.stop(id).await?;
        let server = self.store.get_server(id).map_err(|e| e.to_string())?;
        self.start(server).await
    }

    pub async fn stop_all(&self) {
        let ids: Vec<String> = self.running.lock().keys().cloned().collect();
        for id in ids {
            let _ = self.stop(&id).await;
        }
    }

    pub async fn start_all_autostart(self: &Arc<Self>) {
        let servers = match self.store.list_servers() {
            Ok(servers) => servers,
            Err(err) => {
                tracing::error!("cannot list servers: {err}");
                return;
            }
        };
        for server in servers {
            if server.auto_start {
                if let Err(err) = self.start(server).await {
                    tracing::error!("autostart failed: {err}");
                }
            }
        }
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.running.lock().contains_key(id)
    }

    pub fn running_count(&self) -> usize {
        self.running.lock().len()
    }

    fn on_task_end(&self, id: &str, result: CoreResult<()>) {
        self.running.lock().remove(id);
        let (state, message) = match result {
            Ok(()) => (ServerState::Stopped, None),
            Err(err) => (ServerState::Error, Some(err.to_string())),
        };
        self.statuses.lock().insert(
            id.to_string(),
            RuntimeState {
                state,
                message: message.clone(),
                started_at: None,
            },
        );
        if let Some(message) = message {
            self.metrics.log(
                Some(id),
                LogLevel::Error,
                format!("server stopped: {message}"),
            );
        }
    }

    fn set_status(&self, id: &str, state: ServerState, message: Option<String>) {
        let started_at = if state == ServerState::Running {
            Some(now_ms())
        } else {
            None
        };
        self.statuses.lock().insert(
            id.to_string(),
            RuntimeState {
                state,
                message,
                started_at,
            },
        );
    }

    pub fn status_for(&self, server_id: &str) -> ServerRuntimeStatus {
        let runtime = self
            .statuses
            .lock()
            .get(server_id)
            .cloned()
            .unwrap_or(RuntimeState {
                state: ServerState::Stopped,
                message: None,
                started_at: None,
            });
        let (bytes_in, bytes_out, active_connections) = self.metrics.server_counters(server_id);
        ServerRuntimeStatus {
            id: server_id.to_string(),
            state: runtime.state,
            message: runtime.message,
            uptime_secs: runtime
                .started_at
                .map(|started| ((now_ms() - started) / 1000).max(0) as u64),
            started_at: runtime.started_at,
            active_connections,
            bytes_in,
            bytes_out,
        }
    }

    pub fn snapshot(&self) -> Vec<ServerRuntimeStatus> {
        let servers = self.store.list_servers().unwrap_or_default();
        servers
            .iter()
            .map(|server| self.status_for(&server.id))
            .collect()
    }
}

//! In-memory runtime metrics, connection tracking and activity history.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::models::*;
use crate::store::ConfigStore;

pub struct ServerCounters {
    pub bytes_in: AtomicU64,
    pub bytes_out: AtomicU64,
    pub connections: AtomicU64,
}

pub struct ConnectionHandle {
    pub id: u64,
    pub server_id: String,
    pub server_name: String,
    pub protocol: Protocol,
    pub remote_addr: String,
    pub connected_at: i64,
    username: Mutex<Option<String>>,
    state: Mutex<String>,
    bytes_in: AtomicU64,
    bytes_out: AtomicU64,
    metrics: Arc<Metrics>,
}

impl ConnectionHandle {
    pub fn set_username(&self, username: &str) {
        *self.username.lock() = Some(username.to_string());
    }

    pub fn set_state(&self, state: &str) {
        *self.state.lock() = state.to_string();
    }

    pub fn add_in(&self, bytes: u64) {
        self.bytes_in.fetch_add(bytes, Ordering::Relaxed);
        self.metrics.total_in.fetch_add(bytes, Ordering::Relaxed);
        if let Some(counter) = self.metrics.counters.lock().get(&self.server_id) {
            counter.bytes_in.fetch_add(bytes, Ordering::Relaxed);
        }
    }

    pub fn add_out(&self, bytes: u64) {
        self.bytes_out.fetch_add(bytes, Ordering::Relaxed);
        self.metrics.total_out.fetch_add(bytes, Ordering::Relaxed);
        if let Some(counter) = self.metrics.counters.lock().get(&self.server_id) {
            counter.bytes_out.fetch_add(bytes, Ordering::Relaxed);
        }
    }

    pub fn info(&self) -> ConnectionInfo {
        ConnectionInfo {
            id: self.id,
            server_id: self.server_id.clone(),
            server_name: self.server_name.clone(),
            protocol: self.protocol,
            remote_addr: self.remote_addr.clone(),
            username: self.username.lock().clone(),
            connected_at: self.connected_at,
            bytes_in: self.bytes_in.load(Ordering::Relaxed),
            bytes_out: self.bytes_out.load(Ordering::Relaxed),
            state: self.state.lock().clone(),
        }
    }
}

impl Drop for ConnectionHandle {
    fn drop(&mut self) {
        let mut inner = self.metrics.inner.lock();
        inner.connections.remove(&self.id);
        drop(inner);
        if let Some(counter) = self.metrics.counters.lock().get(&self.server_id) {
            counter.connections.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

struct Inner {
    next_id: u64,
    connections: HashMap<u64, Arc<ConnectionHandle>>,
    activity: VecDeque<ActivityEvent>,
    transfers: VecDeque<TransferRecord>,
    transfer_count: u64,
}

pub struct Metrics {
    store: Arc<ConfigStore>,
    inner: Mutex<Inner>,
    counters: Mutex<HashMap<String, Arc<ServerCounters>>>,
    total_in: AtomicU64,
    total_out: AtomicU64,
}

impl Metrics {
    pub fn new(store: Arc<ConfigStore>) -> Arc<Self> {
        Arc::new(Self {
            store,
            inner: Mutex::new(Inner {
                next_id: 1,
                connections: HashMap::new(),
                activity: VecDeque::new(),
                transfers: VecDeque::new(),
                transfer_count: 0,
            }),
            counters: Mutex::new(HashMap::new()),
            total_in: AtomicU64::new(0),
            total_out: AtomicU64::new(0),
        })
    }

    pub fn counters_for(&self, server_id: &str) -> Arc<ServerCounters> {
        self.counters
            .lock()
            .entry(server_id.to_string())
            .or_insert_with(|| {
                Arc::new(ServerCounters {
                    bytes_in: AtomicU64::new(0),
                    bytes_out: AtomicU64::new(0),
                    connections: AtomicU64::new(0),
                })
            })
            .clone()
    }

    pub fn open_connection(
        self: &Arc<Self>,
        server_id: &str,
        server_name: &str,
        protocol: Protocol,
        remote_addr: String,
    ) -> Arc<ConnectionHandle> {
        let counters = self.counters_for(server_id);
        counters.connections.fetch_add(1, Ordering::Relaxed);
        let mut inner = self.inner.lock();
        let id = inner.next_id;
        inner.next_id += 1;
        let handle = Arc::new(ConnectionHandle {
            id,
            server_id: server_id.to_string(),
            server_name: server_name.to_string(),
            protocol,
            remote_addr,
            connected_at: now_ms(),
            username: Mutex::new(None),
            state: Mutex::new("connected".to_string()),
            bytes_in: AtomicU64::new(0),
            bytes_out: AtomicU64::new(0),
            metrics: self.clone(),
        });
        inner.connections.insert(id, handle.clone());
        handle
    }

    pub fn log(&self, server_id: Option<&str>, level: LogLevel, message: impl Into<String>) {
        let message = message.into();
        let server_name = server_id.and_then(|id| self.store.get_server(id).ok().map(|s| s.name));
        let event =
            match self
                .store
                .add_activity(server_id, server_name.as_deref(), level, &message)
            {
                Ok(id) => Some(ActivityEvent {
                    id,
                    server_id: server_id.map(|s| s.to_string()),
                    server_name,
                    level,
                    message: message.clone(),
                    created_at: now_ms(),
                }),
                Err(_) => None,
            };
        if let Some(event) = event {
            let mut inner = self.inner.lock();
            inner.activity.push_front(event);
            while inner.activity.len() > 300 {
                inner.activity.pop_back();
            }
        }
        match level {
            LogLevel::Info => tracing::info!(server = ?server_id, "{message}"),
            LogLevel::Warning => tracing::warn!(server = ?server_id, "{message}"),
            LogLevel::Error => tracing::error!(server = ?server_id, "{message}"),
        }
    }

    pub fn record_transfer(
        &self,
        server_id: &str,
        server_name: &str,
        username: &str,
        path: &str,
        direction: &str,
        bytes: u64,
        duration_ms: i64,
        status: TransferStatus,
    ) {
        let record = TransferRecord {
            id: 0,
            server_id: Some(server_id.to_string()),
            server_name: Some(server_name.to_string()),
            username: Some(username.to_string()),
            path: path.to_string(),
            direction: direction.to_string(),
            bytes,
            duration_ms,
            status,
            created_at: now_ms(),
        };
        if let Ok(id) = self.store.add_transfer(&record) {
            let mut record = record;
            record.id = id;
            let mut inner = self.inner.lock();
            inner.transfer_count += 1;
            inner.transfers.push_front(record);
            while inner.transfers.len() > 200 {
                inner.transfers.pop_back();
            }
        }
    }

    pub fn connections(&self) -> Vec<ConnectionInfo> {
        let inner = self.inner.lock();
        let mut out: Vec<ConnectionInfo> = inner
            .connections
            .values()
            .map(|handle| handle.info())
            .collect();
        out.sort_by(|a, b| b.connected_at.cmp(&a.connected_at));
        out
    }

    pub fn active_connections(&self, server_id: Option<&str>) -> usize {
        let inner = self.inner.lock();
        match server_id {
            Some(id) => inner
                .connections
                .values()
                .filter(|c| c.server_id == id)
                .count(),
            None => inner.connections.len(),
        }
    }

    pub fn activity(&self, limit: usize) -> Vec<ActivityEvent> {
        self.inner
            .lock()
            .activity
            .iter()
            .take(limit)
            .cloned()
            .collect()
    }

    pub fn transfers(&self, limit: usize) -> Vec<TransferRecord> {
        self.inner
            .lock()
            .transfers
            .iter()
            .take(limit)
            .cloned()
            .collect()
    }

    pub fn totals(&self) -> Totals {
        let inner = self.inner.lock();
        Totals {
            bytes_in: self.total_in.load(Ordering::Relaxed),
            bytes_out: self.total_out.load(Ordering::Relaxed),
            active_connections: inner.connections.len(),
            transfers: inner.transfer_count as usize,
        }
    }

    pub fn server_counters(&self, server_id: &str) -> (u64, u64, usize) {
        let counters = self.counters_for(server_id);
        (
            counters.bytes_in.load(Ordering::Relaxed),
            counters.bytes_out.load(Ordering::Relaxed),
            counters.connections.load(Ordering::Relaxed) as usize,
        )
    }

    pub fn store(&self) -> Arc<ConfigStore> {
        self.store.clone()
    }
}

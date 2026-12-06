//! Application data model shared by the core, the desktop shell and the UI.

use bitflags::bitflags;
use serde::{Deserialize, Serialize};

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    #[default]
    Ftp,
    Ftps,
    Sftp,
}

impl Protocol {
    pub fn label(self) -> &'static str {
        match self {
            Protocol::Ftp => "FTP",
            Protocol::Ftps => "FTPS",
            Protocol::Sftp => "SFTP",
        }
    }

    pub fn scheme(self) -> &'static str {
        match self {
            Protocol::Ftp => "ftp",
            Protocol::Ftps => "ftps",
            Protocol::Sftp => "sftp",
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            Protocol::Ftp => 2121,
            Protocol::Ftps => 2121,
            Protocol::Sftp => 2222,
        }
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Permission: u32 {
        const READ = 1 << 0;
        const WRITE = 1 << 1;
        const DELETE = 1 << 2;
        const RENAME = 1 << 3;
        const MKDIR = 1 << 4;
        const LIST = 1 << 5;
    }
}

impl Permission {
    pub fn from_bits_lossy(bits: u32) -> Self {
        Permission::from_bits_truncate(bits)
    }

    /// Human readable labels, ordered like the UI.
    pub fn names(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.contains(Permission::LIST) {
            out.push("list");
        }
        if self.contains(Permission::READ) {
            out.push("download");
        }
        if self.contains(Permission::WRITE) {
            out.push("upload");
        }
        if self.contains(Permission::DELETE) {
            out.push("delete");
        }
        if self.contains(Permission::RENAME) {
            out.push("rename");
        }
        if self.contains(Permission::MKDIR) {
            out.push("mkdir");
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    pub id: String,
    pub name: String,
    pub protocol: Protocol,
    pub bind_address: String,
    pub port: u16,
    pub passive_port_start: Option<u16>,
    pub passive_port_end: Option<u16>,
    #[serde(default)]
    pub implicit_tls: bool,
    pub tls_cert_path: Option<String>,
    pub tls_key_path: Option<String>,
    pub ssh_host_key_path: Option<String>,
    pub max_connections: u32,
    #[serde(default)]
    pub allowed_ips: Vec<String>,
    #[serde(default)]
    pub auto_start: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UserConfig {
    pub id: String,
    pub username: String,
    #[serde(skip_serializing)]
    pub password_hash: Option<String>,
    #[serde(default)]
    pub ssh_public_keys: Vec<String>,
    pub permissions: u32,
    pub enabled: bool,
    #[serde(default)]
    pub server_ids: Vec<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UserView {
    pub id: String,
    pub username: String,
    pub enabled: bool,
    pub permissions: u32,
    pub server_ids: Vec<String>,
    pub ssh_public_keys: Vec<String>,
    pub has_password: bool,
    pub created_at: i64,
}

impl From<UserConfig> for UserView {
    fn from(u: UserConfig) -> Self {
        Self {
            id: u.id,
            username: u.username,
            enabled: u.enabled,
            permissions: u.permissions,
            server_ids: u.server_ids,
            ssh_public_keys: u.ssh_public_keys,
            has_password: u.password_hash.is_some(),
            created_at: u.created_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FolderMapping {
    pub id: String,
    pub user_id: String,
    pub virtual_path: String,
    pub physical_path: String,
    pub permissions: u32,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CloseAction {
    #[default]
    HideToTray,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum MinimizeAction {
    #[default]
    HideToTray,
    Minimize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub close_action: CloseAction,
    pub minimize_action: MinimizeAction,
    pub launch_at_login: bool,
    pub start_servers_on_launch: bool,
    pub reduce_transparency: bool,
    pub accent: String,
    pub background: String,
    pub ui_scale: u32,
    #[serde(default)]
    pub notify_server_events: bool,
    #[serde(default)]
    pub notify_signins: bool,
    #[serde(default)]
    pub notify_failures: bool,
    #[serde(default)]
    pub notify_transfers: bool,
}

pub const BACKGROUNDS: [&str; 5] = ["graphite", "charcoal", "obsidian", "midnight", "plum"];
pub const MIN_UI_SCALE: u32 = 90;
pub const MAX_UI_SCALE: u32 = 130;

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            close_action: CloseAction::HideToTray,
            minimize_action: MinimizeAction::HideToTray,
            launch_at_login: false,
            start_servers_on_launch: true,
            reduce_transparency: false,
            accent: "#a78bfa".to_string(),
            background: "graphite".to_string(),
            ui_scale: 100,
            notify_server_events: false,
            notify_signins: false,
            notify_failures: false,
            notify_transfers: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ServerInput {
    pub name: String,
    pub protocol: Protocol,
    #[serde(default = "default_bind")]
    pub bind_address: String,
    pub port: u16,
    pub passive_port_start: Option<u16>,
    pub passive_port_end: Option<u16>,
    #[serde(default)]
    pub implicit_tls: bool,
    #[serde(default = "default_max_connections")]
    pub max_connections: u32,
    #[serde(default)]
    pub allowed_ips: Vec<String>,
    #[serde(default)]
    pub auto_start: bool,
}

fn default_bind() -> String {
    "0.0.0.0".to_string()
}

fn default_max_connections() -> u32 {
    50
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserInput {
    pub username: String,
    /// `None` keeps the existing password, `Some("")` clears it.
    pub password: Option<String>,
    #[serde(default)]
    pub ssh_public_keys: Vec<String>,
    pub permissions: u32,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub server_ids: Vec<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerState {
    Stopped,
    Starting,
    Running,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerRuntimeStatus {
    pub id: String,
    pub state: ServerState,
    pub message: Option<String>,
    pub started_at: Option<i64>,
    pub uptime_secs: Option<u64>,
    pub active_connections: usize,
    pub bytes_in: u64,
    pub bytes_out: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerView {
    pub id: String,
    pub name: String,
    pub protocol: Protocol,
    pub bind_address: String,
    pub port: u16,
    pub passive_port_start: Option<u16>,
    pub passive_port_end: Option<u16>,
    pub implicit_tls: bool,
    pub tls_cert_path: Option<String>,
    pub tls_key_path: Option<String>,
    pub ssh_host_key_path: Option<String>,
    pub max_connections: u32,
    pub allowed_ips: Vec<String>,
    pub auto_start: bool,
    pub created_at: i64,
    pub state: ServerState,
    pub message: Option<String>,
    pub started_at: Option<i64>,
    pub uptime_secs: Option<u64>,
    pub active_connections: usize,
    pub bytes_in: u64,
    pub bytes_out: u64,
}

impl ServerView {
    pub fn endpoint(&self) -> String {
        format!(
            "{}://{}:{}",
            self.protocol.scheme(),
            host_for_display(&self.bind_address),
            self.port
        )
    }
}

fn host_for_display(bind: &str) -> String {
    match bind {
        "0.0.0.0" | "::" | "[::]" => "localhost".to_string(),
        other => other
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEvent {
    pub id: i64,
    pub server_id: Option<String>,
    pub server_name: Option<String>,
    pub level: LogLevel,
    pub message: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransferStatus {
    Complete,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRecord {
    pub id: i64,
    pub server_id: Option<String>,
    pub server_name: Option<String>,
    pub username: Option<String>,
    pub path: String,
    /// `upload` or `download`
    pub direction: String,
    pub bytes: u64,
    pub duration_ms: i64,
    pub status: TransferStatus,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub id: u64,
    pub server_id: String,
    pub server_name: String,
    pub protocol: Protocol,
    pub remote_addr: String,
    pub username: Option<String>,
    pub connected_at: i64,
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub active_connections: usize,
    pub transfers: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub servers: Vec<ServerRuntimeStatus>,
    pub connections: Vec<ConnectionInfo>,
    pub totals: Totals,
    pub generated_at: i64,
}

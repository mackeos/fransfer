//! Fransfer server core.
//!
//! This crate is intentionally independent of any desktop framework. It can be
//! embedded in the Tauri application or run headlessly through the
//! `fransfer-server` binary.

pub mod auth;
pub mod error;
pub mod ftp;
pub mod headless;
pub mod manager;
pub mod metrics;
pub mod models;
pub mod paths;
pub mod sftp;
pub mod store;
pub mod tls;
pub mod vfs;

pub use error::{CoreError, CoreResult};
pub use manager::ServerManager;
pub use metrics::Metrics;
pub use models::{
    ActivityEvent, AppSettings, CloseAction, ConnectionInfo, FolderMapping, LogLevel,
    MinimizeAction, Overview, Permission, Protocol, ServerConfig, ServerInput, ServerRuntimeStatus,
    ServerState, TransferRecord, TransferStatus, UserConfig, UserInput, UserView,
};
pub use store::ConfigStore;

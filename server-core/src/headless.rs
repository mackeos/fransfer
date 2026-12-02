//! Headless entry point used by `fransfer-server` and the Tauri `--headless`
//! mode. No desktop dependencies are involved.

use std::path::PathBuf;
use std::sync::Arc;

use crate::manager::ServerManager;
use crate::metrics::Metrics;
use crate::store::ConfigStore;

pub async fn run(data_dir: PathBuf, start_all: bool) -> anyhow::Result<()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();
    let store = ConfigStore::open(data_dir.join("fransfer.db"))?;
    let metrics = Metrics::new(store.clone());
    let manager = ServerManager::new(store.clone(), metrics.clone(), data_dir.clone());

    let servers = store.list_servers()?;
    if servers.is_empty() {
        tracing::warn!("no servers configured yet");
    }
    for server in servers {
        if start_all || server.auto_start {
            if let Err(err) = manager.start(server.clone()).await {
                tracing::error!("failed to start {}: {err}", server.name);
            }
        }
    }

    println!(
        "fransfer-server running ({} active server{}). Press Ctrl+C to stop.",
        manager.running_count(),
        if manager.running_count() == 1 {
            ""
        } else {
            "s"
        }
    );

    tokio::signal::ctrl_c().await?;
    tracing::info!("shutting down");
    manager.stop_all().await;
    Ok(())
}

pub fn run_blocking(data_dir: PathBuf, start_all: bool) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(run(data_dir, start_all))
}

/// Convenience for the desktop shell: start servers in the background and
/// return a handle that keeps them alive for the lifetime of the app.
pub async fn start_background(data_dir: PathBuf) -> anyhow::Result<Arc<ServerManager>> {
    let store = ConfigStore::open(data_dir.join("fransfer.db"))?;
    let metrics = Metrics::new(store.clone());
    let manager = ServerManager::new(store, metrics, data_dir);
    manager.start_all_autostart().await;
    Ok(manager)
}

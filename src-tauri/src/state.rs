use std::path::PathBuf;

use std::sync::Arc;

use fransfer_core::{ConfigStore, Metrics, Overview, ServerManager};

pub struct AppState {
    pub store: Arc<ConfigStore>,
    pub metrics: Arc<Metrics>,
    pub manager: Arc<ServerManager>,
    pub data_dir: PathBuf,
}

impl AppState {
    pub fn overview(&self) -> Overview {
        Overview {
            servers: self.manager.snapshot(),
            connections: self.metrics.connections(),
            totals: self.metrics.totals(),
            generated_at: fransfer_core::models::now_ms(),
        }
    }
}

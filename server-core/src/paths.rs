use std::path::PathBuf;

pub fn default_data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| std::env::temp_dir())
        .join("fransfer")
}

pub fn default_config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| std::env::temp_dir())
        .join("fransfer")
}

pub fn default_db_path() -> PathBuf {
    default_data_dir().join("fransfer.db")
}

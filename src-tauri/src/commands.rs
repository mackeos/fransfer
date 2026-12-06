use std::collections::HashSet;
use std::path::Path;

use fransfer_core::auth;
use fransfer_core::models::*;
use fransfer_core::tls;
use fransfer_core::ServerManager;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::state::AppState;
use crate::systemd;

fn err(value: impl std::fmt::Display) -> String {
    value.to_string()
}

fn server_view(state: &AppState, server: ServerConfig) -> ServerView {
    let runtime = state.manager.status_for(&server.id);
    ServerView {
        id: server.id,
        name: server.name,
        protocol: server.protocol,
        bind_address: server.bind_address,
        port: server.port,
        passive_port_start: server.passive_port_start,
        passive_port_end: server.passive_port_end,
        implicit_tls: server.implicit_tls,
        tls_cert_path: server.tls_cert_path,
        tls_key_path: server.tls_key_path,
        ssh_host_key_path: server.ssh_host_key_path,
        max_connections: server.max_connections,
        allowed_ips: server.allowed_ips,
        auto_start: server.auto_start,
        created_at: server.created_at,
        state: runtime.state,
        message: runtime.message,
        started_at: runtime.started_at,
        uptime_secs: runtime.uptime_secs,
        active_connections: runtime.active_connections,
        bytes_in: runtime.bytes_in,
        bytes_out: runtime.bytes_out,
    }
}

fn extra_ips(bind: &str) -> Vec<std::net::IpAddr> {
    bind.parse::<std::net::IpAddr>()
        .ok()
        .filter(|ip| !ip.is_unspecified())
        .into_iter()
        .collect()
}

// ------------------------------------------------------------------ servers

#[tauri::command]
pub fn list_servers(state: State<'_, AppState>) -> Result<Vec<ServerView>, String> {
    let servers = state.store.list_servers().map_err(err)?;
    Ok(servers
        .into_iter()
        .map(|server| server_view(&state, server))
        .collect())
}

#[tauri::command]
pub fn get_server(state: State<'_, AppState>, id: String) -> Result<ServerView, String> {
    let server = state.store.get_server(&id).map_err(err)?;
    Ok(server_view(&state, server))
}

#[tauri::command]
pub async fn create_server(
    state: State<'_, AppState>,
    input: ServerInput,
) -> Result<ServerView, String> {
    state.store.validate_server(&input, None).map_err(err)?;
    let mut server = ServerConfig {
        id: uuid::Uuid::new_v4().to_string(),
        name: input.name.trim().to_string(),
        protocol: input.protocol,
        bind_address: input.bind_address.trim().to_string(),
        port: input.port,
        passive_port_start: input.passive_port_start,
        passive_port_end: input.passive_port_end,
        implicit_tls: input.implicit_tls,
        tls_cert_path: None,
        tls_key_path: None,
        ssh_host_key_path: None,
        max_connections: input.max_connections,
        allowed_ips: input
            .allowed_ips
            .iter()
            .map(|ip| ip.trim().to_string())
            .filter(|ip| !ip.is_empty())
            .collect(),
        auto_start: input.auto_start,
        created_at: now_ms(),
    };

    if server.protocol == Protocol::Ftps {
        let directory = state.data_dir.join("certs").join(&server.id);
        let (cert, key) =
            tls::generate_self_signed(&directory, &server.name, &extra_ips(&server.bind_address))
                .map_err(err)?;
        server.tls_cert_path = Some(cert.to_string_lossy().to_string());
        server.tls_key_path = Some(key.to_string_lossy().to_string());
    }

    state.store.insert_server(&server).map_err(err)?;

    if server.protocol == Protocol::Sftp {
        fransfer_core::sftp::ensure_host_key(&mut server, &state.data_dir, &state.store)
            .map_err(err)?;
    }

    let auto_start = server.auto_start;
    if auto_start {
        if let Err(error) = state.manager.start(server.clone()).await {
            tracing::error!("auto-start failed for {}: {error}", server.name);
        }
    }

    let stored = state.store.get_server(&server.id).map_err(err)?;
    Ok(server_view(&state, stored))
}

#[tauri::command]
pub async fn update_server(
    state: State<'_, AppState>,
    id: String,
    input: ServerInput,
) -> Result<ServerView, String> {
    let existing = state.store.get_server(&id).map_err(err)?;
    state
        .store
        .validate_server(&input, Some(&id))
        .map_err(err)?;

    let was_running = state.manager.is_running(&id);
    if was_running {
        state.manager.stop(&id).await.map_err(err)?;
    }

    let mut updated = ServerConfig {
        id: existing.id.clone(),
        name: input.name.trim().to_string(),
        protocol: input.protocol,
        bind_address: input.bind_address.trim().to_string(),
        port: input.port,
        passive_port_start: input.passive_port_start,
        passive_port_end: input.passive_port_end,
        implicit_tls: input.implicit_tls,
        tls_cert_path: existing.tls_cert_path.clone(),
        tls_key_path: existing.tls_key_path.clone(),
        ssh_host_key_path: existing.ssh_host_key_path.clone(),
        max_connections: input.max_connections,
        allowed_ips: input
            .allowed_ips
            .iter()
            .map(|ip| ip.trim().to_string())
            .filter(|ip| !ip.is_empty())
            .collect(),
        auto_start: input.auto_start,
        created_at: existing.created_at,
    };

    if updated.protocol != Protocol::Ftps {
        updated.tls_cert_path = None;
        updated.tls_key_path = None;
    } else {
        let has_material = updated
            .tls_cert_path
            .as_deref()
            .zip(updated.tls_key_path.as_deref())
            .is_some_and(|(cert, key)| Path::new(cert).exists() && Path::new(key).exists());
        if !has_material {
            let directory = state.data_dir.join("certs").join(&updated.id);
            let (cert, key) = tls::generate_self_signed(
                &directory,
                &updated.name,
                &extra_ips(&updated.bind_address),
            )
            .map_err(err)?;
            updated.tls_cert_path = Some(cert.to_string_lossy().to_string());
            updated.tls_key_path = Some(key.to_string_lossy().to_string());
        }
    }

    if updated.protocol != Protocol::Sftp {
        updated.ssh_host_key_path = None;
    } else {
        fransfer_core::sftp::ensure_host_key(&mut updated, &state.data_dir, &state.store)
            .map_err(err)?;
    }

    state.store.update_server(&updated).map_err(err)?;

    if was_running {
        if let Err(error) = state.manager.start(updated.clone()).await {
            tracing::error!("restart after update failed for {}: {error}", updated.name);
        }
    }

    let stored = state.store.get_server(&id).map_err(err)?;
    Ok(server_view(&state, stored))
}

#[tauri::command]
pub async fn delete_server(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = state.manager.stop(&id).await;
    state.store.delete_server(&id).map_err(err)?;
    let _ = std::fs::remove_dir_all(state.data_dir.join("certs").join(&id));
    let _ = std::fs::remove_file(state.data_dir.join("keys").join(format!("{id}.pem")));
    Ok(())
}

#[tauri::command]
pub async fn start_server(state: State<'_, AppState>, id: String) -> Result<ServerView, String> {
    let server = state.store.get_server(&id).map_err(err)?;
    state.manager.start(server).await?;
    let stored = state.store.get_server(&id).map_err(err)?;
    Ok(server_view(&state, stored))
}

#[tauri::command]
pub async fn stop_server(state: State<'_, AppState>, id: String) -> Result<ServerView, String> {
    state.manager.stop(&id).await?;
    let server = state.store.get_server(&id).map_err(err)?;
    Ok(server_view(&state, server))
}

#[tauri::command]
pub async fn restart_server(state: State<'_, AppState>, id: String) -> Result<ServerView, String> {
    state.manager.restart(&id).await?;
    let server = state.store.get_server(&id).map_err(err)?;
    Ok(server_view(&state, server))
}

#[tauri::command]
pub fn server_status(state: State<'_, AppState>) -> Vec<ServerRuntimeStatus> {
    state.manager.snapshot()
}

#[tauri::command]
pub async fn generate_certificate(
    state: State<'_, AppState>,
    id: String,
) -> Result<ServerView, String> {
    let mut server = state.store.get_server(&id).map_err(err)?;
    if server.protocol != Protocol::Ftps {
        return Err("this server does not use TLS".to_string());
    }
    let was_running = state.manager.is_running(&id);
    if was_running {
        state.manager.stop(&id).await.map_err(err)?;
    }
    let directory = state.data_dir.join("certs").join(&id);
    let (cert, key) =
        tls::generate_self_signed(&directory, &server.name, &extra_ips(&server.bind_address))
            .map_err(err)?;
    server.tls_cert_path = Some(cert.to_string_lossy().to_string());
    server.tls_key_path = Some(key.to_string_lossy().to_string());
    state.store.update_server(&server).map_err(err)?;
    if was_running {
        state.manager.start(server.clone()).await?;
    }
    Ok(server_view(&state, server))
}

#[tauri::command]
pub async fn generate_host_key(
    state: State<'_, AppState>,
    id: String,
) -> Result<ServerView, String> {
    let mut server = state.store.get_server(&id).map_err(err)?;
    if server.protocol != Protocol::Sftp {
        return Err("this server is not an SFTP server".to_string());
    }
    let was_running = state.manager.is_running(&id);
    if was_running {
        state.manager.stop(&id).await.map_err(err)?;
    }
    if let Some(path) = server.ssh_host_key_path.as_deref() {
        let _ = std::fs::remove_file(path);
    }
    server.ssh_host_key_path = None;
    fransfer_core::sftp::ensure_host_key(&mut server, &state.data_dir, &state.store)
        .map_err(err)?;
    if was_running {
        state.manager.start(server.clone()).await?;
    }
    Ok(server_view(&state, server))
}

// -------------------------------------------------------------------- users

#[tauri::command]
pub fn list_users(state: State<'_, AppState>) -> Result<Vec<UserView>, String> {
    let users = state.store.list_users().map_err(err)?;
    Ok(users.into_iter().map(UserView::from).collect())
}

#[tauri::command]
pub async fn create_user(state: State<'_, AppState>, input: UserInput) -> Result<UserView, String> {
    let mut input = input;
    input.username = input.username.trim().to_string();
    state.store.validate_user(&input, None).map_err(err)?;
    let password_hash = match input.password.as_deref() {
        Some(password) if !password.is_empty() => {
            let password = password.to_string();
            Some(
                tokio::task::spawn_blocking(move || auth::hash_password(&password))
                    .await
                    .map_err(err)?
                    .map_err(err)?,
            )
        }
        _ => None,
    };
    let user = UserConfig {
        id: uuid::Uuid::new_v4().to_string(),
        username: input.username,
        password_hash,
        ssh_public_keys: input
            .ssh_public_keys
            .iter()
            .map(|key| key.trim().to_string())
            .filter(|key| !key.is_empty())
            .collect(),
        permissions: input.permissions,
        enabled: input.enabled,
        server_ids: input.server_ids,
        created_at: now_ms(),
    };
    state.store.insert_user(&user).map_err(err)?;
    Ok(UserView::from(user))
}

#[tauri::command]
pub async fn update_user(
    state: State<'_, AppState>,
    id: String,
    input: UserInput,
) -> Result<UserView, String> {
    let existing = state.store.get_user(&id).map_err(err)?;
    let mut input = input;
    input.username = input.username.trim().to_string();
    state.store.validate_user(&input, Some(&id)).map_err(err)?;

    let password_hash = match input.password.as_deref() {
        None => existing.password_hash.clone(),
        Some("") => None,
        Some(password) => {
            let password = password.to_string();
            Some(
                tokio::task::spawn_blocking(move || auth::hash_password(&password))
                    .await
                    .map_err(err)?
                    .map_err(err)?,
            )
        }
    };
    let user = UserConfig {
        id: existing.id,
        username: input.username,
        password_hash,
        ssh_public_keys: input
            .ssh_public_keys
            .iter()
            .map(|key| key.trim().to_string())
            .filter(|key| !key.is_empty())
            .collect(),
        permissions: input.permissions,
        enabled: input.enabled,
        server_ids: input.server_ids,
        created_at: existing.created_at,
    };
    state.store.update_user(&user).map_err(err)?;
    Ok(UserView::from(user))
}

#[tauri::command]
pub fn delete_user(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.store.delete_user(&id).map_err(err)
}

// ------------------------------------------------------------------ folders

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderInput {
    pub id: Option<String>,
    pub user_id: String,
    pub virtual_path: String,
    pub physical_path: String,
    pub permissions: u32,
}

#[tauri::command]
pub fn list_folders(state: State<'_, AppState>) -> Result<Vec<FolderMapping>, String> {
    state.store.list_folders().map_err(err)
}

#[tauri::command]
pub fn save_folder(
    state: State<'_, AppState>,
    input: FolderInput,
) -> Result<FolderMapping, String> {
    let (virtual_path, physical_path) = state
        .store
        .validate_folder(
            &input.user_id,
            &input.virtual_path,
            &input.physical_path,
            input.id.as_deref(),
        )
        .map_err(err)?;

    match input.id {
        Some(id) => {
            let mut folder = state.store.get_folder(&id).map_err(err)?;
            folder.user_id = input.user_id;
            folder.virtual_path = virtual_path;
            folder.physical_path = physical_path;
            folder.permissions = input.permissions;
            state.store.update_folder(&folder).map_err(err)?;
            Ok(folder)
        }
        None => {
            let folder = FolderMapping {
                id: uuid::Uuid::new_v4().to_string(),
                user_id: input.user_id,
                virtual_path,
                physical_path,
                permissions: input.permissions,
                created_at: now_ms(),
            };
            state.store.insert_folder(&folder).map_err(err)?;
            Ok(folder)
        }
    }
}

#[tauri::command]
pub fn delete_folder(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.store.delete_folder(&id).map_err(err)
}

// ----------------------------------------------------------------- settings

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.store.get_settings().map_err(err)
}

#[tauri::command]
pub fn save_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    if settings.accent.len() != 7 || !settings.accent.starts_with('#') {
        return Err("accent must be a hex color like #a78bfa".to_string());
    }
    if !fransfer_core::models::BACKGROUNDS.contains(&settings.background.as_str()) {
        return Err("unknown background theme".to_string());
    }
    if settings.ui_scale < fransfer_core::models::MIN_UI_SCALE
        || settings.ui_scale > fransfer_core::models::MAX_UI_SCALE
    {
        return Err("text size must be between 90% and 130%".to_string());
    }
    state.store.save_settings(&settings).map_err(err)?;
    crate::autostart::sync(&app, &settings)?;
    Ok(settings)
}

// --------------------------------------------------------------- backup

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupUser {
    id: String,
    username: String,
    password_hash: Option<String>,
    #[serde(default)]
    ssh_public_keys: Vec<String>,
    permissions: u32,
    enabled: bool,
    #[serde(default)]
    server_ids: Vec<String>,
    created_at: i64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Backup {
    format: String,
    version: u32,
    exported_at: i64,
    app_version: String,
    #[serde(default)]
    servers: Vec<ServerConfig>,
    #[serde(default)]
    users: Vec<BackupUser>,
    #[serde(default)]
    folders: Vec<FolderMapping>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    servers: usize,
    users: usize,
    folders: usize,
}

#[tauri::command]
pub fn export_config(state: State<'_, AppState>, path: String) -> Result<usize, String> {
    let servers = state.store.list_servers().map_err(err)?;
    let users = state.store.list_users().map_err(err)?;
    let folders = state.store.list_folders().map_err(err)?;
    let backup = Backup {
        format: "fransfer-backup".to_string(),
        version: 1,
        exported_at: now_ms(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        servers,
        users: users
            .into_iter()
            .map(|user| BackupUser {
                id: user.id,
                username: user.username,
                password_hash: user.password_hash,
                ssh_public_keys: user.ssh_public_keys,
                permissions: user.permissions,
                enabled: user.enabled,
                server_ids: user.server_ids,
                created_at: user.created_at,
            })
            .collect(),
        folders,
    };
    let json = serde_json::to_string_pretty(&backup).map_err(|err| format!("backup: {err}"))?;
    std::fs::write(&path, json).map_err(|err| format!("cannot write {}: {err}", path))?;
    Ok(backup.servers.len() + backup.users.len() + backup.folders.len())
}

#[tauri::command]
pub async fn import_config(
    state: State<'_, AppState>,
    path: String,
) -> Result<ImportSummary, String> {
    let json = std::fs::read_to_string(&path).map_err(|err| format!("cannot read {}: {err}", path))?;
    let backup: Backup =
        serde_json::from_str(&json).map_err(|err| format!("invalid backup file: {err}"))?;
    if backup.format != "fransfer-backup" {
        return Err("this is not a Fransfer backup file".to_string());
    }
    if backup.version != 1 {
        return Err(format!("unsupported backup version {}", backup.version));
    }

    let server_ids: HashSet<&str> = backup.servers.iter().map(|s| s.id.as_str()).collect();
    if server_ids.len() != backup.servers.len() {
        return Err("backup contains duplicate server IDs".to_string());
    }
    let user_ids: HashSet<&str> = backup.users.iter().map(|u| u.id.as_str()).collect();
    if user_ids.len() != backup.users.len() {
        return Err("backup contains duplicate user IDs".to_string());
    }
    for server in &backup.servers {
        if server.id.trim().is_empty() || server.name.trim().is_empty() {
            return Err("backup contains a server without an ID or name".to_string());
        }
    }
    for user in &backup.users {
        if user.id.trim().is_empty() || user.username.trim().is_empty() {
            return Err("backup contains a user without an ID or username".to_string());
        }
        for server_id in &user.server_ids {
            if !server_ids.contains(server_id.as_str()) {
                return Err(format!(
                    "user {} is assigned to unknown server {server_id}",
                    user.username
                ));
            }
        }
    }
    for folder in &backup.folders {
        if !user_ids.contains(folder.user_id.as_str()) {
            return Err(format!(
                "folder {} belongs to unknown user {}",
                folder.virtual_path, folder.user_id
            ));
        }
    }

    state.manager.stop_all().await;
    let users: Vec<UserConfig> = backup
        .users
        .into_iter()
        .map(|user| UserConfig {
            id: user.id,
            username: user.username,
            password_hash: user.password_hash,
            ssh_public_keys: user.ssh_public_keys,
            permissions: user.permissions,
            enabled: user.enabled,
            server_ids: user.server_ids,
            created_at: user.created_at,
        })
        .collect();
    let summary = ImportSummary {
        servers: backup.servers.len(),
        users: users.len(),
        folders: backup.folders.len(),
    };
    state
        .store
        .replace_all(&backup.servers, &users, &backup.folders)
        .map_err(err)?;
    Ok(summary)
}

// ------------------------------------------------------------- monitoring

#[tauri::command]
pub fn get_activity(
    state: State<'_, AppState>,
    server_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<ActivityEvent>, String> {
    state
        .store
        .list_activity(server_id.as_deref(), limit.unwrap_or(300))
        .map_err(err)
}

#[tauri::command]
pub fn clear_activity(state: State<'_, AppState>, server_id: Option<String>) -> Result<(), String> {
    state
        .store
        .clear_activity(server_id.as_deref())
        .map_err(err)
}

#[tauri::command]
pub fn get_transfers(
    state: State<'_, AppState>,
    server_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<TransferRecord>, String> {
    state
        .store
        .list_transfers(server_id.as_deref(), limit.unwrap_or(100))
        .map_err(err)
}

#[tauri::command]
pub fn clear_transfers(
    state: State<'_, AppState>,
    server_id: Option<String>,
) -> Result<(), String> {
    state
        .store
        .clear_transfers(server_id.as_deref())
        .map_err(err)
}

#[tauri::command]
pub fn get_connections(state: State<'_, AppState>) -> Vec<ConnectionInfo> {
    state.metrics.connections()
}

#[tauri::command]
pub fn get_overview(state: State<'_, AppState>) -> Overview {
    state.overview()
}

#[tauri::command]
pub fn get_data_dir(state: State<'_, AppState>) -> String {
    state.data_dir.to_string_lossy().to_string()
}

#[tauri::command]
pub fn get_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

// ---------------------------------------------------------------- systemd

#[tauri::command]
pub fn install_systemd_service(state: State<'_, AppState>) -> Result<String, String> {
    systemd::install(&state.data_dir)
}

#[tauri::command]
pub fn remove_systemd_service() -> Result<String, String> {
    systemd::remove()
}

#[tauri::command]
pub fn get_systemd_status() -> String {
    systemd::status()
}

// ----------------------------------------------------------------- export

fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[tauri::command]
pub fn export_activity(
    state: State<'_, AppState>,
    server_id: Option<String>,
    path: String,
) -> Result<usize, String> {
    let events = state
        .store
        .list_activity(server_id.as_deref(), 2000)
        .map_err(err)?;
    let mut out = String::from("id,timestamp,level,server,message\n");
    for event in &events {
        let timestamp = chrono::DateTime::from_timestamp_millis(event.created_at)
            .map(|value| value.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_else(|| event.created_at.to_string());
        let level = match event.level {
            LogLevel::Info => "info",
            LogLevel::Warning => "warning",
            LogLevel::Error => "error",
        };
        out.push_str(&format!(
            "{},{},{},{},{}\n",
            event.id,
            timestamp,
            level,
            csv_field(event.server_name.as_deref().unwrap_or("")),
            csv_field(&event.message),
        ));
    }
    std::fs::write(&path, out).map_err(|err| format!("cannot write {}: {err}", path))?;
    Ok(events.len())
}

// ---------------------------------------------------------- notifications

#[tauri::command]
pub fn send_test_notification(app: tauri::AppHandle) -> Result<(), String> {
    crate::notify::send_test(&app).map_err(err)
}

// Keep the manager type referenced so the Tauri crate treats the core as a
// direct dependency even if command bodies change.
#[allow(dead_code)]
fn _manager_type(_: &ServerManager) {}

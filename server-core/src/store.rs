//! SQLite-backed configuration, user, folder and history storage.
//!
//! Secrets are never stored in the database: user passwords are Argon2id
//! hashes, TLS private keys and SSH host keys live in permission-restricted
//! files referenced by path.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::auth;
use crate::error::{CoreError, CoreResult};
use crate::models::*;

pub struct ConfigStore {
    conn: Mutex<Connection>,
    path: PathBuf,
}

impl ConfigStore {
    pub fn open(path: impl AsRef<Path>) -> CoreResult<Arc<Self>> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(SCHEMA)?;
        Ok(Arc::new(Self {
            conn: Mutex::new(conn),
            path,
        }))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    // ---------------------------------------------------------------- servers

    pub fn list_servers(&self) -> CoreResult<Vec<ServerConfig>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, protocol, bind_address, port, passive_start, passive_end, \
             implicit_tls, tls_cert_path, tls_key_path, ssh_host_key_path, max_connections, \
             allowed_ips, auto_start, created_at FROM servers ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], row_to_server)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_server(&self, id: &str) -> CoreResult<ServerConfig> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT id, name, protocol, bind_address, port, passive_start, passive_end, \
             implicit_tls, tls_cert_path, tls_key_path, ssh_host_key_path, max_connections, \
             allowed_ips, auto_start, created_at FROM servers WHERE id = ?1",
            params![id],
            row_to_server,
        )
        .optional()?
        .ok_or_else(|| CoreError::not_found("server not found"))
    }

    pub fn insert_server(&self, server: &ServerConfig) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO servers (id, name, protocol, bind_address, port, passive_start, passive_end, \
             implicit_tls, tls_cert_path, tls_key_path, ssh_host_key_path, max_connections, \
             allowed_ips, auto_start, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            params![
                server.id,
                server.name,
                protocol_str(server.protocol),
                server.bind_address,
                server.port,
                server.passive_port_start,
                server.passive_port_end,
                server.implicit_tls as i64,
                server.tls_cert_path,
                server.tls_key_path,
                server.ssh_host_key_path,
                server.max_connections,
                serde_json::to_string(&server.allowed_ips).unwrap_or_else(|_| "[]".into()),
                server.auto_start as i64,
                server.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn update_server(&self, server: &ServerConfig) -> CoreResult<()> {
        let conn = self.conn.lock();
        let changed = conn.execute(
            "UPDATE servers SET name=?2, protocol=?3, bind_address=?4, port=?5, passive_start=?6, \
             passive_end=?7, implicit_tls=?8, tls_cert_path=?9, tls_key_path=?10, \
             ssh_host_key_path=?11, max_connections=?12, allowed_ips=?13, auto_start=?14 WHERE id=?1",
            params![
                server.id,
                server.name,
                protocol_str(server.protocol),
                server.bind_address,
                server.port,
                server.passive_port_start,
                server.passive_port_end,
                server.implicit_tls as i64,
                server.tls_cert_path,
                server.tls_key_path,
                server.ssh_host_key_path,
                server.max_connections,
                serde_json::to_string(&server.allowed_ips).unwrap_or_else(|_| "[]".into()),
                server.auto_start as i64,
            ],
        )?;
        if changed == 0 {
            return Err(CoreError::not_found("server not found"));
        }
        Ok(())
    }

    pub fn delete_server(&self, id: &str) -> CoreResult<()> {
        let conn = self.conn.lock();
        let deleted = conn.execute("DELETE FROM servers WHERE id = ?1", params![id])?;
        if deleted == 0 {
            return Err(CoreError::not_found("server not found"));
        }
        let mut stmt = conn.prepare("SELECT id, server_ids FROM users")?;
        let users: Vec<(String, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .filter_map(|r| r.ok())
            .collect();
        for (user_id, json) in users {
            let mut ids: Vec<String> = serde_json::from_str(&json).unwrap_or_default();
            if ids.iter().any(|s| s == id) {
                ids.retain(|s| s != id);
                let updated = serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into());
                conn.execute(
                    "UPDATE users SET server_ids = ?1 WHERE id = ?2",
                    params![updated, user_id],
                )?;
            }
        }
        Ok(())
    }

    pub fn port_in_use(
        &self,
        port: u16,
        bind_address: &str,
        exclude_id: Option<&str>,
    ) -> CoreResult<Option<String>> {
        let conn = self.conn.lock();
        let mut stmt =
            conn.prepare("SELECT id, bind_address FROM servers WHERE port = ?1 AND id <> ?2")?;
        let rows: Vec<(String, String)> = stmt
            .query_map(params![port, exclude_id.unwrap_or("")], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows
            .into_iter()
            .find(|(_, bind)| binds_overlap(bind, bind_address))
            .map(|(id, _)| id))
    }

    pub fn validate_server(&self, input: &ServerInput, exclude_id: Option<&str>) -> CoreResult<()> {
        let name = input.name.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err(CoreError::invalid("server name must be 1-64 characters"));
        }
        if input.port == 0 {
            return Err(CoreError::invalid("port must be between 1 and 65535"));
        }
        input
            .bind_address
            .parse::<std::net::IpAddr>()
            .map_err(|_| CoreError::invalid("bind address must be a valid IP address"))?;
        match (input.passive_port_start, input.passive_port_end) {
            (Some(start), Some(end)) => {
                if start == 0 || end == 0 || start > end {
                    return Err(CoreError::invalid("invalid passive port range"));
                }
            }
            (None, None) => {}
            _ => return Err(CoreError::invalid("passive port range needs both bounds")),
        }
        if input.max_connections == 0 || input.max_connections > 10_000 {
            return Err(CoreError::invalid("connection limit must be 1-10000"));
        }
        for ip in &input.allowed_ips {
            let ip = ip.trim();
            if ip.is_empty() {
                continue;
            }
            if ip.parse::<std::net::IpAddr>().is_err() && ip.parse::<ipnet::IpNet>().is_err() {
                return Err(CoreError::invalid(format!("invalid IP or CIDR: {ip}")));
            }
        }
        if let Some(conflict) = self.port_in_use(input.port, &input.bind_address, exclude_id)? {
            return Err(CoreError::invalid(format!(
                "port {} is already used by server {conflict}",
                input.port
            )));
        }
        Ok(())
    }

    // ------------------------------------------------------------------ users

    pub fn list_users(&self) -> CoreResult<Vec<UserConfig>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, username, password_hash, ssh_public_keys, permissions, enabled, \
             server_ids, created_at FROM users ORDER BY username ASC",
        )?;
        let rows = stmt.query_map([], row_to_user)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn users_for_server(&self, server_id: &str) -> CoreResult<Vec<UserConfig>> {
        Ok(self
            .list_users()?
            .into_iter()
            .filter(|u| u.server_ids.iter().any(|s| s == server_id))
            .collect())
    }

    pub fn get_user(&self, id: &str) -> CoreResult<UserConfig> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT id, username, password_hash, ssh_public_keys, permissions, enabled, \
             server_ids, created_at FROM users WHERE id = ?1",
            params![id],
            row_to_user,
        )
        .optional()?
        .ok_or_else(|| CoreError::not_found("user not found"))
    }

    pub fn get_user_by_username(&self, username: &str) -> CoreResult<Option<UserConfig>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT id, username, password_hash, ssh_public_keys, permissions, enabled, \
             server_ids, created_at FROM users WHERE username = ?1",
            params![username],
            row_to_user,
        )
        .optional()
        .map_err(CoreError::from)
    }

    pub fn insert_user(&self, user: &UserConfig) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO users (id, username, password_hash, ssh_public_keys, permissions, \
             enabled, server_ids, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                user.id,
                user.username,
                user.password_hash,
                serde_json::to_string(&user.ssh_public_keys).unwrap_or_else(|_| "[]".into()),
                user.permissions,
                user.enabled as i64,
                serde_json::to_string(&user.server_ids).unwrap_or_else(|_| "[]".into()),
                user.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn update_user(&self, user: &UserConfig) -> CoreResult<()> {
        let conn = self.conn.lock();
        let changed = conn.execute(
            "UPDATE users SET username=?2, password_hash=?3, ssh_public_keys=?4, \
             permissions=?5, enabled=?6, server_ids=?7 WHERE id=?1",
            params![
                user.id,
                user.username,
                user.password_hash,
                serde_json::to_string(&user.ssh_public_keys).unwrap_or_else(|_| "[]".into()),
                user.permissions,
                user.enabled as i64,
                serde_json::to_string(&user.server_ids).unwrap_or_else(|_| "[]".into()),
            ],
        )?;
        if changed == 0 {
            return Err(CoreError::not_found("user not found"));
        }
        Ok(())
    }

    pub fn delete_user(&self, id: &str) -> CoreResult<()> {
        let conn = self.conn.lock();
        let deleted = conn.execute("DELETE FROM users WHERE id = ?1", params![id])?;
        if deleted == 0 {
            return Err(CoreError::not_found("user not found"));
        }
        Ok(())
    }

    pub fn username_in_use(&self, username: &str, exclude_id: Option<&str>) -> CoreResult<bool> {
        let conn = self.conn.lock();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM users WHERE username = ?1 AND id <> ?2",
            params![username, exclude_id.unwrap_or("")],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub fn validate_user(&self, input: &UserInput, exclude_id: Option<&str>) -> CoreResult<()> {
        let username = input.username.trim();
        if !auth::valid_username(username) {
            return Err(CoreError::invalid(
                "username must be 1-32 characters (letters, digits, '.', '_', '-')",
            ));
        }
        if self.username_in_use(username, exclude_id)? {
            return Err(CoreError::invalid("username is already in use"));
        }
        if let Some(password) = &input.password {
            if !password.is_empty() && password.chars().count() < 4 {
                return Err(CoreError::invalid("password must be at least 4 characters"));
            }
        }
        auth::validate_public_keys(&input.ssh_public_keys)?;
        for server_id in &input.server_ids {
            self.get_server(server_id)?;
        }
        Ok(())
    }

    // ---------------------------------------------------------------- folders

    pub fn list_folders(&self) -> CoreResult<Vec<FolderMapping>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, user_id, virtual_path, physical_path, permissions, created_at \
             FROM folders ORDER BY user_id ASC, virtual_path ASC",
        )?;
        let rows = stmt.query_map([], row_to_folder)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn list_folders_for_user(&self, user_id: &str) -> CoreResult<Vec<FolderMapping>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, user_id, virtual_path, physical_path, permissions, created_at \
             FROM folders WHERE user_id = ?1 ORDER BY virtual_path ASC",
        )?;
        let rows = stmt.query_map(params![user_id], row_to_folder)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_folder(&self, id: &str) -> CoreResult<FolderMapping> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT id, user_id, virtual_path, physical_path, permissions, created_at \
             FROM folders WHERE id = ?1",
            params![id],
            row_to_folder,
        )
        .optional()?
        .ok_or_else(|| CoreError::not_found("folder not found"))
    }

    pub fn insert_folder(&self, folder: &FolderMapping) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO folders (id, user_id, virtual_path, physical_path, permissions, created_at) \
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                folder.id,
                folder.user_id,
                folder.virtual_path,
                folder.physical_path,
                folder.permissions,
                folder.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn update_folder(&self, folder: &FolderMapping) -> CoreResult<()> {
        let conn = self.conn.lock();
        let changed = conn.execute(
            "UPDATE folders SET user_id=?2, virtual_path=?3, physical_path=?4, permissions=?5 \
             WHERE id=?1",
            params![
                folder.id,
                folder.user_id,
                folder.virtual_path,
                folder.physical_path,
                folder.permissions,
            ],
        )?;
        if changed == 0 {
            return Err(CoreError::not_found("folder not found"));
        }
        Ok(())
    }

    pub fn delete_folder(&self, id: &str) -> CoreResult<()> {
        let conn = self.conn.lock();
        let deleted = conn.execute("DELETE FROM folders WHERE id = ?1", params![id])?;
        if deleted == 0 {
            return Err(CoreError::not_found("folder not found"));
        }
        Ok(())
    }

    pub fn folder_path_in_use(
        &self,
        user_id: &str,
        virtual_path: &str,
        exclude_id: Option<&str>,
    ) -> CoreResult<bool> {
        let conn = self.conn.lock();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM folders WHERE user_id = ?1 AND virtual_path = ?2 AND id <> ?3",
            params![user_id, virtual_path, exclude_id.unwrap_or("")],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub fn validate_folder(
        &self,
        user_id: &str,
        virtual_path: &str,
        physical_path: &str,
        exclude_id: Option<&str>,
    ) -> CoreResult<(String, String)> {
        self.get_user(user_id)?;
        let virtual_path = crate::vfs::normalize(virtual_path)?;
        let physical = PathBuf::from(physical_path);
        if !physical.is_dir() {
            return Err(CoreError::invalid(
                "physical path must be an existing directory",
            ));
        }
        let canonical = std::fs::canonicalize(&physical)?;
        if self.folder_path_in_use(user_id, &virtual_path, exclude_id)? {
            return Err(CoreError::invalid(
                "this virtual path is already mapped for the user",
            ));
        }
        Ok((virtual_path, canonical.to_string_lossy().to_string()))
    }

    // --------------------------------------------------------------- settings

    pub fn get_settings(&self) -> CoreResult<AppSettings> {
        let conn = self.conn.lock();
        let value: Option<String> = conn
            .query_row("SELECT value FROM settings WHERE key = 'app'", [], |row| {
                row.get(0)
            })
            .optional()?;
        match value {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> CoreResult<()> {
        let conn = self.conn.lock();
        let json = serde_json::to_string(settings)
            .map_err(|e| CoreError::Other(format!("settings: {e}")))?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app', ?1) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    // --------------------------------------------------------------- activity

    pub fn add_activity(
        &self,
        server_id: Option<&str>,
        server_name: Option<&str>,
        level: LogLevel,
        message: &str,
    ) -> CoreResult<i64> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO activity (server_id, server_name, level, message, created_at) \
             VALUES (?1,?2,?3,?4,?5)",
            params![server_id, server_name, level_str(level), message, now_ms(),],
        )?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "DELETE FROM activity WHERE id NOT IN \
             (SELECT id FROM activity ORDER BY id DESC LIMIT 2000)",
            [],
        )?;
        Ok(id)
    }

    pub fn list_activity(
        &self,
        server_id: Option<&str>,
        limit: usize,
    ) -> CoreResult<Vec<ActivityEvent>> {
        let conn = self.conn.lock();
        let limit = limit.clamp(1, 2000) as i64;
        let mut out = Vec::new();
        if let Some(server_id) = server_id {
            let mut stmt = conn.prepare(
                "SELECT id, server_id, server_name, level, message, created_at FROM activity \
                 WHERE server_id = ?1 ORDER BY id DESC LIMIT ?2",
            )?;
            for row in stmt.query_map(params![server_id, limit], row_to_activity)? {
                out.push(row?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, server_id, server_name, level, message, created_at FROM activity \
                 ORDER BY id DESC LIMIT ?1",
            )?;
            for row in stmt.query_map(params![limit], row_to_activity)? {
                out.push(row?);
            }
        }
        Ok(out)
    }

    pub fn clear_activity(&self, server_id: Option<&str>) -> CoreResult<()> {
        let conn = self.conn.lock();
        match server_id {
            Some(id) => {
                conn.execute("DELETE FROM activity WHERE server_id = ?1", params![id])?;
            }
            None => {
                conn.execute("DELETE FROM activity", [])?;
            }
        }
        Ok(())
    }

    // -------------------------------------------------------------- transfers

    pub fn add_transfer(&self, record: &TransferRecord) -> CoreResult<i64> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO transfers (server_id, server_name, username, path, direction, bytes, \
             duration_ms, status, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                record.server_id,
                record.server_name,
                record.username,
                record.path,
                record.direction,
                record.bytes,
                record.duration_ms,
                match record.status {
                    TransferStatus::Complete => "complete",
                    TransferStatus::Failed => "failed",
                },
                record.created_at,
            ],
        )?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "DELETE FROM transfers WHERE id NOT IN \
             (SELECT id FROM transfers ORDER BY id DESC LIMIT 2000)",
            [],
        )?;
        Ok(id)
    }

    pub fn list_transfers(
        &self,
        server_id: Option<&str>,
        limit: usize,
    ) -> CoreResult<Vec<TransferRecord>> {
        let conn = self.conn.lock();
        let limit = limit.clamp(1, 2000) as i64;
        let mut out = Vec::new();
        if let Some(server_id) = server_id {
            let mut stmt = conn.prepare(
                "SELECT id, server_id, server_name, username, path, direction, bytes, \
                 duration_ms, status, created_at FROM transfers WHERE server_id = ?1 \
                 ORDER BY id DESC LIMIT ?2",
            )?;
            for row in stmt.query_map(params![server_id, limit], row_to_transfer)? {
                out.push(row?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, server_id, server_name, username, path, direction, bytes, \
                 duration_ms, status, created_at FROM transfers ORDER BY id DESC LIMIT ?1",
            )?;
            for row in stmt.query_map(params![limit], row_to_transfer)? {
                out.push(row?);
            }
        }
        Ok(out)
    }

    pub fn clear_transfers(&self, server_id: Option<&str>) -> CoreResult<()> {
        let conn = self.conn.lock();
        match server_id {
            Some(id) => {
                conn.execute("DELETE FROM transfers WHERE server_id = ?1", params![id])?;
            }
            None => {
                conn.execute("DELETE FROM transfers", [])?;
            }
        }
        Ok(())
    }

    /// Replaces the whole configuration atomically. Used by the JSON backup
    /// restore; the caller is responsible for stopping running servers first.
    pub fn replace_all(
        &self,
        servers: &[ServerConfig],
        users: &[UserConfig],
        folders: &[FolderMapping],
    ) -> CoreResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        tx.execute_batch("DELETE FROM folders; DELETE FROM users; DELETE FROM servers;")?;
        for server in servers {
            tx.execute(
                "INSERT INTO servers (id, name, protocol, bind_address, port, passive_start, passive_end, \
                 implicit_tls, tls_cert_path, tls_key_path, ssh_host_key_path, max_connections, \
                 allowed_ips, auto_start, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
                params![
                    server.id,
                    server.name,
                    protocol_str(server.protocol),
                    server.bind_address,
                    server.port,
                    server.passive_port_start,
                    server.passive_port_end,
                    server.implicit_tls as i64,
                    server.tls_cert_path,
                    server.tls_key_path,
                    server.ssh_host_key_path,
                    server.max_connections,
                    serde_json::to_string(&server.allowed_ips).unwrap_or_else(|_| "[]".into()),
                    server.auto_start as i64,
                    server.created_at,
                ],
            )?;
        }
        for user in users {
            tx.execute(
                "INSERT INTO users (id, username, password_hash, ssh_public_keys, permissions, \
                 enabled, server_ids, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    user.id,
                    user.username,
                    user.password_hash,
                    serde_json::to_string(&user.ssh_public_keys).unwrap_or_else(|_| "[]".into()),
                    user.permissions,
                    user.enabled as i64,
                    serde_json::to_string(&user.server_ids).unwrap_or_else(|_| "[]".into()),
                    user.created_at,
                ],
            )?;
        }
        for folder in folders {
            tx.execute(
                "INSERT INTO folders (id, user_id, virtual_path, physical_path, permissions, created_at) \
                 VALUES (?1,?2,?3,?4,?5,?6)",
                params![
                    folder.id,
                    folder.user_id,
                    folder.virtual_path,
                    folder.physical_path,
                    folder.permissions,
                    folder.created_at,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

fn row_to_server(row: &Row<'_>) -> rusqlite::Result<ServerConfig> {
    let protocol: String = row.get("protocol")?;
    Ok(ServerConfig {
        id: row.get("id")?,
        name: row.get("name")?,
        protocol: protocol_from_str(&protocol),
        bind_address: row.get("bind_address")?,
        port: row.get("port")?,
        passive_port_start: row.get("passive_start")?,
        passive_port_end: row.get("passive_end")?,
        implicit_tls: row.get::<_, i64>("implicit_tls")? != 0,
        tls_cert_path: row.get("tls_cert_path")?,
        tls_key_path: row.get("tls_key_path")?,
        ssh_host_key_path: row.get("ssh_host_key_path")?,
        max_connections: row.get("max_connections")?,
        allowed_ips: serde_json::from_str(&row.get::<_, String>("allowed_ips")?)
            .unwrap_or_default(),
        auto_start: row.get::<_, i64>("auto_start")? != 0,
        created_at: row.get("created_at")?,
    })
}

fn row_to_user(row: &Row<'_>) -> rusqlite::Result<UserConfig> {
    Ok(UserConfig {
        id: row.get("id")?,
        username: row.get("username")?,
        password_hash: row.get("password_hash")?,
        ssh_public_keys: serde_json::from_str(&row.get::<_, String>("ssh_public_keys")?)
            .unwrap_or_default(),
        permissions: row.get("permissions")?,
        enabled: row.get::<_, i64>("enabled")? != 0,
        server_ids: serde_json::from_str(&row.get::<_, String>("server_ids")?).unwrap_or_default(),
        created_at: row.get("created_at")?,
    })
}

fn row_to_folder(row: &Row<'_>) -> rusqlite::Result<FolderMapping> {
    Ok(FolderMapping {
        id: row.get("id")?,
        user_id: row.get("user_id")?,
        virtual_path: row.get("virtual_path")?,
        physical_path: row.get("physical_path")?,
        permissions: row.get("permissions")?,
        created_at: row.get("created_at")?,
    })
}

fn row_to_activity(row: &Row<'_>) -> rusqlite::Result<ActivityEvent> {
    let level: String = row.get("level")?;
    Ok(ActivityEvent {
        id: row.get("id")?,
        server_id: row.get("server_id")?,
        server_name: row.get("server_name")?,
        level: level_from_str(&level),
        message: row.get("message")?,
        created_at: row.get("created_at")?,
    })
}

fn row_to_transfer(row: &Row<'_>) -> rusqlite::Result<TransferRecord> {
    let status: String = row.get("status")?;
    Ok(TransferRecord {
        id: row.get("id")?,
        server_id: row.get("server_id")?,
        server_name: row.get("server_name")?,
        username: row.get("username")?,
        path: row.get("path")?,
        direction: row.get("direction")?,
        bytes: row.get("bytes")?,
        duration_ms: row.get("duration_ms")?,
        status: if status == "failed" {
            TransferStatus::Failed
        } else {
            TransferStatus::Complete
        },
        created_at: row.get("created_at")?,
    })
}

fn protocol_str(protocol: Protocol) -> &'static str {
    match protocol {
        Protocol::Ftp => "ftp",
        Protocol::Ftps => "ftps",
        Protocol::Sftp => "sftp",
    }
}

fn protocol_from_str(value: &str) -> Protocol {
    match value {
        "ftps" => Protocol::Ftps,
        "sftp" => Protocol::Sftp,
        _ => Protocol::Ftp,
    }
}

fn level_str(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Info => "info",
        LogLevel::Warning => "warning",
        LogLevel::Error => "error",
    }
}

fn level_from_str(value: &str) -> LogLevel {
    match value {
        "warning" => LogLevel::Warning,
        "error" => LogLevel::Error,
        _ => LogLevel::Info,
    }
}

fn binds_overlap(a: &str, b: &str) -> bool {
    let wildcard = |s: &str| s == "0.0.0.0" || s == "::" || s == "[::]";
    wildcard(a) || wildcard(b) || a == b
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS servers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    protocol TEXT NOT NULL,
    bind_address TEXT NOT NULL DEFAULT '0.0.0.0',
    port INTEGER NOT NULL,
    passive_start INTEGER,
    passive_end INTEGER,
    implicit_tls INTEGER NOT NULL DEFAULT 0,
    tls_cert_path TEXT,
    tls_key_path TEXT,
    ssh_host_key_path TEXT,
    max_connections INTEGER NOT NULL DEFAULT 50,
    allowed_ips TEXT NOT NULL DEFAULT '[]',
    auto_start INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT,
    ssh_public_keys TEXT NOT NULL DEFAULT '[]',
    permissions INTEGER NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    server_ids TEXT NOT NULL DEFAULT '[]',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS folders (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    virtual_path TEXT NOT NULL,
    physical_path TEXT NOT NULL,
    permissions INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (user_id, virtual_path)
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS activity (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    server_id TEXT,
    server_name TEXT,
    level TEXT NOT NULL,
    message TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS transfers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    server_id TEXT,
    server_name TEXT,
    username TEXT,
    path TEXT NOT NULL,
    direction TEXT NOT NULL,
    bytes INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'complete',
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_activity_created ON activity(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_activity_server ON activity(server_id, id DESC);
CREATE INDEX IF NOT EXISTS idx_transfers_server ON transfers(server_id, id DESC);
CREATE INDEX IF NOT EXISTS idx_folders_user ON folders(user_id);
"#;

//! Password hashing and SSH public key helpers.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use russh::keys::ssh_key::PublicKey;

use crate::error::{CoreError, CoreResult};

pub fn hash_password(password: &str) -> CoreResult<String> {
    if password.is_empty() {
        return Err(CoreError::invalid("password must not be empty"));
    }
    let salt = SaltString::generate(&mut rand::rngs::OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| CoreError::Other(format!("hash: {e}")))
}

pub fn verify_password(hash: &str, password: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

pub fn valid_username(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
        && !name.starts_with('.')
        && !name.starts_with('-')
}

/// Parse an OpenSSH public key line, tolerating a leading options field as
/// found in `authorized_keys`.
pub fn parse_public_key(line: &str) -> Option<PublicKey> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    if let Ok(key) = PublicKey::from_openssh(line) {
        return Some(key);
    }
    const PREFIXES: [&str; 5] = [
        "sk-ssh-ed25519@openssh.com",
        "sk-ecdsa-sha2-nistp256@openssh.com",
        "ecdsa-sha2-",
        "ssh-ed25519",
        "ssh-rsa",
    ];
    for prefix in PREFIXES {
        if let Some(idx) = line.find(prefix) {
            if let Ok(key) = PublicKey::from_openssh(&line[idx..]) {
                return Some(key);
            }
        }
    }
    None
}

pub fn key_authorized(authorized: &[String], key: &PublicKey) -> bool {
    authorized
        .iter()
        .filter_map(|line| parse_public_key(line))
        .any(|candidate| &candidate == key)
}

/// Validate a list of public keys, returning the first error message.
pub fn validate_public_keys(keys: &[String]) -> CoreResult<()> {
    for key in keys {
        let key = key.trim();
        if key.is_empty() || key.starts_with('#') {
            continue;
        }
        if parse_public_key(key).is_none() {
            return Err(CoreError::invalid(format!(
                "invalid SSH public key: {}",
                key.chars().take(48).collect::<String>()
            )));
        }
    }
    Ok(())
}

//! TLS certificate loading and self-signed certificate generation.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustls::ServerConfig;
use tokio_rustls::TlsAcceptor;

use crate::error::{CoreError, CoreResult};

pub fn load_acceptor(cert_path: &Path, key_path: &Path) -> CoreResult<TlsAcceptor> {
    let config = load_server_config(cert_path, key_path)?;
    Ok(TlsAcceptor::from(config))
}

pub fn load_server_config(cert_path: &Path, key_path: &Path) -> CoreResult<Arc<ServerConfig>> {
    if !cert_path.exists() {
        return Err(CoreError::Tls(format!(
            "certificate not found: {}",
            cert_path.display()
        )));
    }
    if !key_path.exists() {
        return Err(CoreError::Tls(format!(
            "private key not found: {}",
            key_path.display()
        )));
    }
    let certs: Vec<_> = rustls_pemfile::certs(&mut BufReader::new(File::open(cert_path)?))
        .collect::<Result<_, _>>()
        .map_err(|e| CoreError::Tls(format!("certificate: {e}")))?;
    if certs.is_empty() {
        return Err(CoreError::Tls(
            "certificate file contains no certificates".into(),
        ));
    }
    let key = rustls_pemfile::private_key(&mut BufReader::new(File::open(key_path)?))
        .map_err(|e| CoreError::Tls(format!("private key: {e}")))?
        .ok_or_else(|| CoreError::Tls("private key file contains no key".into()))?;
    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|e| CoreError::Tls(format!("invalid TLS material: {e}")))?;
    Ok(Arc::new(config))
}

/// Generate a self-signed certificate valid for localhost, the machine
/// hostname and the given extra IP addresses.
pub fn generate_self_signed(
    directory: &Path,
    common_name: &str,
    extra_ips: &[std::net::IpAddr],
) -> CoreResult<(PathBuf, PathBuf)> {
    use rcgen::{CertificateParams, DnType, KeyPair, SanType};

    std::fs::create_dir_all(directory)?;
    let mut params = CertificateParams::new(vec!["localhost".to_string()])
        .map_err(|e| CoreError::Tls(format!("certificate parameters: {e}")))?;
    params
        .distinguished_name
        .push(DnType::CommonName, common_name);
    params.not_after = rcgen::date_time_ymd(2036, 12, 31);
    for ip in [
        std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
        std::net::IpAddr::V6(std::net::Ipv6Addr::LOCALHOST),
    ]
    .into_iter()
    .chain(extra_ips.iter().copied())
    {
        params.subject_alt_names.push(SanType::IpAddress(ip));
    }
    if let Ok(hostname) = std::env::var("HOSTNAME") {
        if !hostname.trim().is_empty() {
            let name = hostname.trim();
            match rcgen::Ia5String::try_from(name) {
                Ok(value) => params.subject_alt_names.push(SanType::DnsName(value)),
                Err(error) => tracing::debug!("skipping hostname SAN {name:?}: {error}"),
            }
        }
    }

    let key_pair =
        KeyPair::generate().map_err(|e| CoreError::Tls(format!("key generation: {e}")))?;
    let cert = params
        .self_signed(&key_pair)
        .map_err(|e| CoreError::Tls(format!("certificate generation: {e}")))?;

    let cert_path = directory.join("cert.pem");
    let key_path = directory.join("key.pem");
    std::fs::write(&cert_path, cert.pem())?;
    std::fs::write(&key_path, key_pair.serialize_pem())?;
    restrict_permissions(&key_path)?;
    Ok((cert_path, key_path))
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) -> CoreResult<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(())
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) -> CoreResult<()> {
    Ok(())
}

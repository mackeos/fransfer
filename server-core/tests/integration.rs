use std::sync::Arc;
use std::time::Duration;

use fransfer_core::auth;
use fransfer_core::models::{FolderMapping, Permission, Protocol, ServerConfig, UserConfig};
use fransfer_core::{ConfigStore, Metrics, ServerManager};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

const PORT: u16 = 2137;

async fn read_line<R: AsyncRead + Unpin>(reader: &mut BufReader<R>) -> String {
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .await
        .expect("read control line");
    line.trim_end().to_string()
}

fn parse_pasv(response: &str) -> u16 {
    let open = response.rfind('(').expect("pasv open") + 1;
    let close = response.rfind(')').expect("pasv close");
    let numbers: Vec<u16> = response[open..close]
        .split(',')
        .map(|part| part.trim().parse().expect("pasv octet"))
        .collect();
    numbers[4] * 256 + numbers[5]
}

#[tokio::test]
async fn ftp_login_list_download_and_upload() {
    let temp = tempfile::tempdir().expect("temp dir");
    let share = temp.path().join("share");
    std::fs::create_dir_all(&share).expect("share dir");
    std::fs::write(share.join("hello.txt"), b"hello fransfer\n").expect("seed file");

    let data_dir = temp.path().to_path_buf();
    let store = ConfigStore::open(data_dir.join("test.db")).expect("store");
    let server = ServerConfig {
        id: "srv-test".to_string(),
        name: "Test FTP".to_string(),
        protocol: Protocol::Ftp,
        bind_address: "127.0.0.1".to_string(),
        port: PORT,
        passive_port_start: None,
        passive_port_end: None,
        implicit_tls: false,
        tls_cert_path: None,
        tls_key_path: None,
        ssh_host_key_path: None,
        max_connections: 10,
        allowed_ips: vec![],
        auto_start: false,
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_server(&server).expect("insert server");

    let hash = auth::hash_password("password").expect("hash");
    let user = UserConfig {
        id: "usr-test".to_string(),
        username: "tester".to_string(),
        password_hash: Some(hash),
        ssh_public_keys: vec![],
        permissions: Permission::all().bits(),
        enabled: true,
        server_ids: vec!["srv-test".to_string()],
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_user(&user).expect("insert user");

    let folder = FolderMapping {
        id: "fld-test".to_string(),
        user_id: "usr-test".to_string(),
        virtual_path: "/".to_string(),
        physical_path: share.to_string_lossy().to_string(),
        permissions: Permission::all().bits(),
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_folder(&folder).expect("insert folder");

    let metrics = Metrics::new(store.clone());
    let manager = ServerManager::new(store.clone(), metrics, data_dir);
    manager.start(server.clone()).await.expect("server starts");

    let test = async {
        let stream = TcpStream::connect(("127.0.0.1", PORT))
            .await
            .expect("connect control");
        let mut reader = BufReader::new(stream);
        let greeting = read_line(&mut reader).await;
        assert!(
            greeting.starts_with("220"),
            "unexpected greeting: {greeting}"
        );

        reader
            .get_mut()
            .write_all(b"USER tester\r\n")
            .await
            .unwrap();
        assert!(read_line(&mut reader).await.starts_with("331"));

        reader
            .get_mut()
            .write_all(b"PASS password\r\n")
            .await
            .unwrap();
        assert!(read_line(&mut reader).await.starts_with("230"));

        reader.get_mut().write_all(b"PWD\r\n").await.unwrap();
        assert!(read_line(&mut reader).await.starts_with("257"));

        reader.get_mut().write_all(b"PASV\r\n").await.unwrap();
        let pasv = read_line(&mut reader).await;
        assert!(pasv.starts_with("227"), "pasv failed: {pasv}");
        let data_port = parse_pasv(&pasv);

        let mut data = TcpStream::connect(("127.0.0.1", data_port))
            .await
            .expect("connect data");
        reader.get_mut().write_all(b"LIST\r\n").await.unwrap();
        assert!(read_line(&mut reader).await.starts_with("150"));
        let mut listing = Vec::new();
        data.read_to_end(&mut listing).await.unwrap();
        let listing = String::from_utf8_lossy(&listing).to_string();
        assert!(listing.contains("hello.txt"), "listing: {listing}");
        assert!(read_line(&mut reader).await.starts_with("226"));

        reader.get_mut().write_all(b"PASV\r\n").await.unwrap();
        let pasv = read_line(&mut reader).await;
        let data_port = parse_pasv(&pasv);
        let mut data = TcpStream::connect(("127.0.0.1", data_port))
            .await
            .expect("connect data 2");
        reader
            .get_mut()
            .write_all(b"RETR hello.txt\r\n")
            .await
            .unwrap();
        assert!(read_line(&mut reader).await.starts_with("150"));
        let mut body = Vec::new();
        data.read_to_end(&mut body).await.unwrap();
        assert_eq!(body, b"hello fransfer\n");
        assert!(read_line(&mut reader).await.starts_with("226"));

        reader.get_mut().write_all(b"PASV\r\n").await.unwrap();
        let pasv = read_line(&mut reader).await;
        let data_port = parse_pasv(&pasv);
        let mut data = TcpStream::connect(("127.0.0.1", data_port))
            .await
            .expect("connect data 3");
        reader
            .get_mut()
            .write_all(b"STOR upload.txt\r\n")
            .await
            .unwrap();
        assert!(read_line(&mut reader).await.starts_with("150"));
        data.write_all(b"uploaded\n").await.unwrap();
        data.shutdown().await.unwrap();
        assert!(read_line(&mut reader).await.starts_with("226"));
        let uploaded = std::fs::read_to_string(share.join("upload.txt")).expect("uploaded file");
        assert_eq!(uploaded, "uploaded\n");

        reader.get_mut().write_all(b"QUIT\r\n").await.unwrap();
        assert!(read_line(&mut reader).await.starts_with("221"));
    };

    tokio::time::timeout(Duration::from_secs(30), test)
        .await
        .expect("ftp test timed out");
    manager.stop_all().await;
}

struct SftpClient;

impl russh::client::Handler for SftpClient {
    type Error = anyhow::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &russh::keys::PublicKey,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

#[tokio::test]
async fn sftp_login_list_read_and_write() {
    use russh_sftp::client::SftpSession;
    use russh_sftp::protocol::OpenFlags;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let temp = tempfile::tempdir().expect("temp dir");
    let share = temp.path().join("share");
    std::fs::create_dir_all(&share).expect("share dir");
    std::fs::write(share.join("hello.txt"), b"hello sftp\n").expect("seed file");

    let data_dir = temp.path().to_path_buf();
    let store = ConfigStore::open(data_dir.join("test.db")).expect("store");
    let server = ServerConfig {
        id: "srv-sftp".to_string(),
        name: "Test SFTP".to_string(),
        protocol: Protocol::Sftp,
        bind_address: "127.0.0.1".to_string(),
        port: 2237,
        passive_port_start: None,
        passive_port_end: None,
        implicit_tls: false,
        tls_cert_path: None,
        tls_key_path: None,
        ssh_host_key_path: None,
        max_connections: 10,
        allowed_ips: vec![],
        auto_start: false,
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_server(&server).expect("insert server");

    let hash = auth::hash_password("password").expect("hash");
    let user = UserConfig {
        id: "usr-sftp".to_string(),
        username: "tester".to_string(),
        password_hash: Some(hash),
        ssh_public_keys: vec![],
        permissions: Permission::all().bits(),
        enabled: true,
        server_ids: vec!["srv-sftp".to_string()],
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_user(&user).expect("insert user");

    let folder = FolderMapping {
        id: "fld-sftp".to_string(),
        user_id: "usr-sftp".to_string(),
        virtual_path: "/".to_string(),
        physical_path: share.to_string_lossy().to_string(),
        permissions: Permission::all().bits(),
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_folder(&folder).expect("insert folder");

    let metrics = Metrics::new(store.clone());
    let manager = ServerManager::new(store.clone(), metrics, data_dir);
    manager.start(server.clone()).await.expect("server starts");

    let test = async {
        let config = Arc::new(russh::client::Config::default());
        let mut session = russh::client::connect(config, ("127.0.0.1", 2237), SftpClient)
            .await
            .expect("ssh connect");
        assert!(session
            .authenticate_password("tester", "password")
            .await
            .expect("authenticate")
            .success());

        let channel = session.channel_open_session().await.expect("channel");
        channel
            .request_subsystem(true, "sftp")
            .await
            .expect("subsystem");
        let sftp = SftpSession::new(channel.into_stream())
            .await
            .expect("sftp session");

        let canonical = sftp.canonicalize(".").await.expect("canonicalize");
        assert_eq!(canonical, "/");

        let names: Vec<String> = sftp
            .read_dir("/")
            .await
            .expect("read dir")
            .map(|entry| entry.file_name())
            .collect();
        assert!(
            names.iter().any(|name| name == "hello.txt"),
            "entries: {names:?}"
        );

        let mut file = sftp
            .open_with_flags("hello.txt", OpenFlags::READ)
            .await
            .expect("open read");
        let mut body = String::new();
        file.read_to_string(&mut body).await.expect("read");
        assert_eq!(body, "hello sftp\n");

        let mut upload = sftp
            .open_with_flags(
                "upload.txt",
                OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
            )
            .await
            .expect("open write");
        upload.write_all(b"uploaded sftp\n").await.expect("write");
        upload.flush().await.expect("flush");
        upload.shutdown().await.expect("shutdown");
        let uploaded = tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                if let Ok(text) = std::fs::read_to_string(share.join("upload.txt")) {
                    if text == "uploaded sftp\n" {
                        break text;
                    }
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("uploaded file visible");
        assert_eq!(uploaded, "uploaded sftp\n");

        session
            .disconnect(russh::Disconnect::ByApplication, "done", "")
            .await
            .ok();
    };

    tokio::time::timeout(Duration::from_secs(30), test)
        .await
        .expect("sftp test timed out");
    manager.stop_all().await;
}

#[derive(Debug)]
struct AcceptAny;

impl rustls::client::danger::ServerCertVerifier for AcceptAny {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &rustls::pki_types::CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &rustls::pki_types::CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        vec![
            rustls::SignatureScheme::RSA_PKCS1_SHA256,
            rustls::SignatureScheme::ECDSA_NISTP256_SHA256,
            rustls::SignatureScheme::ED25519,
        ]
    }
}

#[tokio::test]
async fn explicit_ftps_control_and_data_tls() {
    let temp = tempfile::tempdir().expect("temp dir");
    let share = temp.path().join("share");
    std::fs::create_dir_all(&share).expect("share dir");
    std::fs::write(share.join("secret.txt"), b"tls payload\n").expect("seed file");

    let data_dir = temp.path().to_path_buf();
    let store = ConfigStore::open(data_dir.join("test.db")).expect("store");
    let server = ServerConfig {
        id: "srv-ftps".to_string(),
        name: "Test FTPS".to_string(),
        protocol: Protocol::Ftps,
        bind_address: "127.0.0.1".to_string(),
        port: 2139,
        passive_port_start: Some(50150),
        passive_port_end: Some(50160),
        implicit_tls: false,
        tls_cert_path: None,
        tls_key_path: None,
        ssh_host_key_path: None,
        max_connections: 10,
        allowed_ips: vec![],
        auto_start: false,
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_server(&server).expect("insert server");

    let hash = auth::hash_password("password").expect("hash");
    let user = UserConfig {
        id: "usr-ftps".to_string(),
        username: "tester".to_string(),
        password_hash: Some(hash),
        ssh_public_keys: vec![],
        permissions: Permission::all().bits(),
        enabled: true,
        server_ids: vec!["srv-ftps".to_string()],
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_user(&user).expect("insert user");
    let folder = FolderMapping {
        id: "fld-ftps".to_string(),
        user_id: "usr-ftps".to_string(),
        virtual_path: "/".to_string(),
        physical_path: share.to_string_lossy().to_string(),
        permissions: Permission::all().bits(),
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_folder(&folder).expect("insert folder");

    let metrics = Metrics::new(store.clone());
    let manager = ServerManager::new(store.clone(), metrics, data_dir);
    manager.start(server.clone()).await.expect("server starts");

    let test = async {
        let config = rustls::ClientConfig::builder()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AcceptAny))
            .with_no_client_auth();
        let connector = tokio_rustls::TlsConnector::from(Arc::new(config));

        let stream = TcpStream::connect(("127.0.0.1", 2139))
            .await
            .expect("connect");
        let mut reader = BufReader::new(stream);
        assert!(read_line(&mut reader).await.starts_with("220"));

        reader.get_mut().write_all(b"AUTH TLS\r\n").await.unwrap();
        assert!(read_line(&mut reader).await.starts_with("234"));

        let plain = reader.into_inner();
        let name = "localhost".try_into().expect("server name");
        let tls = connector.connect(name, plain).await.expect("tls handshake");
        let mut reader = BufReader::new(tls);
        reader
            .get_mut()
            .write_all(b"USER tester\r\n")
            .await
            .unwrap();
        assert!(read_line(&mut reader).await.starts_with("331"));
        reader
            .get_mut()
            .write_all(b"PASS password\r\n")
            .await
            .unwrap();
        assert!(read_line(&mut reader).await.starts_with("230"));
        reader.get_mut().write_all(b"PBSZ 0\r\n").await.unwrap();
        assert!(read_line(&mut reader).await.starts_with("200"));
        reader.get_mut().write_all(b"PROT P\r\n").await.unwrap();
        assert!(read_line(&mut reader).await.starts_with("200"));
        reader.get_mut().write_all(b"PASV\r\n").await.unwrap();
        let pasv = read_line(&mut reader).await;
        assert!(pasv.starts_with("227"), "pasv: {pasv}");
        let data_port = parse_pasv(&pasv);
        let data_tcp = TcpStream::connect(("127.0.0.1", data_port))
            .await
            .expect("connect data");
        reader.get_mut().write_all(b"LIST\r\n").await.unwrap();
        let name = "localhost".try_into().expect("server name");
        let mut data = connector.connect(name, data_tcp).await.expect("data tls");
        let reply = read_line(&mut reader).await;
        assert!(reply.starts_with("150"));
        let mut listing = Vec::new();
        data.read_to_end(&mut listing).await.unwrap();
        let listing = String::from_utf8_lossy(&listing).to_string();
        assert!(listing.contains("secret.txt"), "listing: {listing}");
        assert!(read_line(&mut reader).await.starts_with("226"));
    };

    tokio::time::timeout(Duration::from_secs(30), test)
        .await
        .expect("ftps test timed out");
    manager.stop_all().await;
}

#[tokio::test]
async fn sftp_public_key_authentication() {
    use russh::keys::PrivateKeyWithHashAlg;
    use russh_sftp::client::SftpSession;

    let temp = tempfile::tempdir().expect("temp dir");
    let share = temp.path().join("share");
    std::fs::create_dir_all(&share).expect("share dir");
    std::fs::write(share.join("keyed.txt"), b"key auth\n").expect("seed file");

    let data_dir = temp.path().to_path_buf();
    let store = ConfigStore::open(data_dir.join("test.db")).expect("store");
    let server = ServerConfig {
        id: "srv-key".to_string(),
        name: "Test key auth".to_string(),
        protocol: Protocol::Sftp,
        bind_address: "127.0.0.1".to_string(),
        port: 2241,
        passive_port_start: None,
        passive_port_end: None,
        implicit_tls: false,
        tls_cert_path: None,
        tls_key_path: None,
        ssh_host_key_path: None,
        max_connections: 10,
        allowed_ips: vec![],
        auto_start: false,
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_server(&server).expect("insert server");

    let mut rng = russh::keys::ssh_key::rand_core::UnwrapErr(getrandom::SysRng);
    let private = russh::keys::PrivateKey::random(&mut rng, russh::keys::Algorithm::Ed25519)
        .expect("generate key");
    let public = private
        .public_key()
        .to_openssh()
        .expect("encode public key");

    let user = UserConfig {
        id: "usr-key".to_string(),
        username: "tester".to_string(),
        password_hash: None,
        ssh_public_keys: vec![public],
        permissions: Permission::all().bits(),
        enabled: true,
        server_ids: vec!["srv-key".to_string()],
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_user(&user).expect("insert user");
    let folder = FolderMapping {
        id: "fld-key".to_string(),
        user_id: "usr-key".to_string(),
        virtual_path: "/".to_string(),
        physical_path: share.to_string_lossy().to_string(),
        permissions: Permission::all().bits(),
        created_at: fransfer_core::models::now_ms(),
    };
    store.insert_folder(&folder).expect("insert folder");

    let metrics = Metrics::new(store.clone());
    let manager = ServerManager::new(store.clone(), metrics, data_dir);
    manager.start(server.clone()).await.expect("server starts");

    let test = async {
        let config = Arc::new(russh::client::Config::default());
        let mut session = russh::client::connect(config, ("127.0.0.1", 2241), SftpClient)
            .await
            .expect("ssh connect");
        let key = PrivateKeyWithHashAlg::new(Arc::new(private), None);
        assert!(session
            .authenticate_publickey("tester", key)
            .await
            .expect("public key auth")
            .success());

        let channel = session.channel_open_session().await.expect("channel");
        channel
            .request_subsystem(true, "sftp")
            .await
            .expect("subsystem");
        let sftp = SftpSession::new(channel.into_stream())
            .await
            .expect("sftp session");
        assert_eq!(sftp.canonicalize(".").await.expect("canonicalize"), "/");
        let names: Vec<String> = sftp
            .read_dir("/")
            .await
            .expect("read dir")
            .map(|entry| entry.file_name())
            .collect();
        assert!(
            names.iter().any(|name| name == "keyed.txt"),
            "entries: {names:?}"
        );

        session
            .disconnect(russh::Disconnect::ByApplication, "done", "")
            .await
            .ok();
    };

    tokio::time::timeout(Duration::from_secs(30), test)
        .await
        .expect("sftp key test timed out");
    manager.stop_all().await;
}

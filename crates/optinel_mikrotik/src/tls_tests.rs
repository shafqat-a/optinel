//! Real TLS handshakes against disposable loopback services. The integration
//! runner uses a private network namespace with no external interfaces.
use super::*;
use optinel_vpn::Route;
use std::{
    fs, os::unix::fs::DirBuilderExt, path::PathBuf, process::Command as Program, sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::timeout,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        crypto::ring,
        pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
    },
};
use zeroize::Zeroizing;

struct Lab(PathBuf);

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Lab {
    fn create() -> Self {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let lab = Self(dir);
        let openssl = |args: &str| {
            let run = Program::new("openssl")
                .args(args.split_whitespace())
                .current_dir(&lab.0)
                .output()
                .expect("openssl in test environment");
            assert!(run.status.success(), "fixture CA setup failed");
        };
        openssl(
            "req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -subj /CN=TestCA -keyout ca.key -out ca.pem -addext basicConstraints=critical,CA:TRUE",
        );
        openssl(
            "req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj /CN=test -keyout server.key -out server.csr",
        );
        fs::write(
            lab.0.join("ext"),
            "basicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\nsubjectAltName=IP:127.0.0.1\n",
        )
        .unwrap();
        openssl(
            "x509 -req -days 1 -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -extfile ext -out cert.pem",
        );
        lab
    }

    async fn pair(&self, protocol: Protocol) -> (Profile, TcpListener, TlsAcceptor) {
        let certificate = CertificateDer::from_pem_file(self.0.join("cert.pem")).unwrap();
        let key = PrivateKeyDer::from_pem_file(self.0.join("server.key")).unwrap();
        let tls = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![certificate], key)
            .unwrap();
        let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut profile = Profile::new("127.0.0.1", "unit").unwrap();
        profile.port = socket.local_addr().unwrap().port();
        profile.ca = self.0.join("ca.pem").to_str().unwrap().into();
        profile.protocol = protocol;
        (profile, socket, TlsAcceptor::from(Arc::new(tls)))
    }
}

async fn client(p: Profile) -> Client {
    Client::new(p, Zeroizing::new("demo".into()), Route::System)
        .await
        .unwrap()
}

async fn request(io: &mut (impl AsyncReadExt + Unpin)) -> String {
    let mut headers = vec![];
    while !headers.ends_with(b"\r\n\r\n") {
        assert!(headers.len() < 4096);
        headers.push(io.read_u8().await.unwrap());
    }
    String::from_utf8(headers).unwrap()
}

#[tokio::test]
async fn rest_keeps_the_authenticated_connection_and_checks_before_writes() {
    let lab = Lab::create();
    let (p, sock, tls) = lab.pair(Protocol::Rest).await;
    let server = tokio::spawn(async move {
        let mut io = tls.accept(sock.accept().await.unwrap().0).await.unwrap();
        for _ in 0..2 {
            let incoming = request(&mut io).await;
            assert!(incoming.starts_with("GET /rest/system/identity?.proplist=name HTTP/1.1"));
            assert!(incoming.contains("Basic dW5pdDpkZW1v"));
            io.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\n\r\n{\"name\":\"Test\"}")
                .await
                .unwrap();
        }
        let write = request(&mut io).await;
        assert!(write.starts_with("POST /rest/system/identity/set HTTP/1.1"));
        let mut body = [0; 15];
        io.read_exact(&mut body).await.unwrap();
        assert_eq!(&body, b"{\"name\":\"Demo\"}");
        io.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n[]")
            .await
            .unwrap();
        io.shutdown().await.unwrap();
    });
    let c = client(p).await;
    let row = c.read(Section::Identity).await.unwrap().remove(0);
    let edit = Change::new(
        Section::Identity,
        Action::Edit,
        Some(&row),
        &[("name", "Demo")],
    )
    .unwrap();
    c.apply(&edit).await.unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn api_ssl_uses_one_login_then_reads_over_the_verified_stream() {
    let lab = Lab::create();
    let (p, sock, tls) = lab.pair(Protocol::ApiSsl).await;
    let server = tokio::spawn(async move {
        let mut io = tls.accept(sock.accept().await.unwrap().0).await.unwrap();
        let mut login = [0; 34];
        io.read_exact(&mut login).await.unwrap();
        assert_eq!(&login, b"\x06/login\x0a=name=unit\x0e=password=demo\0");
        io.write_all(b"\x05!done\0").await.unwrap();
        let expected = b"\x16/system/identity/print\x0f=.proplist=name\0";
        for _ in 0..2 {
            let mut message = vec![0; expected.len()];
            io.read_exact(&mut message).await.unwrap();
            assert_eq!(message, expected);
            io.write_all(b"\x03!re\x0a=name=Demo\0\x05!done\0")
                .await
                .unwrap();
        }
    });
    let c = client(p).await;
    for _ in 0..2 {
        assert_eq!(
            c.read(Section::Identity).await.unwrap()[0].get("name"),
            "Demo"
        );
    }
    server.await.unwrap();
}

#[tokio::test]
async fn wrong_certificate_and_wrong_hostname_never_receive_credentials() {
    let lab = Lab::create();
    let wrong_ca = Lab::create();
    for bad_host in [false, true] {
        let (mut p, sock, tls) = lab.pair(Protocol::Rest).await;
        if bad_host {
            p.host = "localhost".into();
        } else {
            p.ca = wrong_ca.0.join("ca.pem").to_str().unwrap().into();
        }
        let server = tokio::spawn(async move {
            let result = tls.accept(sock.accept().await.unwrap().0).await;
            assert!(result.is_err());
        });
        let response = client(p).await.read(Section::Identity).await;
        assert!(matches!(response, Err(Error::Tls)));
        timeout(Duration::from_secs(2), server)
            .await
            .unwrap()
            .unwrap();
    }
}

//! A disposable origin counts headers before forwarding authenticated upgrades
//! to the journey's ACP server. Redirects share its certificate to ensure that
//! a second TLS failure cannot hide a forwarded credential.
use super::{press, Journey};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
};
use tokio_rustls::{
    rustls::{
        pki_types::{CertificateDer, PrivatePkcs8KeyDer},
        ServerConfig,
    },
    TlsAcceptor,
};

pub(crate) const PIN: &str = "2f76b52c1a62d120ae18e59e72d18355ca6171a922baa4dd063c09de34d33278";

#[derive(Clone)]
pub(crate) struct Origin {
    pub(crate) url: String,
    redirect: Option<String>,
    connections: Arc<AtomicUsize>,
    secrets: Arc<AtomicUsize>,
    backend: String,
}

impl Origin {
    pub(crate) fn connections(&self) -> usize {
        self.connections.load(Ordering::Relaxed)
    }

    pub(crate) fn credentials(&self) -> usize {
        self.secrets.load(Ordering::Relaxed)
    }

    async fn respond(
        &self,
        mut socket: impl AsyncRead + AsyncWrite + Unpin,
    ) -> std::io::Result<()> {
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            request.push(socket.read_u8().await?);
        }
        let headers = String::from_utf8_lossy(&request);
        let header = |name: &str| {
            headers
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find_map(|(key, value)| key.eq_ignore_ascii_case(name).then(|| value.trim()))
        };
        let secret = header("x-secret-key");
        if secret.is_some() {
            self.secrets.fetch_add(1, Ordering::Relaxed);
        }
        let status = if headers.starts_with("GET /status ") {
            "200 OK"
        } else if !headers.starts_with("GET /acp ") {
            "404 Not Found"
        } else if secret == Some("synthetic-unauthorized") {
            "401 Unauthorized"
        } else if secret != Some("synthetic-secret") {
            "403 Forbidden"
        } else if let Some(url) = &self.redirect {
            &format!("307 Temporary Redirect\r\nLocation: {url}/acp")
        } else if header("upgrade").is_some_and(|value| value.eq_ignore_ascii_case("websocket")) {
            let mut backend = TcpStream::connect(&self.backend).await?;
            backend.write_all(&request).await?;
            tokio::io::copy_bidirectional(&mut socket, &mut backend).await?;
            return Ok(());
        } else {
            "406 Not Acceptable"
        };
        socket
            .write_all(
                format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .await?;
        socket.shutdown().await
    }
}

impl Journey {
    #[expect(
        clippy::expect_used,
        reason = "a loopback listener is required for this scenario"
    )]
    pub(crate) fn origin(&self, tls: bool, redirect: Option<&Origin>) -> Origin {
        let rt = self.screen.runtime();
        let listener = rt
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("bind loopback");
        let scheme = if tls { "https" } else { "http" };
        let acceptor = tls.then(|| {
            let cert = CertificateDer::from(
                include_bytes!("../../crates/goose-acp-client/tests/fixtures/pinned-cert.der")
                    .to_vec(),
            );
            let key = PrivatePkcs8KeyDer::from(
                include_bytes!("../../crates/goose-acp-client/tests/fixtures/pinned-key.der")
                    .to_vec(),
            );
            TlsAcceptor::from(Arc::new(
                ServerConfig::builder()
                    .with_no_client_auth()
                    .with_single_cert(vec![cert], key.into())
                    .expect("test certificate"),
            ))
        });
        let origin = Origin {
            redirect: redirect.map(|target| target.url.clone()),
            connections: Arc::default(),
            url: format!(
                "{scheme}://{}",
                listener.local_addr().expect("listener address")
            ),
            secrets: Arc::default(),
            backend: self.url().trim_start_matches("http://").to_owned(),
        };
        let server = origin.clone();
        rt.spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let server = server.clone();
                server.connections.fetch_add(1, Ordering::Relaxed);
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    if let Some(tls) = acceptor {
                        server.respond(tls.accept(socket).await?).await
                    } else {
                        server.respond(socket).await
                    }
                });
            }
        });
        origin
    }

    pub(crate) fn connection_message(&mut self, class: &str) -> String {
        let start = Instant::now();
        loop {
            if let Some(message) = press::rendered(self.screen.dom(), Some(class)).first() {
                return message.clone();
            }
            assert!(start.elapsed() < Duration::from_secs(5), "missing {class}");
            self.screen.settle_for(1);
        }
    }
}

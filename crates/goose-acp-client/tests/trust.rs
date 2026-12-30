//! Check the trust decision at the HTTP boundary on disposable loopback servers.
#![expect(clippy::unwrap_used, reason = "fixture setup and protocol assertions")]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use goose_acp_client::{
    ensure_crypto_provider, probe, probe_with_fingerprint, AcpClient, ConnectConfig, ProbeOutcome,
};
use rustls_pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};

const CERT: &[u8] = include_bytes!("fixtures/pinned-cert.der");
const SENTINEL: &str = "loopback-marker";

struct Origin {
    address: SocketAddr,
    base: String,
    worker: JoinHandle<Vec<(String, bool)>>,
}

impl Origin {
    fn start(tls: bool, status: &str, acp: &str) -> Self {
        ensure_crypto_provider();
        let key = PrivatePkcs8KeyDer::from(include_bytes!("fixtures/pinned-key.der").as_slice());
        let config = Arc::new(
            rustls::ServerConfig::builder()
                .with_no_client_auth()
                .with_single_cert(vec![CertificateDer::from(CERT)], key.into())
                .unwrap(),
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let base = format!("{}://{address}", if tls { "https" } else { "http" });
        let (status, acp) = (status.to_owned(), acp.to_owned());
        let worker = std::thread::spawn(move || {
            let mut calls = vec![];
            loop {
                let (socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                if socket.peek(&mut [0]).unwrap() == 0 {
                    return calls;
                }
                let mut stream: Box<dyn Stream> = if tls {
                    let conn = rustls::ServerConnection::new(config.clone()).unwrap();
                    Box::new(rustls::StreamOwned::new(conn, socket))
                } else {
                    Box::new(socket)
                };
                let mut head = vec![];
                let mut byte = [0];
                while !head.ends_with(b"\r\n\r\n") && stream.read_exact(&mut byte).is_ok() {
                    head.push(byte[0]);
                }
                if head.is_empty() {
                    continue;
                }
                let head = String::from_utf8(head).unwrap();
                let path = head.split_whitespace().nth(1).unwrap();
                calls.push((path.to_owned(), head.contains(SENTINEL)));
                let code = if path == "/status" { &status } else { &acp };
                write!(
                    stream,
                    "HTTP/1.1 {code}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
                stream.flush().unwrap();
            }
        });
        Self {
            address,
            base,
            worker,
        }
    }

    // An empty connection ends the loop after all earlier requests have
    // been recorded, including any redirects. No timer decides absence.
    fn calls(self) -> Vec<(String, bool)> {
        drop(TcpStream::connect(self.address).unwrap());
        self.worker.join().unwrap()
    }

    async fn connect_error(&self, fingerprint: Option<[u8; 32]>) -> goose_acp_client::AcpError {
        AcpClient::connect(&ConnectConfig {
            base_url: self.base.clone(),
            secret: SENTINEL.into(),
            fingerprint,
        })
        .await
        .unwrap_err()
    }
}
trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

#[tokio::test]
async fn mismatch_never_transmits_a_secret() {
    let origin = Origin::start(true, "200 OK", "406 Not Acceptable");
    let mut expected: [u8; 32] = Sha256::digest(CERT).into();
    expected[0] ^= 1;
    let outcome = probe_with_fingerprint(&origin.base, SENTINEL, Some(expected)).await;
    let error = origin.connect_error(Some(expected)).await;
    let calls = origin.calls();
    assert_eq!(calls.iter().filter(|(_, secret)| *secret).count(), 0);
    assert!(calls.is_empty());
    assert!(
        matches!(&outcome, ProbeOutcome::Unreachable(msg) if msg.contains("fingerprint mismatch")),
        "{outcome:?}"
    );
    assert!(error.to_string().contains("fingerprint mismatch"));
}

#[tokio::test]
async fn plaintext_and_legacy_pins_fail_before_connecting() {
    let origin = Origin::start(false, "200 OK", "401 Unauthorized");
    let pin = Some(Sha256::digest(CERT).into());
    let result = probe(&origin.base, SENTINEL, true).await;
    assert!(matches!(
        probe_with_fingerprint(&origin.base, SENTINEL, pin).await,
        ProbeOutcome::Unreachable(_)
    ));
    let error = origin.connect_error(pin).await;
    assert!(origin.calls().is_empty());
    assert!(matches!(result, ProbeOutcome::Unreachable(_)));
    assert!(matches!(error, goose_acp_client::AcpError::Config(_)));
}

#[test]
fn separators_alone_are_an_invalid_fingerprint() {
    assert!(goose_acp_client::parse_fingerprint(" : : ").is_err());
}

#[tokio::test]
async fn redirects_stop_at_the_configured_origin() {
    for redirect_status in [false, true] {
        let other = Origin::start(false, "200 OK", "406 Not Acceptable");
        let redirect = format!("307 Temporary Redirect\r\nLocation: {}/acp", other.base);
        let origin = Origin::start(
            false,
            if redirect_status { &redirect } else { "200 OK" },
            &redirect,
        );
        let outcome = probe(&origin.base, SENTINEL, false).await;
        assert!(other.calls().is_empty());
        let mut expected = vec![("/status".into(), false)];
        if !redirect_status {
            expected.push(("/acp".into(), true));
        }
        assert_eq!(origin.calls(), expected);
        assert!(matches!(outcome, ProbeOutcome::Unreachable(_)));
    }
}

#[tokio::test]
async fn default_trust_rejects_the_self_signed_leaf_and_the_matching_pin_recovers() {
    let origin = Origin::start(true, "200 OK", "406 Not Acceptable");
    assert!(matches!(
        probe_with_fingerprint(&origin.base, SENTINEL, None).await,
        ProbeOutcome::Unreachable(_)
    ));
    assert!(matches!(
        origin.connect_error(None).await,
        goose_acp_client::AcpError::Connect(_)
    ));
    assert!(matches!(
        probe(&origin.base, SENTINEL, true).await,
        ProbeOutcome::Unreachable(_)
    ));
    let pin = Some(Sha256::digest(CERT).into());
    assert_eq!(
        probe_with_fingerprint(&origin.base, SENTINEL, pin).await,
        ProbeOutcome::Ok
    );
    assert_eq!(
        origin.calls(),
        [("/status".into(), false), ("/acp".into(), true)]
    );
}

#[tokio::test]
async fn matching_pin_allows_authentication_on_both_paths() {
    for refusal in ["401 Unauthorized", "403 Forbidden"] {
        let origin = Origin::start(true, "200 OK", refusal);
        let pin = Some(Sha256::digest(CERT).into());
        assert_eq!(
            probe_with_fingerprint(&origin.base, SENTINEL, pin).await,
            ProbeOutcome::AuthFailed
        );
        let error = origin.connect_error(pin).await;
        assert!(
            error.to_string().contains("authentication failed"),
            "{error}"
        );
        assert_eq!(
            origin.calls(),
            [
                ("/status".into(), false),
                ("/acp".into(), true),
                ("/acp".into(), true)
            ]
        );
    }
}

#[tokio::test]
async fn status_and_authentication_share_the_probe_deadline() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::time::{advance, pause, resume};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let probe = tokio::spawn(async move { probe_with_fingerprint(&url, SENTINEL, None).await });
    // Pause only with a request already in flight. Auto-advance while waiting
    // on socket readiness would race the connection timeout.
    for (path, delay, status) in [("/status", 9, "200 OK"), ("/acp", 7, "406 Not Acceptable")] {
        let (socket, _) = tokio::time::timeout(Duration::from_secs(3), listener.accept())
            .await
            .unwrap()
            .unwrap();
        let mut reader = BufReader::new(socket);
        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        assert!(line.starts_with(&format!("GET {path} ")));
        while line != "\r\n" {
            line.clear();
            assert_ne!(reader.read_line(&mut line).await.unwrap(), 0);
        }
        pause();
        advance(Duration::from_secs(delay)).await;
        tokio::time::sleep(Duration::from_millis(1)).await;
        resume();
        let reply = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let _ = reader.get_mut().write_all(reply.as_bytes()).await;
    }
    assert!(
        matches!(probe.await.unwrap(), ProbeOutcome::Unreachable(msg) if msg.contains("timed out"))
    );
}

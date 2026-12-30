#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test harness: an unwrap or a panic is the assertion"
)]

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::Duration;

use goose_acp_client::{AcpClient, AcpEvent, ConnectConfig};
use tokio::sync::mpsc::Receiver;

const SECRET: &str = "harness-secret";

pub(crate) struct Server {
    child: Child,
    stdin: Option<std::process::ChildStdin>,
    pub(crate) events: Receiver<AcpEvent>,
    stdout: Option<BufReader<ChildStdout>>,
    #[allow(dead_code)]
    cfg: ConnectConfig,
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(self.stdin.take());
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) if std::time::Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                _ => break,
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    async fn wait_for_disconnect_cleanup(&mut self) {
        let mut stdout = self.stdout.take().unwrap();
        let next = tokio::task::spawn_blocking(move || {
            let mut line = String::new();
            stdout.read_line(&mut line).unwrap();
            (stdout, line)
        });
        let (stdout, line) = tokio::time::timeout(Duration::from_secs(10), next)
            .await
            .expect("mock did not finish closing the previous connection")
            .unwrap();
        self.stdout = Some(stdout);
        assert_eq!(line.trim(), "connection cleanup complete");
    }

    #[allow(dead_code)]
    pub(crate) async fn reconnect_after_cleanup(&mut self) -> (AcpClient, Receiver<AcpEvent>) {
        self.wait_for_disconnect_cleanup().await;
        let (client, events, _info) = AcpClient::connect(&self.cfg).await.unwrap();
        (client, events)
    }
}

pub(crate) async fn spawn_mock() -> (Server, AcpClient) {
    spawn_mock_with(&[]).await
}

pub(crate) async fn spawn_mock_with(env: &[(&str, &str)]) -> (Server, AcpClient) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mock-goose-server"));
    command
        .arg("0")
        .env("MOCK_SECRET", SECRET)
        .env("MOCK_REPORT_CLOSE", "1");
    for (key, value) in env {
        command.env(key, value);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdin = child.stdin.take();

    let stdout = child.stdout.take().unwrap();
    let read_banner = tokio::task::spawn_blocking(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let read = reader.read_line(&mut line).unwrap();
        assert!(read > 0, "mock exited before printing its address");
        (line, reader)
    });
    let (banner, stdout) = tokio::time::timeout(Duration::from_secs(10), read_banner)
        .await
        .expect("mock did not print its address within 10s")
        .unwrap();

    let base_url = banner
        .split_whitespace()
        .find(|word| word.starts_with("http://"))
        .unwrap_or_else(|| panic!("no address in mock banner: {banner}"))
        .to_string();

    let cfg = ConnectConfig {
        base_url,
        secret: SECRET.to_string(),
        fingerprint: None,
    };
    let (client, events, _info) = AcpClient::connect(&cfg).await.unwrap();

    (
        Server {
            child,
            stdin,
            events,
            stdout: Some(stdout),
            cfg,
        },
        client,
    )
}

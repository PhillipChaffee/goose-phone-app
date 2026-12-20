//! End-to-end tests against a stub server that speaks the same wire protocol
//! as `goose serve`: the auth surface (`/status`, `/acp` 401/406) and ACP
//! JSON-RPC over a WebSocket.

// Test code: a failing unwrap, or a panic on the wrong variant, IS the failing
// check. Both are denied for shipped code. `expect` rather than `allow`: if a
// use goes away, so should its exception.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test harness: an unwrap or a wrong-variant panic is the assertion"
)]

#[path = "integration/permissions.rs"]
mod permissions;
#[path = "integration/prompts.rs"]
mod prompts;
#[path = "integration/transport.rs"]
mod transport;

use std::net::SocketAddr;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use goose_acp_client::{AcpClient, AcpError, AcpEvent, ConnectConfig, ContentBlock, SessionUpdate};
use serde_json::{json, Value};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;

use transport::handle_ws;

const SECRET: &str = "test-secret";

/// What the stub should do once a session is prompted.
#[derive(Clone, Copy, PartialEq)]
enum PromptBehavior {
    /// Stream a thought, a tool call, and assistant text, then end the turn.
    Stream,
    /// Ask permission before finishing; the answer decides the tool status.
    AskPermission,
    /// Drop the connection mid-turn.
    Disconnect,
    /// Refuse `_goose/unstable/session/rename` the way a goose server that
    /// has the feature switched off does: `-32601` with the explanation in
    /// `data`, not in `message`.
    RenameUnsupported,
    /// Hold the first rename until after accepting the second on this socket.
    LateRenameUnsupported,
    /// Send the `prompt` array straight back as assistant text. The outbound
    /// frame is otherwise unobservable from a test, and the whole point of an
    /// attachment is what it puts on the wire.
    EchoPrompt,
    /// Test supplies a literal JSON-RPC response body.
    Completion,
}

async fn spawn_ws_stub(behavior: PromptBehavior) -> SocketAddr {
    spawn_counting_ws_stub(behavior).await.0
}

/// [`spawn_ws_stub`] plus the count of `session/rename` frames that actually
/// reached the socket, which is how a test proves a call was short-circuited
/// rather than merely answered the same way twice.
async fn spawn_counting_ws_stub(behavior: PromptBehavior) -> (SocketAddr, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let renames = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&renames);
    tokio::spawn(async move {
        loop {
            let Ok((sock, _)) = listener.accept().await else {
                continue;
            };
            tokio::spawn(handle_ws(sock, behavior, Arc::clone(&counter)));
        }
    });
    (addr, renames)
}

type WsStream = tokio_tungstenite::WebSocketStream<TcpStream>;
type WsTx = futures_util::stream::SplitSink<WsStream, Message>;
type WsRx = futures_util::stream::SplitStream<WsStream>;

async fn send(tx: &mut WsTx, frame: Value) {
    let _ = tx.send(Message::Text(frame.to_string().into())).await;
}

fn config(addr: SocketAddr, secret: &str) -> ConnectConfig {
    ConnectConfig {
        base_url: format!("http://{addr}"),
        secret: secret.to_string(),
        fingerprint: None,
    }
}

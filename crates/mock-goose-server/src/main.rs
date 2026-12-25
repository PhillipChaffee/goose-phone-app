//! Protocol-faithful mock of `goose serve` for exercising the app end-to-end
//! without an AI provider. Speaks ACP JSON-RPC over WebSocket at /acp with
//! the same auth surface as the real server (X-Secret-Key / ?token=, 401,
//! and the 406 auth-success probe), streams scripted turns with thinking,
//! markdown, tool calls and permission round-trips, and replays history on
//! session/load.
//!
//!   cargo run -p mock-goose-server -- `port`          (default 3285, 0 = any)
//!   `MOCK_WORKLOAD`=path     (isolated v1 measurement scenario)
//!   `MOCK_LOAD_TIMINGS`=new path (successful workload load queue times)
//!   `MOCK_PILOT_LOG`=path    (append synthetic session events as JSON lines)
//!   `MOCK_SECRET`=...                                    (default mock-secret)
//!   `MOCK_FIXTURES`=full|empty|broken                        (default full)
//!   `MOCK_FAIL_SESSION_REFRESH_ONCE`=1 (full only, first refresh after paging)
//!   `MOCK_NO_SCHEDULER`=1        (goose started without --enable-scheduler)
//!   `MOCK_DROP_ALLOWLIST`=1     (a goose that drops `available_tools` too)
//!   `MOCK_SILENT`=1                    (go dead after the handshake)
//!   `MOCK_DIE_ON_CLOSE`=abort  (throw away a round whose client went away)
//!
//! That last one is the mock being able to be *wrong the way goose is wrong*.
//! By default a turn parked on a permission ask waits forever, which is not
//! what a real goose does: see `crate::state::DieOnClose` and
//! `docs/permission-durability.md` section 0.
//!
//! Prompt keywords: "slow" = long stream (time to hit Stop);
//! "notool" = skip the tool call / permission prompt; "diff" = add a file
//! edit whose tool result carries both halves of its diff; "nokind" = add a
//! tool call with no `kind` field, which is the only way to reach the card
//! that draws a glyph instead of a word.
//!
//! This file is the transport and nothing else: the HTTP head parse that lets
//! one listener serve both HTTP and WebSocket, auth, and the frame loop.
//! [`state`] holds what the mock knows, [`rpc`] builds frames, [`turn`]
//! scripts a prompt, and [`features`] answers requests.

// This binary is a test double, not shipped code: it prints its listening
// address on purpose, and an unwrap on a fixture here is a failing test rather
// than a crash on someone's phone. The reasons those lints are denied
// workspace-wide do not apply to it.
#![expect(
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test double: stdout is its interface and fixtures are trusted"
)]

mod features;
mod rpc;
mod state;
mod turn;
mod workload;

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use crate::rpc::response_frame;
use crate::state::{seed, DieOnClose, Shared, State};
use crate::turn::{run_turn, InFlight, Pending, TurnCancellations};

// ---------------------------------------------------------------------------
// A TcpStream with already-read bytes stitched back on the front, so we can
// inspect the HTTP request head before handing the socket to tungstenite.

struct Prefixed {
    prefix: Vec<u8>,
    pos: usize,
    inner: TcpStream,
}

impl AsyncRead for Prefixed {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.pos < self.prefix.len() {
            let n = (self.prefix.len() - self.pos).min(buf.remaining());
            let start = self.pos;
            buf.put_slice(&self.prefix[start..start + n]);
            self.pos += n;
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for Prefixed {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

// ---------------------------------------------------------------------------

/// The pilot compares request order across fresh observer and app sockets.
/// Only IDs issued by this synthetic store may reach the file.
static PILOT_LOG: std::sync::OnceLock<Mutex<std::fs::File>> = std::sync::OnceLock::new();

struct LoadTimings {
    origin: std::time::Instant,
    invocation: String,
    file: Mutex<std::fs::File>,
}

static LOAD_TIMINGS: std::sync::OnceLock<LoadTimings> = std::sync::OnceLock::new();

fn record_pilot_request(state: &Shared, method: &str, params: &Value) {
    use std::io::Write;

    let Some(log) = PILOT_LOG.get() else { return };
    let session_id = match method {
        "session/list" => None,
        "session/load" | "session/prompt" | "session/delete" => params["sessionId"]
            .as_str()
            .filter(|id| state.lock().unwrap().sessions.contains_key(*id)),
        _ => return,
    };
    let event = serde_json::json!({"method": method, "sessionId": session_id});
    writeln!(log.lock().unwrap(), "{event}").expect("append pilot event");
}

#[tokio::main]
async fn main() -> Result<(), String> {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(3285);
    let secret = std::env::var("MOCK_SECRET").unwrap_or_else(|_| "mock-secret".to_string());

    let mut initial = State::from_env();
    let request = std::env::var_os("MOCK_WORKLOAD")
        .map(|path| workload::read(std::path::Path::new(&path)))
        .transpose()?;
    if let Some(run) = &request {
        initial.scenario = workload::Scenario::parse(run)?;
    }
    if let Some(path) = std::env::var_os("MOCK_LOAD_TIMINGS") {
        let invocation = request
            .as_ref()
            .and_then(|run| run["invocation"].as_str())
            .ok_or("MOCK_LOAD_TIMINGS requires MOCK_WORKLOAD")?;
        let file =
            std::fs::File::create_new(path).map_err(|e| format!("MOCK_LOAD_TIMINGS: {e}"))?;
        LOAD_TIMINGS
            .set(LoadTimings {
                origin: std::time::Instant::now(),
                invocation: invocation.to_owned(),
                file: Mutex::new(file),
            })
            .map_err(|_| "load timings already initialized")?;
    }
    let state: Shared = Arc::new(Mutex::new(initial));
    seed(&state);
    if let Some(path) = std::env::var_os("MOCK_PILOT_LOG") {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .expect("open pilot event log");
        PILOT_LOG.set(Mutex::new(file)).unwrap();
    }

    let listener = TcpListener::bind(("127.0.0.1", port)).await.expect("bind");
    // The bound address, not the requested one: port 0 asks the OS for a free
    // port, which is how a test binds without picking a number that a test in
    // the next file over also picked. That only works if the port comes back
    // out, so this line is the harness's input, not decoration.
    let addr = listener.local_addr().expect("local_addr");
    let (fixtures, scheduler, die_on_close) = {
        let s = state.lock().unwrap();
        (
            s.fixtures.label(),
            if s.no_scheduler { "off" } else { "on" },
            s.die_on_close.label(),
        )
    };
    println!(
        "mock goose serve listening on http://{addr} \
         (secret: {secret}, fixtures: {fixtures}, scheduler: {scheduler}, \
         die-on-close: {die_on_close})"
    );

    if let Some(run) = request {
        println!("{run}");
    }

    // STOP WHEN STDIN CLOSES, and this is about coverage rather than about
    // tidiness.
    //
    // The seven integration test binaries drive this server hard — every
    // method in `features/`, every arm of `turn.rs` — and then drop a `Server`
    // whose `Drop` calls `Child::kill`. That is SIGKILL, which a process
    // cannot catch, so this one never reaches an atexit handler and never
    // writes its `.profraw`. The consequence is that `cargo llvm-cov` reported
    // `main.rs` and `turn.rs` at **0.00%** while both were being exercised on
    // every run — an attribution artifact, not untested code, and one that
    // would have made a 95% workspace bar a lie in either direction.
    //
    // A closed stdin rather than a signal: catching SIGTERM needs tokio's
    // `signal` feature, which this crate does not carry, and stdin costs
    // nothing. The harness pipes it and drops the handle; the read returns 0,
    // the loop breaks, `main` returns, and LLVM writes the profile on the way
    // out. A server run by hand from a terminal keeps stdin open and so runs
    // forever, exactly as before.
    //
    // A blocking thread and not `tokio::io::stdin`, because that spawns a
    // blocking task per read and this only ever needs one.
    let (stop, mut stopped) = tokio::sync::oneshot::channel::<()>();
    std::thread::spawn(move || {
        let mut sink = Vec::new();
        let _ = io::Read::read_to_end(&mut io::stdin(), &mut sink);
        let _ = stop.send(());
    });

    loop {
        let accepted = tokio::select! {
            () = async { (&mut stopped).await.unwrap_or(()) } => break,
            accepted = listener.accept() => accepted,
        };
        let Ok((socket, _)) = accepted else {
            continue;
        };
        let state = state.clone();
        let secret = secret.clone();
        tokio::spawn(async move {
            let _ = handle_conn(socket, state, secret).await;
        });
    }
    Ok(())
}

async fn handle_conn(mut socket: TcpStream, state: Shared, secret: String) -> io::Result<()> {
    // Read the request head.
    let mut head = Vec::with_capacity(1024);
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && head.len() < 16384 {
        if socket.read(&mut byte).await? == 0 {
            return Ok(());
        }
        head.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&head).to_string();
    let request_line = text.lines().next().unwrap_or("").to_string();
    let path_q = request_line.split_whitespace().nth(1).unwrap_or("/");
    let path = path_q.split('?').next().unwrap_or("/");
    let lower = text.to_lowercase();
    let is_upgrade = lower.contains("upgrade: websocket");

    let header = |name: &str| -> Option<String> {
        let prefix = format!("{name}:");
        text.lines()
            .find(|l| l.to_lowercase().starts_with(&prefix))
            .map(|l| l[prefix.len()..].trim().to_string())
    };
    let token = path_q
        .split_once('?')
        .and_then(|(_, q)| q.split('&').find_map(|kv| kv.strip_prefix("token=")))
        .map(str::to_string);
    let authed = header("x-secret-key").as_deref() == Some(secret.as_str())
        || token.as_deref() == Some(secret.as_str());

    if !is_upgrade {
        let (code, body) = match path {
            "/status" | "/health" => ("200 OK", "ok"),
            "/acp" if authed => ("406 Not Acceptable", ""),
            "/acp" => ("401 Unauthorized", ""),
            _ => ("404 Not Found", ""),
        };
        let resp = format!(
            "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        socket.write_all(resp.as_bytes()).await?;
        return Ok(());
    }

    if path != "/acp" || !authed {
        socket
            .write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n")
            .await?;
        return Ok(());
    }

    let stream = Prefixed {
        prefix: head,
        pos: 0,
        inner: socket,
    };
    let ws = tokio_tungstenite::accept_async(stream)
        .await
        .map_err(|e| io::Error::other(e.to_string()))?;
    serve_ws(ws, state).await;
    Ok(())
}

type Ws = tokio_tungstenite::WebSocketStream<Prefixed>;

fn dispatch_request(method: &str, id: &Value, params: &Value, state: &Shared, out: &rpc::Out) {
    let start = LOAD_TIMINGS
        .get()
        .filter(|_| method == "session/load")
        .map(|log| (log, log.origin.elapsed().as_nanos()));
    let response = features::dispatch(method, params, state, out);
    // A successful load has placed all replay updates on this connection's queue.
    // Neither boundary measures socket delivery or rendering.
    let trace = start.filter(|_| response.is_ok()).map(|(log, dispatch)| {
        (
            log,
            dispatch,
            log.origin.elapsed().as_nanos(),
            params["sessionId"].clone(),
        )
    });
    let delayed = method == "session/load"
        && response.is_ok()
        && state.lock().unwrap().scenario == workload::Scenario::LoadDelay;
    let message = Message::Text(response_frame(id, response).to_string().into());
    let acknowledge = move |sender: &rpc::Out| {
        use std::io::Write;
        let send_start = trace
            .as_ref()
            .map(|(log, ..)| log.origin.elapsed().as_nanos());
        if sender.send(message).is_err() {
            return;
        }
        if let Some(((log, dispatch, replay, sid), send_start)) = trace.zip(send_start) {
            let ack = log.origin.elapsed().as_nanos();
            let row = serde_json::json!({
                "invocation": log.invocation, "sessionId": sid, "dispatch_ns": dispatch,
                "dispatch_complete_ns": replay, "ack_send_start_ns": send_start, "ack_queued_ns": ack
            });
            writeln!(log.file.lock().unwrap(), "{row}").expect("append load timing");
        }
    };
    if delayed {
        // Dispatch has enqueued the replay. Delay only the acknowledgement,
        // keeping the socket responsive to unrelated requests and pings.
        let sender = out.downgrade();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if let Some(sender) = sender.upgrade() {
                acknowledge(&sender);
            }
        });
    } else {
        acknowledge(out);
    }
}

/// Per-socket round and permission ownership.
struct Connection {
    state: Shared,
    out: rpc::Out,
    pending: Pending,
    cancels: Arc<TurnCancellations>,
    in_flight: InFlight,
    turns: Vec<tokio::task::JoinHandle<()>>,
}

impl Connection {
    /// Returns true after dispatching an initialize request.
    fn dispatch_frame(&mut self, frame: &Value) -> bool {
        let method = frame.get("method").and_then(Value::as_str);
        let request_id = frame.get("id").cloned();
        let params = frame.get("params").cloned().unwrap_or(Value::Null);

        if let (Some(method), Some(_)) = (method, &request_id) {
            record_pilot_request(&self.state, method, &params);
        }

        match (method, request_id) {
            // Response to one of OUR requests (permission prompt).
            (None, Some(request_id)) => {
                let key = request_id.to_string();
                let waiter = self.pending.lock().unwrap().remove(&key);
                if let Some(tx) = waiter {
                    let _ = tx.send(frame.get("result").cloned().unwrap_or(Value::Null));
                }
            }
            (Some("session/cancel"), None) => {
                let session_id = params
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                self.cancels.stop(session_id);
            }
            (Some("session/prompt"), Some(request_id)) => {
                let out = self.out.clone();
                let state = self.state.clone();
                let pending = self.pending.clone();
                let session_id = params
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let cancel = self.cancels.begin(&session_id);
                let cancels = self.cancels.clone();
                let rounds = self.in_flight.clone();
                self.turns.push(tokio::spawn(async move {
                    run_turn(
                        request_id,
                        params,
                        out,
                        state,
                        pending,
                        cancel.clone(),
                        rounds,
                    )
                    .await;
                    cancels.finish(&session_id, &cancel);
                }));
            }
            (Some(method), Some(request_id)) => {
                dispatch_request(method, &request_id, &params, &self.state, &self.out);
                return method == "initialize";
            }
            _ => {}
        }
        false
    }
}

async fn serve_ws(ws: Ws, state: Shared) {
    // MOCK_SILENT=1 simulates a half-open connection: the socket stays open
    // but the peer stops reading and answering (so tungstenite never
    // auto-pongs). Used to verify the client's ping-timeout detection.
    let silent_after = std::env::var("MOCK_SILENT").is_ok_and(|v| v == "1");

    let (mut sink, mut stream) = ws.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Message>();

    let writer = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            if sink.send(msg).await.is_err() {
                break;
            }
        }
    });

    let mut connection = Connection {
        state,
        out: out_tx,
        pending: Arc::default(),
        cancels: Arc::default(),
        in_flight: Arc::default(),
        turns: Vec::new(),
    };

    while let Some(Ok(msg)) = stream.next().await {
        let text = match msg {
            Message::Text(t) => t,
            Message::Ping(p) => {
                let _ = connection.out.send(Message::Pong(p));
                continue;
            }
            Message::Close(_) => break,
            _ => continue,
        };
        let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else {
            continue;
        };

        if connection.dispatch_frame(&frame) && silent_after {
            // Answer the handshake, then go dead while holding the
            // socket open: stop polling the stream so no pongs are
            // ever sent. A correct client notices via ping timeout.
            #[expect(
                clippy::print_stderr,
                reason = "test double: MOCK_SILENT is opt-in test scaffolding, and this \
                          note belongs on stderr so it stays out of the stdout the \
                          harness reads for the listening address"
            )]
            {
                eprintln!("MOCK_SILENT: going silent after initialize");
            }
            tokio::time::sleep(Duration::from_secs(600)).await;
            return;
        }
    }

    // The socket is gone. What happens to a round that was still running is
    // the whole question this mock had no answer to; `DieOnClose` is that
    // answer, and `Park` — doing nothing here — is the old one.
    let mode = connection.state.lock().unwrap().die_on_close;
    if mode == DieOnClose::Abort {
        discard_rounds(connection.turns, &connection.in_flight, &connection.state).await;
    }

    writer.abort();
    report_disconnect_cleanup();
}

fn report_disconnect_cleanup() {
    if std::env::var_os("MOCK_REPORT_CLOSE").is_some() {
        println!("connection cleanup complete");
    }
}

/// Kill every round this connection had running and keep what a real goose
/// keeps: the prompt and the title, and nothing the round produced.
///
/// See `crate::state::DieOnClose` for why this is a switch rather than the
/// only behaviour.
async fn discard_rounds(
    turns: Vec<tokio::task::JoinHandle<()>>,
    in_flight: &InFlight,
    state: &Shared,
) {
    for turn in turns {
        turn.abort();
        // Joined, not just aborted: an abort is a request, and draining
        // `in_flight` before the task has reached its next await point would
        // race the `remove` a turn does when it finishes cleanly.
        let _ = turn.await;
    }
    let abandoned: Vec<_> = in_flight.lock().unwrap().drain().collect();
    for (_, round) in abandoned {
        turn::abandon(state, round);
    }
}

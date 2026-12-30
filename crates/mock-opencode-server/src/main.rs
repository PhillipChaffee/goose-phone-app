//! Local mock of the code-agent manager and its per-chat `OpenCode` servers.

#![expect(
    clippy::print_stdout,
    clippy::expect_used,
    clippy::suboptimal_flops,
    clippy::assigning_clones,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::significant_drop_tightening,
    reason = "test double: stdout is its interface, and fixtures are \
              hand-written arithmetic rather than data off a wire"
)]

mod routes;
mod state;
mod turn;
mod wire;
mod workload;

use std::io;
use std::sync::Arc;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, Mutex};

use routes::Reply;
use state::{now_ms, State, Step};

type Shared = Arc<Mutex<State>>;

#[tokio::main]
async fn main() -> Result<(), String> {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(4399);
    let request = std::env::var_os("MOCK_WORKLOAD")
        .map(|path| workload::read(std::path::Path::new(&path)))
        .transpose()?;
    let code_diff = request
        .as_ref()
        .is_some_and(|run| run["scenario"] == "code-diff");
    let state: Shared = Arc::new(Mutex::new(State::from_env(code_diff)));

    let listener = TcpListener::bind(("127.0.0.1", port)).await.expect("bind");
    let addr = listener.local_addr().expect("addr");

    {
        let s = state.lock().await;
        println!(
            "mock code-agent manager listening on http://{addr} \
             (user: opencode, chats: {}, repos: {}, fixtures: {})",
            s.chats.len(),
            s.repos.len(),
            if s.chats.is_empty() { "empty" } else { "full" },
        );
    }

    if let Some(run) = request {
        println!("{run}");
    }

    let (tx, mut rx) = oneshot::channel::<()>();
    std::thread::spawn(move || {
        let mut sink = Vec::new();
        let _ = io::Read::read_to_end(&mut io::stdin(), &mut sink);
        let _ = tx.send(());
    });

    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let Ok((sock, _)) = accepted else { continue };
                let state = Arc::clone(&state);
                tokio::spawn(async move {
                    let _ = serve(sock, state).await;
                });
            }
            _ = &mut rx => break,
        }
    }
    Ok(())
}

async fn serve(sock: TcpStream, state: Shared) -> io::Result<()> {
    let (read, mut write) = sock.into_split();
    let mut reader = BufReader::new(read);

    loop {
        let Some((method, path, headers)) = read_head(&mut reader).await? else {
            return Ok(());
        };
        let len: usize = header(&headers, "content-length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let mut body = vec![0u8; len];
        if len > 0 {
            reader.read_exact(&mut body).await?;
        }

        if std::env::var("MOCK_SILENT").is_ok() {
            return Ok(());
        }

        if !authorised(&headers, &state).await {
            let reply = b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"opencode\"\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            write.write_all(reply).await?;
            return Ok(());
        }

        let parsed: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let reply = {
            let mut s = state.lock().await;
            routes::manager(&mut s, &method, &path, &parsed)
                .or_else(|| routes::chat_server(&mut s, &method, &path, &parsed))
        };

        let (code, value) = match reply {
            Some(Reply::Json(code, value)) => (code, value),
            Some(Reply::DelayedHistory(value)) => {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                (200, value)
            }
            Some(Reply::Events(chat_id)) => {
                return pump_events(write, state, chat_id).await;
            }
            None => {
                let head = b"HTTP/1.1 404 Not Found\r\ncontent-type: application/json\r\ncontent-length: 2\r\n\r\n{}";
                write.write_all(head).await?;
                continue;
            }
        };
        let text = value.to_string();
        let head = format!(
            "HTTP/1.1 {code} {}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n",
            reason(code),
            text.len()
        );
        write.write_all(head.as_bytes()).await?;
        write.write_all(text.as_bytes()).await?;
    }
}

async fn pump_events(
    mut write: tokio::net::tcp::OwnedWriteHalf,
    state: Shared,
    chat_id: String,
) -> io::Result<()> {
    let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncache-control: no-cache\r\nconnection: keep-alive\r\n\r\n";
    write.write_all(head.as_bytes()).await?;
    frame(
        &mut write,
        &json!({ "type": "server.connected", "properties": {} }),
    )
    .await?;

    deliver_events(&mut write, &state, &chat_id).await
}

async fn deliver_events(
    write: &mut tokio::net::tcp::OwnedWriteHalf,
    state: &Shared,
    chat_id: &str,
) -> io::Result<()> {
    let mut since_beat = 0u64;
    loop {
        let step = state.lock().await.next_step(chat_id);
        match step {
            Some(Step::Beat(ms)) => {
                tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
                since_beat = 0;
            }
            Some(Step::Message { id, role }) => {
                let session = session_of(state, chat_id).await;
                frame(
                    write,
                    &json!({
                        "type": "message.updated",
                        "properties": { "info": {
                            "id": id,
                            "role": role,
                            "sessionID": session,
                            "time": { "created": now_ms() },
                        }},
                    }),
                )
                .await?;
            }
            Some(Step::Part { message, part }) => {
                let session = session_of(state, chat_id).await;
                frame(
                    write,
                    &json!({
                        "type": "message.part.updated",
                        "properties": { "part": wire::part(&session, &message, &part) },
                    }),
                )
                .await?;
            }
            Some(Step::Ask(ask)) => {
                let session = session_of(state, chat_id).await;
                {
                    let mut s = state.lock().await;
                    if let Some(c) = s.chat_mut(chat_id) {
                        c.asks.push(ask.clone());
                    }
                }
                frame(
                    write,
                    &json!({
                        "type": "permission.updated",
                        "properties": wire::ask(&session, &ask),
                    }),
                )
                .await?;
            }
            Some(Step::Idle) => {
                let session = session_of(state, chat_id).await;
                {
                    let mut s = state.lock().await;
                    if let Some(c) = s.chat_mut(chat_id) {
                        c.status = "running".to_owned();
                    }
                }
                frame(
                    write,
                    &json!({
                        "type": "session.idle",
                        "properties": { "sessionID": session },
                    }),
                )
                .await?;
            }
            None => {
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                since_beat += 250;
                if since_beat >= 10_000 {
                    since_beat = 0;
                    frame(write, &json!({ "type": "server.heartbeat" })).await?;
                }
            }
        }
    }
}

async fn session_of(state: &Shared, chat_id: &str) -> String {
    state
        .lock()
        .await
        .chat(chat_id)
        .map(|c| c.session.id.clone())
        .unwrap_or_default()
}

async fn frame(write: &mut tokio::net::tcp::OwnedWriteHalf, value: &Value) -> io::Result<()> {
    let text = format!("data: {value}\n\n");
    write.write_all(text.as_bytes()).await
}

async fn read_head(
    reader: &mut BufReader<tokio::net::tcp::OwnedReadHalf>,
) -> io::Result<Option<(String, String, Vec<(String, String)>)>> {
    let mut line = String::new();
    if reader.read_line(&mut line).await? == 0 {
        return Ok(None);
    }
    let mut bits = line.split_whitespace();
    let method = bits.next().unwrap_or_default().to_owned();
    let path = bits.next().unwrap_or_default().to_owned();
    if method.is_empty() || path.is_empty() {
        return Ok(None);
    }

    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).await? == 0 {
            break;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_lowercase(), v.trim().to_owned()));
        }
    }
    Ok(Some((method, path, headers)))
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

async fn authorised(headers: &[(String, String)], state: &Shared) -> bool {
    let want = state.lock().await.password.clone();
    let Some(value) = header(headers, "authorization") else {
        return false;
    };
    let Some(encoded) = value.strip_prefix("Basic ") else {
        return false;
    };
    let Some(decoded) = base64_decode(encoded.trim()) else {
        return false;
    };
    decoded
        .split_once(':')
        .is_some_and(|(_user, pass)| pass == want)
}

fn base64_decode(s: &str) -> Option<String> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out: Vec<u8> = Vec::new();
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    for b in s.bytes() {
        if b == b'=' {
            break;
        }
        let v = TABLE.iter().position(|c| *c == b)?;
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    String::from_utf8(out).ok()
}

const fn reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Internal Server Error",
    }
}

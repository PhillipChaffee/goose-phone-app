//! The JSON routes use the same manager contract as opencode-client/tests/routes.rs.
//! A connection owns just one request, so a held reply can't block a later one.
use crate::serverkit::Server;
use serde_json::{json, Value};
use tokio::{
    io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader},
    net::{TcpListener, TcpStream},
    runtime::Runtime,
};

#[expect(
    clippy::expect_used,
    reason = "a bind failure prevents a loopback scenario"
)]
pub(super) fn serve(rt: &Runtime) -> Server {
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("loopback listener");
    let server = Server::new(format!(
        "http://{}",
        listener.local_addr().expect("local address")
    ));
    let log = server.clone();
    rt.spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            tokio::spawn(handle(socket, log.clone()));
        }
    });
    server
}

async fn handle(mut socket: TcpStream, log: Server) -> std::io::Result<()> {
    let mut input = BufReader::new(&mut socket);
    let mut line = String::new();
    input.read_line(&mut line).await?;
    let Some((route, _)) = line.trim_end().rsplit_once(' ') else {
        return Ok(());
    };
    let mut length = 0;
    loop {
        let mut header = String::new();
        if input.read_line(&mut header).await? == 0 || header == "\r\n" {
            break;
        }
        if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes).await?;
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    if !log.record_http(route, &body).await {
        return Ok(());
    }
    let (status, answer) = match route.split('?').next().unwrap_or_default() {
        "GET /api/health" => ("200 OK", json!({"ok":true,"active":1})),
        "GET /api/chats" => (
            "200 OK",
            json!({"chats":[{"id":"notes-1","title":"Quickstart","repo":"notes","status":"running","branch":"agent/notes","base":"main"}]}),
        ),
        "GET /api/repos" => ("200 OK", json!({"repos":[{"name":"notes"}]})),
        "GET /api/permissions" => (
            "200 OK",
            json!({"permissions":[{"chatId":"notes-1","id":"per_1","sessionID":"ses_1","type":"bash","title":"Run build"}],"unreachable":[]}),
        ),
        "POST /chat/notes-1/session/ses_1/permissions/per_1" => ("200 OK", json!({})),
        "DELETE /api/chats/notes-1" => ("403 Forbidden", json!({"error":"read-only manager"})),
        _ => ("404 Not Found", json!({"error":"unknown fixture route"})),
    };
    let body = answer.to_string();
    let response = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
    socket.write_all(response.as_bytes()).await
}

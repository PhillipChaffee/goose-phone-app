//! The JSON routes use the same manager contract as opencode-client/tests/routes.rs.
//! A connection owns just one request, so a held reply can't block a later one.
use crate::serverkit::{CodeResponse, Server};
use serde_json::{json, Value};
use tokio::{
    io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader},
    net::{TcpListener, TcpStream},
    runtime::Runtime,
    sync::broadcast,
};

pub(super) fn serve(rt: &Runtime) -> Server {
    serve_manager(rt, false)
}

pub(super) fn serve_manager(rt: &Runtime, require_account_a: bool) -> Server {
    serve_recording(rt, broadcast::channel(1).0, require_account_a)
}

#[expect(
    clippy::expect_used,
    reason = "a bind failure prevents a loopback scenario"
)]
pub(super) fn serve_recording(
    rt: &Runtime,
    completed: broadcast::Sender<String>,
    require_account_a: bool,
) -> Server {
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
            tokio::spawn(handle(
                socket,
                log.clone(),
                completed.clone(),
                require_account_a,
            ));
        }
    });
    server
}

async fn handle(
    mut socket: TcpStream,
    log: Server,
    completed: broadcast::Sender<String>,
    require_account_a: bool,
) -> std::io::Result<()> {
    let mut input = BufReader::new(&mut socket);
    let mut line = String::new();
    input.read_line(&mut line).await?;
    let Some((route, _)) = line.trim_end().rsplit_once(' ') else {
        return Ok(());
    };
    let mut length = 0;
    let mut account_a = None;
    let mut extra_credential = false;
    let mut second = false;
    let mut refused = false;
    loop {
        let mut header = String::new();
        if input.read_line(&mut header).await? == 0 || header == "\r\n" {
            break;
        }
        // Synthetic Basic auth for the two accounts and one refused login.
        // The log retains neither the Authorization header nor the account password.
        if let Some((key, value)) = header.split_once(':') {
            extra_credential |= key.eq_ignore_ascii_case("x-secret-key");
            if key.eq_ignore_ascii_case("authorization") {
                extra_credential |= account_a.is_some();
                account_a = Some(value.trim() == "Basic b3BlbmNvZGU6c3ludGhldGljLWE=");
                second = value.trim() == "Basic b3BlbmNvZGU6c3ludGhldGljLWI=";
                refused = value.trim() == "Basic b3BlbmNvZGU6c3ludGhldGljLXJlZnVzZWQ=";
            }
        }
        if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    if require_account_a && (extra_credential || account_a != Some(true)) {
        log.record_http("invalid credentials", &Value::Null).await;
        return Ok(());
    }
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes).await?;
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    let default = answer(route.split('?').next().unwrap_or_default(), second, refused);
    let (status, body) = match log.code_response(route, &body, default).await {
        None => return Ok(()),
        Some(CodeResponse::Complete(status, body)) => (status, body),
        Some(CodeResponse::OpenStream(body)) => {
            assert!(route.ends_with("/event"));
            socket
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
            )
            .await?;
            socket.write_all(body.as_bytes()).await?;
            assert_eq!(socket.read(&mut [0]).await?, 0);
            return Ok(());
        }
    };
    let response = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
    socket.write_all(response.as_bytes()).await?;
    // Each request has its own connection. A late-reply assertion waits for
    // the client to close its side, so a queued reply alone cannot pass it.
    if completed.receiver_count() > 0 {
        socket.shutdown().await?;
        assert_eq!(socket.read(&mut [0]).await?, 0);
        let _ = completed.send(route.to_owned());
    }
    Ok(())
}

fn answer(route: &str, second: bool, refused: bool) -> (&'static str, Value) {
    if refused {
        return ("401 Unauthorized", json!({"error":"refused"}));
    }
    let pull = json!({"number": if second {22} else {11}, "title": if second {"Second change"} else {"First change"},
        "state":"open","draft":false,"checks":"passing","base":"main","head":"agent/notes"});
    match route {
        "GET /api/pulls" => (
            "200 OK",
            json!({"pulls":{"notes-1":[pull]},"unreachable":[],"no_remote":[]}),
        ),
        "GET /api/chats/notes-1/pulls" => ("200 OK", json!({"pulls":[pull]})),
        "GET /api/repos" if second => ("200 OK", json!({"repos":[{"name":"second"}]})),
        "GET /chat/notes-1/config/providers" => (
            "200 OK",
            json!({"providers":[{"id":"opencode","models":{"model":{"name": if second {"Second model"} else {"First model"}}}}]}),
        ),

        "GET /api/health" => ("200 OK", json!({"ok":true,"active":1})),
        "GET /api/chats" if second => (
            "200 OK",
            json!({"chats":[{"id":"notes-1","title":"Second chat","repo":"second","status":"stopped","branch":"agent/notes","base":"main"}]}),
        ),
        "GET /api/permissions" if second => ("200 OK", json!({"permissions":[],"unreachable":[]})),
        "GET /chat/notes-2/session" => (
            "200 OK",
            json!([{"id":"ses_other","title":"Other notes","directory":"/chat/workspace"}]),
        ),
        "GET /chat/notes-2/session/ses_other/message" => (
            "200 OK",
            json!([{
                "info":{"id":"msg_2","role":"user","sessionID":"ses_other"},
                "parts":[{"id":"prt_2","messageID":"msg_2","type":"text","text":"Other history"}]
            }]),
        ),
        "GET /chat/notes-1/session" => (
            "200 OK",
            json!([{"id":if second {"ses_2"} else {"ses_1"},"title":"Notes","directory":"/chat/workspace","model":{"id":"model","providerID":"opencode"}}]),
        ),
        "GET /chat/notes-1/session/ses_1/message" | "GET /chat/notes-1/session/ses_2/message" => (
            "200 OK",
            json!([{
                "info":{"id":"msg_1","role":"user","sessionID":if second {"ses_2"} else {"ses_1"}},
                "parts":[{"id":"prt_1","messageID":"msg_1","type":"text","text":if second {"B-only"} else {"A-only"}}]
            }]),
        ),
        "GET /chat/notes-1/session/ses_1/diff" | "GET /chat/notes-1/session/ses_2/diff" => (
            "200 OK",
            json!([{"path":"src/lib.rs","patch":"@@ -1 +1 @@\n-a\n+b\n","additions":1,"deletions":1,"status":"modified"},{"file":"logo.png","status":"added"}]),
        ),
        "GET /api/chats" => (
            "200 OK",
            json!({"chats":[
                {"id":"notes-1","title":"Quickstart","repo":"notes","status":"running","branch":"agent/notes","base":"main"},
                {"id":"notes-2","title":"Other notes","repo":"notes","status":"running","branch":"agent/other","base":"main"}
            ]}),
        ),
        "GET /api/repos" => ("200 OK", json!({"repos":[{"name":"notes"}]})),
        "GET /api/permissions" => (
            "200 OK",
            json!({"permissions":[{"chatId":"notes-1","id":"per_1","sessionID":"ses_1","type":"bash","title":"Run build"}],"unreachable":[]}),
        ),
        "POST /chat/notes-1/session/ses_1/prompt_async"
        | "POST /chat/notes-2/session/ses_other/prompt_async"
        | "POST /chat/notes-1/session/ses_1/permissions/per_1" => ("200 OK", json!({})),
        "DELETE /api/chats/notes-1" => ("403 Forbidden", json!({"error":"read-only manager"})),
        _ => ("404 Not Found", json!({"error":"unknown fixture route"})),
    }
}

impl super::Journey {
    pub(crate) fn wait_for_code_error(&mut self, prefix: &str) {
        let start = std::time::Instant::now();
        while !self.error_text().starts_with(prefix)
            && start.elapsed() < std::time::Duration::from_secs(5)
        {
            self.screen.settle_for(1);
        }
        assert!(
            self.error_text().starts_with(prefix),
            "expected {prefix}, saw {} after {:?}",
            self.error_text(),
            self.routes()
        );
    }
}

impl super::Journey {
    // New-chat tasks can send while the mounted composer's Send is disabled.
    pub(crate) fn send_initial_code_prompt(&self, text: &str) {
        self.screen.with(|ctx| {
            assert!(crate::code::send_code_prompt(ctx, text.to_owned(), &[]));
        });
    }
}

impl super::Journey {
    pub(crate) fn code_with_modal() -> Self {
        use dioxus::prelude::*;

        Self::mount_view(None, || {
            let ctx = crate::state::use_app_ctx();
            let screen = super::view();
            rsx! {
                {screen}
                if crate::code::open_chat_has_ask(&ctx) {
                    crate::views::code::CodePermissionModal {}
                }
            }
        })
    }
}

impl super::Journey {
    pub(crate) fn reconnect_code_manager(&mut self) {
        let (send, done) = tokio::sync::oneshot::channel();
        self.screen.with(|ctx| {
            let ctx = *ctx;
            dioxus::dioxus_core::spawn_forever(async move {
                let _ = send.send(crate::code::code_connect(&ctx).await);
            });
        });
        assert!(self.finish_dial(done));
        self.screen.settle_for(1);
    }
}

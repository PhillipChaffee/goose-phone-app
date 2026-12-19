use crate::serverkit::{ok, Reply};
use serde_json::{json, Value};

pub(super) fn sessions(method: &str, params: &Value) -> Reply {
    let row = |id: &str| json!({"sessionId":id,"title":id,"cwd":format!("/demo/{id}")});
    match method {
        "session/new" => ok(json!({"sessionId":"created"})),
        "session/list" if params["cursor"] == "older" => {
            ok(json!({"sessions":[row("C"),row("D")]}))
        }
        "session/list" => match params["_meta"]["query"].as_str() {
            Some("deploy") => ok(json!({"sessions":[row("Stale")]})),
            Some("rollback") => ok(json!({"sessions":[row("Recent"),row("Earlier")]})),
            Some(_) => ok(json!({"sessions":[]})),
            None => ok(json!({"sessions":[row("A"),row("B")],"nextCursor":"older"})),
        },
        _ => ok(json!({})),
    }
}

pub(super) fn read_only(method: &str, params: &Value) -> Reply {
    if method == "session/delete" {
        crate::serverkit::rpc_error(-32000, "read-only session store")
    } else {
        sessions(method, params)
    }
}

use crate::serverkit::Server;
use futures_util::{SinkExt as _, StreamExt as _};
use tokio::{
    net::{TcpListener, TcpStream},
    runtime::Runtime,
};
use tokio_tungstenite::tungstenite::{
    handshake::server::{Request, Response},
    http::StatusCode,
    Message,
};

#[expect(
    clippy::expect_used,
    reason = "a bind failure prevents the mounted scenario"
)]
pub(super) fn accounts(rt: &Runtime) -> Server {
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
            tokio::spawn(account(socket, log.clone()));
        }
    });
    server
}

async fn send_live_permission(
    ws: &mut tokio_tungstenite::WebSocketStream<TcpStream>,
    log: &Server,
) -> bool {
    let request = json!({"jsonrpc":"2.0","id":7,"method":"session/request_permission",
        "params":{"sessionId":"chat_1","toolCall":{"toolCallId":"tool-1","kind":"read","title":"B request"},
            "options":[{"optionId":"once","name":"allow_once","kind":"allow_once"}]}});
    if ws
        .send(Message::Text(request.to_string().into()))
        .await
        .is_err()
        || !log.record_http("B/next-chunk", &Value::Null).await
    {
        return false;
    }
    let update = json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"chat_1",
        "update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"B next chunk"}}}});
    ws.send(Message::Text(update.to_string().into()))
        .await
        .is_ok()
}

async fn account(socket: TcpStream, log: Server) {
    let mut name = "";
    #[expect(
        clippy::result_large_err,
        reason = "the WebSocket handshake callback fixes the response type"
    )]
    let accept = |request: &Request, response: Response| {
        let headers = request.headers();
        let key = headers
            .get("x-secret-key")
            .and_then(|key| key.to_str().ok());
        let only_goose = !headers.contains_key("authorization")
            && headers.get_all("x-secret-key").iter().count() == 1;
        name = match key {
            Some("synthetic-a") if only_goose => "A",
            Some("synthetic-b") if only_goose => "B",
            _ => {
                let mut denied = Response::new(()).map(|()| None);
                *denied.status_mut() = StatusCode::UNAUTHORIZED;
                return Err(denied);
            }
        };
        Ok(response)
    };
    let Ok(mut ws) = tokio_tungstenite::accept_hdr_async(socket, accept).await else {
        return;
    };
    let mut prompt_id = Value::Null;
    while let Some(Ok(Message::Text(text))) = ws.next().await {
        let Ok(frame) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if !prompt_id.is_null() && frame["id"] == 7 && frame.get("result").is_some() {
            log.record_http("B/decision", &frame).await;
            let done = json!({"jsonrpc":"2.0","id":prompt_id,"result":{"stopReason":"end_turn"}});
            let _ = ws.send(Message::Text(done.to_string().into())).await;
            continue;
        }
        let (Some(id), Some(method)) = (frame.get("id"), frame["method"].as_str()) else {
            continue;
        };
        if !log
            .record_http(&format!("{name}/{method}"), &frame["params"])
            .await
        {
            return;
        }
        let result = match method {
            "initialize" => json!({"protocolVersion":1,"agentInfo":{"name":name,"version":"0"}}),
            "session/new" => json!({"sessionId":"fresh"}),
            "session/prompt" if name == "B" && frame["params"]["prompt"][0]["text"] == "B turn" => {
                prompt_id = id.clone();
                if !send_live_permission(&mut ws, &log).await {
                    return;
                }
                continue;
            }
            "session/prompt" => {
                let request = json!({"jsonrpc":"2.0","id":7,"method":"session/request_permission",
                    "params":{"sessionId":"chat_1","toolCall":{"toolCallId":"tool-1","kind":"read","title":"A-only request"},
                        "options":[{"optionId":"once","name":"Allow once","kind":"allow_once"}]}});
                if ws
                    .send(Message::Text(request.to_string().into()))
                    .await
                    .is_ok()
                {
                    log.record_http(&format!("{name}/permission_sent"), &Value::Null)
                        .await;
                    let _ = ws.send(Message::Close(None)).await;
                }
                return;
            }
            "session/list" => {
                json!({"sessions":[{"sessionId":"chat_1","title":format!("{name} chat"),"cwd":"/demo"}]})
            }
            "session/load" => {
                let update = json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"chat_1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":format!("{name}-only")}}}});
                if ws
                    .send(Message::Text(update.to_string().into()))
                    .await
                    .is_err()
                {
                    return;
                }
                json!({})
            }
            _ => json!({}),
        };
        let answer = json!({"jsonrpc":"2.0","id":id,"result":result});
        if ws
            .send(Message::Text(answer.to_string().into()))
            .await
            .is_err()
        {
            return;
        }
    }
}

#[expect(
    clippy::expect_used,
    reason = "the probe needs a distinct reachable endpoint"
)]
pub(super) fn probe_b(rt: &Runtime) -> Server {
    use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
    let listener = rt
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("probe listener");
    let address = listener.local_addr().expect("probe address");
    let probe = Server::new(format!("http://{address}"));
    let log = probe.clone();
    rt.spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut lines = BufReader::new(&mut socket).lines();
            let Ok(Some(request)) = lines.next_line().await else {
                continue;
            };
            let mut key_matches = false;
            while let Ok(Some(header)) = lines.next_line().await {
                if header.is_empty() {
                    break;
                }
                if let Some((name, value)) = header.split_once(':') {
                    if name.eq_ignore_ascii_case("x-secret-key") {
                        key_matches = value.trim() == "synthetic-b";
                    }
                }
            }
            let status = match request.split_whitespace().nth(1) {
                Some("/status") => 200,
                Some("/acp") if key_matches => 406,
                _ => 401,
            };
            if status == 406 {
                tokio::select! {
                    _ = lines.next_line() => {
                        log.record_http("probe/closed", &Value::Null).await;
                        continue;
                    }
                    _ = log.record_http("GET /acp", &Value::Null) => {}
                }
            }
            let response =
                format!("HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            let _ = socket.write_all(response.as_bytes()).await;
        }
    });
    probe
}

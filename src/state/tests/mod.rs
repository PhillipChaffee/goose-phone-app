mod accounts;
mod composer;
mod connection;
mod lifecycle;
mod lists;
mod offline;
mod permissions;
mod refusal;
mod sessions;
mod timestamps;
mod transcript;
mod turns;

use super::connection::{
    connect_config, connect_goose, disconnect, pump_for, reconnect_loop, ReplayDrain,
};
use super::*;
use crate::chats::permissions::{
    abandon_pending_permissions, answer_permission, dismiss_lost_ask, LivePermission,
};
use crate::chats::sessions::{
    open_session, refresh_sessions, reload_chat, rename_session, search_changed, search_sessions,
    send_prompt, start_chat, start_chat_with_metadata, stop_turn, SessionListRequest,
};
use goose_acp_client::{
    PermissionRequest, SessionInfo, SessionKind, SessionListResponse, SessionQuery, SessionUpdate,
};

use std::sync::{Arc, Mutex, PoisonError};

use futures_util::{FutureExt as _, SinkExt as _, StreamExt as _};
use goose_acp_client::{AcpEvent, ConnectConfig, DisconnectCause, Feature};
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

fn page(ids: &[&str], next_cursor: Option<&str>) -> SessionListResponse {
    let sessions: Vec<Value> = ids.iter().map(|id| json!({"sessionId": id})).collect();
    serde_json::from_value(json!({"sessions": sessions, "nextCursor": next_cursor})).unwrap()
}

fn ids(list: &[SessionInfo]) -> Vec<&str> {
    list.iter().map(|info| info.session_id.as_str()).collect()
}

thread_local! {
    static MOUNTED: std::cell::Cell<Option<AppCtx>> = const { std::cell::Cell::new(None) };
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component, not like a fn"
)]
fn Probe() -> Element {
    let ctx = use_app_ctx_provider();
    MOUNTED.with(|slot| slot.set(Some(ctx)));
    rsx! { div {} }
}

fn tokio_rt() -> &'static tokio::runtime::Runtime {
    static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a current-thread tokio runtime for the toast timers and the sockets")
    })
}

fn keep_the_journals_channel_open() {
    use dioxus_sdk_storage::{LocalStorage, StorageSubscriber as _};
    static ANCHOR: std::sync::OnceLock<
        tokio::sync::watch::Receiver<dioxus_sdk_storage::StorageChannelPayload>,
    > = std::sync::OnceLock::new();
    let _ = ANCHOR.get_or_init(|| {
        LocalStorage::subscribe::<Vec<crate::ask_journal::AskRecord>>(&"lost_asks".to_owned())
    });
}

static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct App {
    _turn: std::sync::MutexGuard<'static, ()>,
    dom: VirtualDom,
    ctx: AppCtx,
    _scope: crate::testkit::StorageScope,
}

impl App {
    fn mount() -> Self {
        Self::mount_over(&Vec::new())
    }

    fn mount_over(journal: &Vec<crate::ask_journal::AskRecord>) -> Self {
        use dioxus_sdk_storage::StorageBacking as _;

        let turn = ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let scope = crate::testkit::StorageScope::fresh();
        for _ in 0..20 {
            let _ = std::fs::create_dir_all(crate::testkit::storage_dir());
            keep_the_journals_channel_open();
            crate::ask_journal::Backing::set(crate::testkit::storage_key("lost_asks"), journal);

            let mut dom = VirtualDom::new(Probe);
            dom.rebuild_in_place();
            let ctx = MOUNTED.with(std::cell::Cell::take).expect(
                "the probe component never published a context — Dioxus swallows a \
                 panic thrown during render, so the provider itself failed",
            );
            if dom.in_runtime(|| ctx.permission_journal.peek().len()) == journal.len() {
                return Self {
                    _turn: turn,
                    dom,
                    ctx,
                    _scope: scope,
                };
            }
            drop(dom);
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the seeded ask journal never survived long enough to be read back")
    }

    fn run<T>(&self, f: impl FnOnce(&AppCtx) -> T) -> T {
        let _tokio = tokio_rt().enter();
        self.dom.in_runtime(|| f(&self.ctx))
    }

    fn drain(&mut self) {
        let _tokio = tokio_rt().enter();
        self.dom.process_events();
    }

    fn drive<F: std::future::Future>(&self, f: impl FnOnce(AppCtx) -> F) -> F::Output {
        let ctx = self.ctx;
        self.dom.in_runtime(|| tokio_rt().block_on(f(ctx)))
    }

    fn settle_until(&mut self, budget: Duration, done: impl Fn(&AppCtx) -> bool) {
        let ctx = self.ctx;
        let dom = &mut self.dom;
        tokio_rt().block_on(async {
            let deadline = tokio::time::Instant::now() + budget;
            loop {
                let _ = tokio::time::timeout(Duration::from_millis(5), dom.wait_for_work()).await;
                dom.render_immediate_to_vec();
                if dom.in_runtime(|| done(&ctx)) || tokio::time::Instant::now() >= deadline {
                    return;
                }
            }
        });
    }

    fn settle(&mut self) {
        let dom = &mut self.dom;
        tokio_rt().block_on(async {
            let mut idle = 0;
            while idle < 20 {
                if tokio::time::timeout(Duration::from_millis(10), dom.wait_for_work())
                    .await
                    .is_err()
                {
                    idle += 1;
                } else {
                    idle = 0;
                }
                dom.render_immediate_to_vec();
            }
        });
    }

    fn dial(&self, server: &Server) -> bool {
        let base = server.base_url.clone();
        self.run(|ctx| {
            ctx.settings.clone().set(Settings {
                server_url: base,
                ..Settings::default()
            });
        });
        self.drive(|ctx| async move { connect_goose(&ctx).await })
    }

    fn attach(&self, server: &Server) -> mpsc::Receiver<AcpEvent> {
        let cfg = ConnectConfig {
            base_url: server.base_url.clone(),
            secret: String::new(),
            fingerprint: None,
        };
        let (client, events, _info) = tokio_rt()
            .block_on(AcpClient::connect(&cfg))
            .expect("the mock server accepted the handshake");
        self.run(|ctx| ctx.client.clone().set(Some(client)));
        events
    }

    fn open_chat(&self, session_id: &str, title: &str) {
        self.run(|ctx| {
            ctx.chats.chat.clone().set(ChatState {
                session_id: Some(session_id.to_owned()),
                title: title.to_owned(),
                ..ChatState::default()
            });
        });
    }

    fn items(&self) -> Vec<String> {
        self.run(|ctx| transcript(&ctx.chats.chat.peek().items))
    }

    fn toast(&self) -> Option<String> {
        self.run(|ctx| ctx.toast.peek().clone())
    }

    fn journal(&self) -> Vec<crate::ask_journal::AskRecord> {
        self.run(|ctx| ctx.permission_journal.peek().clone())
    }
}

fn transcript(items: &[ChatItem]) -> Vec<String> {
    items
        .iter()
        .map(|item| match item {
            ChatItem::User { text, attachments } => {
                let names: Vec<&str> = attachments.iter().map(|a| a.name.as_str()).collect();
                format!("user:{text}:[{}]", names.join(","))
            }
            ChatItem::Assistant { message_id, text } => {
                format!("assistant:{}:{text}", message_id.as_deref().unwrap_or("-"))
            }
            ChatItem::Thought { message_id, text } => {
                format!("thought:{}:{text}", message_id.as_deref().unwrap_or("-"))
            }
            ChatItem::Tool {
                id,
                title,
                kind,
                status,
                output,
                ..
            } => format!("tool:{id}:{title}:{kind}:{status}:{output}"),
        })
        .collect()
}

fn pump_events(app: &App, events: Vec<AcpEvent>) {
    app.run(|ctx| {
        let (tx, rx) = mpsc::channel(64);
        for event in events {
            tx.try_send((event, None))
                .expect("the test channel holds 64");
        }
        drop(tx);
        let owner = ctx.goose_owner.peek().clone();
        pump_for(ctx, rx, &owner, ReplayDrain::new(ctx))
            .now_or_never()
            .expect("the pump parked on an event it should have taken from the buffer");
    });
}

fn session(id: &str, title: Option<&str>) -> SessionInfo {
    serde_json::from_value(json!({"sessionId": id, "title": title})).unwrap()
}

fn notify(session_id: &str, raw: Value) -> AcpEvent {
    AcpEvent::Update {
        session_id: session_id.to_owned(),
        update: SessionUpdate::from_value(raw),
    }
}

fn ask(request_id: i64, session_id: &str, tool_call: Value) -> AcpEvent {
    AcpEvent::Permission(PermissionRequest {
        request_id: json!(request_id),
        session_id: session_id.to_owned(),
        tool_call: serde_json::from_value(tool_call).unwrap(),
        options: serde_json::from_value(json!([{"optionId":"allow_once"}])).unwrap(),
    })
}

type Reply = (Duration, Result<Value, Value>);

type Script = fn(&str, &Value) -> Reply;

fn ok(result: Value) -> Reply {
    (Duration::ZERO, Ok(result))
}

fn rpc_error(code: i64, message: &str) -> Reply {
    (
        Duration::ZERO,
        Err(json!({ "code": code, "message": message })),
    )
}

fn hang_up() -> Reply {
    (Duration::ZERO, Err(Value::Null))
}

fn wire_option(id: &str, current: &str) -> Value {
    json!({"id": id, "name": id, "type": "select", "currentValue": current,
           "options": [{"value": current, "name": current}]})
}

fn happy(method: &str, params: &Value) -> Reply {
    match method {
        "initialize" => ok(json!({
            "protocolVersion": 1,
            "agentInfo": {"name": "goose", "version": "1.46.0"},
        })),
        "session/list" => ok(json!({"sessions": [{"sessionId": "chat_1"}]})),
        "session/load" => ok(json!({"configOptions": [wire_option("model", "sonnet")]})),
        "session/new" => ok(json!({
            "sessionId": "s_new",
            "configOptions": [wire_option("mode", "auto")],
        })),
        "session/prompt" => ok(json!({"stopReason": prompt_text(params)})),
        "session/set_config_option" => ok(json!({"configOptions": [wire_option("mode", "chat")]})),
        _ => ok(json!({})),
    }
}

fn prompt_text(params: &Value) -> String {
    params
        .pointer("/prompt/0/text")
        .and_then(Value::as_str)
        .unwrap_or("end_turn")
        .to_owned()
}

struct Server {
    base_url: String,
    frames: Arc<Mutex<Vec<Value>>>,
}

impl Server {
    fn log(&self) -> Vec<Value> {
        self.frames
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn traffic(&self) -> Vec<String> {
        self.log()
            .iter()
            .map(|frame| {
                frame
                    .get("method")
                    .and_then(Value::as_str)
                    .unwrap_or("answer")
                    .to_owned()
            })
            .filter(|word| word != "initialize")
            .collect()
    }

    fn methods(&self) -> Vec<String> {
        self.traffic()
            .into_iter()
            .filter(|w| w != "answer")
            .collect()
    }

    fn count(&self, method: &str) -> usize {
        self.methods().iter().filter(|m| *m == method).count()
    }

    fn params(&self, method: &str, n: usize) -> Value {
        self.log()
            .iter()
            .filter(|frame| frame.get("method").and_then(Value::as_str) == Some(method))
            .nth(n)
            .and_then(|frame| frame.get("params").cloned())
            .expect("the call the assertion is about was never made")
    }

    fn answers(&self) -> Vec<Value> {
        self.log()
            .iter()
            .filter(|frame| frame.get("method").is_none())
            .filter_map(|frame| frame.get("result").cloned())
            .collect()
    }
}

fn serve(script: Script) -> Server {
    serve_with(move |method, params| std::future::ready(script(&method, &params)))
}

fn serve_with<F, Fut>(script: F) -> Server
where
    F: Fn(String, Value) -> Fut + Clone + Send + 'static,
    Fut: std::future::Future<Output = Reply> + Send + 'static,
{
    let listener = tokio_rt()
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("a loopback port for the mock server");
    let port = listener
        .local_addr()
        .expect("the listener has an address")
        .port();
    let frames: Arc<Mutex<Vec<Value>>> = Arc::default();
    let log = Arc::clone(&frames);
    tokio_rt().spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            let log = Arc::clone(&log);
            tokio::spawn(session_loop(socket, log, script.clone()));
        }
    });
    Server {
        base_url: format!("http://127.0.0.1:{port}"),
        frames,
    }
}

async fn session_loop<F, Fut>(socket: tokio::net::TcpStream, log: Arc<Mutex<Vec<Value>>>, script: F)
where
    F: Fn(String, Value) -> Fut + Clone + Send + 'static,
    Fut: std::future::Future<Output = Reply> + Send + 'static,
{
    let Ok(ws) = tokio_tungstenite::accept_async(socket).await else {
        return;
    };
    let (mut sink, mut stream) = ws.split();
    let (out, mut outbox) = mpsc::unbounded_channel::<String>();
    tokio::spawn(async move {
        while let Some(text) = outbox.recv().await {
            if text.is_empty() {
                let _ = sink.send(Message::Close(None)).await;
                break;
            }
            if sink.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
    });
    while let Some(Ok(msg)) = stream.next().await {
        let Message::Text(text) = msg else { continue };
        let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else {
            continue;
        };
        log.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(frame.clone());
        let (Some(method), Some(id)) = (
            frame
                .get("method")
                .and_then(Value::as_str)
                .map(str::to_owned),
            frame.get("id").cloned(),
        ) else {
            continue;
        };
        let params = frame.get("params").cloned().unwrap_or(Value::Null);
        let out = out.clone();
        let script = script.clone();
        tokio::spawn(async move {
            let (delay, body) = script(method, params).await;
            tokio::time::sleep(delay).await;
            let reply = match body {
                Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
                Err(Value::Null) => {
                    let _ = out.send(String::new());
                    return;
                }
                Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error}),
            };
            let _ = out.send(reply.to_string());
        });
    }
}

fn ended(events: &mut mpsc::Receiver<AcpEvent>) -> Option<DisconnectCause> {
    tokio_rt().block_on(async {
        loop {
            match tokio::time::timeout(Duration::from_secs(2), events.recv()).await {
                Ok(Some(AcpEvent::Disconnected { cause, .. })) => return Some(cause),
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => return None,
            }
        }
    })
}

fn dead_port() -> String {
    let listener = tokio_rt()
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("a loopback port to let go of again");
    let port = listener
        .local_addr()
        .expect("the listener has an address")
        .port();
    drop(listener);
    format!("http://127.0.0.1:{port}")
}

fn pending(name: &str) -> crate::attach::PendingAttachment {
    crate::attach::PendingAttachment {
        record: crate::attach::Attachment {
            name: name.to_owned(),
            mime: "image/jpeg".to_owned(),
            size: 3,
            thumb: "THUMB".to_owned(),
        },
        data: "QUJD".to_owned(),
        text: None,
    }
}

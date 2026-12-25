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

/// A `session/list` reply, parsed the way a real one is so these tests
/// cannot invent a field name the server does not send.
fn page(ids: &[&str], next_cursor: Option<&str>) -> SessionListResponse {
    let sessions: Vec<Value> = ids.iter().map(|id| json!({"sessionId": id})).collect();
    serde_json::from_value(json!({"sessions": sessions, "nextCursor": next_cursor})).unwrap()
}

fn ids(list: &[SessionInfo]) -> Vec<&str> {
    list.iter().map(|info| info.session_id.as_str()).collect()
}

// ------------------------------------------------------------- harness
//
// `src/testkit.rs` mounts a VIEW and hands back markup, which is the right
// shape for `src/views/` and the wrong one for this file: almost nothing
// here draws anything. These are functions that move signals around, and
// the thing worth asserting is the signal.
//
// So the same idea is taken one step further down. A component whose only
// job is to run the real `use_app_ctx_provider` publishes the context it
// built; the test then calls the code under test inside that dom's
// runtime, exactly as the app does, and reads the signals back directly.

thread_local! {
    /// Where `Probe` leaves the context it built, for `App::mount` to
    /// collect. A thread-local and not a static: `cargo test` runs these
    /// in parallel and two mounts on two threads must not see each other's.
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

/// A tokio runtime for the timers this module arms, and for the sockets
/// the second half of this file talks over.
///
/// `show_toast` spawns a task that sleeps for four seconds, and
/// `tokio::time::sleep` panics on construction when no runtime is in
/// scope. *Entering* one is what keeps polling a spawned task from
/// exploding, which is the difference between testing the half of a
/// function after its `spawn_forever` and not; *driving* one — with
/// [`App::settle`] or [`App::drive`], both of which `block_on` — is what
/// makes a timer fire and a WebSocket frame move.
///
/// One runtime for the whole binary, and current-thread because
/// `rt-multi-thread` is not among the dev-dependency's features. Only the
/// test holding [`ONE_AT_A_TIME`] ever touches it, so nothing here calls
/// `block_on` from two threads at once.
fn tokio_rt() -> &'static tokio::runtime::Runtime {
    static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a current-thread tokio runtime for the toast timers and the sockets")
    })
}

/// Hold one receiver on the ask journal's storage channel open for as long
/// as the test binary lives.
///
/// `dioxus-sdk-storage` keeps ONE process-global sender per storage key
/// (`client_storage/fs.rs`'s `SUBSCRIPTIONS`) and `.unwrap()`s the result
/// of sending on it, while every *receiver* belongs to the `VirtualDom`
/// that subscribed. So the moment the last mounted dom has been dropped
/// the sender has no receivers left, and the next mount panics inside
/// `use_app_ctx_provider` — before its own subscription exists to save it.
///
/// Dioxus swallows a panic thrown during render, so the symptom is not a
/// stack trace: it is a provider that publishes nothing, in whichever test
/// happened to mount first after a gap. Measured before this existed: 4 of
/// 25 full-suite runs failed, in six different tests, none of them twice.
///
/// #220's namespaces make this belt and braces rather than load-bearing: a
/// mount now subscribes and writes under a name nothing outside it uses, so
/// the sender it creates cannot be found by any later write. Kept because
/// the hazard is in a dependency, this is one line, and the bare key it
/// holds is still the one `crate::testkit`'s two direct writers use.
fn keep_the_journals_channel_open() {
    use dioxus_sdk_storage::{LocalStorage, StorageSubscriber as _};
    static ANCHOR: std::sync::OnceLock<
        tokio::sync::watch::Receiver<dioxus_sdk_storage::StorageChannelPayload>,
    > = std::sync::OnceLock::new();
    let _ = ANCHOR.get_or_init(|| {
        LocalStorage::subscribe::<Vec<crate::ask_journal::AskRecord>>(&"lost_asks".to_owned())
    });
}

/// One mounted app at a time.
///
/// The ask journal's storage is process-global by construction — one file,
/// one sender, one subscription map — so two mounts alive at once can
/// broadcast into each other's signals. Serialising is what makes a
/// failure here mean something about the code rather than about the order
/// `cargo test` happened to schedule its threads in.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct App {
    /// Held for the test's whole life; see [`ONE_AT_A_TIME`]. A poisoned
    /// lock is taken anyway: one test panicking must not turn every later
    /// one into a second, unrelated failure.
    _turn: std::sync::MutexGuard<'static, ()>,
    /// Kept alive for the whole test: every signal in `ctx` is owned by a
    /// scope of this dom, and dropping it invalidates all of them.
    dom: VirtualDom,
    ctx: AppCtx,
    /// THE NAMESPACE THIS MOUNT'S PERSISTED KEYS GO UNDER, pinned so that
    /// the journal seeded below and the mount that reads it back name one
    /// file.
    ///
    /// Every other harness in the repository can leave this alone —
    /// `use_app_ctx_provider` claims a fresh namespace per mount by itself.
    /// This one cannot, because it writes a key BEFORE the mount exists and
    /// has to know what the mount will call it.
    ///
    /// Held for the whole test, and declared last so it drops last:
    /// `mount_over` retries, and every attempt has to land in the same
    /// namespace as the seed.
    _scope: crate::testkit::StorageScope,
}

impl App {
    fn mount() -> Self {
        Self::mount_over(&Vec::new())
    }

    /// Launch over a journal already on disk — which is the only way to
    /// reach the startup reconcile, and the only way to write a test about
    /// a process that is no longer running.
    fn mount_over(journal: &Vec<crate::ask_journal::AskRecord>) -> Self {
        use dioxus_sdk_storage::StorageBacking as _;

        let turn = ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // The provider reaches filesystem-backed storage for the ask
        // journal and panics without a directory; `testkit` owns the one
        // the whole test binary uses. The namespace INSIDE that directory
        // is this mount's own, and it is pinned before the seed below so
        // that the seed and the mount name one key (#220).
        let scope = crate::testkit::StorageScope::fresh();
        //
        // Laid down and then CHECKED, because the directory is not this
        // module's to keep: `ask_journal`'s own disk test deletes it when
        // it is done, and that test is not serialised against this lock.
        // It can land between the write and the provider reading it back,
        // and the symptom is a seeded journal that arrives empty.
        for _ in 0..20 {
            let _ = std::fs::create_dir_all(crate::testkit::storage_dir());
            keep_the_journals_channel_open();
            // The journal is the one signal backed by a real file, and the
            // file outlives the test that wrote it, so every test here says
            // what it is launching over rather than inheriting it.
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

    /// Call into this module the way the app calls it: inside the Dioxus
    /// runtime that owns the signals, and inside a tokio runtime so a
    /// timer can be armed.
    fn run<T>(&self, f: impl FnOnce(&AppCtx) -> T) -> T {
        let _tokio = tokio_rt().enter();
        self.dom.in_runtime(|| f(&self.ctx))
    }

    /// Poll whatever `spawn_forever` queued. The app's own event loop does
    /// this; a test that skips it never reaches the body of a task.
    fn drain(&mut self) {
        let _tokio = tokio_rt().enter();
        self.dom.process_events();
    }

    /// Run one of this module's async functions to completion, inside both
    /// runtimes: the Dioxus one owns every signal it touches, the tokio one
    /// carries the socket underneath it.
    fn drive<F: std::future::Future>(&self, f: impl FnOnce(AppCtx) -> F) -> F::Output {
        let ctx = self.ctx;
        self.dom.in_runtime(|| tokio_rt().block_on(f(ctx)))
    }

    /// Poll the dom — and the sockets under it — until `done`, or until the
    /// budget runs out.
    ///
    /// Dioxus polls a spawned task from its own executor, so nothing a tap
    /// started happens without this; the timeout is what lets the tokio
    /// runtime carrying the WebSocket actor make progress while the virtual
    /// DOM has nothing to do.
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

    /// Let whatever is in flight finish, when there is no one flag that
    /// says it has. Two hundred milliseconds of *consecutive* idle — an
    /// iteration with work in it resets the count — against loopback round
    /// trips measured in microseconds.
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

    /// Point the app at `server` and press Connect, the way the Settings
    /// screen does.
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

    /// A live client with no `connect_goose` behind it, for the tests that are
    /// about what a request does rather than about how the connection was
    /// opened.
    ///
    /// The event stream comes back to the caller and has to be kept: the
    /// transport gives up the socket when the last receiver goes away, so a
    /// test that dropped it would have a connection that died between the
    /// handshake and the first request.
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

    /// Put a chat on screen, the way `open_session` would have.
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

/// A compact rendering of the transcript, so a failing assertion names
/// what was actually folded rather than printing a length.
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

/// Run the event pump over a fixed list of events and let it finish.
///
/// The sender is dropped before the pump starts, so `recv` answers from
/// the buffer and then reports the stream closed: the whole loop completes
/// on the first poll, with no executor to drive it.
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

/// A `session/update` notification, parsed the way a real one is so a test
/// cannot invent a tag or a field name the server never sends.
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

// ------------------------------------------------ a goose on a loopback port
//
// A successful `connect_goose`, reconnects and requests need a live `AcpClient`.
// Its only constructor is `connect`, so tests use a plain-`ws://` JSON-RPC
// listener on a loopback port that logs every frame it is sent and answers
// from a script. `ws_url` only reaches for TLS on an `https://` base, so
// `http://` here means no certificate and no pin.
//
// The technique is `src/scheduler.rs`'s. What is different is that these
// tests mount the REAL provider through `App`, so the pump reading the
// socket is the app's own and the ask journal is a real file.

/// The reply to one request: how long the server sits on it, then a
/// JSON-RPC `result` or `error`.
///
/// The delay is not decoration. Two of the rules in this file are about
/// *ordering* — a page that answers after a newer search has claimed the
/// list must write nowhere, and must not take that newer fetch's spinner
/// down on its way past — and neither can be provoked on a server that
/// answers in the order it was asked.
type Reply = (Duration, Result<Value, Value>);

/// What a server answers, per method. A plain `fn` and never a closure, so
/// a test's whole script is one readable `match`.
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

/// Not a reply at all: the server hangs up instead of answering. The only
/// way to reach [`AcpError::Closed`], which `send_prompt` treats
/// differently from every other failure.
fn hang_up() -> Reply {
    (Duration::ZERO, Err(Value::Null))
}

/// One `configOptions` entry in goose's own spelling — `id`, not
/// `configId` — so a test cannot assert against a shape no server sends.
fn wire_option(id: &str, current: &str) -> Value {
    json!({"id": id, "name": id, "type": "select", "currentValue": current,
           "options": [{"value": current, "name": current}]})
}

/// A goose that answers everything.
///
/// The stop reason it ends a turn with is whatever the message said, so
/// one script can drive every arm of `send_prompt`'s post-turn match.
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

/// The first text block of a `session/prompt`, which the scripts read as
/// the test's instruction to the server.
fn prompt_text(params: &Value) -> String {
    params
        .pointer("/prompt/0/text")
        .and_then(Value::as_str)
        .unwrap_or("end_turn")
        .to_owned()
}

struct Server {
    base_url: String,
    /// Every frame the app sent, in order: requests, notifications, and the
    /// answers it gave to the agent's own asks.
    frames: Arc<Mutex<Vec<Value>>>,
}

impl Server {
    fn log(&self) -> Vec<Value> {
        self.frames
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// What the app sent, in order, one word each: the method it called, or
    /// `answer` for a reply to one of the agent's own requests. The
    /// handshake is left out — it is the harness's, not the screen's.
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

    /// The params of the `n`th call to `method`.
    fn params(&self, method: &str, n: usize) -> Value {
        self.log()
            .iter()
            .filter(|frame| frame.get("method").and_then(Value::as_str) == Some(method))
            .nth(n)
            .and_then(|frame| frame.get("params").cloned())
            .expect("the call the assertion is about was never made")
    }

    /// The outcome of every permission reply the app sent, in order.
    fn answers(&self) -> Vec<Value> {
        self.log()
            .iter()
            .filter(|frame| frame.get("method").is_none())
            .filter_map(|frame| frame.get("result").cloned())
            .collect()
    }
}

/// Stand a goose up on a loopback port, answering from `script`.
fn serve(script: Script) -> Server {
    serve_with(move |method, params| std::future::ready(script(&method, &params)))
}

/// An asynchronous script can hold a logged request while the socket keeps reading.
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
                // The hang-up: a close frame and no answer, which is what
                // reaches the client as `AcpError::Closed`.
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
        // A frame with no method is the app ANSWERING one of the agent's
        // own asks, and one with no id is a notification. Neither is a
        // question, so neither gets a reply.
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
        // Answered on a task of its own, so a scripted delay holds up one
        // reply rather than the whole socket.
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

/// Wait for a connection's event stream to say it is over, and report who
/// ended it.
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

/// A loopback address with nothing listening on it: bound to learn a free
/// port and then let go. A connection to it is refused at once, which is
/// what a tailnet that is not up yet does — and is not the 20-second
/// connect timeout a blackholed address would cost.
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

/// A photo in the composer, picked and read and not yet sent.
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

//! The other half of [`crate::testkit`]: a real [`AcpClient`], talking to a
//! real socket, under a real [`AppCtx`].
//!
//! `testkit` mounts a *view* and hands back markup, which is the right shape
//! for `src/views/` and the wrong one for the state modules beside them. A
//! feature module like `src/extensions.rs` or `src/skills.rs` is almost
//! entirely code that runs AFTER a `let Some(client) = ... else { return }` —
//! store this credential, add that extension, re-list and compare — and
//! [`AcpClient`] has no constructor that is not `connect`. So without a server
//! every one of those functions stops at its first line and the branch that
//! matters is unreachable.
//!
//! `src/scheduler.rs`'s test module solved that first: stand up a plain-`ws://`
//! JSON-RPC listener on a loopback port and connect a real client to it.
//! `ws_url` only reaches for TLS on an `https://` base, so `http://127.0.0.1`
//! means no certificate, no fingerprint and no mock of the client itself. This
//! is that harness lifted out of one feature's tests so a second feature does
//! not need a second copy — a copy being the thing that goes quietly out of
//! step with the [`AppCtx`] the app actually builds.
//!
//! **Why the request log is the point.** A server that answers is only half of
//! it. The other half is [`Server::methods`] and [`Server::params`]: what went
//! out, in what order, and with what in it. That is how a test can say "the
//! credential was stored before the extension was added", or "no `set-enabled`
//! was ever sent", which are statements about the security properties these
//! modules exist to hold — and neither of them is visible in a signal after
//! the fact.
//!
//! **Why the context is built field by field** rather than by calling
//! `state::use_app_ctx_provider`. Two of that provider's fields are persistent
//! and reach `dioxus-sdk-storage`, which keeps ONE process-global sender per
//! key and `.unwrap()`s the send while every receiver belongs to a live
//! `VirtualDom`. A harness that holds a dom open across socket work would then
//! be racing every other mounted dom in the binary, and Dioxus swallows a panic
//! thrown during render — so the symptom is not a stack trace but a test that
//! sometimes sees an empty signal. This one touches no disk and subscribes to
//! nothing, so it cannot take part in that race. The cost is that a new field
//! on [`AppCtx`] fails to compile here, which is the intended trade: the
//! alternative is a harness quietly handing a feature a context the app never
//! builds.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use futures_util::{SinkExt as _, StreamExt as _};
use goose_acp_client::{AcpClient, ConnectConfig};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;

use crate::state::{AppCtx, Tab};

mod tests;

/// A single response, reserved before the next matching request arrives.
pub(crate) struct ReplyGate {
    receipt: oneshot::Receiver<Value>,
    release: oneshot::Sender<Release>,
}

impl ReplyGate {
    #[expect(clippy::expect_used, reason = "missing receipt fails the scenario")]
    pub(crate) async fn received(&mut self) -> Value {
        tokio::time::timeout(Duration::from_secs(5), &mut self.receipt)
            .await
            .expect("no matching request within five seconds")
            .expect("server stopped before receipt")
    }

    #[expect(
        clippy::expect_used,
        reason = "the next request must follow this reply on the wire"
    )]
    pub(crate) async fn release_queued(self) {
        let (queued, sent) = oneshot::channel();
        let _ = self.release.send((Some(queued), None));
        sent.await.expect("held reply was never queued");
    }

    #[expect(
        clippy::expect_used,
        reason = "negative assertions need a queued reply"
    )]
    pub(crate) async fn reply(self, body: Result<Value, Value>) {
        let (queued, sent) = oneshot::channel();
        let _ = self.release.send((Some(queued), Some(Response::Rpc(body))));
        sent.await.expect("held reply was never queued");
    }

    pub(crate) fn open_event_stream(self, frames: &str) {
        let _ = self
            .release
            .send((None, Some(Response::OpenStream(frames.to_owned()))));
    }

    pub(crate) fn release_http(self, raw: &str) {
        self.release_http_status(200, raw);
    }

    pub(crate) fn release_http_status(self, status: u16, raw: &str) {
        let _ = self
            .release
            .send((None, Some(Response::Http(status, raw.to_owned()))));
    }

    pub(crate) fn release(self) {
        let _ = self.release.send((None, None));
    }
}

// A caller checking the absence of a state change needs proof that the
// response entered this socket's FIFO outbox before sending a follow-up.
type Release = (Option<oneshot::Sender<()>>, Option<Response>);

enum Response {
    Rpc(Result<Value, Value>),
    Http(u16, String),
    OpenStream(String),
}

pub(crate) enum CodeResponse {
    Complete(String, String),
    OpenStream(String),
}

struct Pending {
    receipt: oneshot::Sender<Value>,
    release: oneshot::Receiver<Release>,
}

#[derive(Default)]
struct Requests {
    outbox: Option<tokio::sync::mpsc::WeakUnboundedSender<Message>>,
    calls: Vec<(String, Value)>,
    holds: HashMap<String, VecDeque<Pending>>,
}

impl Requests {
    fn record(
        &mut self,
        method: &str,
        params: &Value,
        key: &str,
    ) -> Option<oneshot::Receiver<Release>> {
        self.calls.push((method.to_owned(), params.clone()));
        let queue = self.holds.get_mut(key)?;
        while let Some(gate) = queue.pop_front() {
            if gate.receipt.send(params.clone()).is_ok() {
                return Some(gate.release);
            }
        }
        None
    }
}

thread_local! {
    /// Where [`Probe`] leaves the context it built, for [`Harness::offline`]
    /// to collect. A thread-local rather than a static: `cargo test` runs
    /// these in parallel and two mounts on two threads must not see each
    /// other's.
    static PUBLISHED: RefCell<Option<AppCtx>> = const { RefCell::new(None) };
}

/// One component holding one [`AppCtx`], built field by field. See the module
/// doc for why it is not `state::use_app_ctx_provider`.
#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component, not like a fn"
)]
fn Probe() -> Element {
    let ctx = memory_ctx();
    use_context_provider(|| ctx);
    PUBLISHED.with(|slot| *slot.borrow_mut() = Some(ctx));
    rsx! { div {} }
}

/// Build fresh in-memory signals inside a mounted scope.
pub(crate) fn memory_ctx() -> AppCtx {
    AppCtx {
        screen: use_signal(|| crate::state::Screen::Settings),
        settings: use_signal(crate::state::Settings::default),
        goose_owner: use_signal(Default::default),
        goose_attempt: use_signal(Default::default),
        goose_login: use_signal(|| false),
        accounts: use_signal(Default::default),
        active_journal: use_signal(|| None),
        conn: use_signal(|| crate::state::ConnState::Disconnected),
        client: use_signal(|| None),
        want_connected: use_signal(|| false),
        sessions: use_signal(Vec::new),
        sessions_next: use_signal(|| None),
        sessions_loading: use_signal(|| false),
        sessions_query: use_signal(String::new),
        sessions_epoch: use_signal(|| 0),
        chat: use_signal(crate::state::ChatState::default),
        running_sessions: use_signal(HashSet::new),
        goose_turns: use_signal(Default::default),
        replay_drain: use_signal(|| None),
        pending_first_prompts: use_signal(HashSet::new),
        session_creations: use_signal(Default::default),
        draft_sessions: use_signal(Default::default),
        chat_drafts: use_signal(Default::default),
        goose_picker_generations: use_signal(Default::default),
        goose_pending_permissions: use_signal(Vec::new),
        permission_tokens: use_signal(HashMap::new),
        permission_writes: use_signal(HashMap::new),
        permission_journal: use_signal(Vec::new),
        usage: use_signal(|| None),
        config_options: use_signal(Vec::new),
        config_requests: use_signal(Default::default),
        chat_draft: use_signal(String::new),
        home_draft: use_signal(String::new),
        chat_start_request: use_signal(Default::default),
        unsent_prompts: use_signal(Vec::new),
        toast: use_signal(|| None),
        toast_timer: use_signal(Default::default),
        attachments: use_signal(Vec::new),
        attach_reading: use_signal(Vec::new),
        tab: use_signal(|| Tab::Home),
        drawer_open: use_signal(|| false),
        inspector_open: use_signal(|| true),
        code_screen: use_signal(|| crate::code::CodeScreen::List),
        code_client: use_signal(|| None),
        code_owner: use_signal(Default::default),
        code_connect_request: use_signal(Default::default),
        code_requests: use_signal(Default::default),
        code_conn: use_signal(|| crate::state::ConnState::Disconnected),
        code_chats: use_signal(Vec::new),
        code_chats_loading: use_signal(|| false),
        code_repos: use_signal(Vec::new),
        code_repos_status: use_signal(crate::code::PickerStatus::default),
        code_models: use_signal(Vec::new),
        code_models_loading: use_signal(|| false),
        code_agents: use_signal(Vec::new),
        code_agents_from: use_signal(String::new),
        code_agents_loading: use_signal(|| false),
        code_branches: use_signal(crate::code::BranchList::default),
        code_chat: use_signal(crate::code::CodeChatState::default),
        code_permissions: use_signal(Vec::new),
        code_answered: use_signal(HashSet::new),
        code_cache: use_signal(|| None),
        code_epoch: use_signal(|| 0),
        code_poll: use_signal(|| 0),
        code_stream: use_signal(|| None),
        code_diff: use_signal(crate::code::DiffState::default),
        code_pulls: use_signal(crate::code::PullsState::default),
        code_diff_wrap: use_signal(|| true),
        code_draft: use_signal(String::new),
        code_attachments: use_signal(Vec::new),
        new_attachments: use_signal(Vec::new),
        new_task: use_signal(String::new),
        new_where: use_signal(crate::code::RepoSelection::default),
        extensions: crate::extensions::use_ctx(),
        skills: crate::skills::use_ctx(),
        recipes: crate::recipes::use_ctx(),
        scheduler: crate::scheduler::use_ctx(),
    }
}

/// The reply the mock server sends for one request: how long it sits on it,
/// then a JSON-RPC `result` or `error`.
pub(crate) type Reply = (Duration, Result<Value, Value>);

/// What a mock server answers, per method. A plain `fn` and never a closure,
/// so the whole script of a test is one readable `match`.
pub(crate) type Script = fn(&str, &Value) -> Reply;

/// A successful result, answered at once.
pub(crate) fn ok(result: Value) -> Reply {
    (Duration::ZERO, Ok(result))
}

/// A JSON-RPC error. `-32601` is goose's own "this feature is absent", which
/// the client turns into `AcpError::Unsupported`; anything else is a plain
/// failure.
pub(crate) fn rpc_error(code: i64, message: &str) -> Reply {
    (
        Duration::ZERO,
        Err(json!({ "code": code, "message": message })),
    )
}

/// The method name with goose's unstable namespace taken off, so a script and
/// its assertions read as `config/extensions/list` rather than as a URL.
pub(crate) fn short(method: &str) -> &str {
    method.trim_start_matches("_goose/unstable/")
}

/// A handle on the mock server: its address, and everything it was asked.
#[derive(Clone)]
pub(crate) struct Server {
    requests: Arc<Mutex<Requests>>,
    pub(crate) base_url: String,
}

#[expect(
    clippy::expect_used,
    reason = "test scaffolding: a missing call is the failing check, and the \
              message names it"
)]
impl Server {
    pub(crate) fn new(base_url: String) -> Self {
        Self {
            requests: Arc::default(),
            base_url,
        }
    }

    async fn http_release(&self, route: &str, body: &Value) -> Option<Release> {
        let path = route.split_once('?').map_or(route, |(path, _)| path);
        let release = self.requests().record(route, body, path);
        if let Some(release) = release {
            return release.await.ok();
        }
        Some((None, None))
    }

    pub(crate) async fn code_response(
        &self,
        route: &str,
        body: &Value,
        default: (&str, Value),
    ) -> Option<CodeResponse> {
        match self.http_release(route, body).await? {
            (_, Some(Response::OpenStream(frames))) => Some(CodeResponse::OpenStream(frames)),
            (_, Some(Response::Http(status, raw))) => {
                Some(CodeResponse::Complete(format!("{status} Test"), raw))
            }
            _ => Some(CodeResponse::Complete(
                default.0.to_owned(),
                default.1.to_string(),
            )),
        }
    }

    pub(crate) async fn record_http(&self, route: &str, body: &Value) -> bool {
        self.http_release(route, body).await.is_some()
    }

    pub(crate) fn notify(&self, frame: &Value) {
        self.requests()
            .outbox
            .as_ref()
            .and_then(tokio::sync::mpsc::WeakUnboundedSender::upgrade)
            .expect("connected test socket")
            .send(Message::Text(frame.to_string().into()))
            .expect("connected test client");
    }

    /// Reserve the next matching request in FIFO order. Accept the full
    /// wire method or its short form, just like the request log.
    pub(crate) fn hold(&self, method: &str) -> ReplyGate {
        let (receipt, received) = oneshot::channel();
        let (release, wait) = oneshot::channel();
        self.requests()
            .holds
            .entry(short(method).to_owned())
            .or_default()
            .push_back(Pending {
                receipt,
                release: wait,
            });
        ReplyGate {
            receipt: received,
            release,
        }
    }

    /// Every request this server was sent, in order, by short name. The
    /// handshake is left out: it is the harness's, not the feature's.
    pub(crate) fn methods(&self) -> Vec<String> {
        self.requests()
            .calls
            .iter()
            .map(|(method, _)| short(method).to_owned())
            .filter(|method| method != "initialize")
            .collect()
    }

    pub(crate) fn count(&self, method: &str) -> usize {
        self.requests()
            .calls
            .iter()
            .filter(|(m, _)| m != "initialize" && (m == method || short(m) == method))
            .count()
    }

    /// The params of the `n`th call to `method`.
    pub(crate) fn params(&self, method: &str, n: usize) -> Value {
        self.requests()
            .calls
            .iter()
            .filter(|(m, _)| m == method || short(m) == method)
            .nth(n)
            .map(|(_, params)| params.clone())
            .expect("the call the assertion is about was never made")
    }

    /// Every request body this server received, as one JSON array.
    ///
    /// For the assertion a per-call getter cannot make: that a secret the user
    /// typed appears in exactly one frame and nowhere else.
    pub(crate) fn frames(&self) -> Value {
        Value::Array(
            self.requests()
                .calls
                .iter()
                .map(|(method, params)| json!({ "method": method, "params": params }))
                .collect(),
        )
    }

    pub(crate) fn log(&self) -> Vec<(String, Value)> {
        self.requests().calls.clone()
    }

    fn requests(&self) -> std::sync::MutexGuard<'_, Requests> {
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// A mounted context, a tokio runtime, and optionally a live client.
pub(crate) struct Harness {
    dom: VirtualDom,
    rt: tokio::runtime::Runtime,
    ctx: AppCtx,
    /// The connection's event stream, parked here for its lifetime. The
    /// client's actor gives up the socket when this end goes away, so a
    /// harness that dropped it would have a connection that died between the
    /// handshake and the first request.
    events: Option<tokio::sync::mpsc::Receiver<goose_acp_client::AcpEvent>>,
}

#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test scaffolding: a harness that cannot start is the failing check"
)]
impl Harness {
    /// A mounted app context with no connection: the offline half of every
    /// action.
    pub(crate) fn offline() -> Self {
        Self::mount(VirtualDom::new(Probe))
    }

    pub(crate) fn screen(view: fn() -> Element) -> Self {
        Self::mount(crate::testkit::mounted_view(
            |ctx| PUBLISHED.with(|slot| *slot.borrow_mut() = Some(*ctx)),
            view,
        ))
    }

    fn mount(mut dom: VirtualDom) -> Self {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        PUBLISHED.take();
        rt.block_on(async { dom.rebuild_in_place() });
        let ctx = PUBLISHED
            .take()
            .expect("the probe rendered, so it published its context");
        Self {
            dom,
            rt,
            ctx,
            events: None,
        }
    }

    /// The same, plus a live client talking to a server running `script`.
    pub(crate) fn connected(script: Script) -> (Self, Server) {
        let mut harness = Self::offline();
        let server = harness.attach(script);
        (harness, server)
    }

    fn attach(&mut self, script: Script) -> Server {
        let server = serve(&self.rt, script);
        let cfg = ConnectConfig {
            base_url: server.base_url.clone(),
            secret: String::new(),
            fingerprint: None,
        };
        let (client, events, _info) = self.rt.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), AcpClient::connect(&cfg))
                .await
                .expect("mock handshake timed out")
                .expect("the mock server accepted the handshake")
        });
        self.events = Some(events);
        self.with(|ctx| ctx.client.clone().set(Some(client)));
        server
    }

    /// Bring a real socket up under a screen that has already rendered.
    pub(crate) fn connect(&mut self, script: Script) {
        self.attach(script);
        self.act(|ctx| {
            let mut conn = ctx.conn;
            conn.set(crate::state::ConnState::Connected {
                agent: "goose".to_owned(),
            });
        });
    }

    pub(crate) fn markup(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// Read or write the context. Signals belong to the virtual DOM's runtime
    /// and panic outside it, so every touch goes through here.
    pub(crate) fn with<T>(&self, f: impl FnOnce(&AppCtx) -> T) -> T {
        let ctx = self.ctx;
        self.dom.in_runtime(|| f(&ctx))
    }

    /// Call a synchronous entry point the way a tap would, then let whatever
    /// it spawned run to completion.
    pub(crate) fn act(&mut self, f: impl FnOnce(&AppCtx)) {
        self.with(f);
        self.settle();
    }

    /// Drive an `async fn` that takes the context — the shape a `use_future`
    /// on a screen would put on the executor — and let it finish.
    pub(crate) fn drive<Fut>(&mut self, f: impl FnOnce(AppCtx) -> Fut)
    where
        Fut: std::future::Future<Output = ()> + 'static,
    {
        let task = f(self.ctx);
        self.dom.in_runtime(|| spawn_forever(task));
        self.settle();
    }

    /// Let the queued Dioxus tasks — and the socket under them — run.
    ///
    /// Dioxus polls a spawned task from its own executor, so nothing an action
    /// started happens without this; the timeout is what lets the tokio
    /// runtime carrying the WebSocket actor make progress while the virtual
    /// DOM has nothing to do. The budget is 400 ms of *idle* — an iteration
    /// with work in it returns at once — so a loaded machine has room before
    /// this becomes a flake.
    pub(crate) fn settle(&mut self) {
        let dom = &mut self.dom;
        self.rt.block_on(async {
            for _ in 0..40 {
                let _ = tokio::time::timeout(Duration::from_millis(10), dom.wait_for_work()).await;
                dom.render_immediate_to_vec();
            }
        });
    }

    /// Await a receipt or completion while polling both Dioxus and Tokio.
    /// The live socket's deadline uses wall time, even when the DOM is idle.
    pub(crate) fn pump_until<F: std::future::Future>(&mut self, future: F) -> F::Output {
        let dom = &mut self.dom;
        self.rt.block_on(async {
            tokio::pin!(future);
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    tokio::select! {
                        result = &mut future => return result,
                        () = dom.wait_for_work() => { dom.render_immediate_to_vec(); }
                    }
                }
            })
            .await
            .expect("mounted operation timed out")
        })
    }

    /// Wait for the stale reply to enter the socket outbox, then complete
    /// another request through the same client and mounted Dioxus executor.
    /// Checking unchanged signals before that point could miss a lost reply.
    pub(crate) fn release_and_wait(&mut self, gate: ReplyGate) {
        let (queued, sent) = oneshot::channel();
        let _ = gate.release.send((Some(queued), None));

        let (done, completed) = oneshot::channel();
        self.with(|ctx| {
            let client = ctx.client.peek().clone().expect("connected client");
            spawn_forever(async move {
                sent.await.expect("held reply was never queued");
                let result = client.request("test/round-trip", json!({})).await;
                let _ = done.send(result);
            });
        });
        self.pump_until(completed)
            .expect("round trip task ended")
            .expect("round trip failed");
    }

    pub(crate) fn toast(&self) -> Option<String> {
        self.with(|ctx| ctx.toast.peek().clone())
    }

    /// Put an absolute (or deliberately not-absolute) working directory into
    /// Settings, which is where every `cwd` and `projectDir` in these features
    /// comes from.
    pub(crate) fn set_working_dir(&self, dir: &str) {
        self.with(|ctx| {
            let mut settings = ctx.settings;
            settings.write().working_dir = dir.to_owned();
        });
    }
}

#[expect(clippy::unwrap_used, reason = "test server requires a loopback socket")]
pub(crate) fn serve(
    rt: &tokio::runtime::Runtime,
    script: impl Fn(&str, &Value) -> Reply + Copy + Send + 'static,
) -> Server {
    let listener = rt.block_on(async { TcpListener::bind("127.0.0.1:0").await.unwrap() });
    let port = listener.local_addr().unwrap().port();
    let server = Server::new(format!("http://127.0.0.1:{port}"));
    let log = Arc::clone(&server.requests);
    rt.spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            let log = Arc::clone(&log);
            tokio::spawn(async move { session_loop(socket, log, script).await });
        }
    });
    server
}

async fn session_loop(
    socket: tokio::net::TcpStream,
    log: Arc<Mutex<Requests>>,
    script: impl Fn(&str, &Value) -> Reply + Copy + Send + 'static,
) {
    let Ok(ws) = tokio_tungstenite::accept_async(socket).await else {
        return;
    };
    let (mut sink, mut stream) = ws.split();
    let (out, mut outbox) = tokio::sync::mpsc::unbounded_channel::<Message>();
    log.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .outbox = Some(out.downgrade());
    tokio::spawn(async move {
        while let Some(message) = outbox.recv().await {
            let closing = message.is_close();
            if sink.send(message).await.is_err() || closing {
                break;
            }
        }
    });
    while let Some(Ok(msg)) = stream.next().await {
        let Message::Text(text) = msg else { continue };
        let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else {
            continue;
        };
        let Some(id) = frame.get("id").cloned() else {
            if frame["method"] == "session/cancel" {
                log.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .record("session/cancel", &frame["params"], "session/cancel");
            }
            continue;
        };
        let method = frame
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if method.is_empty() {
            log.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .record("test/response", &frame, "response");
            continue;
        }
        let params = frame.get("params").cloned().unwrap_or(Value::Null);
        if method == "test/emit" {
            let _ = out.send(Message::Text(params.to_string().into()));
        }
        // Reserve in arrival order before spawning independent reply tasks.
        let release = log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .record(&method, &params, short(&method));
        let out = out.clone();
        // Answered on a task of its own, so a scripted delay holds up one
        // reply rather than the whole socket.
        tokio::spawn(async move {
            let (delay, body) = if method == "initialize" {
                ok(json!({
                    "protocolVersion": 1,
                    "agentInfo": { "name": "mock", "version": "0" },
                }))
            } else {
                script(&method, &params)
            };
            let (queued, override_body) = if let Some(release) = release {
                let Ok(queued) = release.await else { return };
                queued
            } else {
                (None, None)
            };
            let body = match override_body {
                Some(Response::Rpc(reply)) => reply,
                _ => body,
            };
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            let frame = match body {
                Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                // Scheduler scripts use a null error to simulate a disconnect.
                Err(Value::Null) => {
                    let _ = out.send(Message::Close(None));
                    return;
                }
                Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
            };
            if out.send(Message::Text(frame.to_string().into())).is_err() {
                return;
            }
            if let Some(queued) = queued {
                let _ = queued.send(());
            }
        });
    }
}

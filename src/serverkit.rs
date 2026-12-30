use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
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
    static PUBLISHED: RefCell<Option<AppCtx>> = const { RefCell::new(None) };
}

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
        chats: crate::chats::use_ctx(),
        permission_journal: use_signal(Vec::new),
        toast: use_signal(|| None),
        toast_timer: use_signal(Default::default),
        attach_reading: use_signal(Vec::new),
        tab: use_signal(|| Tab::Home),
        drawer_open: use_signal(|| false),
        code: crate::code::use_ctx(),
        extensions: crate::extensions::use_ctx(),
        skills: crate::skills::use_ctx(),
        recipes: crate::recipes::use_ctx(),
        scheduler: crate::scheduler::use_ctx(),
    }
}

pub(crate) type Reply = (Duration, Result<Value, Value>);

pub(crate) type Script = fn(&str, &Value) -> Reply;

pub(crate) fn ok(result: Value) -> Reply {
    (Duration::ZERO, Ok(result))
}

pub(crate) fn rpc_error(code: i64, message: &str) -> Reply {
    (
        Duration::ZERO,
        Err(json!({ "code": code, "message": message })),
    )
}

pub(crate) fn short(method: &str) -> &str {
    method.trim_start_matches("_goose/unstable/")
}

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

    pub(crate) fn params(&self, method: &str, n: usize) -> Value {
        self.requests()
            .calls
            .iter()
            .filter(|(m, _)| m == method || short(m) == method)
            .nth(n)
            .map(|(_, params)| params.clone())
            .expect("the call the assertion is about was never made")
    }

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

pub(crate) struct Harness {
    dom: VirtualDom,
    rt: tokio::runtime::Runtime,
    ctx: AppCtx,
    events: Option<tokio::sync::mpsc::Receiver<goose_acp_client::AcpEvent>>,
}

#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test scaffolding: a harness that cannot start is the failing check"
)]
impl Harness {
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

    pub(crate) fn with<T>(&self, f: impl FnOnce(&AppCtx) -> T) -> T {
        let ctx = self.ctx;
        self.dom.in_runtime(|| f(&ctx))
    }

    pub(crate) fn act(&mut self, f: impl FnOnce(&AppCtx)) {
        self.with(f);
        self.settle();
    }

    pub(crate) fn drive<Fut>(&mut self, f: impl FnOnce(AppCtx) -> Fut)
    where
        Fut: std::future::Future<Output = ()> + 'static,
    {
        let task = f(self.ctx);
        self.dom.in_runtime(|| spawn_forever(task));
        self.settle();
    }

    pub(crate) fn settle(&mut self) {
        let dom = &mut self.dom;
        self.rt.block_on(async {
            for _ in 0..40 {
                let _ = tokio::time::timeout(Duration::from_millis(10), dom.wait_for_work()).await;
                dom.render_immediate_to_vec();
            }
        });
    }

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
        let release = log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .record(&method, &params, short(&method));
        let out = out.clone();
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

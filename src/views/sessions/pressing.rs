use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use dioxus::dioxus_core::{ElementId, Event, NoOpMutations};
use dioxus::html::{
    set_event_converter, PlatformEventData, SerializedFormData, SerializedHtmlEventConverter,
    SerializedMouseData,
};
use dioxus::prelude::*;
use goose_acp_client::{
    AcpClient, AcpEvent, ConnectConfig, SessionInfo, SessionKind, SessionListResponse, SessionQuery,
};
use serde_json::{json, Value};

use crate::state::{AppCtx, ConnState, Screen};

fn alone() -> MutexGuard<'static, ()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

type Mount = (fn(&AppCtx), fn() -> Element);

thread_local! {
    static MOUNT: Cell<Option<Mount>> = const { Cell::new(None) };
    static PUBLISHED: RefCell<Option<AppCtx>> = const { RefCell::new(None) };
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component, not like a fn"
)]
fn Probe() -> Element {
    let ctx = crate::state::use_app_ctx_provider();
    let (seed, view) = MOUNT.with(Cell::get).expect("nothing was mounted");
    use_hook(|| seed(&ctx));
    PUBLISHED.with(|slot| *slot.borrow_mut() = Some(ctx));
    view()
}

pub(crate) struct Mounted {
    dom: VirtualDom,
    rt: tokio::runtime::Runtime,
    ctx: AppCtx,
    events: Option<tokio::sync::mpsc::Receiver<AcpEvent>>,
    _alone: MutexGuard<'static, ()>,
}

impl Mounted {
    pub(crate) fn mount(seed: fn(&AppCtx), view: fn() -> Element) -> Self {
        let guard = alone();
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let _ = crate::testkit::storage_dir();
        MOUNT.set(Some((seed, view)));
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a current-thread tokio runtime with a timer and a reactor");
        let mut dom = VirtualDom::new(Probe);
        dom.rebuild_in_place();
        let ctx = PUBLISHED
            .with(|slot| *slot.borrow())
            .expect("the probe rendered, so it published its context");
        Self {
            dom,
            rt,
            ctx,
            events: None,
            _alone: guard,
        }
    }

    pub(crate) fn with<T>(&self, f: impl FnOnce(&AppCtx) -> T) -> T {
        let ctx = self.ctx;
        self.dom.in_runtime(|| f(&ctx))
    }

    pub(crate) fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    pub(crate) fn runtime(&self) -> &tokio::runtime::Runtime {
        &self.rt
    }

    pub(crate) fn serve(&self, script: Script) -> Server {
        crate::serverkit::serve(&self.rt, move |method, params| {
            (Duration::ZERO, script(method, params))
        })
    }

    pub(crate) fn connect(&mut self, script: Script) -> Server {
        let server = self.serve(script);
        let cfg = ConnectConfig {
            base_url: server.base_url.clone(),
            secret: String::new(),
            fingerprint: None,
        };
        let (client, events, _info) = self
            .rt
            .block_on(AcpClient::connect(&cfg))
            .expect("the mock server accepted the handshake");
        self.events = Some(events);
        self.with(|ctx| {
            let mut slot = ctx.client;
            let mut conn = ctx.conn;
            slot.set(Some(client));
            conn.set(ConnState::Connected {
                agent: "mock 0".to_owned(),
            });
        });
        server
    }

    pub(crate) fn settle(&mut self) {
        self.settle_for(40);
    }

    pub(crate) fn settle_for(&mut self, slices: usize) {
        let dom = &mut self.dom;
        self.rt.block_on(async {
            for _ in 0..slices {
                let _ = tokio::time::timeout(Duration::from_millis(10), dom.wait_for_work()).await;
                dom.render_immediate(&mut NoOpMutations);
            }
        });
    }

    pub(crate) fn press(&mut self, label: &str) {
        self.press_in("", label);
    }

    pub(crate) fn remount(&mut self) {
        self.events = None;
        self.dom = VirtualDom::new(Probe);
        self.dom.rebuild_in_place();
        self.ctx = PUBLISHED
            .with(|slot| *slot.borrow())
            .expect("the new probe rendered");
    }

    pub(crate) fn dom(&self) -> &VirtualDom {
        &self.dom
    }

    pub(crate) fn pump_until<F: std::future::Future>(&mut self, future: F) -> F::Output {
        let dom = &mut self.dom;
        self.rt.block_on(async {
            tokio::pin!(future);
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    tokio::select! {
                        result = &mut future => {
                            dom.render_immediate(&mut NoOpMutations);
                            return result;
                        }
                        () = dom.wait_for_work() => dom.render_immediate(&mut NoOpMutations),
                    }
                }
            })
            .await
            .expect("mounted operation timed out")
        })
    }

    pub(crate) fn press_in(&mut self, scope: &str, label: &str) {
        let id = crate::views::press::control(&self.dom, scope, "click", label)
            .unwrap_or_else(|error| panic!("{error}"));
        self.dispatch(id, "click", Box::new(SerializedMouseData::default()));
    }

    pub(crate) fn type_into(&mut self, placeholder: &str, text: &str) {
        let id = crate::views::press::control(&self.dom, "", "input", placeholder)
            .unwrap_or_else(|error| panic!("{error}"));
        self.dispatch(
            id,
            "input",
            Box::new(SerializedFormData::new(text.to_owned(), Vec::new())),
        );
    }

    fn dispatch(&mut self, id: ElementId, name: &str, data: Box<dyn Any>) {
        let payload: Rc<dyn Any> = Rc::new(PlatformEventData::new(data));
        let _timer = self.rt.enter();
        self.dom
            .runtime()
            .handle_event(name, Event::new(payload, true), id);
        self.dom.render_immediate(&mut NoOpMutations);
    }

    fn tap_only(&mut self, id: ElementId) {
        let payload: Rc<dyn Any> = Rc::new(PlatformEventData::new(Box::new(
            SerializedMouseData::default(),
        )));
        let _timer = self.rt.enter();
        self.dom
            .runtime()
            .handle_event("click", Event::new(payload, false), id);
        self.dom.render_immediate(&mut NoOpMutations);
    }
}

const EVERY_ELEMENT: u32 = 160;

pub(crate) fn taps_that(
    seed: fn(&AppCtx),
    view: fn() -> Element,
    outcome: fn(&AppCtx) -> bool,
) -> usize {
    every_element(seed, view, outcome).count()
}

pub(crate) fn every_element(
    seed: fn(&AppCtx),
    view: fn() -> Element,
    outcome: fn(&AppCtx) -> bool,
) -> impl Iterator<Item = ElementId> {
    (1..=EVERY_ELEMENT).filter_map(move |target| {
        let id = ElementId(target as usize);
        let mut screen = Mounted::mount(seed, view);
        screen.tap_only(id);
        screen.with(outcome).then_some(id)
    })
}

pub(crate) type Script = fn(&str, &Value) -> Result<Value, Value>;

use crate::serverkit::Server;

#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature belongs to `Script`, not to this function"
)]
fn happy(method: &str, _params: &Value) -> Result<Value, Value> {
    match method {
        "session/list" => Ok(json!({ "sessions": [wire("s-1", "Rotate the certificate")] })),
        "session/new" => Ok(json!({ "sessionId": "s-new" })),
        _ => Ok(json!({})),
    }
}

fn refuses(method: &str, params: &Value) -> Result<Value, Value> {
    match method {
        "session/delete" | "_goose/unstable/session/rename" => {
            Err(json!({ "code": -32000, "message": "read-only session store" }))
        }
        _ => happy(method, params),
    }
}

fn wire(id: &str, title: &str) -> Value {
    json!({ "sessionId": id, "cwd": "/home/demo", "title": title })
}

fn session(id: &str, title: &str) -> SessionInfo {
    serde_json::from_value(wire(id, title)).unwrap()
}

fn two_chats(ctx: &AppCtx) {
    let mut sessions = ctx.chats.sessions;
    sessions.set(vec![
        session("s-1", "Rotate the certificate"),
        session("s-2", "Rewrite the audit"),
    ]);
}

fn a_page_with_more_behind_it(ctx: &AppCtx) {
    two_chats(ctx);
    let page: SessionListResponse =
        serde_json::from_value(json!({ "sessions": [], "nextCursor": "page-2" })).unwrap();
    let mut next = ctx.chats.sessions_next;
    next.set(SessionQuery::new(&SessionKind::ALL, None).next_page(&page));
}

fn two_chats_and_a_working_dir(ctx: &AppCtx) {
    two_chats(ctx);
    let mut settings = ctx.settings;
    settings.write().working_dir = "/home/demo".to_owned();
}

fn list() -> Element {
    rsx! { super::SessionsView {} }
}

fn toast_says(ctx: &AppCtx, phrase: &str) -> bool {
    ctx.toast
        .peek()
        .as_ref()
        .is_some_and(|toast| toast.contains(phrase))
}

fn titles(ctx: &AppCtx) -> Vec<String> {
    ctx.chats
        .sessions
        .peek()
        .iter()
        .map(SessionInfo::display_title)
        .collect()
}

#[test]
fn typing_in_the_search_box_asks_the_server_for_that_search() {
    let mut screen = Mounted::mount(two_chats, list);
    let server = screen.connect(happy);
    assert_eq!(
        server.count("session/list"),
        0,
        "the screen asked for a list before anything was typed"
    );

    screen.type_into("Search messages", "deploy");
    screen.settle_for(80);

    assert_eq!(
        screen.with(|ctx| ctx.chats.sessions_query.peek().clone()),
        "deploy",
        "the query the rest of the app reads never moved, so leaving this \
         screen and coming back would show an unfiltered list under a \
         filtered box"
    );
    assert_eq!(
        server.count("session/list"),
        1,
        "one word typed once should be one request: {:?}",
        server.methods()
    );
    assert_eq!(
        server.params("session/list", 0)["_meta"]["query"],
        json!("deploy"),
        "the search text never reached the server, so the box filters \
         nothing: {}",
        server.params("session/list", 0)
    );
}

#[test]
fn a_search_that_matches_nothing_keeps_the_box_that_emptied_the_list() {
    fn nothing_matches(method: &str, params: &Value) -> Result<Value, Value> {
        match method {
            "session/list" => Ok(json!({ "sessions": [] })),
            _ => happy(method, params),
        }
    }
    let mut screen = Mounted::mount(two_chats, list);
    let _server = screen.connect(nothing_matches);

    screen.type_into("Search messages", "deploy");
    screen.settle_for(80);

    let html = screen.html();
    assert!(
        html.contains("No chats match “deploy”."),
        "an empty result said nothing about the search that emptied it: {html}"
    );
    assert!(
        html.contains(r#"type="search""#),
        "the search box went away with the rows it filtered, so there is \
         no way back to the full list: {html}"
    );
    assert!(
        html.contains(r#"value="deploy""#),
        "the box came back blank over a filtered list, so the screen and \
         the field disagree about what is being searched: {html}"
    );
}

#[test]
fn a_tap_on_a_row_opens_that_rows_chat() {
    let mut screen = Mounted::mount(two_chats, list);
    screen.press("Rewrite the audit");

    screen.with(|ctx| {
        let chat = ctx.chats.chat.peek();
        assert_eq!(
            chat.session_id.as_deref(),
            Some("s-2"),
            "the second row opened a different chat from the one it names"
        );
        assert_eq!(
            chat.cwd, "/home/demo",
            "the transcript would replay against the wrong directory"
        );
        assert!(
            matches!(*ctx.screen.peek(), Screen::Chat),
            "the row set a chat up and left the reader on the list"
        );
    });
}

#[test]
fn rename_opens_the_sheet_on_the_rows_own_title() {
    let mut screen = Mounted::mount(two_chats, list);
    assert!(
        !screen.html().contains("Rename chat"),
        "the rename sheet is up before anything asked for it"
    );

    screen.press_in("Rewrite the audit", "Rename");
    let html = screen.html();
    assert!(
        html.contains("Rename chat"),
        "the row's Rename opened nothing: {html}"
    );
    assert!(
        html.contains(r#"value="Rewrite the audit""#),
        "the sheet opened on an empty field, or on the wrong row's title, \
         so a correction is a retype: {html}"
    );
}

#[test]
fn saving_a_rename_sends_it_and_the_row_takes_the_new_name() {
    let mut screen = Mounted::mount(two_chats, list);
    let server = screen.connect(happy);

    screen.press_in("Rewrite the audit", "Rename");
    screen.type_into("What this chat is about", "  Certificate rotation, done  ");
    screen.press("Save");
    screen.settle();

    assert_eq!(
        server.params("_goose/unstable/session/rename", 0),
        json!({ "sessionId": "s-2", "title": "Certificate rotation, done" }),
        "the rename that went out is not the one that was typed, or not \
         for the row it was typed on: {:?}",
        server.methods()
    );
    assert_eq!(
        screen.with(titles),
        vec![
            "Rotate the certificate".to_owned(),
            "Certificate rotation, done".to_owned()
        ],
        "the row still shows the name the server no longer has"
    );
    assert!(
        !screen.html().contains("Rename chat"),
        "the sheet stayed up after it was answered"
    );
    assert_eq!(
        server.count("session/list"),
        0,
        "the list was re-fetched to show one changed word, which throws \
         away where the reader had scrolled to"
    );
}

#[test]
fn a_refused_rename_leaves_the_row_alone_and_says_why() {
    let mut screen = Mounted::mount(two_chats, list);
    let _server = screen.connect(refuses);

    screen.press_in("Rewrite the audit", "Rename");
    screen.type_into("What this chat is about", "Certificate rotation, done");
    screen.press("Save");
    screen.settle();

    assert_eq!(
        screen.with(titles)[1],
        "Rewrite the audit",
        "the row took a name the server refused to give it"
    );
    assert!(
        screen.with(|ctx| toast_says(ctx, "Rename failed")),
        "a refused rename said nothing at all: {:?}",
        screen.with(|ctx| ctx.toast.peek().clone())
    );
}

#[test]
fn dismissing_the_rename_sheet_renames_nothing() {
    let mut screen = Mounted::mount(two_chats, list);
    let server = screen.connect(happy);

    screen.press_in("Rewrite the audit", "Rename");
    screen.press("class=\"modal-backdrop\"");
    screen.settle();

    assert!(
        !screen.html().contains("Rename chat"),
        "the sheet stayed up after it was dismissed"
    );
    assert_eq!(
        server.count("_goose/unstable/session/rename"),
        0,
        "dismissing the sheet renamed the chat anyway"
    );
    assert_eq!(screen.with(titles)[1], "Rewrite the audit");
}

#[test]
fn deleting_a_chat_is_asked_before_it_is_done() {
    let mut screen = Mounted::mount(two_chats, list);
    let server = screen.connect(happy);

    screen.press_in("Rewrite the audit", "Delete");
    let html = screen.html();
    assert!(
        html.contains("Delete this chat?"),
        "the row's delete went straight to the server with no question in \
         between: {html}"
    );
    assert!(
        html.contains("The whole conversation goes from the goose server."),
        "the confirm does not say what is destroyed or where: {html}"
    );
    assert_eq!(
        server.count("session/delete"),
        0,
        "the question was asked after the deletion"
    );

    screen.press("Cancel");
    screen.settle();
    assert!(
        !screen.html().contains("Delete this chat?"),
        "Cancel left the question on screen"
    );
    assert_eq!(
        server.count("session/delete"),
        0,
        "declining the confirm deleted the chat anyway"
    );
    assert_eq!(screen.with(titles).len(), 2, "a declined delete took a row");
}

#[test]
fn a_confirmed_delete_takes_that_row_after_the_server_agrees() {
    let mut screen = Mounted::mount(two_chats, list);
    let server = screen.connect(happy);

    screen.press_in("Rewrite the audit", "Delete");
    screen.press_in("Delete this chat?", "Delete");
    screen.settle();

    assert_eq!(
        server.params("session/delete", 0),
        json!({ "sessionId": "s-2" }),
        "the delete that went out is not the row that was swiped: {:?}",
        server.methods()
    );
    assert_eq!(
        screen.with(titles),
        vec!["Rotate the certificate".to_owned()],
        "the confirmed row is still in the list, or it took its neighbour \
         with it"
    );
}

#[test]
fn a_refused_delete_keeps_the_row_and_says_why() {
    let mut screen = Mounted::mount(two_chats, list);
    let _server = screen.connect(refuses);

    screen.press_in("Rewrite the audit", "Delete");
    screen.press_in("Delete this chat?", "Delete");
    screen.settle();

    assert_eq!(
        screen.with(titles).len(),
        2,
        "the row went from the list on a delete the server refused"
    );
    assert!(
        screen.with(|ctx| toast_says(ctx, "Delete failed")),
        "a refused delete said nothing at all: {:?}",
        screen.with(|ctx| ctx.toast.peek().clone())
    );
}

#[test]
fn load_more_sends_the_cursor_back_and_appends_the_page() {
    fn second_page(method: &str, params: &Value) -> Result<Value, Value> {
        match method {
            "session/list" => Ok(json!({ "sessions": [wire("s-3", "Older business")] })),
            _ => happy(method, params),
        }
    }
    let mut screen = Mounted::mount(a_page_with_more_behind_it, list);
    let server = screen.connect(second_page);
    assert!(
        screen.html().contains("Load more"),
        "a list with a next page offered no way to reach it"
    );

    screen.press("Load more");
    screen.settle();

    assert_eq!(
        server.params("session/list", 0)["cursor"],
        json!("page-2"),
        "the next page was asked for without the cursor that identifies \
         it: {}",
        server.params("session/list", 0)
    );
    assert_eq!(
        screen.with(titles),
        vec![
            "Rotate the certificate".to_owned(),
            "Rewrite the audit".to_owned(),
            "Older business".to_owned()
        ],
        "the second page replaced the first instead of following it"
    );
    assert!(
        !screen.html().contains("Load more"),
        "the button is still offering a page the server said was the last"
    );
}

#[test]
fn exactly_one_control_starts_a_new_chat_and_it_says_what_is_missing() {
    fn asked_for_a_directory(ctx: &AppCtx) -> bool {
        toast_says(ctx, "Set an absolute working directory")
    }
    assert_eq!(
        taps_that(two_chats, list, asked_for_a_directory),
        1,
        "either nothing on the chats list starts a new chat, or more than \
         one thing does"
    );
}

#[test]
fn the_new_chat_button_opens_the_chat_the_server_made() {
    fn wanted_a_connection_without_opening_anything(ctx: &AppCtx) -> bool {
        toast_says(ctx, "Not connected") && ctx.chats.chat.peek().session_id.is_none()
    }
    let candidate_count = every_element(
        two_chats_and_a_working_dir,
        list,
        wanted_a_connection_without_opening_anything,
    )
    .count();
    assert_eq!(
        candidate_count, 1,
        "either nothing on the chats list starts a new chat, or more than \
         one thing does"
    );

    let mut screen = Mounted::mount(two_chats_and_a_working_dir, list);
    let server = screen.connect(happy);
    screen.press("class=\"fab\"");
    screen.settle();

    assert_eq!(
        server.params("session/new", 0)["cwd"],
        json!("/home/demo"),
        "the new chat was started somewhere other than the configured \
         working directory: {}",
        server.params("session/new", 0)
    );
    screen.with(|ctx| {
        assert_eq!(
            ctx.chats.chat.peek().session_id.as_deref(),
            Some("s-new"),
            "the server made a session and the app never opened it"
        );
        assert!(
            matches!(*ctx.screen.peek(), Screen::Chat),
            "a new chat was created and the reader was left on the list"
        );
    });
}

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

// ---------------------------------------------------------- the harness

/// One press at a time, across every module that mounts on this harness.
///
/// Rendering after an event runs the `VirtualDom`'s task queue, and
/// `use_app_ctx_provider`'s ask journal is a `use_synced_storage` whose
/// watch channel `dioxus-sdk-storage` keys in a `static` — process-wide, so
/// every mount in the binary is on the same one. Two mounts rendering at
/// once feed each other through it and never settle; `views/chat.rs`
/// measured that at 7 wedged runs in 40, each a thread spinning inside
/// `watch::Receiver::changed`, and 0 in 40 serialized. The guard lives on
/// [`Mounted`] so it is held for exactly as long as a dom exists.
///
/// `PoisonError::into_inner` because a test that fails while holding this
/// has already reported what it exists to report; taking the rest of the
/// module down behind it would only hide which one broke.
fn alone() -> MutexGuard<'static, ()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What to put in the context, and what to render over it. A thread-local
/// rather than props because `cargo test` gives every test its own thread,
/// and this way the component needs no props type of its own.
type Mount = (fn(&AppCtx), fn() -> Element);

thread_local! {
    static MOUNT: Cell<Option<Mount>> = const { Cell::new(None) };
    /// The context [`Probe`] built, so a test can read the app's state and
    /// not only the markup it produced.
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

/// A mounted view that can be pressed and typed into, with a runtime under
/// it for the tasks a press starts.
pub(crate) struct Mounted {
    dom: VirtualDom,
    rt: tokio::runtime::Runtime,
    ctx: AppCtx,
    /// The connection's event stream, parked for the harness's lifetime.
    /// The client's actor gives up the socket when this end goes away, so a
    /// harness that dropped it would hold a connection that died between
    /// the handshake and the first request.
    events: Option<tokio::sync::mpsc::Receiver<AcpEvent>>,
    _alone: MutexGuard<'static, ()>,
}

impl Mounted {
    pub(crate) fn mount(seed: fn(&AppCtx), view: fn() -> Element) -> Self {
        let guard = alone();
        // The listener `dioxus-html` installs converts the platform's own
        // event into a `MouseData` before the handler sees it, through a
        // process-global converter that panics when it is missing. Setting
        // it twice is setting it once.
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        // The one owner of the storage directory: `set_directory` writes a
        // process-wide `OnceLock` and unwraps it, so a second setter panics.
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

    /// Read or write the context. Signals belong to the virtual dom's
    /// runtime and panic outside it, so every touch goes through here.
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

    /// A goose on a loopback port, answering `script`.
    pub(crate) fn serve(&self, script: Script) -> Server {
        crate::serverkit::serve(&self.rt, move |method, params| {
            (Duration::ZERO, script(method, params))
        })
    }

    /// The same, plus a live [`AcpClient`] on the context — the state the
    /// app is in once Settings has connected.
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

    /// Let the queued Dioxus tasks — and the socket under them — run.
    ///
    /// Dioxus polls a spawned task from its own executor, so nothing a
    /// press started happens without this; the timeout is what lets the
    /// tokio runtime carrying the WebSocket actor make progress while the
    /// virtual dom has nothing to do. Each slice is 10 ms of *idle*, so the
    /// default budget is 400 ms — comfortably past `SEARCH_DEBOUNCE`, which
    /// is the one deliberate wait on this screen.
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

    /// Reuse the runtime so the same loopback listener survives the new app.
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

    /// Deliver one non-bubbling click to one element id, for [`taps_that`].
    /// Without bubbling, or a press would fire the same handler once per
    /// element inside the control and the count would mean nothing.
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

/// An `ElementId` past the end is ignored rather than fatal
/// (`Runtime::handle_event` does a `get`), so this only has to be larger
/// than any screen these tests mount.
const EVERY_ELEMENT: u32 = 160;

/// How many of the screen's elements, tapped one at a time in a mount of
/// their own, leave the app in a state `outcome` recognises.
///
/// The `views/extensions.rs` technique, and it is stronger than naming a
/// button: "exactly one control on this screen does that" cannot rot into
/// pointing at the wrong element the way a positional press can, and it is
/// the only way to reach a control whose every word and class is a literal.
pub(crate) fn taps_that(
    seed: fn(&AppCtx),
    view: fn() -> Element,
    outcome: fn(&AppCtx) -> bool,
) -> usize {
    every_element(seed, view, outcome).count()
}

/// The elements that, tapped alone, satisfy `outcome` — the iterator
/// [`taps_that`] counts, so a caller that needs the id itself can take the
/// first one.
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

// ----------------------------------------------------------- the server

/// What a mock goose answers, per method. A plain `fn` and never a closure,
/// so a test's whole script is one readable `match`.
pub(crate) type Script = fn(&str, &Value) -> Result<Value, Value>;

use crate::serverkit::Server;

/// A goose that agrees to everything and has one chat.
///
/// The `Result` is not optional even though this arm of it never fails: a
/// script is a [`Script`], and a server that could not be handed a happy
/// one would leave every test here running against a refusal.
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

/// A goose that refuses whatever it is asked to change.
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

// ---------------------------------------------------------------- seeds

fn session(id: &str, title: &str) -> SessionInfo {
    serde_json::from_value(wire(id, title)).unwrap()
}

/// Two chats on screen, which is what makes the search box, the rows and
/// their trays exist at all.
fn two_chats(ctx: &AppCtx) {
    let mut sessions = ctx.sessions;
    sessions.set(vec![
        session("s-1", "Rotate the certificate"),
        session("s-2", "Rewrite the audit"),
    ]);
}

/// The same, plus the cursor a previous page left behind.
fn a_page_with_more_behind_it(ctx: &AppCtx) {
    two_chats(ctx);
    let page: SessionListResponse =
        serde_json::from_value(json!({ "sessions": [], "nextCursor": "page-2" })).unwrap();
    let mut next = ctx.sessions_next;
    next.set(SessionQuery::new(&SessionKind::ALL, None).next_page(&page));
}

/// A list with a working directory set, so the FAB gets past its first
/// guard and reaches the server.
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
    ctx.sessions
        .peek()
        .iter()
        .map(SessionInfo::display_title)
        .collect()
}

// ------------------------------------------------------------ searching

/// The box is wired to goose's search, not to the rows already on screen.
///
/// It is a *server* filter — goose matches the text of the messages, which
/// is the whole reason the placeholder says "messages" — so a box that
/// quietly filtered the local list instead would answer "deploy" with the
/// chats whose titles happen to say it and hide every conversation that
/// discussed it. What proves it is not a local filter is the request.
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
        screen.with(|ctx| ctx.sessions_query.peek().clone()),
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

/// The one search that must not take its own box away with it.
///
/// `searchable` keeps the field once a query is running precisely because
/// the list it filtered is empty — and if it did not, the control that
/// emptied the screen would vanish with the rows and the only way back
/// would be to reconnect.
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

// ----------------------------------------------------------------- rows

/// A tap on a row opens THAT chat. Each row closes over its own clone of
/// the session it names, so a list that shared one would open the first
/// chat whichever row was tapped — and the transcript would be somebody
/// else's conversation under the title that was pressed. The SECOND row is
/// pressed throughout this module for exactly that reason.
#[test]
fn a_tap_on_a_row_opens_that_rows_chat() {
    let mut screen = Mounted::mount(two_chats, list);
    screen.press("Rewrite the audit");

    screen.with(|ctx| {
        let chat = ctx.chat.peek();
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

/// Rename opens on the name it is about to change, because most renames are
/// a correction to the title goose guessed from the first message. A sheet
/// that opened empty would make every rename a retype.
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

/// Saving sends the new title AND puts it on the row, without re-fetching.
///
/// Both halves matter: a rename that reached the server and not the list
/// shows the old name until the next connection, and a list updated without
/// the request is a rename that never happened.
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

/// A rename goose refuses must not be painted as done. The list is updated
/// in place rather than re-fetched, so an optimistic row would keep a title
/// the server has never heard of until the next reconnect.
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

/// The sheet has a way out that is not Save. Tapping the backdrop is the
/// phone's own gesture for "not this", and a sheet that answered it by
/// renaming would turn a mis-tap into an edit of somebody's history.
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

/// goose's `session/delete` is not a soft delete and there is no undo, so a
/// swipe — or, on the desktop, a click on an always-visible icon — is not
/// consent on its own. The sentence has to say the conversation goes from
/// the server, because it is not on the phone in the first place.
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

/// The row leaves only once the server has agreed, and only that row.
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

/// A delete goose refuses must leave the row where it is. Removing it
/// anyway would report a chat as gone that the server still has, and the
/// list is not re-fetched afterwards — so the lie would survive until the
/// next connection.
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

// ------------------------------------------------------------- the tail

/// "Load more" fetches the NEXT page and appends it. goose ties a cursor to
/// a hash of the filters it was minted under, so the button has to send
/// that cursor back — and appending is the point: a button that replaced
/// the list would scroll the reader to the top of a page they had already
/// read past.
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

/// The FAB is the only way to start a chat from this screen, and with no
/// working directory configured it has to say so. goose refuses a relative
/// `cwd` outright, so the alternative is a button that looks broken.
///
/// Counted rather than pressed by name: every word and class on this
/// control is a literal, and "exactly one control does this" is a stronger
/// claim than "this one does".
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

/// With a directory set, the same press reaches the server and lands in the
/// conversation the server made.
///
/// The FAB is found the same way it is counted above, and by the state it
/// leaves with no connection under it: it asks for one, and — unlike a row,
/// which asks for the same thing — it opens no chat while doing so.
#[test]
fn the_new_chat_button_opens_the_chat_the_server_made() {
    fn wanted_a_connection_without_opening_anything(ctx: &AppCtx) -> bool {
        toast_says(ctx, "Not connected") && ctx.chat.peek().session_id.is_none()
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
            ctx.chat.peek().session_id.as_deref(),
            Some("s-new"),
            "the server made a session and the app never opened it"
        );
        assert!(
            matches!(*ctx.screen.peek(), Screen::Chat),
            "a new chat was created and the reader was left on the list"
        );
    });
}

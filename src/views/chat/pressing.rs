use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use dioxus::dioxus_core::NoOpMutations;
use dioxus::html::{
    Code, Key, Location, Modifiers, PlatformEventData, SerializedFormData,
    SerializedHtmlEventConverter, SerializedKeyboardData, SerializedMouseData,
};
use dioxus::prelude::*;
use goose_acp_client::{AcpClient, AcpEvent, ConnectConfig};
use serde_json::{json, Value};

use super::tests::{lost, mode_option, model_option, permission_ask};
use crate::serverkit::{ok, rpc_error, serve, Reply, Script, Server};
use crate::state::{AppCtx, ChatItem, ChatState, Screen};

/// The two process-wide things a press needs, set up exactly once, and
/// the runtime handed back because that is the half a press has to enter.
///
/// Both were per-mount first, and both had to stop being: `cargo test`
/// runs these on every core at once, and an event converter reinstalled
/// under a reader — or a `tokio` runtime built and dropped around every
/// press — wedged the whole binary for minutes while every one of these
/// tests still passed when run on its own. Order- and
/// parallelism-dependent failure is the worst property a merge gate can
/// have.
///
/// The runtime is entered and never driven. `show_toast` arms a
/// `tokio::time::sleep` to take the toast away again and polling that
/// without a reactor panics; registered-and-never-fired is the right
/// answer for a test that renders one frame and reads it.
fn install_once() -> &'static tokio::runtime::Runtime {
    static TIMERS: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    TIMERS.get_or_init(|| {
        dioxus::html::set_event_converter(Box::new(SerializedHtmlEventConverter));
        // `enable_all` rather than `enable_time`: the timer is what a
        // toast needs, and the IO driver is what [`wire`]'s socket needs.
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a current-thread tokio runtime for the toast timer")
    })
}

/// A mounted view with a way in.
pub(crate) struct Pressable {
    dom: VirtualDom,
}

#[derive(Clone, Copy)]
struct Mount {
    seed: fn(&AppCtx),
    view: fn() -> Element,
}

/// Never memoise: a harness renders once and is dropped, and comparing
/// `fn` pointers is meaningless (see `crate::testkit`).
impl PartialEq for Mount {
    fn eq(&self, _other: &Self) -> bool {
        false
    }
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component, not like a fn"
)]
fn Harness(props: Mount) -> Element {
    let ctx = crate::state::use_app_ctx_provider();
    use_hook(|| (props.seed)(&ctx));
    (props.view)()
}

impl Pressable {
    pub(crate) fn mount(seed: fn(&AppCtx), view: fn() -> Element) -> Self {
        // The same one owner as `crate::testkit`: `set_directory` writes a
        // process-wide `OnceLock` and unwraps, so the second caller in a
        // test binary panics.
        let _ = crate::testkit::storage_dir();
        let _ = install_once();
        let mut dom = VirtualDom::new_with_props(Harness, Mount { seed, view });
        dom.rebuild_in_place();
        Self { dom }
    }

    /// What the screen says right now.
    pub(crate) fn markup(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// Let the tasks a press started run, and re-read the screen.
    ///
    /// Most handlers in this app finish inside the dispatch: they write a
    /// signal and return. The exception is anything that waits — the
    /// debounce in `views::chrome::SearchField` sleeps 250 ms before it
    /// calls anything at all — and for those the press alone proves
    /// nothing, because the observable half has not happened yet.
    ///
    /// Wall-clock rather than `tokio::time::pause`, deliberately: the
    /// timer lives on a task Dioxus owns and polls from its own executor,
    /// so nothing here is in a position to hand tokio the idle it needs
    /// before it will auto-advance. The budget is 20 slices of 25 ms
    /// against a 250 ms debounce, and a slice with work in it returns at
    /// once — so a settled screen costs nothing and an unsettled one
    /// cannot hang the suite.
    pub(crate) fn settle(&mut self) {
        let dom = &mut self.dom;
        install_once().block_on(async {
            for _ in 0..20 {
                let _ =
                    tokio::time::timeout(std::time::Duration::from_millis(25), dom.wait_for_work())
                        .await;
                dom.render_immediate_to_vec();
            }
        });
    }

    fn dispatch(&mut self, event: &str, needle: &str, data: Box<dyn Any>) {
        let id = crate::views::press::control(&self.dom, "", event, needle)
            .unwrap_or_else(|error| panic!("{error}"));
        let payload: Rc<dyn Any> = Rc::new(PlatformEventData::new(data));
        {
            let _timers = install_once().enter();
            self.dom
                .runtime()
                .handle_event(event, Event::new(payload, true), id);
            self.dom.render_immediate(&mut NoOpMutations);
        }
    }

    /// Tap the control whose opening tag contains `needle`.
    pub(crate) fn press(&mut self, needle: &str) {
        self.dispatch("click", needle, Box::new(SerializedMouseData::default()));
    }

    /// Type into the field whose opening tag contains `needle`,
    /// exactly as a `WebView` reports it: the field's whole new value.
    pub(crate) fn type_into(&mut self, needle: &str, value: &str) {
        self.dispatch(
            "input",
            needle,
            Box::new(SerializedFormData::new(value.to_owned(), Vec::new())),
        );
    }

    /// Press a key in the field whose opening tag contains `needle`.
    ///
    /// The logical key and the physical one are both given because a
    /// browser sends both; this app reads only the logical one, and a
    /// harness that quietly reported every keystroke as physically Enter
    /// would be lying to the next handler that looks at `code`.
    fn key(&mut self, needle: &str, key: &Key, code: Code, modifiers: Modifiers) {
        self.dispatch(
            "keydown",
            needle,
            Box::new(SerializedKeyboardData::new(
                key.clone(),
                code,
                Location::Standard,
                false,
                modifiers,
                false,
            )),
        );
    }
}

/// The chat, plus the two pieces of state a press changes that the chat
/// itself never puts on screen.
fn chat_and_state() -> Element {
    let ctx = crate::state::use_app_ctx();
    let toast = (ctx.toast)().unwrap_or_default();
    let left = (ctx.screen)() == Screen::Sessions;
    rsx! {
        p { class: "probe-toast", "{toast}" }
        p { class: "probe-left", "{left}" }
        super::ChatView {}
    }
}

fn chat() -> fn() -> Element {
    || rsx! { super::ChatView {} }
}

/// These tests run one at a time, and the lock is not decoration.
///
/// Rendering after an event is the only thing in this file that runs the
/// `VirtualDom`'s task queue, and the ask journal's `use_synced_storage`
/// puts two tasks on that queue talking to a watch channel that
/// `dioxus-sdk-storage` keys by storage key in a `static` — process-wide,
/// so every mount in the binary is on the same one. Two mounts rendering
/// at once feed each other through it and never settle: measured at 7
/// wedged runs in 40 of this module, each one a single thread spinning
/// inside `watch::Receiver::changed`, and 0 in 40 with
/// `--test-threads=1`. Every one of these tests passes when run alone,
/// which is precisely what makes that shape of failure worth locking out
/// rather than living with.
///
/// `PoisonError::into_inner` because a test that fails while holding this
/// has already reported the thing it exists to report, and taking the
/// rest of the module down behind it would only hide which one broke.
pub(crate) fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A conversation that exists, so the composer and the transcript are on
/// their live arms rather than their empty ones.
fn open_chat(ctx: &AppCtx) {
    let mut chat = ctx.chats.chat;
    chat.set(ChatState {
        session_id: Some("s-1".to_owned()),
        title: "Rotate the certificate".to_owned(),
        ..ChatState::default()
    });
}

// ---------------------------------------------------- with a real socket
//
// Three of this screen's presses do nothing observable without one. Send
// returns before it clears the composer unless `send_prompt` got as far as
// a client, and Delete's whole outcome — the chat leaving, the row going
// from the list, the sentence when goose refuses — is on the far side of
// an `await` on one. `AcpClient` has no constructor but `connect`, so the
// answer is the same as `src/scheduler.rs`'s: a scripted JSON-RPC server
// on a loopback port over plain `ws://`.
//
// The client is parked in a `thread_local` rather than handed to the
// seed, because a seed is a plain `fn` pointer — `Mount` is `Copy` and has
// to be — and a `fn` cannot carry one.

thread_local! {
    /// The live client a seed installs, and the event stream that keeps it
    /// alive: the client's actor gives up the socket the moment the
    /// receiver is dropped.
    static WIRED: RefCell<Option<(AcpClient, tokio::sync::mpsc::Receiver<AcpEvent>)>> =
        const { RefCell::new(None) };
}

/// Stand a goose up that answers `script`, and connect to it.
///
/// The returned [`Server`] is the log of what the screen actually asked
/// for; holding it also keeps the listener's port claimed.
fn wire(script: Script) -> Server {
    let runtime = install_once();
    let server = serve(runtime, script);
    let cfg = ConnectConfig {
        base_url: server.base_url.clone(),
        secret: String::new(),
        fingerprint: None,
    };
    let (client, events, _info) = runtime
        .block_on(AcpClient::connect(&cfg))
        .expect("the mock server accepted the handshake");
    WIRED.with(|slot| *slot.borrow_mut() = Some((client, events)));
    server
}

fn install_wired_client(ctx: &AppCtx) {
    WIRED.with(|slot| {
        if let Some((client, _)) = slot.borrow().as_ref() {
            ctx.client.clone().set(Some(client.clone()));
        }
    });
}

fn open_chat_on_a_live_socket(ctx: &AppCtx) {
    open_chat(ctx);
    install_wired_client(ctx);
}

/// The same, with the chat also present in the list it was opened from —
/// which is the copy a delete has to remove.
fn a_listed_chat_on_a_live_socket(ctx: &AppCtx) {
    ctx.screen.clone().set(Screen::Chat);
    open_chat_on_a_live_socket(ctx);
    let mut sessions = ctx.chats.sessions;
    sessions.set(vec![
        goose_acp_client::SessionInfo {
            session_id: "s-1".to_owned(),
            cwd: None,
            title: Some("Rotate the certificate".to_owned()),
            updated_at: None,
            meta: None,
        },
        goose_acp_client::SessionInfo {
            session_id: "s-2".to_owned(),
            cwd: None,
            title: Some("Nightly deploy".to_owned()),
            updated_at: None,
            meta: None,
        },
    ]);
}

/// The chat, plus the two things a delete changes that it never draws.
fn chat_and_sessions() -> Element {
    let ctx = crate::state::use_app_ctx();
    let toast = (ctx.toast)().unwrap_or_default();
    let left = (ctx.screen)() == Screen::Sessions;
    let listed: Vec<String> = (ctx.chats.sessions)()
        .iter()
        .map(|info| info.session_id.clone())
        .collect();
    rsx! {
        p { class: "probe-toast", "{toast}" }
        p { class: "probe-left", "{left}" }
        p { class: "probe-list", "{listed.join(\",\")}" }
        super::ChatView {}
    }
}

/// A goose that takes whatever it is sent.
fn agreeable(_method: &str, _params: &Value) -> Reply {
    ok(json!({}))
}

/// The composer is cleared only once the message is on its way — and this
/// is the "on its way" half, which nothing could reach before there was a
/// socket to be on the way over.
///
/// Three things happen together or the screen lies about what it did: the
/// text leaves the box, the message joins the transcript, and the turn
/// starts. Drop the clear and the next Enter sends the message twice; drop
/// the push and the reader watches an agent answer something that is not
/// on screen anywhere.
#[test]
fn a_send_that_leaves_the_phone_clears_the_composer_and_posts_the_message() {
    let _alone = alone();
    let server = wire(agreeable);
    let mut screen = Pressable::mount(open_chat_on_a_live_socket, chat_and_sessions);
    screen.type_into(r#"class="input""#, "roll the certificate");

    screen.press(r#"title="Send""#);
    let html = screen.markup();
    assert!(
        html.contains(r#"value="""#),
        "the composer kept the message it had just sent, so the next Enter \
         sends it a second time: {html}"
    );
    assert!(
        html.contains(r#"<div class="bubble-text">roll the certificate</div>"#),
        "the sent message is not in the transcript, so the reader watches \
         an agent answer something that is nowhere on screen: {html}"
    );
    assert!(
        html.contains(r#"<button class="send stop" title="Stop">"#),
        "the turn is not showing as running, so the composer will take a \
         second prompt into a session already answering: {html}"
    );
    assert!(
        html.contains(r#"<p class="probe-toast"></p>"#),
        "a send that reached goose reported a failure: {html}"
    );

    screen.settle();
    let sent: Vec<String> = server
        .log()
        .iter()
        .map(|(method, _)| method.clone())
        .filter(|method| method != "initialize")
        .collect();
    assert_eq!(
        sent,
        ["session/prompt"],
        "the press cleared the composer without putting a prompt on the \
         wire, which loses the message outright"
    );
}

/// The delete goose agreed to: the chat leaves, and its row leaves with
/// it.
///
/// The row is dropped locally rather than by re-listing, so it has to be
/// dropped on the `Ok` arm and nowhere else. Leave it and the list you
/// land on still offers the conversation that has just been unlinked —
/// one tap from a `session/load` that cannot answer.
#[test]
fn a_delete_goose_took_leaves_the_chat_and_takes_its_row_with_it() {
    let _alone = alone();
    let server = wire(agreeable);
    let mut screen = Pressable::mount(a_listed_chat_on_a_live_socket, chat_and_sessions);
    assert!(screen
        .markup()
        .contains(r#"<p class="probe-list">s-1,s-2</p>"#));

    screen.press(r#"title="More""#);
    screen.press(r#"class="setting-row danger""#);
    screen.press(r#"class="btn danger""#);
    screen.settle();

    let html = screen.markup();
    assert!(
        html.contains(r#"<p class="probe-left">true</p>"#),
        "the deleted chat is still on screen, showing a conversation that \
         is no longer on the server: {html}"
    );
    assert!(
        html.contains(r#"<p class="probe-list">s-2</p>"#),
        "the chats list still offers the conversation that was just \
         unlinked, which is one tap from a load that cannot answer: {html}"
    );
    assert_eq!(
        server
            .log()
            .last()
            .map(|(method, params)| (method.clone(), params.clone())),
        Some(("session/delete".to_owned(), json!({ "sessionId": "s-1" }))),
        "the confirmation deleted a different session than the one it was \
         asked about"
    );
}

/// The delete goose refused: nothing moves, and the reason is said.
///
/// This is the arm that must not be optimistic. Walking back to the list
/// and dropping the row on a refusal reports a deletion that did not
/// happen — and the chat is still there, so the next list brings it
/// straight back.
#[test]
fn a_delete_goose_refused_keeps_the_chat_and_says_why() {
    fn refuses(method: &str, params: &Value) -> Reply {
        if method == "session/delete" {
            return rpc_error(-32602, "no session with that id");
        }
        agreeable(method, params)
    }
    let _alone = alone();
    let _server = wire(refuses);
    let mut screen = Pressable::mount(a_listed_chat_on_a_live_socket, chat_and_sessions);
    screen.press(r#"title="More""#);
    screen.press(r#"class="setting-row danger""#);
    screen.press(r#"class="btn danger""#);
    screen.settle();

    let html = screen.markup();
    assert!(
        html.contains(r#"<p class="probe-toast">Delete failed: no session with that id</p>"#),
        "a delete goose refused said nothing, so the chat looks deleted \
         and is not: {html}"
    );
    assert!(
        html.contains(r#"<p class="probe-left">false</p>"#),
        "a refused delete walked back to the chats list, which reports a \
         deletion that never happened: {html}"
    );
    assert!(
        html.contains(r#"<p class="probe-list">s-1,s-2</p>"#),
        "a refused delete dropped the row anyway — and the next list \
         brings it back, which reads as an undo: {html}"
    );
}

/// The chip summarises the sheet, and the sheet is where the summary can
/// be changed. If the press stopped opening it, the model, the provider
/// and the session's own name would all become unreachable from the
/// composer — there is no other way in.
#[test]
fn the_composers_chip_opens_the_sheet_it_summarises() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            open_chat(ctx);
            let mut config = ctx.chats.config_options;
            config.set(vec![model_option(), mode_option()]);
        },
        chat(),
    );
    assert!(
        !screen.markup().contains("Session settings</h2>"),
        "the settings sheet is open before anything was pressed"
    );

    screen.press("title=\"Session settings\"");
    let html = screen.markup();
    assert!(
        html.contains("<h2>Session settings</h2>"),
        "pressing the composer's chip did not open the sheet, so nothing \
         it summarises can be changed: {html}"
    );
    assert!(
        html.contains("goose · applies from your next message"),
        "the sheet does not say which agent it is about: {html}"
    );
    assert!(
        html.contains("Rotate the certificate"),
        "the sheet's first row should be the session's own name, which is \
         the only row about this chat rather than about the agent: {html}"
    );
    assert!(
        html.contains("Claude Sonnet 5"),
        "the model the chip named is not a row in the sheet it opened: {html}"
    );
    assert!(
        !html.contains(">Mode<"),
        "mode is in the sheet as well as on its own chip, so the same \
         setting is offered twice: {html}"
    );
}

/// Mode is the setting you change mid-conversation, so it is the one with
/// a chip of its own — and it is filtered out of the settings sheet
/// precisely because this picker is where it lives. A press that stopped
/// opening it would strand the setting with no way to reach it at all.
#[test]
fn the_mode_chip_opens_a_picker_of_the_agents_own_modes() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            open_chat(ctx);
            let mut config = ctx.chats.config_options;
            config.set(vec![model_option(), mode_option()]);
        },
        chat(),
    );
    screen.press("title=\"Mode\"");
    let html = screen.markup();
    assert!(
        html.contains("<h2>Select mode</h2>"),
        "the mode chip opened no picker: {html}"
    );
    assert!(
        html.contains("Manual approval") && html.contains("Run tools without asking."),
        "the picker does not carry the agent's own names and descriptions \
         for its modes, which is what tells them apart: {html}"
    );
    assert!(
        !html.contains("This agent offers no other mode."),
        "a picker with two modes in it is claiming to have none: {html}"
    );
}

/// Delete lives behind the overflow because it is the one irreversible
/// thing on this screen. It is also the only item there, so a press that
/// stopped opening the menu would take deleting a chat out of the app.
#[test]
fn the_overflow_is_the_only_way_to_delete_a_chat() {
    let _alone = alone();
    let mut screen = Pressable::mount(open_chat, chat());
    assert!(
        !screen.markup().contains("Delete chat"),
        "the overflow menu is open before it was pressed"
    );

    screen.press("title=\"More\"");
    let html = screen.markup();
    assert!(
        html.contains("Delete chat"),
        "pressing the overflow opened no menu, so a chat cannot be \
         deleted from the app at all: {html}"
    );
    assert!(
        html.contains("danger"),
        "the one irreversible item in the menu is not marked as one: {html}"
    );
}

/// The composer is cleared only once the message is on its way. A send
/// that never starts — no connection — has to leave the typed text where
/// it was, or a dropped tailnet silently eats what you wrote.
#[test]
fn a_send_that_never_starts_keeps_what_you_typed() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            open_chat(ctx);
            let mut draft = ctx.chats.chat_draft;
            draft.set("roll the certificate".to_owned());
        },
        chat_and_state,
    );
    screen.press("title=\"Send\"");
    let html = screen.markup();
    assert!(
        html.contains("value=\"roll the certificate\""),
        "a send that never left the phone cleared the composer, so the \
         message is gone and was never sent: {html}"
    );
    assert!(
        html.contains("<p class=\"probe-toast\">Not connected — reconnect in Settings</p>"),
        "pressing Send with no connection said nothing at all: {html}"
    );
}

/// An empty composer is not a message, and the guard is what stops Send
/// from posting a blank turn into the transcript. Asserted through the
/// toast: reaching `send_prompt` at all would report the connection.
#[test]
fn an_empty_composer_sends_nothing_at_all() {
    let _alone = alone();
    let mut screen = Pressable::mount(open_chat, chat_and_state);
    screen.press("title=\"Send\"");
    let html = screen.markup();
    assert!(
        html.contains("<p class=\"probe-toast\"></p>"),
        "Send with nothing typed and nothing attached went on to try to \
         send, which posts an empty turn: {html}"
    );
}

/// Enter sends and Shift+Enter does not, which is the difference between
/// a paragraph break and a message posted mid-sentence. Both arms are
/// checked in one test because the bug is always that one of them started
/// behaving like the other.
#[test]
fn enter_sends_and_shift_enter_writes_a_new_line() {
    let _alone = alone();
    let seed: fn(&AppCtx) = |ctx| {
        open_chat(ctx);
        let mut draft = ctx.chats.chat_draft;
        draft.set("roll the certificate".to_owned());
    };

    let mut plain = Pressable::mount(seed, chat_and_state);
    plain.key(
        "class=\"input\"",
        &Key::Enter,
        Code::Enter,
        Modifiers::empty(),
    );
    assert!(
        plain
            .markup()
            .contains("Not connected — reconnect in Settings"),
        "Enter did not try to send, so the only way to post a message is \
         the button: {}",
        plain.markup()
    );

    let mut shifted = Pressable::mount(seed, chat_and_state);
    shifted.key(
        "class=\"input\"",
        &Key::Enter,
        Code::Enter,
        Modifiers::SHIFT,
    );
    assert!(
        shifted.markup().contains("<p class=\"probe-toast\"></p>"),
        "Shift+Enter sent the message instead of breaking the line, so a \
         half-written thought is posted: {}",
        shifted.markup()
    );

    let mut other = Pressable::mount(seed, chat_and_state);
    other.key(
        "class=\"input\"",
        &Key::Escape,
        Code::Escape,
        Modifiers::empty(),
    );
    assert!(
        other.markup().contains("<p class=\"probe-toast\"></p>"),
        "a key that is not Enter sent the message: {}",
        other.markup()
    );
}

/// The draft is on the context rather than in the component because it
/// has to outlive the screen — a recipe and a scheduled run both fill it
/// in from elsewhere. This is the write half of that: what is typed goes
/// somewhere that survives leaving the chat.
#[test]
fn what_is_typed_goes_into_the_draft_the_screen_does_not_own() {
    let _alone = alone();
    let mut screen = Pressable::mount(open_chat, chat_and_state);
    assert!(screen.markup().contains("value=\"\""));

    screen.type_into("class=\"input\"", "half a thought");
    assert!(
        screen.markup().contains("value=\"half a thought\""),
        "typing did not reach the draft, so the composer shows nothing \
         back and nothing survives navigating away: {}",
        screen.markup()
    );
}

/// The modal renders the FRONT of the queue, so answering has to reveal
/// the next ask rather than closing the dialog on the ones behind it —
/// each of which is a turn blocked on an answer.
#[test]
fn answering_the_front_of_the_queue_reveals_the_ask_behind_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut queue = ctx.chats.goose_pending_permissions;
            let mut first = permission_ask("s-1", Some("shell · uname -a"));
            first.request_id = serde_json::Value::from(1);
            let mut second = permission_ask("s-1", Some("shell · rm -rf /"));
            second.request_id = serde_json::Value::from(2);
            queue.set(vec![first, second]);
        },
        || rsx! { super::PermissionModal {} },
    );
    assert!(screen.markup().contains("+1 more waiting"));

    screen.press("class=\"btn primary\"");
    let html = screen.markup();
    assert!(
        html.contains("<p class=\"modal-tool\">shell · rm -rf /</p>"),
        "answering the first ask did not bring up the second, so a turn \
         is left blocked on an answer nobody can give: {html}"
    );
    assert!(
        !html.contains("modal-pending"),
        "the last ask in the queue still claims more are waiting: {html}"
    );
}

/// Dismissing is the only thing the reader can do about a lost ask, and
/// it has to stick: the card is derived from the journal on every render,
/// so an acknowledgement that did not reach the journal would put the
/// same card straight back on screen.
#[test]
fn dismissing_a_lost_ask_takes_the_card_away_for_good() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            open_chat(ctx);
            let mut journal = ctx.permission_journal;
            journal.set(vec![lost("s-1", "shell · uname -a")]);
        },
        chat(),
    );
    assert!(screen.markup().contains("was waiting on your answer"));

    screen.press("class=\"btn small secondary\"");
    let html = screen.markup();
    assert!(
        !html.contains("was waiting on your answer"),
        "the dismissed loss came straight back, so the acknowledgement \
         never reached the journal the card is rendered from: {html}"
    );
}

/// The back arrow is the only way off this screen on a phone, and it also
/// kicks off the refresh that puts the chat you were just in at the top
/// of the list you land on.
#[test]
fn the_back_arrow_leaves_the_chat_for_the_chats_list() {
    let _alone = alone();
    let mut screen = Pressable::mount(open_chat, chat_and_state);
    assert!(screen
        .markup()
        .contains("<p class=\"probe-left\">false</p>"));

    screen.press("class=\"icon-btn back\"");
    assert!(
        screen.markup().contains("<p class=\"probe-left\">true</p>"),
        "the back arrow did not leave the chat, which is the only way off \
         this screen: {}",
        screen.markup()
    );
}

/// A new chat needs somewhere on the server to run, and the app cannot
/// guess it. Saying so is the whole of the failure: without it the button
/// does nothing and looks broken.
#[test]
fn a_new_chat_with_nowhere_to_run_says_what_is_missing() {
    let _alone = alone();
    let mut screen = Pressable::mount(open_chat, chat_and_state);
    screen.press("title=\"New chat\"");
    assert!(
        screen.markup().contains(
            "Set an absolute working directory (a path on the server) in \
             Settings first"
        ),
        "New chat with no working directory set said nothing, so the \
         button reads as broken: {}",
        screen.markup()
    );
}

/// A folded run is only worth folding if it opens, and what it opens is
/// the cards themselves — this is the one place the transcript hides
/// something the reader may need.
#[test]
fn a_folded_run_keeps_the_cards_it_folded() {
    let _alone = alone();
    let screen = Pressable::mount(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                items: vec![
                    ChatItem::Tool {
                        id: "a".to_owned(),
                        title: "Read main.rs".to_owned(),
                        kind: "read".to_owned(),
                        status: "completed".to_owned(),
                        output: "fn main".to_owned(),
                        contents: Vec::new(),
                    },
                    ChatItem::Tool {
                        id: "b".to_owned(),
                        title: "Read state.rs".to_owned(),
                        kind: "read".to_owned(),
                        status: "completed".to_owned(),
                        output: String::new(),
                        contents: Vec::new(),
                    },
                ],
                ..ChatState::default()
            });
        },
        chat(),
    );
    let html = screen.markup();
    assert!(
        html.contains("Read main.rs") && html.contains("Read state.rs"),
        "the fold dropped the cards instead of hiding them: {html}"
    );
    assert!(
        html.contains("<pre>fn main</pre>"),
        "a folded tool's output is not inside the fold, so opening it \
         shows a card with nothing in it: {html}"
    );
}

/// Renaming swaps one sheet for another rather than nesting them: the
/// rename field is a screen's worth of keyboard, and the settings sheet
/// underneath it would be a backdrop nobody can reach. It is also the only
/// route to renaming a chat from inside the chat.
#[test]
fn the_settings_sheet_hands_a_rename_over_rather_than_stacking_on_top_of_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            open_chat(ctx);
            let mut config = ctx.chats.config_options;
            config.set(vec![model_option()]);
        },
        chat(),
    );
    screen.press("title=\"Session settings\"");
    screen.press("Title");
    let html = screen.markup();
    assert!(
        html.contains("<h2>Rename chat</h2>"),
        "the sheet's Title row did not open the rename field, so a chat \
         cannot be renamed from inside itself: {html}"
    );
    assert!(
        !html.contains("<h2>Session settings</h2>"),
        "the rename sheet opened ON TOP of the settings sheet, leaving a \
         backdrop under the keyboard that nobody can reach: {html}"
    );
    assert!(
        html.contains("value=\"Rotate the certificate\""),
        "the field is not filled in with the name being corrected, so \
         every rename starts from an empty box: {html}"
    );

    screen.press("class=\"btn secondary\"");
    assert!(
        !screen.markup().contains("Rename chat"),
        "Cancel left the rename sheet on screen: {}",
        screen.markup()
    );
}

/// It saves on the button and never on a keystroke — the app's standing
/// rule for anything that writes to the server. What has to be true after
/// the press is that the sheet is gone: one that stayed open would read as
/// a save that did not take.
#[test]
fn renaming_saves_on_the_button_and_puts_the_sheet_away() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            open_chat(ctx);
            let mut config = ctx.chats.config_options;
            config.set(vec![model_option()]);
        },
        chat(),
    );
    screen.press("title=\"Session settings\"");
    screen.press("Title");
    screen.type_into("class=\"field\"", "Certificate rotation, take two");
    assert!(
        screen
            .markup()
            .contains("value=\"Certificate rotation, take two\""),
        "the rename field does not show what was typed into it: {}",
        screen.markup()
    );

    screen.press("class=\"btn primary\"");
    assert!(
        !screen.markup().contains("Rename chat"),
        "Save left the rename sheet open, which reads as a save that did \
         not take: {}",
        screen.markup()
    );
}

/// A settings row drills into the values it can take, and picking one
/// comes straight back to the list. A picker that stayed open would hide
/// the change it just made behind itself.
#[test]
fn a_settings_row_drills_into_its_values_and_comes_back() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut config = ctx.chats.config_options;
            config.set(vec![model_option()]);
        },
        chat(),
    );
    screen.press("title=\"Session settings\"");
    screen.press("Model");
    let drilled = screen.markup();
    assert!(
        drilled.contains("<h2>Model</h2>") && drilled.contains("Claude Opus 5"),
        "the Model row did not open the models the agent offers: {drilled}"
    );
    assert!(
        drilled.contains("class=\"choice selected\""),
        "the model in use is not marked as the current one, so the list \
         says nothing about where you are: {drilled}"
    );

    // The one that is not already selected.
    screen.press("class=\"choice\"");
    let back = screen.markup();
    assert!(
        back.contains("<h2>Session settings</h2>"),
        "picking a model left the drill-down open, hiding the sheet the \
         change was made in: {back}"
    );
    assert!(
        !back.contains("choice-list"),
        "the value list is still on screen after a value was picked: {back}"
    );
}

/// The mode picker is a one-shot: pick and it applies and closes. Mode is
/// the setting you change mid-conversation, so leaving the picker up
/// after a choice puts a sheet between the reader and the reply.
#[test]
fn choosing_a_mode_applies_it_and_puts_the_picker_away() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            open_chat(ctx);
            let mut config = ctx.chats.config_options;
            config.set(vec![model_option(), mode_option()]);
        },
        chat(),
    );
    screen.press("title=\"Mode\"");
    assert!(screen.markup().contains("Select mode"));

    screen.press("class=\"choice\"");
    assert!(
        !screen.markup().contains("Select mode"),
        "picking a mode left the picker on screen: {}",
        screen.markup()
    );
}

/// Every sheet in this view closes on a tap beside it. That is the only
/// dismissal an overlay with no visible close button has, and each one
/// wires its own handler — so they are checked one by one rather than
/// assumed from the first.
#[test]
fn a_tap_beside_a_sheet_closes_it() {
    let _alone = alone();
    let mut settings = Pressable::mount(
        |ctx| {
            open_chat(ctx);
            let mut config = ctx.chats.config_options;
            config.set(vec![model_option(), mode_option()]);
        },
        chat(),
    );
    settings.press("title=\"Session settings\"");
    settings.press("class=\"modal-backdrop\"");
    assert!(
        !settings.markup().contains("<h2>Session settings</h2>"),
        "the settings sheet cannot be dismissed by tapping beside it: {}",
        settings.markup()
    );

    let mut mode = Pressable::mount(
        |ctx| {
            open_chat(ctx);
            let mut config = ctx.chats.config_options;
            config.set(vec![model_option(), mode_option()]);
        },
        chat(),
    );
    mode.press("title=\"Mode\"");
    mode.press("class=\"modal-backdrop\"");
    assert!(
        !mode.markup().contains("Select mode"),
        "the mode picker cannot be dismissed by tapping beside it: {}",
        mode.markup()
    );

    let mut menu = Pressable::mount(open_chat, chat());
    menu.press("title=\"More\"");
    menu.press("class=\"modal-backdrop\"");
    assert!(
        !menu.markup().contains("Delete chat"),
        "the overflow menu cannot be dismissed by tapping beside it: {}",
        menu.markup()
    );
}

/// `session/delete` is not a soft delete and there is no undo, so the menu
/// item asks before it acts — and it has to say what goes. Cancel is the
/// half that must work: a confirmation you cannot back out of is not one.
#[test]
fn deleting_a_chat_asks_first_and_the_question_can_be_answered_either_way() {
    let _alone = alone();
    let mut backed_out = Pressable::mount(open_chat, chat());
    backed_out.press("title=\"More\"");
    backed_out.press("class=\"setting-row danger\"");
    let asked = backed_out.markup();
    assert!(
        asked.contains("<h2>Delete this chat?</h2>"),
        "picking Delete deleted it without asking: {asked}"
    );
    assert!(
        asked.contains("The whole conversation goes from the goose server")
            && asked.contains("This cannot be undone."),
        "the confirmation does not say what is about to be lost: {asked}"
    );
    assert!(
        !asked.contains("Delete chat"),
        "the menu is still open underneath its own confirmation: {asked}"
    );

    backed_out.press("class=\"btn secondary\"");
    assert!(
        !backed_out.markup().contains("Delete this chat?"),
        "Cancel left the confirmation on screen, so there is no way out \
         of it: {}",
        backed_out.markup()
    );

    let mut confirmed = Pressable::mount(open_chat, chat());
    confirmed.press("title=\"More\"");
    confirmed.press("class=\"setting-row danger\"");
    confirmed.press("class=\"btn danger\"");
    assert!(
        !confirmed.markup().contains("Delete this chat?"),
        "confirming left the dialog up, so the delete reads as one that \
         never happened: {}",
        confirmed.markup()
    );
}

/// Stop is a message to the agent, not a change of mind here. With no
/// socket to send the cancel on there is nothing to report, and the turn
/// is still running as far as anyone knows — so the screen must go on
/// saying so. Clearing `running` on the press instead would be the app
/// telling the reader something it has no way to know.
#[test]
fn stop_does_not_pretend_to_have_stopped_a_turn_it_could_not_reach() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                running: true,
                ..ChatState::default()
            });
        },
        chat(),
    );
    screen.press("title=\"Stop\"");
    let html = screen.markup();
    assert!(
        html.contains("<button class=\"send stop\" title=\"Stop\">"),
        "Stop cleared the turn locally, so a cancel that never left the \
         phone reads as one the agent acted on: {html}"
    );
    assert_eq!(
        html.matches("class=\"dot-anim\"").count(),
        3,
        "the typing indicator went away without the agent having been \
         told anything: {html}"
    );
}

/// The overflow is on the bar of every chat, including one that has never
/// been opened and so has no session to delete. Confirming there has
/// nothing to send, and the one thing it must not do is act as though it
/// had: leaving for the chats list would report a deletion that never
/// happened.
#[test]
fn deleting_a_chat_that_was_never_opened_deletes_nothing() {
    let _alone = alone();
    let mut screen = Pressable::mount(|_| {}, chat_and_state);
    screen.press("title=\"More\"");
    screen.press("class=\"setting-row danger\"");
    screen.press("class=\"btn danger\"");
    let html = screen.markup();
    assert!(
        !html.contains("Delete this chat?"),
        "the confirmation is still up after being answered: {html}"
    );
    assert!(
        html.contains("<p class=\"probe-left\">false</p>"),
        "confirming a delete with no session behind it walked back to the \
         chats list, which reports a deletion that never happened: {html}"
    );
}

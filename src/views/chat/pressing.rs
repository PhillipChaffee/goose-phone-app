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

fn install_once() -> &'static tokio::runtime::Runtime {
    static TIMERS: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    TIMERS.get_or_init(|| {
        dioxus::html::set_event_converter(Box::new(SerializedHtmlEventConverter));
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a current-thread tokio runtime for the toast timer")
    })
}

pub(crate) struct Pressable {
    dom: VirtualDom,
}

#[derive(Clone, Copy)]
struct Mount {
    seed: fn(&AppCtx),
    view: fn() -> Element,
}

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
        let _ = crate::testkit::storage_dir();
        let _ = install_once();
        let mut dom = VirtualDom::new_with_props(Harness, Mount { seed, view });
        dom.rebuild_in_place();
        Self { dom }
    }

    pub(crate) fn markup(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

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

    pub(crate) fn press(&mut self, needle: &str) {
        self.dispatch("click", needle, Box::new(SerializedMouseData::default()));
    }

    pub(crate) fn type_into(&mut self, needle: &str, value: &str) {
        self.dispatch(
            "input",
            needle,
            Box::new(SerializedFormData::new(value.to_owned(), Vec::new())),
        );
    }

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

pub(crate) fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn open_chat(ctx: &AppCtx) {
    let mut chat = ctx.chats.chat;
    chat.set(ChatState {
        session_id: Some("s-1".to_owned()),
        title: "Rotate the certificate".to_owned(),
        ..ChatState::default()
    });
}

thread_local! {
    static WIRED: RefCell<Option<(AcpClient, tokio::sync::mpsc::Receiver<AcpEvent>)>> =
        const { RefCell::new(None) };
}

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

fn agreeable(_method: &str, _params: &Value) -> Reply {
    ok(json!({}))
}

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

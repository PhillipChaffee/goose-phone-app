use std::any::Any;
use std::rc::Rc;
use std::time::Duration;

use dioxus::dioxus_core::NoOpMutations;
use dioxus::html::{
    Code, Key, Location, Modifiers, PlatformEventData, SerializedFormData,
    SerializedHtmlEventConverter, SerializedKeyboardData, SerializedMouseData,
};
use dioxus::prelude::*;
use opencode_client::{AgentMode, Checks, CodeClient, CodeConfig, PullState};

use super::tests::{
    agent, chat_meta, connect, diff_file, gapped_patch, model, permission, pull, seed_repos,
    seed_three_files, sonnet, unescape, DELETED_PATCH,
};
use super::{
    CodeChatListView, CodeChatView, CodeDiffView, CodePermissionModal, CodePullsView,
    NewCodeChatView,
};
use crate::code::review::{DiffState, DiffStatus, PullsState};
use crate::code::{CodeChatState, CodeScreen};
use crate::state::{use_app_ctx, AppCtx, ChatItem, ConnState, Settings};
use opencode_client::FileStatus;

mod chat;
mod new_session;
mod permissions;
mod pulls;
mod review;
mod sessions;

// ----------------------------------------------------------- the harness

/// The two process-wide things a press needs, set up exactly once.
///
/// The converter because `dioxus-html` routes every listener through a
/// global one that a renderer installs at launch, and the `.unwrap()`
/// inside `ListenerCallback` panics without it. The runtime because a
/// refusal ends in `show_toast`, which arms a `tokio::time::sleep` to take
/// the toast away again — and polling that with no reactor panics.
///
/// Both are `OnceLock`ed rather than built per mount for the reason
/// `views/chat.rs` records: `cargo test` runs on every core at once, and a
/// converter reinstalled under a reader wedged that whole binary while
/// every test in it still passed alone.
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

/// These tests run one at a time.
///
/// [`Pressable::settle`] runs the `VirtualDom`'s task queue, and the ask
/// journal's `use_synced_storage` puts two tasks on that queue talking to
/// a watch channel `dioxus-sdk-storage` keys in a `static` — process-wide,
/// so every mount in the binary shares it. Two of them draining at once
/// feed each other and never settle. See `views/chat.rs` for the
/// measurement.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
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

/// A mounted view with a way in.
struct Pressable {
    dom: VirtualDom,
}

impl Pressable {
    fn mount(seed: fn(&AppCtx), view: fn() -> Element) -> Self {
        // The same one owner as `crate::testkit`: `set_directory` writes a
        // process-wide `OnceLock` and unwraps, so a second caller panics.
        let _ = crate::testkit::storage_dir();
        let _ = install_once();
        let mut dom = VirtualDom::new_with_props(Harness, Mount { seed, view });
        dom.rebuild_in_place();
        Self { dom }
    }

    /// What the screen says right now, with the escapes `dioxus_ssr`
    /// applies to text undone — so a negative assertion about a sentence
    /// carrying an apostrophe is a claim about the screen rather than one
    /// about the escaper.
    fn markup(&self) -> String {
        unescape(&dioxus_ssr::render(&self.dom))
    }

    /// Let the work a press STARTED finish before the markup is read.
    ///
    /// A handler that spawns is only half a press: `refresh_code_chats`,
    /// `connect_code`, `client.abort` and the rest all answer after the
    /// render that dispatched them has returned. The loop is bounded for
    /// the reason `testkit::render_settled`'s is — a view whose tasks
    /// never settle must not be able to hang the suite.
    fn settle(&mut self) {
        const PASSES: usize = 8;
        const SLICE: Duration = Duration::from_millis(20);
        install_once().block_on(async {
            for _ in 0..PASSES {
                let _ = tokio::time::timeout(SLICE, self.dom.wait_for_work()).await;
                self.dom.render_immediate(&mut NoOpMutations);
            }
        });
    }

    fn dispatch(&mut self, scope: &str, event: &str, needle: &str, data: Box<dyn Any>) {
        let id = crate::views::press::control(&self.dom, scope, event, needle)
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
    fn press(&mut self, needle: &str) {
        self.press_in("", needle);
    }

    fn press_in(&mut self, scope: &str, needle: &str) {
        self.dispatch(
            scope,
            "click",
            needle,
            Box::new(SerializedMouseData::default()),
        );
    }

    /// Type into the field whose opening tag contains `needle`,
    /// exactly as a `WebView` reports it: the field's whole new value.
    fn type_into(&mut self, needle: &str, value: &str) {
        self.dispatch(
            "",
            "input",
            needle,
            Box::new(SerializedFormData::new(value.to_owned(), Vec::new())),
        );
    }

    /// Press Return in the field whose opening tag contains
    /// `needle`. The physical key is given as well as the logical one
    /// because a browser sends both.
    fn enter(&mut self, needle: &str, modifiers: Modifiers) {
        self.dispatch(
            "",
            "keydown",
            needle,
            Box::new(SerializedKeyboardData::new(
                Key::Enter,
                Code::Enter,
                Location::Standard,
                false,
                modifiers,
                false,
            )),
        );
    }
}

// ------------------------------------------------------------- the probe

/// The state a press changes that no screen in this file paints.
///
/// Rendered above whichever view is under test, so one `markup()` answers
/// both "what does the reader see" and "where did that press leave the
/// app". Every field is here because some assertion below would otherwise
/// have nothing to stand on.
fn probe(ctx: &AppCtx) -> Element {
    let screen = match (ctx.code.screen)() {
        CodeScreen::ChatList => "list",
        CodeScreen::New => "new",
        CodeScreen::ChatDetail => "chat",
        CodeScreen::Diff => "diff",
        CodeScreen::Pulls => "pulls",
    };
    let toast = (ctx.toast)().unwrap_or_default();
    let drawer = (ctx.drawer_open)();
    let drafts = ctx.code.new_attachments.read().len();
    let pulls_error = ctx.code.pulls.read().error.clone().unwrap_or_default();
    let open = ctx.code.chat.read().title.clone();
    rsx! {
        p { class: "probe",
            "{screen}|{toast}|{drawer}|new:{drafts}|open:{open}|pulls:{pulls_error}"
        }
    }
}

fn sessions_probe() -> Element {
    let ctx = use_app_ctx();
    rsx! {
        {probe(&ctx)}
        CodeChatListView {}
    }
}

fn new_probe() -> Element {
    let ctx = use_app_ctx();
    rsx! {
        {probe(&ctx)}
        NewCodeChatView {}
    }
}

fn chat_probe() -> Element {
    let ctx = use_app_ctx();
    rsx! {
        {probe(&ctx)}
        CodeChatView {}
    }
}

fn diff_probe() -> Element {
    let ctx = use_app_ctx();
    rsx! {
        {probe(&ctx)}
        CodeDiffView {}
    }
}

fn pulls_probe() -> Element {
    let ctx = use_app_ctx();
    rsx! {
        {probe(&ctx)}
        CodePullsView {}
    }
}

fn modal_probe() -> Element {
    let ctx = use_app_ctx();
    rsx! {
        {probe(&ctx)}
        CodePermissionModal {}
    }
}

// --------------------------------------------------------------- seeds

/// A client that exists and can reach nothing.
///
/// The half of `crate::code` behind `ctx.code.client` is unreachable
/// without one — `send_code_prompt` returns false, `merge_pull` toasts,
/// `answer_code_permission` returns before it has taken the ask off the
/// queue — so a press against an empty slot can only ever assert the
/// refusal. `CodeClient::new` checks that the base is non-empty and
/// nothing else, and `code-plane` prefixed to a path is not a URL, so
/// every request fails inside `reqwest`'s builder without opening a socket
/// or asking a resolver anything.
fn stub_client(ctx: &AppCtx) {
    let client = CodeClient::new(&CodeConfig {
        base_url: "code-plane".to_owned(),
        password: "secret".to_owned(),
    })
    .expect("a client for a non-empty base");
    ctx.code.client.clone().set(Some(client));
}

fn seed_list(ctx: &AppCtx) {
    connect(ctx);
    let mut chats = ctx.code.chats;
    chats.set(vec![
        chat_meta("c1", "Rotate the cert", "acme/infra", "agent/c1", "running"),
        chat_meta("c2", "Tidy the audit", "acme/tools", "", "stopped"),
    ]);
}

fn seed_list_with_ask(ctx: &AppCtx) {
    seed_list(ctx);
    stub_client(ctx);
    let mut asks = ctx.code.permissions;
    asks.set(vec![
        ("c1".to_owned(), permission("p1", "Write to src/main.rs")),
        ("c1".to_owned(), permission("p2", "Run cargo test")),
    ]);
}

fn seed_modal(ctx: &AppCtx) {
    stub_client(ctx);
    let mut chat = ctx.code.chat;
    chat.set(CodeChatState {
        chat_id: Some("c1".to_owned()),
        ..CodeChatState::default()
    });
    let mut asks = ctx.code.permissions;
    asks.set(vec![
        ("c1".to_owned(), permission("p1", "Write a file")),
        ("c1".to_owned(), permission("p2", "Run cargo test")),
    ]);
}

fn seed_new(ctx: &AppCtx) {
    seed_repos(ctx);
    let mut branches = ctx.code.branches;
    branches.set(crate::code::catalogue::BranchList {
        repo: "PhillipChaffee/personal-ai-setup".to_owned(),
        default: Some("main".to_owned()),
        names: vec!["main".to_owned(), "release/2.x".to_owned()],
        truncated: false,
        status: crate::code::catalogue::PickerStatus::Loaded,
    });
    let mut models = ctx.code.models;
    models.set(vec![sonnet()]);
    let mut agents = ctx.code.agents;
    agents.set(vec![
        agent("build", AgentMode::Primary, None),
        agent("plan", AgentMode::Primary, None),
    ]);
}

/// A chat screen the reader has arrived on, so "the press left the screen
/// where it was" is a claim with something behind it.
fn open_chat(ctx: &AppCtx) {
    ctx.code.screen.clone().set(CodeScreen::ChatDetail);
    let mut chat = ctx.code.chat;
    chat.set(CodeChatState {
        chat_id: Some("c1".to_owned()),
        session_id: Some("s-1".to_owned()),
        title: "Rotate the cert".to_owned(),
        repo: "acme/infra".to_owned(),
        branch: "agent/c1".to_owned(),
        items: vec![ChatItem::Assistant {
            message_id: None,
            text: "Rotated it.".to_owned(),
        }],
        ..CodeChatState::default()
    });
}

/// A chat the app has finished opening: a client, a session, a catalogue
/// and the agent list this chat's own container answered.
///
/// Two models rather than one because `SettingRow::select` demotes a
/// one-item list to a fact — with nothing to choose between, the row is
/// where the setting is stuck rather than a control. And
/// `code.agents_from` because that is what says the held list belongs to
/// THIS chat; without it `ensure_code_agents` throws the seeded list away
/// and asks the container again, which is a fair reading of an empty
/// `agents_from` and not the state under test.
fn seed_chat(ctx: &AppCtx) {
    stub_client(ctx);
    open_chat(ctx);
    let mut models = ctx.code.models;
    models.set(vec![
        sonnet(),
        model("anthropic", "claude-opus-4", "Claude Opus 4"),
    ]);
    let mut agents = ctx.code.agents;
    agents.set(vec![
        agent("build", AgentMode::Primary, None),
        agent("plan", AgentMode::Primary, None),
    ]);
    ctx.code.agents_from.clone().set("c1".to_owned());
}

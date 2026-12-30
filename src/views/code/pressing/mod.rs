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

struct Pressable {
    dom: VirtualDom,
}

impl Pressable {
    fn mount(seed: fn(&AppCtx), view: fn() -> Element) -> Self {
        let _ = crate::testkit::storage_dir();
        let _ = install_once();
        let mut dom = VirtualDom::new_with_props(Harness, Mount { seed, view });
        dom.rebuild_in_place();
        Self { dom }
    }

    fn markup(&self) -> String {
        unescape(&dioxus_ssr::render(&self.dom))
    }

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

    fn type_into(&mut self, needle: &str, value: &str) {
        self.dispatch(
            "",
            "input",
            needle,
            Box::new(SerializedFormData::new(value.to_owned(), Vec::new())),
        );
    }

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

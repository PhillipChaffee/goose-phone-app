use crate::attach::{self, AttachTarget};
use crate::code::CodeScreen;
use crate::serverkit::Server;
use crate::state::{ReplayStatus, Screen, Tab};
use crate::views::press::{control, Js};
use crate::views::sessions::pressing::Mounted;
use dioxus::dioxus_core::{ElementId, Event, ScopeId};
use dioxus::html::{Code, Key, Location, Modifiers, PlatformEventData, SerializedKeyboardData};
use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use opencode_client::{CodeClient, CodeConfig};
use serde_json::json;
use std::any::Any;
use std::rc::Rc;

#[derive(Clone, Copy)]
enum Backend {
    Goose,
    Code,
}

impl Backend {
    #[expect(
        clippy::expect_used,
        reason = "the existing recording manager binds a valid URL"
    )]
    fn open(self) -> (Mounted, Server) {
        match self {
            Self::Goose => {
                let mut app = Mounted::mount(
                    |ctx| {
                        ctx.screen.clone().set(Screen::Chat);
                        ctx.chats.chat.clone().write().session_id = Some("A".to_owned());
                    },
                    crate::views::chat::ChatView,
                );
                let server = app.connect(|_, _| Ok(json!({})));
                app.settle_for(1);
                (app, server)
            }
            Self::Code => {
                let mut app = Mounted::mount(
                    |ctx| {
                        ctx.tab.clone().set(Tab::Code);
                        ctx.code.screen.clone().set(CodeScreen::ChatDetail);
                        let mut chat = ctx.code.chat;
                        let mut chat = chat.write();
                        chat.chat_id = Some("notes-2".to_owned());
                        chat.session_id = Some("ses_other".to_owned());
                    },
                    crate::views::code::CodeChatView,
                );
                let server = crate::support::code_manager(app.runtime());
                let client = CodeClient::new(&CodeConfig {
                    base_url: server.base_url.clone(),
                    password: "synthetic-password".to_owned(),
                })
                .expect("recording manager URL");
                app.with(|ctx| ctx.code.client.clone().set(Some(client)));
                app.settle_for(1);
                (app, server)
            }
        }
    }

    fn set_loading(self, app: &mut Mounted, loading: bool) {
        app.with(|ctx| match self {
            Self::Goose => {
                ctx.chats.chat.clone().write().replay = loading.then_some(ReplayStatus::Loading);
            }
            Self::Code => ctx.code.chat.clone().write().loading = loading,
        });
        app.settle_for(1);
    }

    fn draft(self, app: &Mounted) -> String {
        app.with(|ctx| match self {
            Self::Goose => ctx.chats.chat_draft.peek().clone(),
            Self::Code => ctx.code.draft.peek().clone(),
        })
    }

    const fn input(self) -> &'static str {
        match self {
            Self::Goose => "Message goose…",
            Self::Code => "Message the code agent…",
        }
    }

    const fn prompt(self) -> &'static str {
        match self {
            Self::Goose => "session/prompt",
            Self::Code => "POST /chat/notes-2/session/ses_other/prompt_async",
        }
    }

    const fn parts(self) -> &'static str {
        match self {
            Self::Goose => "prompt",
            Self::Code => "parts",
        }
    }

    const fn scroll_id(self) -> &'static str {
        match self {
            Self::Goose => "chat-scroll",
            Self::Code => "code-chat-scroll",
        }
    }
}

#[expect(
    clippy::expect_used,
    reason = "the mounted chat must contain one editor"
)]
fn input_id(app: &Mounted, backend: Backend) -> ElementId {
    control(app.dom(), "", "input", backend.input()).expect("one chat textarea")
}

fn enter(app: &mut Mounted, id: ElementId, modifiers: Modifiers) {
    let keyboard = SerializedKeyboardData::new(
        Key::Enter,
        Code::Enter,
        Location::Standard,
        false,
        modifiers,
        false,
    );
    let payload: Rc<dyn Any> = Rc::new(PlatformEventData::new(Box::new(keyboard)));
    {
        let _timer = app.runtime().enter();
        app.dom()
            .runtime()
            .handle_event("keydown", Event::new(payload, true), id);
    }
    app.settle_for(1);
}

fn jumps(js: &Js, backend: Backend) -> usize {
    let element = format!("document.getElementById('{}')", backend.scroll_id());
    js.scripts()
        .iter()
        .filter(|script| {
            script.starts_with("(() =>")
                && script.contains("window.__atBottom = true;")
                && script.contains(&element)
                && script.contains("if (window.__tbPin)")
        })
        .count()
}

fn keyboard_and_stop(backend: Backend) {
    let (mut app, server) = backend.open();
    let id = input_id(&app, backend);
    let js = Js::default();
    app.dom().in_scope(ScopeId::APP, || js.install());

    backend.set_loading(&mut app, true);
    app.type_into(backend.input(), "first line");
    enter(&mut app, id, Modifiers::empty());
    assert_eq!(backend.draft(&app), "first line");
    assert_eq!(server.count(backend.prompt()), 0);
    backend.set_loading(&mut app, false);
    assert_eq!(input_id(&app, backend), id);
    enter(&mut app, id, Modifiers::SHIFT);
    assert_eq!(server.count(backend.prompt()), 0);
    // A browser performs the native line break after Shift+Enter's keydown.
    app.type_into(backend.input(), "first line\nsecond line");
    assert_eq!(input_id(&app, backend), id);
    assert_eq!(jumps(&js, backend), 0);

    let mut prompt = server.hold(backend.prompt());
    enter(&mut app, id, Modifiers::empty());
    let body = app.pump_until(prompt.received());
    assert_eq!(backend.draft(&app), "");
    assert_eq!(body[backend.parts()][0]["text"], "first line\nsecond line");
    assert_eq!(input_id(&app, backend), id);
    assert_eq!(jumps(&js, backend), 1);

    app.type_into(backend.input(), "keep me");
    enter(&mut app, id, Modifiers::empty());
    assert_eq!(backend.draft(&app), "keep me");
    assert_eq!(server.count(backend.prompt()), 1);
    assert_eq!(jumps(&js, backend), 1);
    let stop = match backend {
        Backend::Goose => "session/cancel",
        Backend::Code => "POST /chat/notes-2/session/ses_other/abort",
    };
    let mut cancelled = server.hold(stop);
    app.press("Stop");
    app.pump_until(cancelled.received());
    assert_eq!(server.count(stop), 1);
    match backend {
        Backend::Goose => {
            cancelled.release();
            app.pump_until(prompt.reply(Ok(json!({"stopReason":"cancelled"}))));
        }
        Backend::Code => {
            cancelled.release_http_status(204, "");
            prompt.release();
        }
    }
    let started = std::time::Instant::now();
    while control(app.dom(), "", "click", "Send").is_err() {
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "Stop left Send unavailable"
        );
        app.settle_for(1);
    }
    assert_eq!(server.count(stop), 1);
    assert_eq!(server.count(backend.prompt()), 1);
    assert_eq!(backend.draft(&app), "keep me");
    assert_eq!(input_id(&app, backend), id);
}

fn photo_only(backend: Backend) {
    let (mut app, server) = backend.open();
    let id = input_id(&app, backend);
    let (target, conversation) = match backend {
        Backend::Goose => (AttachTarget::Goose, "A"),
        Backend::Code => (AttachTarget::Code, "notes-2"),
    };
    app.with(|ctx| {
        let owner = attach::picker_tag(ctx, target, conversation);
        let mut pick = json!({"target":target.as_str(),"conversation":conversation,"owner":owner,"pick":1,"reading":1});
        attach::receive(ctx, &pick.to_string());
        pick["reading"] = serde_json::Value::Null;
        pick["files"] = json!([{"name":"notes.jpg","mime":"image/jpeg","data":"YQ==","thumb":"Yg=="}]);
        attach::receive(ctx, &pick.to_string());
    });
    app.settle_for(1);
    assert!(app.html().contains("notes.jpg"));
    assert_eq!(backend.draft(&app), "");
    assert_eq!(input_id(&app, backend), id);
    let mut prompt = server.hold(backend.prompt());
    app.press("Send");
    let body = app.pump_until(prompt.received());
    let parts = &body[backend.parts()];
    assert_eq!(parts.as_array().map(Vec::len), Some(1));
    match backend {
        Backend::Goose => {
            assert_eq!(parts[0]["type"], "image");
            assert_eq!(parts[0]["mimeType"], "image/jpeg");
            assert_eq!(parts[0]["data"], "YQ==");
        }
        Backend::Code => {
            assert_eq!(parts[0]["mime"], "image/jpeg");
            assert_eq!(parts[0]["filename"], "notes.jpg");
            assert_eq!(parts[0]["url"], "data:image/jpeg;base64,YQ==");
        }
    }
    assert_eq!(server.count(backend.prompt()), 1);
    assert_eq!(input_id(&app, backend), id);
    prompt.release();
}

#[test]
fn composer_preserves_input_and_focus() {
    for backend in [Backend::Goose, Backend::Code] {
        keyboard_and_stop(backend);
        photo_only(backend);
    }
}

use std::time::Duration;

use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use serde_json::Value;

use super::{happy, new_session_sending, rpc_error, serve, App, Reply, Screen, Settings};

const DRAFT: &str = "rotate the tailscale cert";
const VALIDATION_TOAST: &str =
    "Set an absolute working directory (a path on the server) in Settings first";
const SERVER_TOAST: &str = "Failed to create session: the working directory does not exist";

#[test]
fn missing_directory_keeps_draft() {
    let app = App::mount();
    let server = serve(happy);
    let _events = app.attach(&server);

    let draft = app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            working_dir: String::new(),
            ..Settings::default()
        });
        ctx.chat_draft.clone().set(DRAFT.to_owned());
        new_session_sending(ctx, ctx.chat_draft, None);
        ctx.chat_draft.peek().clone()
    });

    assert_eq!(app.toast().as_deref(), Some(VALIDATION_TOAST));
    assert_eq!(server.count("session/new"), 0);
    assert_eq!(server.count("session/prompt"), 0);
    assert_eq!(draft, DRAFT);
}

#[test]
fn refused_create_restores_draft() {
    fn refusing(method: &str, params: &Value) -> Reply {
        if method == "session/new" {
            return rpc_error(-32000, "the working directory does not exist");
        }
        happy(method, params)
    }

    let mut app = App::mount();
    let server = serve(refusing);
    let _events = app.attach(&server);

    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            working_dir: "/srv/work".to_owned(),
            ..Settings::default()
        });
        // A previous validation message can still be visible during this request.
        ctx.toast.clone().set(Some(VALIDATION_TOAST.to_owned()));
        ctx.chat_draft.clone().set(DRAFT.to_owned());
        new_session_sending(ctx, ctx.chat_draft, None);
    });
    app.settle_until(Duration::from_secs(5), |ctx| {
        ctx.toast.peek().as_deref() == Some(SERVER_TOAST)
    });

    assert_eq!(app.toast().as_deref(), Some(SERVER_TOAST));
    let draft = app.run(|ctx| {
        assert!(
            matches!(*ctx.screen.peek(), Screen::Settings),
            "a chat that was never created was navigated into"
        );
        ctx.chat_draft.peek().clone()
    });
    assert_eq!(server.count("session/new"), 1);
    assert_eq!(server.count("session/prompt"), 0);
    assert_eq!(draft, DRAFT);
}

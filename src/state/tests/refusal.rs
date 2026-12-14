use std::time::Duration;

use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use serde_json::json;
use tokio::sync::watch;

use super::{
    hang_up, happy, rpc_error, serve, serve_with, start_chat_and_send_prompt, App, Screen, Settings,
};

const WAIT: Duration = Duration::from_secs(5);
const DRAFT: &str = "rotate the tailscale cert";
const VALIDATION_TOAST: &str =
    "Set an absolute working directory (a path on the server) in Settings first";
const SERVER_TOAST: &str = "Failed to create session: the working directory does not exist";

#[test]
fn missing_directory_keeps_draft() {
    let mut app = App::mount();
    let server = serve(happy);
    let _events = app.attach(&server);

    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            working_dir: String::new(),
            ..Settings::default()
        });
        ctx.chat_draft.clone().set(DRAFT.to_owned());
        start_chat_and_send_prompt(ctx, ctx.chat_draft, None);
    });

    // Poll queued app tasks before sending a read on the same ACP connection.
    // Its reply proves the mock has logged every request queued ahead of it.
    app.drain();
    app.drive(|ctx| async move {
        let client = ctx.client.peek().clone().expect("attached mock client");
        client
            .request_with_timeout("session/list", json!({}), WAIT)
            .await
            .expect("the mock acknowledged the request after the app drained");
    });

    assert_eq!(app.toast().as_deref(), Some(VALIDATION_TOAST));
    assert_eq!(server.count("session/new"), 0, "validation queued a create");
    assert_eq!(
        server.count("session/prompt"),
        0,
        "validation queued a prompt"
    );
    let draft = app.run(|ctx| ctx.chat_draft.peek().clone());
    assert_eq!(draft, DRAFT);
}

#[test]
fn refused_create_restores_draft() {
    let mut app = App::mount();
    let (release, hold) = watch::channel(false);
    let server = serve_with(move |method, params| {
        let mut hold = hold.clone();
        async move {
            if method == "session/new" {
                if hold.wait_for(|released| *released).await.is_err() {
                    return hang_up();
                }
                return rpc_error(-32000, "the working directory does not exist");
            }
            happy(&method, &params)
        }
    });
    let _events = app.attach(&server);

    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            working_dir: "/srv/work".to_owned(),
            ..Settings::default()
        });
        // A previous validation message can still be visible during this request.
        ctx.toast.clone().set(Some(VALIDATION_TOAST.to_owned()));
        ctx.chat_draft.clone().set(DRAFT.to_owned());
        start_chat_and_send_prompt(ctx, ctx.chat_draft, None);
    });
    app.settle_until(WAIT, |_| server.count("session/new") > 0);
    assert_eq!(
        server.count("session/new"),
        1,
        "the mock never logged the create"
    );
    assert_eq!(app.toast().as_deref(), Some(VALIDATION_TOAST));
    release.send(true).expect("release the logged create reply");

    app.settle_until(WAIT, |ctx| {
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

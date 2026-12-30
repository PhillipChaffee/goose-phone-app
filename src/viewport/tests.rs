use std::sync::{Arc, Mutex};

use dioxus::prelude::*;
use futures_util::{SinkExt as _, StreamExt as _};
use goose_acp_client::{AcpClient, AcpEvent, ConnectConfig};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

use super::{jump_script, pin_script, refresh_named, TRANSCRIPT_BOTTOM};
use crate::views::press::{alone, Js, Pressable};

#[test]
fn each_script_addresses_the_scroller_it_was_given() {
    for script in [pin_script("chat-scroll"), jump_script("chat-scroll")] {
        assert!(script.contains("getElementById('chat-scroll')"), "{script}");
        assert!(!script.contains("{{") && !script.contains("}}"), "{script}");
    }
    assert!(jump_script("code-chat-scroll").contains("'code-chat-scroll'"));
}

#[test]
fn a_transcript_is_watched_for_height_as_well_as_for_scrolling() {
    assert!(
        TRANSCRIPT_BOTTOM.contains("ResizeObserver"),
        "{TRANSCRIPT_BOTTOM}"
    );
    assert!(
        TRANSCRIPT_BOTTOM.contains("window.__tbWatch = "),
        "{TRANSCRIPT_BOTTOM}"
    );
    let script = pin_script("chat-scroll");
    assert!(script.contains("window.__tbWatch(el)"), "{script}");
}

#[test]
fn every_scroller_that_names_a_refresh_has_an_arm_that_answers_to_it() -> std::io::Result<()> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views");
    let path = dir.with_file_name("viewport.rs");
    let dispatch = crate::selfscan::functions(&path, &crate::selfscan::production_source(&path)?)?;
    let mut names = Vec::new();
    for path in crate::selfscan::production_files(&dir)? {
        let source = crate::selfscan::production_source(&path)?;
        for (line, name) in crate::selfscan::attributes(&source, "\"data-refresh\"") {
            assert!(
                dispatch["refresh_named"]
                    .tokens
                    .contains(&format!("{name:?} =>")),
                "{}:{line} emits data-refresh={name:?} without a refresh_named arm",
                path.display()
            );
            names.push(name);
        }
    }
    names.sort();
    assert_eq!(
        names,
        [
            "chats",
            "code",
            "diff",
            "extensions",
            "pulls",
            "recipes",
            "scheduler",
            "scheduler",
            "skills"
        ]
    );
    Ok(())
}

thread_local! {
    static RECORDER: Js = Js::default();
}

#[test]
fn the_mobile_gestures_leave_tray_buttons_and_horizontal_swipes_alone() {
    let _alone = alone();
    RECORDER.with(Js::clear);
    let mut screen = Pressable::mount(
        |_| {},
        || {
            use_hook(|| RECORDER.with(Js::clone)).install();
            super::use_close_open_row();
            super::use_pull_to_refresh();
            rsx! { div {} }
        },
    );
    screen.settle();
    let scripts = RECORDER.with(Js::clone);
    let close = scripts.script_with("row.scrollLeft");
    assert!(
        close.contains("if (e.target.closest('.session-actions, .session-ask button')) return;")
    );
    assert!(close.contains("row.scrollTo({ left: 0"));
    let pull = scripts.script_with("__ptrWired");
    assert!(pull.contains("dy <= 0 || Math.abs(dx) > Math.abs(dy)"));
    assert!(pull.contains("!scroller.dataset.refresh"));
}

fn app_root_hooks() -> Element {
    use_hook(|| RECORDER.with(Js::clone)).install();
    super::use_visual_viewport();
    super::use_transcript_bottom();
    super::use_file_picker();
    rsx! { div {} }
}

#[test]
fn the_shell_is_wired_to_follow_the_visual_viewport() {
    let _alone = alone();
    let script = mount_the_root_hooks().script_with("--vv-top");
    assert!(
        script.contains("window.visualViewport"),
        "the mirror reads something other than the visual viewport, which \
         is the only object that reports the keyboard's offset: {script}"
    );
    assert!(
        script.contains("--vv-height"),
        "only the offset is mirrored, so the shell knows where the visible \
         viewport starts but not how tall it is: {script}"
    );
    assert!(
        script.contains("vv.addEventListener('resize'")
            && script.contains("vv.addEventListener('scroll'"),
        "the properties are written once at mount and never again, so they \
         are right until the first time the keyboard moves: {script}"
    );
    assert!(
        script.contains("--safe-bottom"),
        "the bottom inset is never dropped, so the composer parks 42px \
         above the keyboard on a strip of nothing: {script}"
    );
}

#[test]
fn the_transcript_bottom_listener_is_installed_once_for_the_whole_app() {
    let _alone = alone();
    let script = mount_the_root_hooks().script_with("__tbWired");
    assert!(
        script.contains("window.__tbWired") && script.contains("if (window.__tbWired) return"),
        "nothing guards the listener, so every chat screen adds another \
         copy of it: {script}"
    );
    assert!(
        script.contains("ResizeObserver"),
        "the transcript is listened to for scrolling but not watched for \
         height, so the keyboard shrinking the shell moves the bottom away \
         from a reader who never scrolled: {script}"
    );
    assert!(
        script.contains("away-from-bottom"),
        "the answer never reaches the class the button's visibility is \
         keyed off: {script}"
    );
}

#[test]
fn what_the_file_picker_sends_back_reaches_the_code_that_reads_it() {
    let _alone = alone();
    RECORDER.with(|js| {
        js.clear();
        js.will_send("{ not a payload this app knows }");
    });
    let mut screen = Pressable::mount(|_| {}, app_root_hooks);
    screen.settle();

    assert!(
        RECORDER
            .with(Js::scripts)
            .contains(&crate::attach::picker_js()),
        "the picker hook installed something other than `attach::picker_js`, \
         so the limits it is compiled with are not the ones the sheet \
         enforces"
    );
    assert_eq!(
        screen.with(|ctx| ctx.toast.peek().clone()),
        Some("The file picker sent something this app cannot read".to_owned()),
        "the payload the picker sent up never reached `attach::receive`, \
         so nothing the reader chooses can ever land in the tray"
    );
}

fn mount_the_root_hooks() -> Js {
    RECORDER.with(Js::clear);
    let mut screen = Pressable::mount(|_| {}, app_root_hooks);
    screen.settle();
    RECORDER.with(Js::clone)
}

fn empty_lists() -> Value {
    json!({
        "sessions": [],
        "sources": [],
        "recipes": [],
        "jobs": [],
        "extensions": [],
        "warnings": [],
    })
}

#[derive(Clone, Default)]
struct Asked(Arc<Mutex<Vec<String>>>);

impl Asked {
    fn methods(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|method| *method != "initialize")
            .cloned()
            .collect()
    }
}

struct Wire {
    screen: Pressable,
    asked: Asked,
    _events: tokio::sync::mpsc::Receiver<AcpEvent>,
}

impl Wire {
    fn connect() -> Self {
        let rt = crate::views::press::runtime();
        let listener = rt.block_on(async { TcpListener::bind("127.0.0.1:0").await.unwrap() });
        let port = listener.local_addr().unwrap().port();
        let asked = Asked::default();
        let log = asked.clone();
        rt.spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let log = log.clone();
                tokio::spawn(async move { session_loop(socket, log).await });
            }
        });

        let cfg = ConnectConfig {
            base_url: format!("http://127.0.0.1:{port}"),
            secret: String::new(),
            fingerprint: None,
        };
        let (client, events, _info) = rt
            .block_on(AcpClient::connect(&cfg))
            .expect("the mock goose accepted the handshake");
        let screen = Pressable::mount(|_| {}, || rsx! { div {} });
        screen.with(|ctx| ctx.client.clone().set(Some(client)));
        Self {
            screen,
            asked,
            _events: events,
        }
    }

    fn pull(&mut self, which: &'static str) -> Vec<String> {
        self.screen.with(|ctx| refresh_named(ctx, which));
        self.screen.settle();
        self.asked.methods()
    }
}

async fn session_loop(socket: tokio::net::TcpStream, log: Asked) {
    let Ok(ws) = tokio_tungstenite::accept_async(socket).await else {
        return;
    };
    let (mut sink, mut stream) = ws.split();
    while let Some(Ok(msg)) = stream.next().await {
        let Message::Text(text) = msg else { continue };
        let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else {
            continue;
        };
        let Some(id) = frame.get("id").cloned() else {
            continue;
        };
        let method = frame
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let result = if method == "initialize" {
            json!({
                "protocolVersion": 1,
                "agentInfo": { "name": "mock", "version": "0" },
            })
        } else {
            empty_lists()
        };
        log.0.lock().unwrap().push(method);
        let reply = json!({ "jsonrpc": "2.0", "id": id, "result": result });
        let _ = sink.send(Message::Text(reply.to_string().into())).await;
    }
}

#[test]
fn every_name_fetches_the_list_it_names_and_no_other() {
    let _alone = alone();
    let mut wire = Wire::connect();

    for (which, method) in [
        ("chats", "session/list"),
        ("extensions", "_goose/unstable/config/extensions/list"),
        ("skills", "_goose/unstable/sources/list"),
        ("recipes", "_goose/unstable/recipes/list"),
        ("scheduler", "_goose/unstable/schedules/list"),
    ] {
        let before = wire.asked.methods();
        let after = wire.pull(which);
        let fresh: Vec<&String> = after.iter().skip(before.len()).collect();
        assert!(
            fresh.iter().any(|m| *m == method),
            "pulling {which:?} asked goose for {fresh:?}, and {method} is \
             not among them — that list is refreshed by no route at all, \
             or by the wrong one"
        );
        assert!(
            !fresh.is_empty() && fresh.iter().all(|m| m.as_str() == method),
            "pulling {which:?} also asked for {fresh:?}; one pull fetches \
             one list"
        );
    }
}

#[test]
fn a_name_this_match_does_not_know_asks_for_nothing() {
    let _alone = alone();
    let mut wire = Wire::connect();
    assert!(
        wire.pull("settings").is_empty(),
        "a destination with nothing to fetch went to the server anyway"
    );
    assert!(
        wire.pull("").is_empty(),
        "a scroller that names no refresh went to the server anyway"
    );
}

#[test]
fn the_code_planes_pulls_say_why_when_there_is_no_code_plane() {
    let _alone = alone();
    let screen = Pressable::mount(
        |ctx| {
            let mut chat = ctx.code.chat;
            chat.write().chat_id = Some("chat-1".to_owned());
            chat.write().session_list_empty = true;
        },
        || rsx! { div {} },
    );

    screen.with(|ctx| refresh_named(ctx, "pulls"));
    assert_eq!(
        screen.with(|ctx| ctx.code.pulls.peek().error.clone()),
        Some("Code server not connected — check Settings".to_owned()),
        "pulling on the pull-request list with no gateway configured left \
         the screen empty and silent"
    );

    screen.with(|ctx| refresh_named(ctx, "diff"));
    assert_eq!(
        screen.with(|ctx| ctx.toast.peek().clone()),
        Some("No changes yet — the chat has no session".to_owned()),
        "pulling on the diff of a chat that has never run said nothing at \
         all"
    );
}

#[test]
fn pulling_the_code_list_reports_a_gateway_it_cannot_reach() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let client = opencode_client::CodeClient::new(&opencode_client::CodeConfig {
                base_url: "http://127.0.0.1:1".to_owned(),
                password: String::new(),
            })
            .expect("a client for a base URL that is not blank");
            let mut code = ctx.code.client;
            code.set(Some(client));
        },
        || rsx! { div {} },
    );

    screen.with(|ctx| refresh_named(ctx, "code"));
    screen.settle();
    let toast = screen
        .with(|ctx| ctx.toast.peek().clone())
        .unwrap_or_default();
    assert!(
        toast.starts_with("Failed to list code chats:"),
        "pulling the Code list against an unreachable gateway said {toast:?} \
         — the arm either fetched nothing or swallowed the reason"
    );
    assert!(
        !screen.with(|ctx| (ctx.code.chats_loading)()),
        "the spinner is still turning after the fetch came back"
    );
}

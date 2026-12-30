use std::sync::{Arc, Mutex};
use std::time::Duration;

use dioxus::prelude::*;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

use crate::state::{AppCtx, ConnState, Screen, Settings};
use crate::testkit::render_seeded;
use crate::views::sessions::pressing::{every_element, taps_that, Mounted};

fn saved() -> Settings {
    Settings {
        server_url: "https://goose-box.tailnet.ts.net".to_owned(),
        secret_key: "seeded-secret".to_owned(),
        fingerprint: "9F:2C:41:AB:6D:3E:05:17:9F:2C:41:AB:6D:3E:05:17:\
                          9F:2C:41:AB:6D:3E:05:17:9F:2C:41:AB:6D:3E:05:17"
            .to_owned(),
        working_dir: "/home/demo/projects".to_owned(),
        code_server_url: "https://brain.tailnet.ts.net:4300".to_owned(),
        code_password: "seeded-code-password".to_owned(),
    }
}

fn a_saved_server(ctx: &AppCtx) {
    let mut settings = ctx.settings;
    settings.set(saved());
}

fn connected(ctx: &AppCtx) {
    let mut conn = ctx.conn;
    conn.set(ConnState::Connected {
        agent: "goose 1.10".to_owned(),
    });
}

fn connected_with_a_turn_running(ctx: &AppCtx) {
    connected(ctx);
    let (mut want, mut running) = (ctx.want_connected, ctx.chats.running_sessions);
    want.set(true);
    running.write().insert("s-1".to_owned());
}

fn connected_and_wanted(ctx: &AppCtx) {
    connected(ctx);
    let mut want = ctx.want_connected;
    want.set(true);
}

fn wanted_but_not_connected(ctx: &AppCtx) {
    let mut want = ctx.want_connected;
    want.set(true);
}

fn connecting(ctx: &AppCtx) {
    let mut conn = ctx.conn;
    conn.set(ConnState::Connecting);
}

fn refused(ctx: &AppCtx) {
    let mut conn = ctx.conn;
    conn.set(ConnState::Failed(
        "handshake failed: HTTP 401 Unauthorized".to_owned(),
    ));
}

fn settings_view() -> Element {
    rsx! { super::SettingsView {} }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature belongs to the harness's `Script`, not to this \
                  function"
)]
fn a_goose_with_one_chat(method: &str, _params: &Value) -> Result<Value, Value> {
    match method {
        "session/list" => Ok(json!({
            "sessions": [{ "sessionId": "s-1", "cwd": "/home/demo", "title": "Standup" }]
        })),
        _ => Ok(json!({})),
    }
}

const NOWHERE: &str = "https://127.0.0.1:1";

fn head(html: &str) -> &str {
    &html[..html.len().min(600)]
}

fn press_test(screen: &mut Mounted) {
    screen.press("Test connection");
}

fn press_connect(screen: &mut Mounted) {
    screen.press("Save & Connect");
}

#[test]
fn every_saved_setting_comes_back_into_its_own_field() {
    let html = render_seeded(a_saved_server, settings_view);
    let saved = saved();
    let fields = [
        saved.server_url,
        saved.secret_key,
        saved.fingerprint,
        saved.working_dir,
        saved.code_server_url,
        saved.code_password,
    ];
    let mut at = 0;
    for value in fields {
        let found = html.find(&format!("value=\"{value}\"")).unwrap_or_else(|| {
            panic!("{value:?} is saved and no field on the screen shows it: {html}")
        });
        assert!(
            found > at,
            "{value:?} is on the screen out of order, so two fields are \
                 crossed and what you typed into one is saved as the other"
        );
        at = found;
    }
}

#[test]
fn a_disconnected_screen_offers_to_connect_and_claims_nothing() {
    let html = render_seeded(a_saved_server, settings_view);
    assert!(
        html.contains(">Save &#38; Connect<"),
        "the primary button does not offer to connect: {}",
        head(&html)
    );
    assert!(
        !html.contains("Disconnect"),
        "a disconnected screen offers to disconnect: {html}"
    );
    assert!(
        !html.contains("Connected to"),
        "a disconnected screen names an agent it is not talking to: {html}"
    );
    assert!(
        !html.contains("error-box"),
        "nothing has failed yet and the screen is showing an error"
    );
}

#[test]
fn a_connected_screen_names_the_agent_and_offers_the_way_off() {
    let html = render_seeded(connected, settings_view);
    assert!(
        html.contains("Connected to goose 1.10"),
        "the screen does not say what it is connected to: {html}"
    );
    assert!(
        html.contains("Disconnect"),
        "a connected screen offers no way to disconnect: {html}"
    );
    assert!(
        html.contains(">Reconnect<"),
        "the primary button still offers to connect something already \
             connected: {html}"
    );
}

#[test]
fn a_connection_in_flight_disables_both_buttons() {
    let html = render_seeded(connecting, settings_view);
    assert!(
        html.contains("Connecting…"),
        "the button says nothing while the handshake is out: {html}"
    );
    assert_eq!(
        html.matches("disabled").count(),
        2,
        "both buttons should be disabled while a connection is in flight, \
             or a second press starts a second handshake: {html}"
    );
}

#[test]
fn a_failed_connection_puts_the_servers_own_words_on_screen() {
    let html = render_seeded(refused, settings_view);
    assert!(
        html.contains("handshake failed: HTTP 401 Unauthorized"),
        "the reason the connection failed never reached the reader: {html}"
    );
    assert!(
        html.contains("error-box"),
        "the failure is on screen as ordinary prose: {html}"
    );
}

#[test]
fn the_tailscale_hint_names_the_machine_the_reader_is_holding() {
    let html = render_seeded(a_saved_server, settings_view);
    assert!(
        html.contains("Tailscale app enabled on this phone."),
        "missing phone hint: {html}"
    );
}

#[test]
fn the_screen_is_named_once() {
    let html = render_seeded(a_saved_server, settings_view);
    assert!(
        html.contains(r#"<h1 class="title ellipsis">Settings</h1>"#),
        "the header is not showing the one name this screen has: {}",
        head(&html)
    );
}

#[test]
fn what_is_typed_is_what_is_saved_and_it_is_saved_trimmed() {
    let mut screen = Mounted::mount(a_saved_server, settings_view);
    let server = screen.serve(a_goose_with_one_chat);
    let code = crate::support::code_manager(screen.runtime());
    screen.type_into(
        "https://goose-box.tailnet-name.ts.net",
        &format!("  {}  ", server.base_url),
    );
    screen.type_into("GOOSE_SERVER__SECRET_KEY value", "  typed-secret\n");
    screen.type_into("AA:BB:CC:…", "   ");
    screen.type_into("/home/you/projects", "  /srv/work  ");
    screen.type_into(
        "https://brain.tailnet-name.ts.net:4300",
        &format!("  {}  ", code.base_url),
    );
    screen.type_into("OPENCODE_SERVER_PASSWORD value", " typed-code-password ");

    press_connect(&mut screen);
    screen.settle();

    let stored = screen.with(|ctx| ctx.settings.peek().clone());
    for (field, got, want) in [
        (
            "the server URL",
            stored.server_url,
            server.base_url.as_str(),
        ),
        ("the secret key", stored.secret_key, "typed-secret"),
        ("the fingerprint", stored.fingerprint, ""),
        ("the working directory", stored.working_dir, "/srv/work"),
        (
            "the code server URL",
            stored.code_server_url,
            code.base_url.as_str(),
        ),
        (
            "the code password",
            stored.code_password,
            "typed-code-password",
        ),
    ] {
        assert!(
            got == want,
            "{field} was saved as something else, so a field is bound to \
                 the wrong signal or the value was stored untrimmed"
        );
    }
}

#[test]
fn a_connection_that_fails_stays_on_the_screen_that_can_fix_it() {
    let mut screen = Mounted::mount(a_saved_server, settings_view);
    screen.type_into("https://goose-box.tailnet-name.ts.net", NOWHERE);
    press_connect(&mut screen);
    screen.settle();

    screen.with(|ctx| {
        let ConnState::Failed(reason) = &*ctx.conn.peek() else {
            panic!("a refused connection did not end as a failure");
        };
        assert!(
            !reason.contains("fingerprint"),
            "the connection was refused by the app's own validation rather \
                 than by the machine at the other end: {reason}"
        );
        assert!(
            matches!(*ctx.screen.peek(), Screen::Settings),
            "the app left for the chats list on a connection that never \
                 happened"
        );
    });
    assert!(
        screen.html().contains("error-box"),
        "the failure is not on the screen: {}",
        head(&screen.html())
    );
}

#[test]
fn save_and_connect_uses_what_was_typed_and_ends_on_the_chats_list() {
    let mut screen = Mounted::mount(a_saved_server, settings_view);
    let server = screen.serve(a_goose_with_one_chat);
    screen.type_into("https://goose-box.tailnet-name.ts.net", &server.base_url);
    screen.type_into("AA:BB:CC:…", "");

    press_connect(&mut screen);
    screen.settle();

    screen.with(|ctx| {
        assert!(
            matches!(*ctx.conn.peek(), ConnState::Connected { .. }),
            "the typed server was never reached, so the field the button \
                 reads is not the field that was typed into"
        );
        assert!(
            matches!(*ctx.screen.peek(), Screen::Sessions),
            "the connection was made and the reader was left on Settings"
        );
    });
    assert_eq!(
        server.count("session/list"),
        1,
        "connecting landed on a Chats screen nothing had fetched: {:?}",
        server.methods()
    );
}

#[test]
fn a_reachable_server_that_takes_the_secret_is_reported_as_both() {
    let mut screen = Mounted::mount(a_saved_server, settings_view);
    let probe = serve_probe(&screen, 406, Duration::ZERO);
    screen.type_into("https://goose-box.tailnet-name.ts.net", &probe.base_url);
    screen.type_into("AA:BB:CC:…", "");
    screen.type_into("GOOSE_SERVER__SECRET_KEY value", "typed-secret");

    press_test(&mut screen);
    screen.settle();

    assert_eq!(
        screen.with(|ctx| ctx.toast.peek().clone()),
        Some("Server reachable, secret accepted ✓".to_owned()),
        "a server that accepted the secret was not reported as accepting it"
    );
    assert_eq!(
        probe.secret_for("/acp"),
        Some("typed-secret".to_owned()),
        "the secret in the field is not the secret the probe sent, so a \
             pass here says nothing about the key that will be used"
    );
}

#[test]
fn a_rejected_secret_is_not_reported_as_an_unreachable_server() {
    let mut screen = Mounted::mount(a_saved_server, settings_view);
    let probe = serve_probe(&screen, 401, Duration::ZERO);
    screen.type_into("https://goose-box.tailnet-name.ts.net", &probe.base_url);
    screen.type_into("AA:BB:CC:…", "");

    press_test(&mut screen);
    screen.settle();

    let toast = screen
        .with(|ctx| ctx.toast.peek().clone())
        .unwrap_or_default();
    assert!(
        toast.contains("the secret key was rejected"),
        "a 401 was not reported as a rejected key: {toast}"
    );
    assert!(
        !toast.contains("Unreachable"),
        "a server that answered was reported as unreachable: {toast}"
    );
}

#[test]
fn a_server_that_is_not_there_is_reported_with_what_went_wrong() {
    let mut screen = Mounted::mount(a_saved_server, settings_view);
    screen.type_into("https://goose-box.tailnet-name.ts.net", NOWHERE);

    press_test(&mut screen);
    screen.settle();

    let toast = screen
        .with(|ctx| ctx.toast.peek().clone())
        .unwrap_or_default();
    assert!(
        toast.starts_with("Unreachable:"),
        "a refused connection was not reported as unreachable: {toast}"
    );
    assert!(
        toast.len() > "Unreachable:".len() + 1,
        "the reason was dropped, so the reader is told it failed and not \
             what failed: {toast}"
    );
}

#[test]
fn the_test_button_says_it_is_working_and_will_not_be_pressed_twice() {
    let mut screen = Mounted::mount(a_saved_server, settings_view);
    let probe = serve_probe(&screen, 406, Duration::from_millis(400));
    screen.type_into("https://goose-box.tailnet-name.ts.net", &probe.base_url);
    screen.type_into("AA:BB:CC:…", "");

    press_test(&mut screen);
    screen.settle_for(5);
    let mid = screen.html();
    assert!(
        mid.contains("Testing…"),
        "the button is idle while a probe is out: {}",
        head(&mid)
    );
    assert!(
        mid.contains("disabled"),
        "the button can be pressed again while its own probe is still \
             out: {}",
        head(&mid)
    );

    screen.settle_for(120);
    let after = screen.html();
    assert!(
        after.contains("Test connection"),
        "the button never came back, so one slow probe disables it for \
             good: {}",
        head(&after)
    );
}

#[test]
fn a_running_turn_is_asked_about_before_the_reconnect_throws_it_away() {
    let mut screen = Mounted::mount(connected_with_a_turn_running, settings_view);
    screen.type_into("https://goose-box.tailnet-name.ts.net", NOWHERE);
    screen.press("Reconnect");

    let html = screen.html();
    assert!(
        html.contains("A turn is still running"),
        "a reconnect went through under a running turn with no question \
             in between: {}",
        head(&html)
    );
    assert!(
        html.contains("Your message stays in the chat; the reply does not."),
        "the question does not say what is lost: {html}"
    );
    screen.settle();
    screen.with(|ctx| {
        assert!(
            matches!(*ctx.conn.peek(), ConnState::Connected { .. }),
            "the connection was torn down by the question about tearing \
                 it down"
        );
    });

    screen.press("Reconnect anyway");
    screen.settle();
    assert!(
        !screen.html().contains("A turn is still running"),
        "the question stayed up after it was answered"
    );
    screen.with(|ctx| {
        assert!(
            matches!(*ctx.conn.peek(), ConnState::Failed(_)),
            "answering the question did not reconnect, so the only way \
                 past it is to lose the turn for nothing"
        );
    });
}

#[test]
fn declining_the_reconnect_leaves_the_connection_alone() {
    let mut screen = Mounted::mount(connected_with_a_turn_running, settings_view);
    screen.press("Reconnect");
    assert!(
        screen.html().contains("A turn is still running"),
        "the question never opened, so there is nothing to decline"
    );

    screen.press("Cancel");
    screen.settle();

    assert!(
        !screen.html().contains("A turn is still running"),
        "Cancel left the question on screen"
    );
    screen.with(|ctx| {
        assert!(
            matches!(*ctx.conn.peek(), ConnState::Connected { .. }),
            "declining the reconnect reconnected anyway"
        );
        assert!(
            *ctx.want_connected.peek(),
            "declining the reconnect gave up on the connection"
        );
    });
}

#[test]
fn a_reconnect_with_nothing_running_asks_nothing() {
    let mut screen = Mounted::mount(connected_and_wanted, settings_view);
    screen.type_into("https://goose-box.tailnet-name.ts.net", NOWHERE);
    screen.press("Reconnect");

    assert!(
        !screen.html().contains("A turn is still running"),
        "a reconnect with no turn running asked about a turn"
    );
    screen.settle();
    screen.with(|ctx| {
        assert!(
            matches!(*ctx.conn.peek(), ConnState::Failed(_)),
            "the reconnect never left"
        );
    });
}

#[test]
fn exactly_one_control_gives_up_the_connection() {
    fn gave_up(ctx: &AppCtx) -> bool {
        !*ctx.want_connected.peek()
    }
    assert_eq!(
        taps_that(connected_and_wanted, settings_view, gave_up),
        1,
        "either nothing on the settings screen disconnects, or something \
             else does it by accident"
    );
    assert_eq!(
        every_element(wanted_but_not_connected, settings_view, gave_up).count(),
        0,
        "a screen with no connection to give up still has a control that \
             gives one up"
    );
}

type Requests = Arc<Mutex<Vec<(String, Option<String>)>>>;

struct HttpProbe {
    base_url: String,
    requests: Requests,
}

impl HttpProbe {
    fn secret_for(&self, path: &str) -> Option<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .find(|(target, _)| target == path)
            .and_then(|(_, secret)| secret.clone())
    }
}

fn serve_probe(screen: &Mounted, acp_status: u16, delay: Duration) -> HttpProbe {
    let rt = screen.runtime();
    let listener = rt.block_on(async { TcpListener::bind("127.0.0.1:0").await.unwrap() });
    let port = listener.local_addr().unwrap().port();
    let requests: Requests = Arc::default();
    let log = Arc::clone(&requests);
    rt.spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let log = Arc::clone(&log);
            tokio::spawn(async move {
                let mut buf = [0_u8; 2048];
                let Ok(read) = socket.read(&mut buf).await else {
                    return;
                };
                let request = String::from_utf8_lossy(&buf[..read]).to_string();
                let path = request
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or_default()
                    .to_owned();
                let secret = request.lines().find_map(|line| {
                    line.strip_prefix("x-secret-key: ")
                        .or_else(|| line.strip_prefix("X-Secret-Key: "))
                        .map(str::to_owned)
                });
                let status = if path == "/status" { 200 } else { acp_status };
                log.lock().unwrap().push((path, secret));
                tokio::time::sleep(delay).await;
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                );
                let _ = socket.write_all(reply.as_bytes()).await;
            });
        }
    });
    HttpProbe {
        base_url: format!("http://127.0.0.1:{port}"),
        requests,
    }
}

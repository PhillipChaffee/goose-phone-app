use dioxus::dioxus_core::{spawn_forever, Task};
use dioxus::prelude::*;
use goose_acp_client::{probe_with_fingerprint, ProbeOutcome};

use crate::nav::Crumb;
use crate::shell::{this_device, Shell};
use crate::state::ownership::{AccountChoice, Backend, RequestId};
use crate::state::{
    connect_config, disconnect, establish_with_settings, refresh_sessions, show_toast, use_app_ctx,
    ConnState, Screen, Settings, Tab,
};
use crate::views::chrome::TopBar;
use crate::views::Confirm;

/// What this screen is called, once.
///
/// Read by two things that are never on screen together: this view's own
/// header, and — on the desktop — the window's bar, which takes the heading
/// out of the pane and paints it in `.shell-chrome` instead
/// (`src/shell/desktop/mod.rs`). One expression, so the window and the pane cannot
/// end up calling the same screen two different things.
pub(crate) fn crumb() -> Crumb {
    Crumb::plain("Settings")
}

// The same choice can be made twice while the first connection is pending.
// Tag it with the revision that selected it, independent of later field edits.
type Selection = Option<(RequestId, AccountChoice)>;

fn account_choice(selection: Selection) -> AccountChoice {
    selection.map_or(AccountChoice::Reconnect, |(_, choice)| choice)
}

fn consume_selection(mut pending: Signal<Selection>, submitted: Selection) {
    if submitted.is_some()
        && pending
            .try_peek()
            .is_ok_and(|current| *current == submitted)
    {
        pending.set(None);
    }
}

/// A selection belongs to this form until its connection succeeds. Each
/// service has an independent choice, even when both use the same host.
#[component]
fn AccountPicker(
    service: &'static str,
    accounts: Vec<(u64, bool)>,
    choice: AccountChoice,
    on_select: EventHandler<AccountChoice>,
) -> Element {
    let mut expanded = use_signal(|| false);
    let Some(&(current, _)) = accounts.iter().find(|(_, selected)| *selected) else {
        return rsx! {};
    };
    let selected = match choice {
        AccountChoice::Reconnect => Some(current),
        AccountChoice::Saved(number) => Some(number),
        AccountChoice::New => None,
    };
    let mut choose = move |choice| {
        expanded.set(false);
        on_select.call(choice);
    };
    rsx! {
        div { class: "btn-row",
            button {
                class: "btn secondary",
                aria_label: "Use a different account for {service}",
                aria_expanded: "{expanded}",
                onclick: move |_| expanded.toggle(),
                "Use a different account"
            }
        }
        if expanded() {
            p { class: "hint",
                "Choose a saved account for this server, or start fresh. Connect to apply the change."
            }
            div { class: "btn-row", role: "group", aria_label: "{service} accounts",
                for (number, _) in accounts {
                    button {
                        key: "{number}",
                        class: "btn secondary",
                        aria_pressed: (selected == Some(number)).to_string(),
                        onclick: move |_| choose(AccountChoice::Saved(number)),
                        "Local account {number}"
                    }
                }
                button {
                    class: "btn secondary",
                    aria_pressed: selected.is_none().to_string(),
                    onclick: move |_| choose(AccountChoice::New),
                    "New account"
                }
            }
        }
        p { class: "hint", aria_live: "polite",
            if let Some(number) = selected {
                "Local account {number}"
            } else {
                "New account"
            }
        }
    }
}

// The machine the Tailscale client has to be running on is named by
// `crate::shell::this_device`, which is where the local `tailscale_host` this
// screen used to carry went when #161 found nine more sentences that need the
// same noun. The reasoning is written there; the part that is this screen's
// own is why it matters here at all. This is the one screen a reader arrives at
// *because* the connection is not working, and being told to check an app on a
// device they are not holding is advice that cannot be followed.

#[component]
pub fn SettingsView() -> Element {
    let ctx = use_app_ctx();
    let saved = (ctx.settings)();

    // Local drafts so typing doesn't hammer persistent storage.
    let server_url = use_signal(|| saved.server_url.clone());
    let secret_key = use_signal(|| saved.secret_key.clone());
    let fingerprint = use_signal(|| saved.fingerprint.clone());
    let working_dir = use_signal(|| saved.working_dir.clone());
    let code_server_url = use_signal(|| saved.code_server_url.clone());
    let code_password = use_signal(|| saved.code_password.clone());
    let mut goose_account = use_signal(|| None::<(RequestId, AccountChoice)>);
    let mut code_account = use_signal(|| None::<(RequestId, AccountChoice)>);
    let revision = use_signal(RequestId::default);
    let advance = move || {
        let next = revision.peek().next();
        revision.clone().set(next);
        next
    };
    // A probe belongs to the form that launched it. Editing even one field
    // retires the result, including when the original text is typed again.
    let probe = use_signal(|| None::<Task>);
    let testing = probe.read().is_some();
    let cancel_probe = move || {
        let pending = *probe.peek();
        if let Some(task) = pending {
            task.cancel();
            probe.clone().set(None);
        }
    };
    let edit = move |mut field: Signal<String>, value: String| {
        cancel_probe();
        advance();
        field.set(value);
    };

    let edit_endpoint = move |field: Signal<String>,
                              value: String,
                              mut choice: Signal<Selection>,
                              mut credential: Signal<String>| {
        // A credential must not follow a URL edit to another server. The
        // optional pin comes after the key in first-time pairing, but changing
        // it also invalidates an explicit local account choice.
        if field.peek().trim() != value.trim() && (field != fingerprint || choice.peek().is_some())
        {
            choice.set(None);
            credential.set(String::new());
        }
        edit(field, value);
    };

    let conn = (ctx.conn)();
    let connected = conn.is_connected();
    let connecting = matches!(conn, ConnState::Connecting);

    let draft = move || Settings {
        server_url: server_url.peek().trim().to_owned(),
        secret_key: secret_key.peek().trim().to_owned(),
        fingerprint: fingerprint.peek().trim().to_owned(),
        working_dir: working_dir.peek().trim().to_owned(),
        code_server_url: code_server_url.peek().trim().to_owned(),
        code_password: code_password.peek().trim().to_owned(),
    };
    let form = draft();
    let goose_accounts = ctx.saved_accounts(Backend::Goose, &form);
    let code_accounts = ctx.saved_accounts(Backend::Code, &form);

    // While B is connecting the saved fields still describe A. Submitting
    // A again must supersede B even though those fields compare equal.
    let update_code = move |candidate: &Settings| {
        let active = ctx.settings.peek();
        code_account.peek().is_some()
            || matches!(*ctx.code_conn.peek(), ConnState::Connecting)
            || candidate.code_server_url != active.code_server_url
            || candidate.code_password != active.code_password
    };
    let code_only = move |candidate: &Settings| {
        let active = ctx.settings.peek();
        // A refused change blocks automatic Code retries. Explicitly
        // submitting the saved manager again is the way out of that state.
        let retry_code = !candidate.code_server_url.is_empty()
            && (candidate.server_url.is_empty() || crate::code::needs_code_settings(&ctx));
        goose_account.peek().is_none()
            && candidate.same_goose_login(&active)
            && candidate.working_dir == active.working_dir
            && (update_code(candidate) || retry_code)
    };
    let connect_now = move || {
        cancel_probe();
        let candidate = draft();
        let submitted = advance();
        // The connection outlives Settings. Navigation belongs to this
        // mounted form and expires on edit, resubmission or departure.
        let current_form = move || {
            revision
                .try_peek()
                .is_ok_and(|current| *current == submitted)
                && *ctx.tab.peek() == Tab::Home
                && *ctx.screen.peek() == Screen::Settings
        };
        let goose_selection = *goose_account.peek();
        let code_selection = *code_account.peek();
        let code_choice = account_choice(code_selection);
        let code_bound = move || consume_selection(code_account, code_selection);
        let only_code = code_only(&candidate);
        let update_code = update_code(&candidate);
        spawn_forever(async move {
            if only_code {
                if crate::code::replace_code(&ctx, &candidate, code_choice, code_bound).await
                    && current_form()
                {
                    (crate::nav::primary(crate::nav::Plane::Code).go_root)(&ctx);
                }
                return;
            }
            if update_code {
                let code = candidate.clone();
                spawn_forever(async move {
                    if !crate::code::replace_code(&ctx, &code, code_choice, code_bound).await
                        && matches!(*ctx.code_conn.peek(), ConnState::Failed(_))
                    {
                        show_toast(&ctx, "Could not connect to Code. Check Settings.");
                    }
                });
            }
            if establish_with_settings(&ctx, candidate, account_choice(goose_selection)).await {
                consume_selection(goose_account, goose_selection);
                if current_form() {
                    let mut screen = ctx.screen;
                    screen.set(Screen::Sessions);
                }
                refresh_sessions(&ctx, false).await;
            }
        });
    };

    // Reconnecting closes the live client first (`state::establish`), which
    // sends a real Close frame — and a Close frame under a running turn
    // destroys that turn's round on the server, prompt and title surviving
    // and nothing else (docs/permission-durability.md section 0). The app
    // cannot undo that afterwards, so it asks first. Only when there is
    // something to lose: with nothing running this button is unchanged.
    let mut confirm_reconnect = use_signal(|| false);
    let running = !ctx.running_sessions.read().is_empty();
    let on_connect = move |_| {
        if running && !code_only(&draft()) {
            confirm_reconnect.set(true);
        } else {
            connect_now();
        }
    };

    let on_test = move |_| {
        let cfg = match connect_config(&draft()) {
            Ok(cfg) => cfg,
            Err(reason) => {
                show_toast(&ctx, reason);
                return;
            }
        };
        let task = spawn(async move {
            let outcome = probe_with_fingerprint(&cfg.base_url, &cfg.secret, cfg.fingerprint).await;
            probe.clone().set(None);
            match outcome {
                ProbeOutcome::Ok => show_toast(&ctx, "Server reachable, secret accepted ✓"),
                ProbeOutcome::AuthFailed => {
                    show_toast(&ctx, "Server reachable, but the secret key was rejected");
                }
                ProbeOutcome::Unreachable(e) => show_toast(&ctx, format!("Unreachable: {e}")),
            }
        });
        probe.clone().set(Some(task));
    };

    rsx! {
        // No `on_back`: Settings is a drawer destination, not a pushed
        // screen, so TopBar gives it the hamburger. The back chevron it
        // replaces rendered only when connected, which left a disconnected
        // user with no way off this screen once the tab bar went away — the
        // component is where that stops being a per-screen decision.
        TopBar { title: crumb().title }
        main { class: "scroll settings",
            section { class: "card",
                h2 { "Server" }
                label { class: "field-label", "Server URL" }
                input {
                    class: "field",
                    r#type: "url",
                    placeholder: "https://goose-box.tailnet-name.ts.net",
                    autocapitalize: "off",
                    autocomplete: "off",
                    spellcheck: "false",
                    value: "{server_url}",
                    oninput: move |e| edit_endpoint(server_url, e.value(), goose_account, secret_key),
                }
                p { class: "hint",
                    "Over Tailscale: use your server's MagicDNS name. With "
                    code { "tailscale serve" }
                    " fronting goose this is an https:// URL; a plain "
                    code { "goose serve" }
                    " on the tailnet is http://host:3284."
                }

                AccountPicker {
                    service: "Goose",
                    accounts: goose_accounts,
                    choice: ctx.account_choice(Backend::Goose, &form, account_choice(goose_account())),
                    on_select: move |choice| {
                        edit(secret_key, String::new());
                        goose_account.set(Some((*revision.peek(), choice)));
                    },
                }
                label { class: "field-label", r#for: "goose-credential", "Secret key" }
                input {
                    class: "field",
                    r#type: "password",
                    id: "goose-credential",
                    placeholder: "GOOSE_SERVER__SECRET_KEY value",
                    autocapitalize: "off",
                    autocomplete: "off",
                    value: "{secret_key}",
                    oninput: move |e| edit(secret_key, e.value()),
                }

                label { class: "field-label", "TLS certificate fingerprint (optional)" }
                input {
                    class: "field",
                    r#type: "text",
                    placeholder: "AA:BB:CC:…",
                    autocapitalize: "off",
                    autocomplete: "off",
                    spellcheck: "false",
                    value: "{fingerprint}",
                    oninput: move |e| edit_endpoint(fingerprint, e.value(), goose_account, secret_key),
                }
                p { class: "hint",
                    "Paste the GOOSED_CERT_FINGERPRINT line goose prints at startup to pin a "
                    "self-signed certificate. Leave empty for real certificates (tailscale serve)."
                }
            }

            section { class: "card",
                h2 { "Agent" }
                label { class: "field-label", "Working directory on the server" }
                input {
                    class: "field",
                    r#type: "text",
                    placeholder: "/home/you/projects",
                    autocapitalize: "off",
                    autocomplete: "off",
                    spellcheck: "false",
                    value: "{working_dir}",
                    oninput: move |e| edit(working_dir, e.value()),
                }
                p { class: "hint",
                    "Absolute path on the goose server; new chats start here."
                }
            }

            section { class: "card",
                h2 { "Code agents" }
                label { class: "field-label", "Code server URL" }
                input {
                    class: "field",
                    r#type: "url",
                    placeholder: "https://brain.tailnet-name.ts.net:4300",
                    autocapitalize: "off",
                    autocomplete: "off",
                    spellcheck: "false",
                    value: "{code_server_url}",
                    oninput: move |e| edit_endpoint(code_server_url, e.value(), code_account, code_password),
                }
                AccountPicker {
                    service: "Code",
                    accounts: code_accounts,
                    choice: ctx.account_choice(Backend::Code, &form, account_choice(code_account())),
                    on_select: move |choice| {
                        edit(code_password, String::new());
                        code_account.set(Some((*revision.peek(), choice)));
                    },
                }
                label { class: "field-label", r#for: "code-credential", "Code server password" }
                input {
                    class: "field",
                    r#type: "password",
                    id: "code-credential",
                    placeholder: "OPENCODE_SERVER_PASSWORD value",
                    autocapitalize: "off",
                    autocomplete: "off",
                    value: "{code_password}",
                    oninput: move |e| edit(code_password, e.value()),
                }
                p { class: "hint",
                    "The code-agent gateway on the brain (docs/setup/70-code-agents.md). "
                    "Save, then open the Code tab — it connects with these."
                }
            }

            if let ConnState::Failed(error) = (ctx.code_conn)() {
                p { class: "error-box", "Code: {error}" }
            }
            if let ConnState::Failed(error) = &conn {
                p { class: "error-box", "{error}" }
            }

            div { class: "btn-row",
                button {
                    class: "btn secondary",
                    disabled: testing || connecting,
                    onclick: on_test,
                    if testing { "Testing…" } else { "Test connection" }
                }
                button {
                    class: "btn primary",
                    disabled: connecting,
                    onclick: on_connect,
                    if connecting { "Connecting…" }
                    else if connected { "Reconnect" }
                    else { "Save & Connect" }
                }
            }
            if connected {
                div { class: "btn-row",
                    button {
                        class: "btn danger-outline",
                        onclick: move |_| {
                            cancel_probe();
                            disconnect(&ctx);
                        },
                        "Disconnect"
                    }
                }
            }

            section { class: "about",
                // The bar shows connection state as a bare dot, so the thing
                // it is connected to gets named here instead.
                if let ConnState::Connected { agent } = &conn {
                    p { class: "about-conn",
                        span { class: "dot on" }
                        " Connected to {agent}"
                    }
                }
                p { "Connects to a remote goose AI agent over its ACP WebSocket API." }
                p { "Reach a private server from anywhere with the Tailscale app enabled on {this_device(Shell::CURRENT)}." }
            }
        }

        if confirm_reconnect() {
            Confirm {
                title: "A turn is still running",
                body: "Reconnecting closes this connection, and goose throws away \
                       whatever the agent was working on. Your message stays in the \
                       chat; the reply does not.",
                confirm_label: "Reconnect anyway",
                danger: true,
                on_cancel: move |()| confirm_reconnect.set(false),
                on_confirm: move |()| {
                    confirm_reconnect.set(false);
                    connect_now();
                },
            }
        }
    }
}

/// The form, filled in and pressed.
///
/// This screen is six fields and four buttons, and until this existed it was
/// measured at 13.70%: `crate::testkit` renders it, and a rendered form is a
/// form nobody has typed into. Everything below the markup — what a keystroke
/// saves, what Save & Connect connects to, what Test connection reports, and
/// the question a reconnect asks while a turn is running — is a closure, and
/// they were 63 of this file's 73 lines.
///
/// It presses on `views::sessions::pressing`, which is the same harness the
/// chats list uses, for a reason that is about this screen in particular: what
/// Save & Connect *does* is leave for the chats list with a live connection
/// behind it, so the two screens share one story and should share the socket
/// that tells it.
///
/// The one thing that is this screen's own is the second server. `probe` is
/// plain HTTP and not the WebSocket — `GET /status` proves the server is up,
/// `GET /acp` returning 406 proves the secret was accepted — so Test
/// connection needs an HTTP listener, and it is the only way to reach the
/// three sentences that button can say.
#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test scaffolding: a socket that will not open has nothing left \
              to assert, so failing loudly there IS the check"
)]
#[expect(
    clippy::significant_drop_tightening,
    reason = "a mounted screen holds the harness's one-at-a-time guard, and it \
              has to hold it until the dom is gone — dropping it at the last \
              assertion is exactly what would let the next test's dom start \
              rendering into the same process-wide storage subscription"
)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use dioxus::prelude::*;
    use serde_json::{json, Value};
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::TcpListener;

    use super::{crumb, this_device, Shell};
    use crate::state::{AppCtx, ConnState, Screen, Settings};
    use crate::testkit::render_seeded;
    use crate::views::sessions::pressing::{every_element, taps_that, Mounted};

    // ---------------------------------------------------------------- seeds

    /// Six values that cannot be mistaken for one another, so a field bound to
    /// the wrong signal shows up as a value in the wrong place rather than as
    /// nothing at all.
    ///
    /// The fingerprint must parse so the unavailable server cases reach
    /// the socket. Plain HTTP fixtures clear it explicitly.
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

    /// Connected, wanting to be, with a turn running somewhere.
    fn connected_with_a_turn_running(ctx: &AppCtx) {
        connected(ctx);
        let (mut want, mut running) = (ctx.want_connected, ctx.running_sessions);
        want.set(true);
        running.write().insert("s-1".to_owned());
    }

    fn connected_and_wanted(ctx: &AppCtx) {
        connected(ctx);
        let mut want = ctx.want_connected;
        want.set(true);
    }

    /// Wanting a connection and not having one: what the app is between a
    /// failed attempt and the next. There is nothing to disconnect from here,
    /// and the screen must not offer to.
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

    /// A goose that answers the one call this screen makes after connecting.
    ///
    /// The `Result` belongs to the harness's `Script` signature rather than to
    /// this goose, which has nothing to refuse.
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

    /// A port nothing is listening on, so a connection attempt is refused
    /// rather than left hanging on a name that has to be resolved first.
    const NOWHERE: &str = "https://127.0.0.1:1";

    fn head(html: &str) -> &str {
        &html[..html.len().min(600)]
    }

    // --------------------------------------------------------- the buttons

    fn press_test(screen: &mut Mounted) {
        screen.press("Test connection");
    }

    fn press_connect(screen: &mut Mounted) {
        screen.press("Save & Connect");
    }

    // ------------------------------------------------------- what it shows

    /// Everything saved is in the field it was saved from.
    ///
    /// Six drafts are initialised from one struct in six lines that differ by a
    /// word, and two of them crossed would put the secret in the fingerprint
    /// box — where it is not a password field, and where saving would send it
    /// to `parse_fingerprint` instead of to the server. So this asserts on the
    /// ORDER as well: the values have to appear down the page in the order the
    /// form asks for them.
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

    /// A disconnected screen offers to connect and claims nothing else. The
    /// Disconnect button and the "Connected to" line are both answers about a
    /// connection that does not exist.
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

    /// The bar shows the connection as a bare dot, so this screen is the one
    /// place the thing on the other end is named — and the way off it lives
    /// here too.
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

    /// A connection in flight has to say so on the button and refuse a second
    /// press. Both buttons: a Test connection fired mid-handshake would put a
    /// second socket on the same server and report about the wrong one.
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

    /// A failed connection prints what the server or the transport actually
    /// said. The alternative — a generic "could not connect" — is the one
    /// screen in the app that can tell you the secret was rejected rather than
    /// that the machine is asleep.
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

    /// The screen is named once, and the header is what shows the name. On the
    /// desktop the window's bar reads the same expression, so a header that
    /// went its own way would put two different names on one screen.
    /// The Tailscale hint names a device, and this screen is shared, so it has
    /// to name the device the reader is actually holding.
    ///
    /// Both arms asserted here rather than through the render, because only one
    /// of them can ever be rendered in a `cargo test`: the host build is
    /// `Shell::Desktop`, so a render-only check would leave the phone's
    /// wording — the one that shipped, and the one `assets/shared.css` states
    /// nothing about — verified by nothing at all. The render half below is
    /// then the other question: that the screen consumes the function rather
    /// than carrying a second, frozen copy of the sentence.
    #[test]
    fn the_tailscale_hint_names_the_machine_the_reader_is_holding() {
        assert_eq!(this_device(Shell::Mobile), "this phone");
        assert_eq!(this_device(Shell::Desktop), "this computer");

        let html = render_seeded(a_saved_server, settings_view);
        assert!(
            html.contains(&format!(
                "Tailscale app enabled on {}.",
                this_device(Shell::CURRENT)
            )),
            "the hint is not the one this shell selects, so the sentence has \
             been frozen somewhere the shell cannot reach it: {html}"
        );
        assert!(
            !html.contains("this phone"),
            "a 1440x860 window is telling the reader they are holding a \
             phone: {html}"
        );
    }

    #[test]
    fn the_screen_is_named_once() {
        assert_eq!(crumb().title, "Settings");
        let html = render_seeded(a_saved_server, settings_view);
        assert!(
            html.contains(&format!(
                "<h1 class=\"title ellipsis\">{}</h1>",
                crumb().title
            )),
            "the header is not showing the one name this screen has: {}",
            head(&html)
        );
    }

    // ------------------------------------------------------------- typing

    /// What is typed is what is saved, trimmed, into the field it was typed
    /// into.
    ///
    /// Six `oninput` closures and one `save` that reads six drafts: a pair
    /// crossed anywhere along that path silently sends the code-server password
    /// as the goose secret. The trimming is not cosmetic either — a URL or a
    /// secret with a pasted trailing newline fails the handshake with an error
    /// about the value, not about the space.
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

        // Field by field rather than one comparison of the whole struct:
        // `Settings` holds two secrets and deliberately does not derive
        // `Debug`, so there is nothing to print a mismatch with — and naming
        // the field is what makes a crossed pair say which pair.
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

    /// A connection that cannot be made leaves the reader on the screen that
    /// can fix it, with the reason on it. Moving to the chats list on a failure
    /// would show an empty list and no way to tell why.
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
            // Named, because a fixture with an unparseable fingerprint in it
            // would fail here BEFORE a socket was opened — and this whole test
            // would pass having proved nothing about a connection at all.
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

    /// Save & Connect connects to what was JUST TYPED, not to what was saved
    /// before it — the drafts are local signals and `save` runs first for
    /// exactly this reason — and it ends on the chats list with the list
    /// fetched.
    ///
    /// The last part is the one a reader would notice: without the
    /// `refresh_sessions` after the screen change, connecting lands on an empty
    /// Chats screen that only a pull-to-refresh fills in.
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

    // ------------------------------------------------------ testing the URL

    /// Test connection is the button that separates "the box is asleep" from
    /// "the secret is wrong", and it can only do that by asking. 406 on
    /// `GET /acp` is goose's documented auth-success signal, and the secret in
    /// the field has to be the one that goes with the request — a test that
    /// passed without it would report a server as reachable using nobody's
    /// credentials.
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

    /// The failure this button exists to tell apart from the other one. A
    /// rejected secret is a server that is up, and saying "unreachable" about
    /// it sends the reader to check the tailnet instead of the key.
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

    /// And the third answer: nothing there at all. It carries the transport's
    /// own words, because "unreachable" on its own does not distinguish a
    /// misspelled host from a machine that is asleep.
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

    /// While the probe is out the button says so and refuses a second press.
    /// Both matter on a phone: the round trip is seconds long over a tailnet,
    /// and a button that looks idle gets pressed again — which is a second
    /// probe whose answer arrives after the first and overwrites it.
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

    // -------------------------------------------------- reconnect, and off

    /// Reconnecting closes the live client, and a Close frame under a running
    /// turn destroys that turn's round on the server — prompt and title
    /// survive, the answer does not, and nothing the app does afterwards can
    /// get it back (`docs/permission-durability.md` section 0). So it asks
    /// first, and asking means NOT connecting yet.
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

    /// The other half: the question can be declined, and declining changes
    /// nothing at all.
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

    /// With nothing running there is nothing to lose, so the same button goes
    /// straight through. The confirm is for the case that has a cost; a
    /// confirm on every reconnect is a confirm nobody reads.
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

    /// Exactly one control gives up the connection, and it is not one of the
    /// two that make one.
    ///
    /// `want_connected` is the flag the app's own reconnect logic reads, so a
    /// Disconnect that closed the socket without clearing it would be undone
    /// by the next reconnect attempt — the button would look like it had done
    /// nothing. Counted rather than named because every word and class on it is
    /// a literal.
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

    // ------------------------------------------- the HTTP server `probe` uses

    /// What each request asked for, and what it carried as its secret.
    type Requests = Arc<Mutex<Vec<(String, Option<String>)>>>;

    struct HttpProbe {
        base_url: String,
        requests: Requests,
    }

    impl HttpProbe {
        /// The `X-Secret-Key` the probe sent with its request for `path`.
        fn secret_for(&self, path: &str) -> Option<String> {
            self.requests
                .lock()
                .unwrap()
                .iter()
                .find(|(target, _)| target == path)
                .and_then(|(_, secret)| secret.clone())
        }
    }

    /// A server that answers `GET /status` with 200 and `GET /acp` with
    /// `acp_status`, after `delay`.
    ///
    /// On the harness's own runtime, which is the same current-thread runtime
    /// the probe it is answering will run on. That works because the wait is a
    /// `tokio::time::sleep` and not a sleeping thread: the harness drives that
    /// runtime in 10 ms slices between renders, and a blocking sleep in here
    /// would stop the client's half from being polled at all — a deadlock
    /// dressed up as a timeout.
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
                    // The reason phrase is not read by anything here, and
                    // `connection: close` is: `probe` makes two requests, and
                    // a kept-alive socket would have the second one waiting on
                    // a task that has already answered and gone.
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
}

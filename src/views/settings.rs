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
mod tests;

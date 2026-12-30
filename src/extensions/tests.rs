use super::*;
use serde_json::{json, Map, Value};

use crate::serverkit::{ok, rpc_error, short, Harness, Reply};

fn entry(tools: Vec<&str>) -> GooseExtensionEntry {
    GooseExtensionEntry {
        extension: GooseExtension::mcp(
            McpServer::Stdio(StdioMcpServer::new("mail-imap", "uvx", Vec::new())),
            Vec::new(),
            "test",
            tools.into_iter().map(str::to_string).collect(),
        ),
        enabled: true,
        config_key: Some("mail-imap".to_string()),
        extra: Map::<String, Value>::new(),
    }
}

#[test]
fn a_transport_is_shown_as_copy_never_as_the_enum() {
    assert_eq!(kind_copy("stdio"), "Local command");
    assert_eq!(kind_copy("http"), "Remote");
    assert_eq!(kind_copy("streamable_http"), "Remote");
    assert_eq!(kind_copy("builtin"), "Built in");
    assert_eq!(kind_copy("platform"), "Built in");
    assert_eq!(kind_copy("carrier_pigeon"), "Extension");
}

#[test]
fn what_the_user_just_asked_for_outranks_the_last_list() {
    assert_eq!(RowState::of(true, false, false), RowState::On);
    assert_eq!(RowState::of(false, false, false), RowState::Off);
    assert_eq!(RowState::of(false, false, true), RowState::Failed);
    assert_eq!(RowState::of(true, true, true), RowState::Busy);
}

#[test]
fn every_state_has_a_word_and_a_dot() {
    for state in [
        RowState::On,
        RowState::Off,
        RowState::Busy,
        RowState::Failed,
    ] {
        assert!(!state.word().is_empty());
        assert!(["dot on", "dot off", "dot busy", "dot err"].contains(&state.dot()));
    }
}

#[test]
fn the_meta_line_is_the_state_then_the_kind() {
    assert_eq!(meta_line(RowState::On, "stdio"), "On · Local command");
    assert_eq!(meta_line(RowState::Off, "http"), "Off · Remote");
    assert_eq!(meta_line(RowState::Failed, "builtin"), "Failed · Built in");
}

#[test]
fn no_allowlist_reads_as_everything() {
    assert_eq!(
        tool_summary(&entry(Vec::new())),
        "every tool this server publishes"
    );
}

#[test]
fn a_long_allowlist_is_summarised_rather_than_listed() {
    assert_eq!(tool_summary(&entry(vec!["one"])), "one");
    assert_eq!(tool_summary(&entry(vec!["a", "b", "c"])), "a, b, c");
    assert_eq!(
        tool_summary(&entry(vec!["a", "b", "c", "d"])),
        "a, b, and 2 more"
    );
}

#[test]
fn a_title_prefers_gooses_display_name_over_a_config_key() {
    let builtin = GooseExtension::Builtin {
        name: "developer".to_string(),
        description: None,
        display_name: Some("Developer".to_string()),
        timeout: None,
        bundled: None,
        available_tools: None,
        extra: Map::new(),
    };
    assert_eq!(title_for(&builtin), "Developer");
    assert_eq!(title_for(&entry(Vec::new()).extension), "Mail imap");
}

#[test]
fn each_screen_dumps_under_a_key_of_its_own() {
    assert_ne!(dump_key(Screen::List), dump_key(Screen::Detail));
    assert_eq!(dump_key(Screen::List), "extensions");
}

#[test]
fn no_catalogue_entry_can_call_everything() {
    for entry in CATALOG.iter() {
        let extension = (entry.build)();
        assert!(
            !extension.available_tools().is_empty(),
            "{} has no tool allowlist, which means every tool",
            entry.id
        );
        assert!(!entry.secrets.is_empty(), "{} asks for nothing", entry.id);
    }
}

const TODOIST: usize = 0;

const TOKEN: &str = "tok-secret-42";

fn faithful_entry(index: usize) -> Value {
    json!({
        "extension": serde_json::to_value((CATALOG[index].build)()).unwrap(),
        "enabled": false,
        "configKey": CATALOG[index].id,
    })
}

fn mangled_entry(index: usize, tools: Option<&[&str]>) -> Value {
    let mut entry = faithful_entry(index);
    let extension = entry["extension"]
        .as_object_mut()
        .expect("an extension serializes as an object");
    match tools {
        Some(tools) => {
            extension.insert("available_tools".to_owned(), json!(tools));
        }
        None => {
            extension.remove("available_tools");
        }
    }
    entry
}

fn happy(method: &str, _params: &Value) -> Reply {
    match short(method) {
        "config/extensions/list" => ok(json!({
            "extensions": [faithful_entry(TODOIST)],
            "warnings": [],
        })),
        "session/new" => ok(json!({ "sessionId": "throwaway-1", "configOptions": [] })),
        _ => ok(json!({})),
    }
}

fn refuses_every_write(_method: &str, _params: &Value) -> Reply {
    rpc_error(-32603, "secrets.yaml is not writable")
}

fn refuses_the_extension(method: &str, params: &Value) -> Reply {
    if short(method) == "config/extensions/add" {
        return rpc_error(-32602, "unsupported extension shape");
    }
    happy(method, params)
}

fn drops_a_tool(method: &str, params: &Value) -> Reply {
    if short(method) == "config/extensions/list" {
        return ok(json!({
            "extensions": [mangled_entry(TODOIST, Some(&["find-tasks"]))],
            "warnings": [],
        }));
    }
    happy(method, params)
}

fn drops_the_allowlist(method: &str, params: &Value) -> Reply {
    if short(method) == "config/extensions/list" {
        return ok(json!({
            "extensions": [mangled_entry(TODOIST, None)],
            "warnings": [],
        }));
    }
    happy(method, params)
}

fn will_not_start(method: &str, params: &Value) -> Reply {
    if short(method) == "session/extensions/add" {
        return rpc_error(-32603, "401 Unauthorized from ai.todoist.net");
    }
    happy(method, params)
}

fn set_enabled_fails(method: &str, params: &Value) -> Reply {
    if short(method) == "config/extensions/set-enabled" {
        return rpc_error(-32602, "no extension has that config key");
    }
    happy(method, params)
}

fn list_breaks(_method: &str, _params: &Value) -> Reply {
    rpc_error(-32603, "config.yaml is unreadable")
}

fn no_extensions_at_all(_method: &str, _params: &Value) -> Reply {
    rpc_error(-32601, "Method not found")
}

fn outcome(h: &Harness) -> (Option<String>, bool, Sheet) {
    h.with(|ctx| {
        (
            ctx.extensions
                .setup
                .peek()
                .as_ref()
                .map(|setup| setup.error.clone()),
            *ctx.extensions.busy.peek(),
            *ctx.extensions.sheet.peek(),
        )
    })
}

fn open_the_sheet(h: &Harness) {
    h.with(|ctx| ctx.extensions.sheet.clone().set(Sheet::Picked(TODOIST)));
}

#[test]
fn the_add_tests_are_pointed_at_todoist() {
    assert_eq!(
        CATALOG[TODOIST].id, "todoist",
        "CATALOG was reordered, so every add test below is now typing a \
         Todoist token into a different service"
    );
}

#[test]
fn a_config_file_problem_reaches_the_screen_beside_the_list_it_shortened() {
    fn warns(_method: &str, _params: &Value) -> Reply {
        ok(json!({
            "extensions": [faithful_entry(TODOIST)],
            "warnings": ["mail-imap: unknown field `timeout_ms`"],
        }))
    }

    let (mut h, _server) = Harness::connected(warns);
    h.drive(|ctx| async move { refresh(&ctx).await });

    h.with(|ctx| {
        let list = ctx.extensions.list.peek();
        assert_eq!(
            list.items
                .iter()
                .map(|e| e.extension.name())
                .collect::<Vec<_>>(),
            ["todoist"],
            "the listed extension never reached the screen"
        );
        assert!(
            !list.loading(),
            "the list is still spinning after it landed"
        );
        assert_eq!(
            *ctx.extensions.warnings.peek(),
            ["mail-imap: unknown field `timeout_ms`"],
            "goose reported a config file it could not parse and the screen \
             dropped it, so an extension is missing with nothing to say why"
        );
    });
}

#[test]
fn a_refresh_without_a_connection_leaves_the_list_alone() {
    let mut h = Harness::offline();
    h.drive(|ctx| async move { refresh(&ctx).await });
    h.with(|ctx| {
        let list = ctx.extensions.list.peek();
        assert!(!list.loading(), "a disconnected refresh armed a spinner");
        assert!(list.items.is_empty() && list.inline_error.is_none());
    });
    assert_eq!(h.toast(), None, "being offline is not news worth a toast");
}

#[test]
fn a_list_that_fails_with_nothing_behind_it_stays_on_screen() {
    let (mut h, _server) = Harness::connected(list_breaks);
    h.drive(|ctx| async move { refresh(&ctx).await });
    h.with(|ctx| {
        let list = ctx.extensions.list.peek();
        let inline_error = list
            .inline_error
            .clone()
            .expect("the failure was thrown away");
        assert!(
            inline_error.contains("config.yaml is unreadable"),
            "the sticky failure does not say what went wrong: {inline_error}"
        );
        assert!(
            !list.unsupported(),
            "a broken config was reported as a server without the feature, \
             which hides the Retry"
        );
    });
}

#[test]
fn missing_extension_support_marks_list_unsupported_without_inline_error() {
    let (mut h, _server) = Harness::connected(no_extensions_at_all);
    h.drive(|ctx| async move { refresh(&ctx).await });
    h.with(|ctx| {
        let list = ctx.extensions.list.peek();
        assert!(
            list.unsupported(),
            "the screen offers a Retry that cannot work"
        );
        assert_eq!(
            list.inline_error, None,
            "an absent feature is not an error to keep on screen"
        );
    });
}

#[test]
fn a_toggle_is_followed_by_a_re_list_rather_than_believed() {
    let (mut h, server) = Harness::connected(happy);
    h.act(|ctx| set_enabled(ctx, "todoist", false));

    assert_eq!(
        server.methods(),
        ["config/extensions/set-enabled", "config/extensions/list"],
        "the screen either skipped the re-list or ran it before the change"
    );
    assert_eq!(
        server.params("config/extensions/set-enabled", 0),
        json!({ "configKey": "todoist", "enabled": false })
    );
    assert!(
        h.with(|ctx| ctx.extensions.toggle.peek().is_none()),
        "the row is still showing \"Switching…\" after the toggle landed"
    );
}

#[test]
fn a_failed_toggle_marks_the_row_and_not_only_the_toast() {
    let (mut h, server) = Harness::connected(set_enabled_fails);
    h.act(|ctx| set_enabled(ctx, "todoist", true));

    let toggle = h
        .with(|ctx| ctx.extensions.toggle.peek().clone())
        .expect("the failed toggle was forgotten, so the row shows nothing");
    assert_eq!(toggle.key, "todoist");
    assert!(
        toggle.failed,
        "the row went back to a plain dot, so only the toast said anything"
    );
    let toast = h.toast().expect("a failed toggle said nothing at all");
    assert!(
        toast.contains("Could not change todoist"),
        "the toast does not name the extension: {toast}"
    );
    assert_eq!(
        server.count("config/extensions/list"),
        1,
        "a failed toggle still has to re-list: what the row shows now is \
         whatever the server still holds"
    );
}

#[test]
fn an_add_stores_the_secret_first_and_never_goes_live_unverified() {
    let (mut h, server) = Harness::connected(happy);
    h.set_working_dir("/srv/goose");
    open_the_sheet(&h);
    h.act(|ctx| add_from_catalog(ctx, TODOIST, vec![TOKEN.to_owned()]));

    assert_eq!(
        server.methods(),
        [
            "config/upsert",
            "config/extensions/add",
            "config/extensions/list",
            "config/extensions/set-enabled",
            "session/new",
            "session/extensions/add",
            "session/delete",
            "config/extensions/list",
        ],
        "the add did not happen in the order the failing-closed rules require"
    );
    assert_eq!(
        server.params("config/extensions/add", 0)["enabled"],
        json!(false),
        "the extension was added ENABLED, so it was live and unrestricted \
         for the length of the read-back"
    );
    assert_eq!(
        server.params("config/extensions/set-enabled", 0),
        json!({ "configKey": "todoist", "enabled": true })
    );
    assert_eq!(
        server.params("session/new", 0)["cwd"],
        json!("/srv/goose"),
        "the throwaway handshake session was rooted somewhere else"
    );

    let (inline_error, busy, sheet) = outcome(&h);
    assert_eq!(inline_error, None, "a clean add still reported a failure");
    assert!(
        !busy,
        "the sheet is still showing a spinner after a clean add"
    );
    assert!(
        matches!(sheet, Sheet::Closed),
        "the add finished and the catalogue sheet stayed over the list"
    );
    let toast = h.toast().expect("a finished add said nothing");
    assert!(
        toast.contains("Todoist connected"),
        "the toast does not name the service: {toast}"
    );
}

#[test]
fn the_typed_credential_reaches_one_frame_and_no_persisted_state() {
    let (mut h, server) = Harness::connected(happy);
    h.set_working_dir("/srv/goose");
    h.act(|ctx| add_from_catalog(ctx, TODOIST, vec![TOKEN.to_owned()]));

    assert_eq!(
        server.params("config/upsert", 0),
        json!({ "key": "TODOIST_API_KEY", "value": TOKEN, "isSecret": true }),
        "a secret written without `isSecret` lands in plaintext config.yaml"
    );
    let frames = server.frames().to_string();
    assert_eq!(
        frames.matches(TOKEN).count(),
        1,
        "the token crossed the wire more than once — everything after the \
         upsert must travel as the NAME of a stored secret: {frames}"
    );
    assert!(
        !frames.contains("Bearer tok-secret-42"),
        "the token was substituted into the header instead of being left as \
         ${{TODOIST_API_KEY}} for goose to expand: {frames}"
    );

    let settings = h.with(|ctx| serde_json::to_string(&*ctx.settings.peek()).unwrap());
    assert!(
        !settings.contains(TOKEN),
        "the credential was written into persisted settings: {settings}"
    );
}

#[test]
fn an_allowlist_that_did_not_stick_never_switches_the_extension_on() {
    let cases: [(crate::serverkit::Script, &str); 2] = [
        (drops_the_allowlist, "NO tool allowlist"),
        (drops_a_tool, "different tool allowlist"),
    ];
    for (script, expected) in cases {
        let (mut h, server) = Harness::connected(script);
        h.set_working_dir("/srv/goose");
        open_the_sheet(&h);
        h.act(|ctx| add_from_catalog(ctx, TODOIST, vec![TOKEN.to_owned()]));

        assert_eq!(
            server.count("config/extensions/set-enabled"),
            0,
            "an extension whose allowlist did not survive was switched ON"
        );
        assert_eq!(
            server.count("session/extensions/add"),
            0,
            "an unverified extension was started in a session anyway"
        );

        let (inline_error, busy, sheet) = outcome(&h);
        let inline_error = inline_error.expect("the allowlist failure was never reported");
        assert!(
            inline_error.contains(expected),
            "the report does not say what came back: {inline_error}"
        );
        assert!(
            inline_error.contains("switched off on the server and was never started"),
            "the report leaves the user thinking the extension may be live: \
             {inline_error}"
        );
        assert!(
            !busy,
            "the sheet is stuck showing a spinner after a failure"
        );
        assert!(
            matches!(sheet, Sheet::Picked(TODOIST)),
            "the sheet closed over a failure, so the report is on a screen \
             the user was just navigated away from"
        );
    }
}

#[test]
fn the_report_outlives_the_refresh_that_follows_it() {
    let (mut h, server) = Harness::connected(drops_a_tool);
    h.act(|ctx| add_from_catalog(ctx, TODOIST, vec![TOKEN.to_owned()]));
    assert!(
        server.count("config/extensions/list") >= 2,
        "the failure path skipped the re-list, so the screen still shows \
         the list from before the add"
    );
    assert!(
        outcome(&h).0.is_some(),
        "the re-list cleared the failure it was supposed to follow"
    );
}

#[test]
fn an_extension_goose_refuses_is_reported_as_itself() {
    let (mut h, server) = Harness::connected(refuses_the_extension);
    open_the_sheet(&h);
    h.act(|ctx| add_from_catalog(ctx, TODOIST, vec![TOKEN.to_owned()]));

    assert_eq!(
        server.methods(),
        [
            "config/upsert",
            "config/extensions/add",
            "config/extensions/list"
        ],
        "the add was rejected and the screen carried on anyway"
    );
    let (inline_error, busy, sheet) = outcome(&h);
    let inline_error = inline_error.expect("goose refused the extension and nothing said so");
    assert!(
        inline_error.contains("Could not add Todoist"),
        "the report does not name the service in the words the catalogue              uses: {inline_error}"
    );
    assert!(
        !inline_error.contains("never started"),
        "a rejected add borrowed the verification failure's sentence, which              claims something is on the server: {inline_error}"
    );
    assert!(!busy, "the sheet is stuck showing a spinner");
    assert!(
        matches!(sheet, Sheet::Picked(TODOIST)),
        "the sheet closed over the failure it was supposed to show"
    );
}

#[test]
fn a_credential_that_would_not_store_stops_the_add_before_it_starts() {
    let (mut h, server) = Harness::connected(refuses_every_write);
    h.act(|ctx| add_from_catalog(ctx, TODOIST, vec![TOKEN.to_owned()]));

    assert_eq!(
        server.methods(),
        ["config/upsert", "config/extensions/list"],
        "the extension was configured anyway, with no credential behind it"
    );
    let (inline_error, busy, _) = outcome(&h);
    let inline_error = inline_error.expect("the store failure was never reported");
    assert!(
        inline_error.contains("Could not store TODOIST_API_KEY"),
        "the report does not name the credential that failed: {inline_error}"
    );
    assert!(!busy, "the sheet is stuck showing a spinner");
}

#[test]
fn an_extension_that_will_not_start_is_reported_as_a_credential_problem() {
    let (mut h, server) = Harness::connected(will_not_start);
    h.set_working_dir("/srv/goose");
    open_the_sheet(&h);
    h.act(|ctx| add_from_catalog(ctx, TODOIST, vec![TOKEN.to_owned()]));

    let (inline_error, busy, sheet) = outcome(&h);
    let inline_error = inline_error.expect("a mistyped credential reported nothing");
    assert!(
        inline_error.contains("would not start"),
        "the report does not say the handshake failed: {inline_error}"
    );
    assert!(
        inline_error.contains("Re-enter it above"),
        "the report says what broke but not what to do: {inline_error}"
    );
    assert!(!busy);
    assert!(
        matches!(sheet, Sheet::Picked(TODOIST)),
        "the sheet closed, so there is no field left to re-enter the \
         credential into"
    );
    assert_eq!(
        server.count("session/delete"),
        1,
        "the throwaway handshake session was left behind on the server"
    );
    assert_eq!(h.toast(), None, "a failed add still toasted \"connected\"");
}

#[test]
fn an_open_chat_is_borrowed_for_the_handshake_rather_than_a_new_session() {
    let (mut h, server) = Harness::connected(happy);
    h.set_working_dir("/srv/goose");
    h.with(|ctx| {
        ctx.chats.chat.clone().set(crate::state::ChatState {
            session_id: Some("s-live".to_owned()),
            ..crate::state::ChatState::default()
        });
    });
    h.act(|ctx| add_from_catalog(ctx, TODOIST, vec![TOKEN.to_owned()]));

    assert_eq!(
        server.count("session/new"),
        0,
        "a throwaway session was created while a chat was already open"
    );
    assert_eq!(
        server.count("session/delete"),
        0,
        "the handshake deleted the user's own open session"
    );
    assert_eq!(
        server.params("session/extensions/add", 0)["sessionId"],
        json!("s-live")
    );
}

#[test]
fn a_working_directory_that_is_not_a_path_still_gets_a_handshake() {
    let (mut h, server) = Harness::connected(happy);
    h.set_working_dir("work/pilot");
    h.act(|ctx| add_from_catalog(ctx, TODOIST, vec![TOKEN.to_owned()]));

    assert_eq!(
        server.params("session/new", 0)["cwd"],
        json!("/"),
        "a relative working directory was sent as the session's cwd, which \
         goose refuses — so the credential would never be checked"
    );
    assert_eq!(
        server.count("session/extensions/add"),
        1,
        "the handshake was skipped because Settings was half filled in"
    );
}

#[test]
fn the_handshake_root_is_the_configured_directory_or_slash() {
    let h = Harness::offline();
    for (configured, expected) in [
        ("/srv/goose", "/srv/goose"),
        ("  /srv/goose  ", "/srv/goose"),
        ("", "/"),
        ("   ", "/"),
        ("work/pilot", "/"),
        ("~/work", "/"),
    ] {
        h.set_working_dir(configured);
        assert_eq!(
            h.with(handshake_cwd),
            expected,
            "a working directory of {configured:?} was rooted wrongly"
        );
    }
}

#[test]
fn an_index_off_the_end_of_the_catalogue_sends_nothing() {
    let (mut h, server) = Harness::connected(happy);
    h.act(|ctx| add_from_catalog(ctx, CATALOG.len(), vec![TOKEN.to_owned()]));
    let attempted = server.methods();
    assert!(
        attempted.is_empty(),
        "an out-of-range catalogue index still talked to the server:              {attempted:?}"
    );
    assert!(
        !outcome(&h).1,
        "an add that never started left the sheet showing a spinner"
    );
}

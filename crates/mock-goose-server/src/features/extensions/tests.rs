use std::sync::Arc;

use goose_acp_client::{GooseExtension, McpServer, StdioMcpServer};
use tokio::sync::mpsc;

use super::*;
use crate::state::SessionData;

/// Call the handler the way [`super::super::dispatch`] would, asserting on
/// the way past that the method is one this feature owns — a `None` here
/// is a routing bug, and saying so beats a confusing unwrap downstream.
fn call(method: &str, params: &Value, state: &Shared) -> Result<Value, (i64, String)> {
    let (out, _rx) = mpsc::unbounded_channel();
    handle(method, params, state, &out).expect("the extension handler owns this method")
}

fn mail() -> GooseExtension {
    GooseExtension::mcp(
        McpServer::Stdio(StdioMcpServer::new(
            "mail-imap",
            "uvx",
            vec!["stdio".into()],
        )),
        vec!["MCP_EMAIL_SERVER_PASSWORD".into()],
        "IMAP mail",
        vec!["list_mailboxes".into(), "get_emails_content".into()],
    )
}

fn add_mail(state: &Shared, extension: &Value) -> Result<Value, (i64, String)> {
    call(
        "_goose/unstable/config/extensions/add",
        &json!({"extension": extension, "enabled": true}),
        state,
    )
}

/// A live session for the handshake to run in, as `session/new` would
/// have left behind.
fn open_session(state: &Shared, sid: &str) {
    state
        .lock()
        .unwrap()
        .sessions
        .insert(sid.to_string(), SessionData::default());
}

fn listed(state: &Shared) -> Value {
    call(
        "_goose/unstable/config/extensions/list",
        &Value::Null,
        state,
    )
    .unwrap()
}

#[test]
fn a_snake_case_allowlist_is_kept() {
    let state: Shared = Arc::default();
    add_mail(&state, &serde_json::to_value(mail()).unwrap()).unwrap();

    let rows = listed(&state);
    assert_eq!(rows["extensions"][0]["configKey"], json!("mail-imap"));
    assert_eq!(rows["extensions"][0]["enabled"], json!(true));
    assert_eq!(
        rows["extensions"][0]["extension"]["available_tools"],
        json!(["list_mailboxes", "get_emails_content"])
    );
}

#[test]
fn a_camel_case_allowlist_is_dropped_exactly_as_goose_drops_it() {
    let state: Shared = Arc::default();
    let mut extension = serde_json::to_value(mail()).unwrap();
    let obj = extension.as_object_mut().unwrap();
    let tools = obj.remove("available_tools").unwrap();
    obj.insert("availableTools".to_string(), tools);

    add_mail(&state, &extension).unwrap();

    let rows = listed(&state);
    let stored = &rows["extensions"][0]["extension"];
    assert!(
        stored.get("available_tools").is_none(),
        "the camelCase spelling must not become an allowlist: {stored}"
    );
}

/// A credential is proved by starting the extension, never by reading the
/// value back — so a missing secret has to be an error here.
#[test]
fn a_session_add_fails_until_the_secret_is_stored() {
    let state: Shared = Arc::default();
    open_session(&state, "20260821_1");
    let extension = serde_json::to_value(mail()).unwrap();
    let params = json!({"sessionId": "20260821_1", "extension": extension});

    let err = call("_goose/unstable/session/extensions/add", &params, &state).unwrap_err();
    assert!(
        err.1.contains("MCP_EMAIL_SERVER_PASSWORD"),
        "got: {}",
        err.1
    );

    call(
        "_goose/unstable/config/upsert",
        &json!({"key": "MCP_EMAIL_SERVER_PASSWORD", "value": "pw", "isSecret": true}),
        &state,
    )
    .unwrap();
    call("_goose/unstable/session/extensions/add", &params, &state).unwrap();
}

/// goose logs "Secret value is not a string; skipping" for a value that
/// arrived as a number — an app password of all digits is the realistic
/// case — and then starts the extension with no credential at all.
#[test]
fn a_non_string_secret_is_skipped_and_the_extension_will_not_start() {
    let state: Shared = Arc::default();
    open_session(&state, "s");
    call(
        "_goose/unstable/config/upsert",
        &json!({"key": "MCP_EMAIL_SERVER_PASSWORD", "value": 12_345_678, "isSecret": true}),
        &state,
    )
    .unwrap();

    let err = call(
        "_goose/unstable/session/extensions/add",
        &json!({"sessionId": "s", "extension": serde_json::to_value(mail()).unwrap()}),
        &state,
    )
    .unwrap_err();
    assert!(err.1.contains("missing env"), "got: {}", err.1);
}

/// The handshake is worth nothing without a session to run it in, so an
/// unknown session id must not look like a passing credential check.
#[test]
fn a_session_add_needs_a_live_session() {
    let state: Shared = Arc::default();
    let err = call(
        "_goose/unstable/session/extensions/add",
        &json!({"sessionId": "never-opened",
                "extension": serde_json::to_value(mail()).unwrap()}),
        &state,
    )
    .unwrap_err();
    assert_eq!(err.0, -32002);
    assert!(err.1.contains("session not found"), "got: {}", err.1);
}

#[test]
fn toggling_an_unknown_extension_is_an_error() {
    let state: Shared = Arc::default();
    assert!(call(
        "_goose/unstable/config/extensions/set-enabled",
        &json!({"configKey": "nope", "enabled": true}),
        &state,
    )
    .is_err());
}

/// An `mcp` extension's name lives on the server, not beside it — a mock
/// that read the wrong one would key everything it stored as `""`, and the
/// client's verified add would never find what it had just written.
#[test]
fn an_mcp_extension_is_named_by_its_server() {
    let mcp = json!({"type": "mcp", "server": {"name": "todoist", "url": "u", "headers": []}});
    assert_eq!(extension_name(&mcp), "todoist");
    let builtin = json!({"type": "builtin", "name": "developer"});
    assert_eq!(extension_name(&builtin), "developer");
}

/// goose *drops* whitespace rather than folding it to `_`, so a display
/// name with a space is one underscore shorter than the obvious reading.
#[test]
fn a_config_key_is_folded_the_way_goose_folds_it() {
    assert_eq!(name_to_key("Mail (IMAP)"), "mail_imap_");
    assert_eq!(name_to_key("mail-imap"), "mail-imap");
}

/// The zero state has to be reachable, and the fixture switch is what
/// makes it reachable without deleting anybody's config.
#[test]
fn the_empty_fixture_configures_nothing() {
    assert!(Store::new(Fixtures::Empty).configured.is_empty());
    assert!(!Store::new(Fixtures::Full).configured.is_empty());
}

/// `broken` fails the *first* list and then behaves, so the retry after
/// the error screen has something to show — and what it shows is an
/// extension with no allowlist, which is the dangerous state rather than a
/// malformed one.
#[test]
fn the_broken_fixture_fails_once_and_then_serves_an_unrestricted_extension() {
    let state: Shared = Arc::default();
    state.lock().unwrap().extensions = Store::new(Fixtures::Broken);

    let err = call(
        "_goose/unstable/config/extensions/list",
        &Value::Null,
        &state,
    )
    .unwrap_err();
    assert_eq!(err.0, -32603);
    assert!(err.1.contains("config.yaml"), "got: {}", err.1);

    let rows = listed(&state);
    assert!(rows["extensions"][0]["extension"]
        .get("available_tools")
        .is_none());
    assert!(!rows["warnings"].as_array().unwrap().is_empty());
}

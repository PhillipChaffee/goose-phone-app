use super::*;
use serde_json::json;

#[test]
fn parses_session_info() {
    let raw = json!({
        "sessionId": "20260821_1",
        "cwd": "/home/me/project",
        "title": "Fix the build",
        "updatedAt": "2026-08-21T09:00:00Z",
        "additionalDirectories": [],
        "_meta": {
            "messageCount": 12,
            "createdAt": "2026-08-20T18:00:00Z",
            "userSetName": false,
            "sessionType": "user",
            "hasRecipe": false,
            "lastMessageSnippet": "Done — the build is green."
        }
    });
    let info: SessionInfo = serde_json::from_value(raw).unwrap();
    assert_eq!(info.session_id, "20260821_1");
    assert_eq!(info.display_title(), "Fix the build");
    assert_eq!(info.message_count(), Some(12));
    assert_eq!(
        info.last_message_snippet().as_deref(),
        Some("Done — the build is green.")
    );
}

/// The three strings goose accepts in `_meta.types`; anything else is an
/// `invalid_params` error, so these have to match exactly.
#[test]
fn session_kinds_use_the_wire_spelling() {
    assert_eq!(SessionKind::User.as_wire(), "user");
    assert_eq!(SessionKind::Scheduled.as_wire(), "scheduled");
    assert_eq!(SessionKind::Acp.as_wire(), "acp");
    for kind in SessionKind::ALL {
        assert_eq!(SessionKind::from_wire(kind.as_wire()), Some(kind));
    }
    // goose has seven session types; four of them never list.
    assert_eq!(SessionKind::from_wire("sub_agent"), None);
}

fn with_meta(meta: &Value) -> SessionInfo {
    serde_json::from_value(json!({"sessionId": "s1", "_meta": meta})).unwrap()
}

/// The badge each kind earns. A user chat gets none — it is every other
/// row in the list — and so does a session whose type never arrived.
#[test]
fn kind_label_names_only_the_unusual_kinds() {
    let scheduled = with_meta(&json!({"sessionType": "scheduled"}));
    assert_eq!(scheduled.kind(), Some(SessionKind::Scheduled));
    assert_eq!(scheduled.kind_label(), Some("Scheduled"));

    let acp = with_meta(&json!({"sessionType": "acp"}));
    assert_eq!(acp.kind(), Some(SessionKind::Acp));
    assert_eq!(acp.kind_label(), Some("Agent"));

    let user = with_meta(&json!({"sessionType": "user"}));
    assert_eq!(user.kind(), Some(SessionKind::User));
    assert_eq!(user.kind_label(), None);

    // `_meta` without the field at all, and no `_meta` at all: an
    // unlabelled row either way, never a panic and never a wrong badge.
    let untyped = with_meta(&json!({"messageCount": 3}));
    assert_eq!(untyped.kind(), None);
    assert_eq!(untyped.kind_label(), None);
    let bare: SessionInfo = serde_json::from_value(json!({"sessionId": "s1"})).unwrap();
    assert_eq!(bare.kind_label(), None);
}

use super::*;
use serde_json::json;

#[test]
fn classifies_every_goose_namespace() {
    let cases = [
        ("_goose/unstable/recipes/list", Feature::Recipes),
        ("_goose/unstable/recipes/save", Feature::Recipes),
        ("_goose/unstable/sources/list", Feature::Skills),
        ("_goose/unstable/sources/update", Feature::Skills),
        ("_goose/unstable/schedules/list", Feature::Scheduler),
        (
            "_goose/unstable/schedules/running-job/kill",
            Feature::Scheduler,
        ),
        // Scheduler-gated despite the recipe prefix.
        ("_goose/unstable/recipes/schedule", Feature::Scheduler),
        ("_goose/unstable/extensions/available", Feature::Extensions),
        (
            "_goose/unstable/config/extensions/list",
            Feature::Extensions,
        ),
        (
            "_goose/unstable/session/extensions/add",
            Feature::Extensions,
        ),
        ("_goose/unstable/session/rename", Feature::SessionHistory),
        ("_goose/unstable/session/export", Feature::SessionHistory),
        // Custom, but none of the five areas.
        ("_goose/unstable/providers/list", Feature::Other),
        ("_goose/unstable/tools/list", Feature::Other),
        // Base ACP.
        ("session/prompt", Feature::Other),
        ("session/list", Feature::Other),
        ("", Feature::Other),
    ];
    for (method, expected) in cases {
        assert_eq!(Feature::of_method(method), expected, "method: {method}");
    }
}

#[test]
fn unsupported_reads_the_reason_when_there_is_one() {
    let switched_off = AcpError::Unsupported {
        feature: Feature::Scheduler,
        method: "_goose/unstable/schedules/list".into(),
        reason: Some("Scheduled recipe execution is not enabled".into()),
    };
    assert_eq!(
        switched_off.to_string(),
        "Scheduler: Scheduled recipe execution is not enabled"
    );
    assert!(switched_off.is_unsupported());

    let too_old = AcpError::Unsupported {
        feature: Feature::SessionHistory,
        method: "_goose/unstable/session/export".into(),
        reason: None,
    };
    assert_eq!(
        too_old.to_string(),
        "Session history is not available on this goose server"
    );

    assert_eq!(
        AcpError::Unsupported {
            feature: Feature::Other,
            method: "_goose/unstable/tools/list".into(),
            reason: None,
        }
        .to_string(),
        "This feature is not available on this goose server"
    );
}

/// goose puts the sentence in `data` and leaves `message` as the canned
/// JSON-RPC text, so `data` wins whenever it is a non-blank string.
#[test]
fn rpc_prefers_a_string_data_over_the_message() {
    let with_data = |data: Value| AcpError::Rpc {
        code: -32603,
        message: "Internal error".into(),
        data: Some(data),
    };

    assert_eq!(
        with_data(json!("cwd must be an absolute path")).to_string(),
        "cwd must be an absolute path"
    );
    // Absent, blank, and non-string all fall back to `message`.
    assert_eq!(
        AcpError::Rpc {
            code: -32603,
            message: "Internal error".into(),
            data: None,
        }
        .to_string(),
        "Internal error"
    );
    assert_eq!(with_data(json!("   ")).to_string(), "Internal error");
    assert_eq!(
        with_data(json!({"detail": "x"})).to_string(),
        "Internal error"
    );
    assert_eq!(with_data(Value::Null).to_string(), "Internal error");
}

#[test]
fn verification_is_not_an_rpc_error() {
    let err = AcpError::Verification("the server kept the old title".into());
    assert!(!err.is_unsupported());
    assert_eq!(err.to_string(), "the server kept the old title");
}

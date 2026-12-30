use super::*;
use serde_json::json;

#[test]
fn serializes_the_exact_wire_spellings() {
    let ext = GooseExtension::mcp(
        McpServer::Stdio(StdioMcpServer::new(
            "mail-imap",
            "uvx",
            vec!["mcp-email-server@1.4.2".into(), "stdio".into()],
        )),
        vec!["MCP_EMAIL_SERVER_PASSWORD".into()],
        "IMAP mail",
        vec!["list_mailboxes".into(), "get_emails_content".into()],
    );
    let v = serde_json::to_value(&ext).unwrap();
    let obj = v.as_object().unwrap();

    assert!(
        obj.contains_key("available_tools"),
        "the allowlist MUST be snake_case; camelCase is silently dropped \
         by goose and an absent allowlist allows every tool: {v}"
    );
    assert!(
        !obj.contains_key("availableTools"),
        "camelCase availableTools would be dropped on the floor: {v}"
    );
    assert!(
        obj.contains_key("envKeys"),
        "envKeys MUST be camelCase — it is the one field goose renames: {v}"
    );
    assert!(
        !obj.contains_key("env_keys"),
        "snake_case env_keys is the config.yaml spelling, not the wire one: {v}"
    );

    assert_eq!(
        v,
        json!({
            "type": "mcp",
            "server": {
                "name": "mail-imap",
                "command": "uvx",
                "args": ["mcp-email-server@1.4.2", "stdio"],
                "env": [],
            },
            "envKeys": ["MCP_EMAIL_SERVER_PASSWORD"],
            "description": "IMAP mail",
            "timeout": 300,
            "available_tools": ["list_mailboxes", "get_emails_content"],
        })
    );
}

#[test]
fn builtin_display_name_is_snake_case_on_the_wire() {
    let ext = GooseExtension::Builtin {
        name: "developer".into(),
        description: None,
        display_name: Some("Developer".into()),
        timeout: None,
        bundled: Some(true),
        available_tools: Some(vec!["shell".into()]),
        extra: Map::new(),
    };
    let v = serde_json::to_value(&ext).unwrap();
    assert_eq!(
        v,
        json!({
            "type": "builtin",
            "name": "developer",
            "display_name": "Developer",
            "bundled": true,
            "available_tools": ["shell"],
        })
    );
}

#[test]
fn http_server_is_tagged_and_headers_are_a_list() {
    let ext = GooseExtension::mcp(
        McpServer::Http(HttpMcpServer::new(
            "todoist",
            "https://ai.todoist.net/mcp",
            vec![HttpHeader::new(
                "Authorization",
                "Bearer ${TODOIST_API_KEY}",
            )],
        )),
        vec!["TODOIST_API_KEY".into()],
        "Todoist tasks",
        vec!["find-tasks".into()],
    );
    let v = serde_json::to_value(&ext).unwrap();
    assert_eq!(
        v.pointer("/server/type").and_then(Value::as_str),
        Some("http")
    );
    assert_eq!(
        v.pointer("/server/headers"),
        Some(&json!([{"name": "Authorization", "value": "Bearer ${TODOIST_API_KEY}"}]))
    );
    assert_eq!(
        v.pointer("/server/url").and_then(Value::as_str),
        Some("https://ai.todoist.net/mcp")
    );
}

#[test]
fn parses_a_stdio_server_with_no_type_tag() {
    let raw = json!({
        "extension": {
            "type": "mcp",
            "server": {"name": "mail-imap", "command": "uvx", "args": ["x"], "env": []},
            "envKeys": ["MCP_EMAIL_SERVER_PASSWORD"],
            "timeout": 300,
            "available_tools": ["list_mailboxes"]
        },
        "enabled": true,
        "configKey": "mail-imap"
    });
    let entry: GooseExtensionEntry = serde_json::from_value(raw).unwrap();
    assert!(entry.enabled);
    assert_eq!(entry.config_key.as_deref(), Some("mail-imap"));
    assert_eq!(entry.extension.name(), "mail-imap");
    assert_eq!(entry.extension.transport(), "stdio");
    assert_eq!(entry.extension.available_tools(), ["list_mailboxes"]);
    assert_eq!(entry.extension.env_keys(), ["MCP_EMAIL_SERVER_PASSWORD"]);
}

#[test]
fn a_missing_allowlist_reads_as_empty_meaning_everything() {
    let raw = json!({
        "type": "mcp",
        "server": {"name": "probe_camel", "command": "uvx", "args": [], "env": []},
    });
    let ext: GooseExtension = serde_json::from_value(raw).unwrap();
    assert!(ext.available_tools().is_empty());
}

#[test]
fn newer_server_fields_are_ignored_not_fatal() {
    let raw = json!({
        "type": "mcp",
        "server": {"type": "http", "name": "x", "url": "https://x/mcp", "headers": []},
        "clientId": "abc",
        "clientSecretKey": "X_SECRET",
        "scopes": ["read"],
        "available_tools": ["a"]
    });
    let ext: GooseExtension = crate::assert_round_trip(&raw);
    assert_eq!(ext.transport(), "http");
    assert_eq!(ext.available_tools(), ["a"]);
}

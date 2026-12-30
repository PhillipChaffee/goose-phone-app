use super::validate_fields;

#[test]
fn malformed_extension_fields_identify_the_first_invalid_pair() {
    let keys = ["A".into(), "B".into()];
    let values = ["user".into(), "token".into()];
    assert_eq!(validate_fields(&keys, &values), Ok(()));
    assert_eq!(validate_fields(&keys, &values[..1]), Err(1));
    assert_eq!(validate_fields(&keys[..1], &values), Err(1));
    assert_eq!(validate_fields(&keys, &[" ".into()]), Err(0));
    assert_eq!(validate_fields(&["A".into(), " ".into()], &values), Err(1));
    assert_eq!(validate_fields(&["A".into(), "A".into()], &values), Err(1));
}

#[test]
fn extension_identity_ignores_optional_server_and_header_metadata() {
    for service in [super::mail_extension(), super::todoist_extension()] {
        let mut listed = service.clone();
        if let super::GooseExtension::Mcp { server, .. } = &mut listed {
            let meta = serde_json::json!({"goose":{"source":"config.yaml"}});
            match server.as_mut() {
                super::McpServer::Stdio(local) => {
                    local.extra.insert("_meta".into(), meta);
                }
                super::McpServer::Http(remote) => {
                    remote.headers[0].extra.insert("_meta".into(), meta);
                }
            }
        }
        assert!(super::same_service(&service, &listed));
    }
}

#[test]
fn extension_identity_rejects_a_different_socket() {
    let service = super::mail_extension();
    let mut listed = service.clone();
    if let super::GooseExtension::Mcp { socket, .. } = &mut listed {
        *socket = Some("/tmp/replacement.sock".into());
    }
    assert!(!super::same_service(&service, &listed));
}

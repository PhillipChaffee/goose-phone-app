use crate::support::{
    trust::{Origin, PIN},
    Journey,
};
use serde_json::json;

fn connect(mut app: Journey) -> Journey {
    app.type_text("https://goose-box.tailnet-name.ts.net", &app.url());
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("/home/you/projects", "/demo");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    assert_eq!(app.titles(), ["A", "B"]);
    app
}

#[test]
fn confirmed_delete_targets_only_the_selected_chat() {
    let mut app = connect(Journey::goose());
    let mut older = app.hold("session/list");
    app.type_text("Search messages", "deploy");
    assert_eq!(app.received(&mut older)["_meta"]["query"], "deploy");
    app.type_text("Search messages", "rollback");
    assert!(app.wait_for("Recent"));
    assert_eq!(app.titles(), ["Recent", "Earlier"]);
    app.release_and_wait(older);
    assert_eq!(app.titles(), ["Recent", "Earlier"]);
    app.type_text("Search messages", "");
    assert!(app.wait_for("A"));
    assert_eq!(app.titles(), ["A", "B"]);
    let searches: Vec<_> = app
        .calls("session/list")
        .into_iter()
        .filter_map(|p| p["_meta"].get("query").cloned())
        .collect();
    assert_eq!(searches, ["deploy", "rollback"]);

    app.tap("A", "Delete");
    app.tap("Delete this chat?", "Cancel");
    app.round_trip();
    assert_eq!(app.titles(), ["A", "B"]);
    app.tap("B", "Delete");
    let before_confirm = app.calls("session/delete").len();
    let mut deletion = app.hold("session/delete");
    app.tap("Delete this chat?", "Delete");
    app.received(&mut deletion);
    let deletes = app.calls("session/delete");
    let deleted_ids: Vec<_> = deletes.iter().map(|p| &p["sessionId"]).collect();
    assert_eq!(before_confirm, 0);
    assert_eq!(deleted_ids, ["B"]);
    assert_eq!(deletes, [json!({"sessionId":"B"})]);
    assert_eq!(app.titles(), ["A", "B"]);
    app.release_and_wait(deletion);
    assert!(app.visible("A"));
    assert!(!app.visible("B"));
    assert_eq!(app.calls("session/delete"), deletes);
}

#[test]
fn refused_delete_keeps_both_chats_and_shows_the_reason() {
    let mut app = connect(Journey::read_only_goose());
    app.tap("B", "Delete");
    app.tap("Delete this chat?", "Delete");
    assert!(app.wait_for("Delete failed: read-only session store"));
    assert_eq!(app.calls("session/delete"), [json!({"sessionId":"B"})]);
    assert_eq!(app.titles(), ["A", "B"]);
}

#[test]
fn paging_appends_in_order_and_resumes_the_selected_session() {
    let mut app = connect(Journey::goose());
    app.tap("", "Load more");
    assert!(app.wait_for("D"));
    assert_eq!(app.titles(), ["A", "B", "C", "D"]);
    assert_eq!(app.visible_count("", "Load more"), 0);
    let cursors: Vec<_> = app
        .calls("session/list")
        .into_iter()
        .filter_map(|p| p.get("cursor").cloned())
        .collect();
    assert_eq!(cursors, ["older"]);
    let mut load = app.hold("session/load");
    app.tap("", "D");
    app.received(&mut load);
    assert_eq!(
        app.calls("session/load"),
        [json!({"sessionId":"D", "cwd":"/demo/D", "mcpServers":[]})]
    );
    assert!(app.visible("Loading history…"));
    app.release_and_wait(load);
    assert!(app.visible("D"));
    assert!(!app.visible("Loading history…"));
    assert_eq!(app.visible_count("", "Send"), 1);
}

#[test]
fn rename_changes_only_the_saved_title() {
    let mut app = connect(Journey::goose());
    app.tap("A", "Rename");
    app.type_text("What this chat is about", "Discard");
    app.tap("Rename chat", "Cancel");
    app.round_trip();
    assert_eq!(app.titles(), ["A", "B"]);
    assert!(app.calls("_goose/unstable/session/rename").is_empty());
    app.tap("B", "Rename");
    app.type_text("What this chat is about", "  Release notes  ");
    app.tap("Rename chat", "Save");
    assert!(app.wait_for("Release notes"));
    assert_eq!(
        app.calls("_goose/unstable/session/rename"),
        [json!({"sessionId":"B", "title":"Release notes"})]
    );
    assert_eq!(app.titles(), ["A", "Release notes"]);
}

#[test]
fn first_prompt_goes_to_the_new_session() {
    let mut app = connect(Journey::goose());
    app.tap("", "New chat");
    assert!(app.wait_for("Session"));
    assert_eq!(
        app.calls("session/new"),
        [json!({"cwd":"/demo", "mcpServers":[], "_meta":{"client":"goose-mobile"}})]
    );
    app.type_text("Message goose…", "Review notes");
    assert_eq!(app.draft(), "Review notes");
    let mut prompt = app.hold("session/prompt");
    app.tap("", "Send");
    app.received(&mut prompt);
    assert_eq!(
        app.calls("session/prompt"),
        [json!({"sessionId":"created", "prompt":[{"type":"text", "text":"Review notes"}]})]
    );
    app.release_and_wait(prompt);
    assert_eq!(app.draft(), "");
}

#[test]
fn relaunch_keeps_the_endpoint_and_drops_the_open_chat() {
    let mut app = connect(Journey::goose());
    app.tap("", "New chat");
    assert!(app.wait_for("Session"));
    app.type_text("Message goose…", "unsent");
    app.relaunch();
    assert!(app.visible("Save & Connect"));
    assert_eq!(app.draft(), "");
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    assert_eq!(app.titles(), ["A", "B"]);
}

fn pair(app: &mut Journey, url: &str, pin: &str) {
    app.type_text("https://goose-box.tailnet-name.ts.net", url);
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("AA:BB:CC:…", pin);
    app.type_text("/home/you/projects", "/demo");
}

fn accepted(mut app: Journey, server: &Origin) {
    let before = server.credentials();
    app.tap("", "Test connection");
    assert!(app.wait_for("Server reachable, secret accepted ✓"));
    assert_eq!(server.credentials(), before + 1);
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    assert_eq!(server.credentials(), before + 2);
    assert_eq!(app.calls("session/list").len(), 1);
}

fn rejected(app: &mut Journey) -> (String, String) {
    app.tap("", "Test connection");
    let toast = app.connection_message("toast");
    app.tap("", "Save & Connect");
    let error = app.connection_message("error-box");
    (toast, error)
}

#[test]
fn settings_accepts_an_unpinned_http_server() {
    let mut app = Journey::goose();
    let server = app.origin(false, None);
    pair(&mut app, &server.url, "");
    accepted(app, &server);
}

#[test]
fn settings_rejects_an_invalid_fingerprint_before_contacting_the_server() {
    for (tls, pin) in [(true, "zz"), (false, ":"), (false, PIN)] {
        let mut app = Journey::goose();
        let server = app.origin(tls, None);
        pair(&mut app, &server.url, pin);
        let (toast, error) = rejected(&mut app);
        assert!(app.calls("session/list").is_empty());
        drop(app);
        assert_eq!((server.connections(), server.credentials()), (0, 0));
        assert!(toast.contains("fingerprint"), "{toast}");
        assert!(error.contains("fingerprint"), "{error}");
    }
}

#[test]
fn settings_rejects_an_untrusted_certificate_and_recovers_with_the_matching_fingerprint() {
    for pin in ["", &"00".repeat(32)] {
        let mut app = Journey::goose();
        let server = app.origin(true, None);
        pair(&mut app, &server.url, pin);
        let (toast, error) = rejected(&mut app);
        assert_eq!(server.credentials(), 0);
        assert!(server.connections() >= 2);
        assert!(toast.starts_with("Unreachable:"), "{toast}");
        assert!(error.contains("certificate"), "{error}");
        if !pin.is_empty() {
            assert!(toast.contains("fingerprint mismatch"), "{toast}");
            assert!(error.contains("fingerprint mismatch"), "{error}");
        }
        app.type_text("AA:BB:CC:…", PIN);
        accepted(app, &server);
    }
}

#[test]
fn settings_reports_a_rejected_secret_and_recovers_after_correction() {
    for wrong in ["synthetic-unauthorized", "synthetic-forbidden"] {
        let mut app = Journey::goose();
        let server = app.origin(true, None);
        pair(&mut app, &server.url, PIN);
        app.type_text("GOOSE_SERVER__SECRET_KEY value", wrong);
        let (toast, error) = rejected(&mut app);
        assert_eq!(server.credentials(), 2);
        assert!(toast.contains("secret key was rejected"), "{toast}");
        assert!(error.contains("authentication failed"), "{error}");
        app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
        accepted(app, &server);
    }
}

#[test]
fn settings_recovers_after_an_unavailable_server() {
    let mut app = Journey::goose();
    let server = app.origin(true, None);
    pair(&mut app, "https://127.0.0.1:1", PIN);
    let (toast, error) = rejected(&mut app);
    assert!(toast.starts_with("Unreachable:"), "{toast}");
    assert!(error.starts_with("connection failed:"), "{error}");
    let empty_fields = app.visible_count("", "value=\"\"");
    assert_eq!(app.visible_count("", "value=\"synthetic-secret\""), 1);
    app.type_text("https://goose-box.tailnet-name.ts.net", &server.url);
    assert_eq!(app.visible_count("", "value=\"synthetic-secret\""), 0);
    assert_eq!(app.visible_count("", "value=\"\""), empty_fields + 1);
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    accepted(app, &server);
}

#[test]
fn settings_refuses_to_follow_an_authenticated_redirect() {
    let mut app = Journey::goose();
    let target = app.origin(true, None);
    let server = app.origin(true, Some(&target));
    pair(&mut app, &server.url, PIN);
    let (toast, error) = rejected(&mut app);
    assert!(app.calls("session/list").is_empty());
    drop(app);
    assert_eq!(server.credentials(), 2);
    assert_eq!((target.connections(), target.credentials()), (0, 0));
    assert!(toast.contains("307"), "{toast}");
    assert!(error.contains("307"), "{error}");
}

pub(super) fn chat_app(mut app: Journey) -> Journey {
    let url = app.url();
    pair(&mut app, &url, "");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("second"));
    app
}

#[test]
fn blank_chat_clears_only_after_creation() {
    let mut app = chat_app(Journey::chat_start());
    app.tap("", "original");
    app.type_text("Message goose…", "keep me");
    let pick = app.pick_file("a.txt");
    app.finish_pick(&pick);
    let mut creation = app.hold("session/new");
    app.tap("", "New chat");
    app.received(&mut creation);
    assert_eq!(app.draft(), "keep me");
    assert_eq!(app.visible_count("", "Remove a.txt"), 1);
    app.release_and_wait(creation);
    assert!(app.visible("New chat"));
    let blank_text = app.draft();
    let blank_files = app.visible_count("", "Remove a.txt");
    assert_eq!((blank_text, blank_files), (String::new(), 0));
    assert!(app.calls("session/prompt").is_empty());
    drop(app);
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod desktop {
    mod first_model;

    use super::*;

    fn desktop_app() -> Journey {
        let mut app = chat_app(Journey::desktop_home());
        assert!(app.wait_for("default"));
        app.tap("", "Model");
        assert!(app.wait_for("Picked"));
        app.tap("", "Picked");
        app.type_text("Ask goose anything…", "keep me");
        app
    }

    fn model_refused() -> Result<serde_json::Value, serde_json::Value> {
        Err(json!({"code":-32602,"message":"unknown model"}))
    }

    #[test]
    fn first_send_keeps_the_created_session() {
        for (response, navigate) in [
            (Ok(crate::support::chat_start::model_reply("picked")), false),
            (model_refused(), false),
            (model_refused(), true),
            (Ok(crate::support::chat_start::model_reply("picked")), true),
        ] {
            let mut app = desktop_app();
            let mut selection = app.hold("session/set_config_option");
            let mut prompt = app.hold("session/prompt");
            app.tap("", "Start a chat");
            assert_eq!(
                app.received(&mut selection),
                json!({"sessionId":"s_new","configId":"model","type":"id","value":"picked"})
            );
            assert_eq!(app.calls("session/new").len(), 1);
            assert!(app.calls("session/prompt").is_empty());
            if navigate {
                app.tap("", "second");
                assert!(app.wait_for("second model"));
                app.type_text("Message goose…", "B");
            }
            let refused = response.is_err();
            app.reply(selection, response);
            assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
            if refused {
                assert!(app.visible("Could not start on picked: unknown model"));
            }
            if navigate {
                let second_draft = app.draft();
                assert_eq!(second_draft, "B");
                assert!(app.visible("second model"));
                assert!(!app.visible("keep me"));
                assert_eq!(app.visible_count("", "Send"), 1);
            }
            app.release_and_wait(prompt);
            let prompts = app.calls("session/prompt");
            drop(app);
            let model_refusal_targets: Vec<_> = prompts.iter().map(|p| &p["sessionId"]).collect();
            assert_eq!(model_refusal_targets, ["s_new"]);
            assert_eq!(
                prompts[0]["prompt"],
                json!([{"type":"text","text":"keep me"}])
            );
        }
    }

    #[test]
    fn refused_desktop_create_protects_new_input_and_recovers_the_original() {
        for newer in [false, true] {
            let mut app = desktop_app();
            let mut creation = app.hold("session/new");
            app.tap("", "Start a chat");
            app.received(&mut creation);
            if newer {
                app.type_text("Ask goose anything…", "newer");
            }
            app.reply(creation, Err(json!({"code":-32000,"message":"refused"})));
            assert!(app.visible("Failed to create session: refused"));
            assert!(app.calls("session/prompt").is_empty());
            if newer {
                assert_eq!(app.visible_count("", r#"value="newer""#), 1);
                app.tap("", "Restore unsent message");
                assert_eq!(app.visible_count("", r#"value="keep me""#), 1);
                app.tap("", "Restore unsent message");
                assert_eq!(app.visible_count("", r#"value="newer""#), 1);
                continue;
            }
            assert_eq!(app.visible_count("", r#"value="keep me""#), 1);
        }
    }

    #[test]
    fn delayed_create_keeps_the_second_chat_open() {
        let mut app = desktop_app();
        let mut creation = app.hold("session/new");
        let mut prompt = app.hold("session/prompt");
        app.tap("", "Start a chat");
        app.received(&mut creation);
        app.tap("", r#"title="second""#);
        assert!(app.wait_for("second model"));
        app.type_text("Message goose…", "B");
        app.release_and_wait(creation);
        assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
        assert_eq!(app.draft(), "B");
        assert!(app.visible("second model"));
        app.release_and_wait(prompt);
    }

    #[test]
    fn interrupted_model_selection_recovers_the_unsent_message() {
        for (key, expected_draft) in [("synthetic-secret", "keep me"), ("another-account", "")] {
            let mut app = desktop_app();
            let mut selection = app.hold("session/set_config_option");
            app.tap("", "Start a chat");
            app.received(&mut selection);
            let old = app.defer_close();
            let reconnect = app.start_dial(key);
            assert!(app.finish_dial(reconnect));
            app.reply_on(
                &old,
                selection,
                Ok(crate::support::chat_start::model_reply("picked")),
            );
            assert_eq!(app.draft(), expected_draft);
            assert_eq!(app.visible_count("", "Restore unsent message"), 0);
            assert!(app.calls("session/prompt").is_empty());
            drop(app);
        }
    }

    #[test]
    fn model_selection_reserves_the_first_turn_even_after_reopening() {
        for reopen in [false, true] {
            for response in [
                Ok(crate::support::chat_start::model_reply("picked")),
                model_refused(),
            ] {
                let mut app = desktop_app();
                let mut selection = app.hold("session/set_config_option");
                app.tap("", "Start a chat");
                assert_eq!(app.received(&mut selection)["sessionId"], "s_new");
                if reopen {
                    app.tap("", "second");
                    assert!(app.wait_for("second model"));
                    open_first_chat(&mut app);
                }
                app.type_text("Message goose…", "follow-up");
                // The mounted driver can call a disabled control. Both the
                // control and the action must keep this draft in place.
                app.tap("", "Send");
                app.round_trip();
                assert_eq!(app.calls("session/prompt"), Vec::<serde_json::Value>::new());
                assert_eq!(app.draft(), "follow-up");
                let mut first = app.hold("session/prompt");
                app.reply(selection, response);
                assert_eq!(
                    app.received(&mut first),
                    json!({
                        "sessionId":"s_new","prompt":[{"type":"text","text":"keep me"}]
                    })
                );
                assert_eq!(app.visible_count("", "Stop"), 1);
                assert_eq!(app.draft(), "follow-up");
                app.release_and_wait(first);
                let mut next = app.hold("session/prompt");
                app.tap("", "Send");
                assert_eq!(
                    app.received(&mut next),
                    json!({
                        "sessionId":"s_new","prompt":[{"type":"text","text":"follow-up"}]
                    })
                );
                app.release_and_wait(next);
                assert_eq!(app.calls("session/prompt").len(), 2);
            }
        }
    }

    #[test]
    fn an_unlisted_first_prompt_can_be_recovered_when_load_fails() {
        let mut app = desktop_app();
        let mut prompt = app.hold("session/prompt");
        app.tap("", "Start a chat");
        app.received(&mut prompt);
        app.tap("", "second");
        assert!(app.wait_for("second model"));
        app.reply(
            prompt,
            Err(json!({"code":-32000,"message":"session unavailable"})),
        );
        app.refresh_goose();
        assert_eq!(app.visible_count("", "Draft · s_new"), 1);
        let mut load = app.hold("session/load");
        app.tap("", "Draft · s_new");
        app.received(&mut load);
        app.reply(
            load,
            Err(json!({"code":-32000,"message":"session unavailable"})),
        );
        app.tap("", "Restore unsent message");
        assert_eq!(app.draft(), "keep me");
        app.open_chats();
        let mut other = app.hold("session/new");
        app.tap("", "New chat");
        app.received(&mut other);
        app.reply(other, Ok(json!({"sessionId":"another"})));
        assert_eq!(app.draft(), "");
        open_first_chat(&mut app);
        assert_eq!(app.draft(), "keep me");
        assert_eq!(app.calls("session/prompt").len(), 1);
    }

    #[test]
    fn deleting_the_reserved_chat_retires_its_late_model_reply() {
        let mut app = desktop_app();
        let mut selection = app.hold("session/set_config_option");
        app.tap("", "Start a chat");
        app.received(&mut selection);
        app.tap("", "More");
        app.tap("", "Delete chat");
        let mut delete = app.hold("session/delete");
        app.tap("Delete this chat?", "Delete");
        assert_eq!(app.received(&mut delete)["sessionId"], "s_new");
        app.release_and_wait(delete);
        app.reply(selection, model_refused());
        app.round_trip();
        assert!(app.calls("session/prompt").is_empty());
        assert_eq!(app.visible_count("", "Draft · s_new"), 0);
        drop(app);
    }

    #[test]
    fn refused_first_prompt_recovers_only_on_its_own_session() {
        let mut app = desktop_app();
        let mut prompt = app.hold("session/prompt");
        app.tap("", "Start a chat");
        assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
        app.tap("", "second");
        assert!(app.wait_for("second model"));
        app.type_text("Message goose…", "B");
        app.reply(prompt, Err(json!({"code":-32000,"message":"refused"})));
        assert_eq!(app.draft(), "B");
        assert_eq!(app.visible_count("", "Restore unsent message"), 0);
        open_first_chat(&mut app);
        app.tap("", "Restore unsent message");
        assert_eq!(app.draft(), "keep me");
        assert_eq!(app.calls("session/prompt").len(), 1);
    }
}

#[test]
fn reopening_a_chat_without_history_keeps_its_tray() {
    let mut app = chat_app(Journey::chat_start());
    app.tap("", "original");
    app.type_text("Message goose…", "keep me");
    let pick = app.pick_file("a.txt");
    app.finish_pick(&pick);
    app.open_chats();
    app.tap("", "original");
    assert_eq!(app.draft(), "keep me");
    assert_eq!(app.visible_count("", "Remove a.txt"), 1);
}

pub(super) fn open_first_chat(app: &mut Journey) {
    // Goose only lists sessions containing messages. The fixture lists
    // original and second, never the still-empty s_new.
    app.refresh_goose();
    assert_eq!(app.visible_count("", "Draft · s_new"), 1);
    let mut load = app.hold("session/load");
    app.tap("", "Draft · s_new");
    assert_eq!(
        app.received(&mut load),
        json!({
            "sessionId":"s_new","cwd":"/demo","mcpServers":[]
        })
    );
    app.release_and_wait(load);
}

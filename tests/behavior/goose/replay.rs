use super::{connect, Journey};
use serde_json::{json, Value};

const LOAD: &str = "session/load";
const PROMPT: &str = "session/prompt";
const INPUT: &str = "Message goose…";

fn open(app: &mut Journey, id: &str) {
    app.open_chats();
    app.tap("", id);
    app.round_trip();
}

fn refuse() -> Result<Value, Value> {
    Err(json!({"code":-32602,"message":"Invalid params","data":"refused"}))
}

fn history() -> Vec<Value> {
    vec![
        json!({"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"inspect notes"}}),
        json!({"sessionUpdate":"user_message_chunk","content":{"type":"image","mimeType":"image/jpeg","data":"YQ=="}}),
        json!({"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"check notes"}}),
        json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"**Notes**\n\n- first\n- second\n\n| Detail |\n| --- |\n| example |\n\n```\ncode line\n```"}}),
        json!({"sessionUpdate":"tool_call","toolCallId":"tool","title":"Read notes","status":"in_progress"}),
        json!({"sessionUpdate":"tool_call_update","toolCallId":"tool","status":"failed","content":[{"type":"content","content":{"type":"text","text":"missing file"}}]}),
    ]
}

fn pick_photo(app: &mut Journey) {
    let mut photo = app.begin_pick(1);
    photo["files"] = json!([{"name":"notes.jpg","mime":"image/jpeg","data":"YQ==","thumb":"Yg=="}]);
    app.finish_pick(&photo.to_string());
}

fn live_output() -> String {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    pick_photo(&mut app);
    app.type_text(INPUT, "inspect notes");
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    assert_eq!(app.received(&mut prompt)["prompt"][1]["type"], "image");
    app.push_history("A", &history()[2..]);
    app.reply(prompt, Ok(json!({"stopReason":"end_turn"})));
    assert!(app.shows_thumbnail("attach-image", "notes.jpg", "Yg=="));
    let output = app.transcript_html();
    drop(app);
    let mut rest = output.as_str();
    for marker in [
        "inspect notes",
        "<details",
        "Thinking",
        "check notes",
        "<strong>Notes",
        "<ul>",
        "<li>first",
        "<table",
        "example",
        "<pre",
        "code line",
        "Read notes",
        "Failed",
        "missing file",
    ] {
        assert!(
            rest.contains(marker),
            "missing or misplaced {marker} in {output}"
        );
        rest = rest.split_once(marker).map_or("", |(_, tail)| tail);
    }
    output
}

#[test]
fn partial_replay_reloads_without_resending() {
    let live = live_output();
    let mut app = connect(Journey::goose());
    let mut partial = app.hold(LOAD);
    open(&mut app, "A");
    app.received(&mut partial);
    app.push_history("A", &history()[..1]);
    app.reply(partial, refuse());
    app.type_text(INPUT, "unsent");
    assert!(!app.send_enabled());
    app.tap("", "Send");
    app.round_trip();
    assert_eq!(app.draft(), "unsent");
    assert!(app.calls(PROMPT).is_empty());
    let incomplete = app.visible("History incomplete. Reopen this chat to reload.");
    assert!(app.transcript_html().contains("inspect notes"));
    let mut load_counts = vec![app.calls(LOAD).len()];
    let mut retry = app.hold(LOAD);
    open(&mut app, "A");
    load_counts.push(app.calls(LOAD).len());
    assert_eq!(load_counts, [1, 2]);
    assert!(incomplete);
    app.received(&mut retry);
    app.push_history("A", &history());
    app.release_and_wait(retry);
    open(&mut app, "A");
    load_counts.push(app.calls(LOAD).len());
    assert_eq!(load_counts, [1, 2, 2]);
    assert_eq!(app.draft(), "unsent");
    let replay = app.transcript_html();
    let user_message_copies = replay.matches("inspect notes").count();
    assert_eq!(user_message_copies, 1);
    let failed_tool_visible = app.visible("Failed");
    assert!(failed_tool_visible);
    assert!(replay.contains("image/jpeg"));
    assert_eq!(
        live.split_once("inspect notes").map(|(_, s)| s),
        replay.split_once("inspect notes").map(|(_, s)| s)
    );
    assert!(app.calls(PROMPT).is_empty());
    drop(app);
}

#[test]
fn empty_success_is_warm_but_failure_before_the_first_frame_retries() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    let before = app.calls(LOAD).len();
    open(&mut app, "A");
    let empty_success_then_reopen_load_counts = [before, app.calls(LOAD).len()];
    assert_eq!(empty_success_then_reopen_load_counts, [1, 1]);
    let empty_history_visible = app.visible("No messages yet.");
    let send_enabled_after_empty_success = app.send_enabled();
    assert!(empty_history_visible && send_enabled_after_empty_success);
    let mut failed = app.hold(LOAD);
    open(&mut app, "B");
    app.received(&mut failed);
    app.reply(failed, refuse());
    assert!(app.visible("History incomplete. Reopen this chat to reload."));
    open(&mut app, "B");
    assert_eq!(app.calls(LOAD).len(), 3);
    assert!(app.visible("No messages yet."));
    drop(app);
}

#[test]
fn stop_targets_one_turn_once() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    app.type_text(INPUT, "stop this");
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut prompt);
    app.tap("", "Stop");
    if app.visible_count("", "Stop") > 0 {
        app.tap("", "Stop");
    }
    open(&mut app, "B");
    assert!(app.send_enabled());
    app.reply(prompt, Ok(json!({"stopReason":"cancelled"})));
    assert_eq!(app.calls("session/cancel"), [json!({"sessionId":"A"})]);
}

#[test]
fn refusal_preserves_new_draft_and_full_tray_until_explicit_retry() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    app.type_text(INPUT, "retry me");
    let file = app.pick_file("old.txt");
    app.finish_pick(&file);
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut prompt);
    app.type_text(INPUT, "newer");
    for i in 1..=6 {
        let file = app.pick_file(&format!("{i}.txt"));
        app.finish_pick(&file);
    }
    app.reply(prompt, refuse());
    assert!(app.visible("Message refused."));
    assert_eq!(app.draft(), "newer");
    assert_eq!(app.calls(PROMPT).len(), 1);
    for i in 1..=6 {
        assert!(app.visible(&format!("{i}.txt")));
    }
    for i in 1..=6 {
        app.tap("", &format!("Remove {i}.txt"));
    }
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "retry me");
    let mut retry = app.hold(PROMPT);
    app.tap("", "Send");
    let retried = app.received(&mut retry);
    assert_eq!(retried["sessionId"], "A");
    assert_eq!(retried["prompt"][0]["text"], "retry me");
    assert_eq!(retried, app.calls(PROMPT)[0]);
    app.reply(retry, Ok(json!({"stopReason":"end_turn"})));
    assert_eq!(app.calls(PROMPT).len(), 2);
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "newer");
}

#[test]
fn malformed_completion_requires_history_before_recovery() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    app.type_text(INPUT, "try later");
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut prompt);
    app.reply(prompt, Ok(json!({})));
    assert!(app.visible("Turn outcome unknown. Reopen this chat to check history."));
    assert!(app.transcript_html().contains("try later"));
    assert_eq!(app.visible_count("", "Review message"), 0);
    assert_eq!(app.draft(), "");
    let mut retry = app.hold(LOAD);
    open(&mut app, "A");
    app.received(&mut retry);
    app.reply(retry, refuse());
    assert_eq!(app.visible_count("", "Review message"), 0);
    open(&mut app, "A");
    assert!(app.visible("Turn outcome unknown."));
    app.tap("", "Review message");
    assert_eq!(app.draft(), "try later");
    assert_eq!(app.calls(PROMPT).len(), 1);
}

#[test]
fn disconnect_after_receipt_reconciles_the_originating_turn_only() {
    let mut app = connect(Journey::features());
    open(&mut app, "A");
    pick_photo(&mut app);
    app.type_text(INPUT, "inspect notes");
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut prompt);
    app.push_history("A", &history()[4..5]);
    open(&mut app, "B");
    app.type_text(INPUT, "newer");
    let mut reconnect = app.hold(LOAD);
    app.drop_goose_socket();
    assert_eq!(app.received(&mut reconnect)["sessionId"], "B");
    app.release_and_wait(reconnect);
    let draft_in_b = app.draft();
    assert_eq!(draft_in_b, "newer");
    assert!(!app.transcript_html().contains("unknown"));
    assert!(!app.visible("Read notes"));
    let mut replay = app.hold(LOAD);
    open(&mut app, "A");
    app.received(&mut replay);
    app.push_history("A", &history());
    app.release_and_wait(replay);
    assert!(app.visible("Failed"));
    let user_message_copies = app.transcript_html().matches("inspect notes").count();
    assert_eq!(user_message_copies, 1);
    assert!(app.visible("Turn outcome unknown."));
    assert_eq!(app.visible_count("", "Restore unsent message"), 0);
    assert_eq!(app.visible_count("", "Review message"), 0);
    assert_eq!(app.draft(), "");
    let prompt_targets: Vec<_> = app
        .calls(PROMPT)
        .into_iter()
        .map(|p| p["sessionId"].clone())
        .collect();
    drop(app);
    assert_eq!(prompt_targets, ["A"]);
}

#[test]
fn older_failure_cannot_retire_the_current_replay() {
    let mut app = connect(Journey::goose());
    let mut first = app.hold(LOAD);
    open(&mut app, "A");
    app.received(&mut first);
    open(&mut app, "B");
    let mut recent = app.hold(LOAD);
    open(&mut app, "A");
    app.received(&mut recent);
    app.reply(first, refuse());
    assert!(app.visible("Loading history…"));
    assert!(!app.send_enabled());
    app.release_and_wait(recent);
    assert!(app.send_enabled());
    drop(app);
}

#[test]
fn a_background_refusal_recovers_only_in_its_original_chat() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    app.type_text(INPUT, "restore A");
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut prompt);
    open(&mut app, "B");
    app.type_text(INPUT, "newer");
    app.reply(prompt, Ok(json!({"stopReason":"refusal"})));
    assert_eq!(app.draft(), "newer");
    assert!(!app.visible("The agent declined to continue"));
    assert_eq!(app.visible_count("", "Restore unsent message"), 0);
    open(&mut app, "A");
    assert!(app.visible("Message refused."));
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "restore A");
    assert_eq!(app.calls(PROMPT).len(), 1);
}

#[test]
fn a_new_success_does_not_hide_the_previous_refused_turn() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    for (text, result) in [
        ("refused turn", refuse()),
        ("later turn", Ok(json!({"stopReason":"end_turn"}))),
    ] {
        app.type_text(INPUT, text);
        let mut prompt = app.hold(PROMPT);
        app.tap("", "Send");
        app.received(&mut prompt);
        app.reply(prompt, result);
    }
    let html = app.transcript_html();
    assert!(html
        .split_once("Message refused.")
        .is_some_and(
            |(before, after)| before.contains("refused turn") && after.contains("later turn")
        ));
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "refused turn");
}

#[test]
fn a_partial_reconnect_carries_the_unreplayed_photo_into_the_retry() {
    let mut app = connect(Journey::features());
    open(&mut app, "A");
    pick_photo(&mut app);
    app.type_text(INPUT, "inspect notes");
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut prompt);
    app.reply(prompt, Ok(json!({"stopReason":"end_turn"})));
    let mut reconnect = app.hold(LOAD);
    app.drop_goose_socket();
    app.received(&mut reconnect);
    app.push_history("A", &history()[..1]);
    app.reply(reconnect, refuse());
    let mut retry = app.hold(LOAD);
    open(&mut app, "A");
    app.received(&mut retry);
    app.push_history("A", &history());
    app.release_and_wait(retry);
    assert!(app.shows_thumbnail("attach-image", "notes.jpg", "Yg=="));
    assert_eq!(app.calls(PROMPT).len(), 1);
}

fn lost_prompt(previous: &[Value], replayed: &[Value], picked: Option<&str>) {
    let mut app = connect(Journey::goose());
    let mut initial = app.hold(LOAD);
    open(&mut app, "A");
    app.received(&mut initial);
    app.push_history("A", previous);
    app.release_and_wait(initial);
    app.type_text(INPUT, "inspect notes");
    if let Some(name) = picked {
        let file = app.pick_file(name);
        app.finish_pick(&file);
    }
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut prompt);
    app.reply(prompt, Ok(json!({})));
    let mut replay = app.hold(LOAD);
    open(&mut app, "A");
    app.received(&mut replay);
    app.push_history("A", replayed);
    app.release_and_wait(replay);
    assert!(app.visible("Turn outcome unknown."));
    assert_eq!(app.visible_count("", "Review message"), 1);
    app.tap("", "Review message");
    assert_eq!(app.draft(), "inspect notes");
    if let Some(name) = picked {
        assert_eq!(app.visible_count("", &format!("Remove {name}")), 1);
    }
    assert_eq!(app.calls(PROMPT).len(), 1);
    drop(app);
}

#[test]
fn older_identical_prompt_cannot_confirm_the_new_turn() {
    let previous = &history()[..1];
    lost_prompt(previous, previous, None);
}

#[test]
fn same_caption_with_a_different_file_cannot_confirm_the_new_turn() {
    let user = history().remove(0);
    let file = json!({"sessionUpdate":"user_message_chunk","content":{"type":"resource","resource":{"uri":"attachment:other.txt","mimeType":"text/plain","text":"a"}}});
    lost_prompt(&[], &[user, file], Some("notes.txt"));
}

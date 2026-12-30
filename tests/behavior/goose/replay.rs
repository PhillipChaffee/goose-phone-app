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

fn submit(app: &mut Journey, text: &str, response: Result<Value, Value>) -> Value {
    app.type_text(INPUT, text);
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    let sent = app.received(&mut prompt);
    app.reply(prompt, response);
    sent
}

#[test]
fn first_unconfirmed_send_in_a_blank_chat_stays_reachable() {
    for (failure, restore) in [
        (Ok(json!({})), "Review message"),
        (refuse(), "Restore unsent message"),
    ] {
        let mut app = connect(Journey::goose());
        app.tap("", "New chat");
        assert!(app.wait_for("Session"));
        let sent = submit(&mut app, "first try", failure);
        assert_eq!(sent["sessionId"], "created");
        open(&mut app, "B");
        app.open_chats();
        app.refresh_goose();
        assert!(app.visible("Draft · created"));
        open(&mut app, "Draft · created");
        app.tap("", restore);
        assert_eq!(app.draft(), "first try");
        let retried = submit(&mut app, "first try", Ok(json!({"stopReason":"end_turn"})));
        assert_eq!(sent, retried);
        app.open_chats();
        app.refresh_goose();
        assert!(!app.visible("Draft · created"));
        assert_eq!(app.calls(PROMPT).len(), 2);
        drop(app);
    }
}

#[test]
fn refused_photos_return_intact_after_leaving_the_chat() {
    for text in ["with caption", ""] {
        let mut app = connect(Journey::goose());
        open(&mut app, "A");
        pick_photo(&mut app);
        let sent = submit(&mut app, text, refuse());
        open(&mut app, "B");
        assert_eq!(app.visible_count("", "Remove notes.jpg"), 0);
        open(&mut app, "A");
        assert_eq!(app.visible_count("", "Restore unsent message"), 1);
        app.tap("", "Restore unsent message");
        assert_eq!(app.draft(), text);
        assert_eq!(app.visible_count("", "Remove notes.jpg"), 1);
        let retry = submit(&mut app, text, Ok(json!({"stopReason":"end_turn"})));
        assert_eq!(retry, sent);
        drop(app);
    }
}

#[test]
fn restoring_a_refused_prompt_swaps_its_entire_tray_and_draft() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    pick_photo(&mut app);
    app.type_text(INPUT, "with caption");
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    let first = app.received(&mut prompt);
    app.type_text(INPUT, "newer");
    let file = app.pick_file("later.txt");
    app.finish_pick(&file);
    app.reply(prompt, refuse());
    assert_eq!(app.visible_count("", "Remove notes.jpg"), 0);
    assert_eq!(app.visible_count("", "Remove later.txt"), 1);
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "with caption");
    assert_eq!(app.visible_count("", "Remove later.txt"), 0);
    let retry = submit(
        &mut app,
        "with caption",
        Ok(json!({"stopReason":"end_turn"})),
    );
    assert_eq!(retry, first);
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "newer");
    assert_eq!(app.visible_count("", "Remove later.txt"), 1);
    assert_eq!(app.visible_count("", "Remove notes.jpg"), 0);
    drop(app);
}

fn replay_received_prompt(app: &mut Journey) {
    let mut replay = app.hold(LOAD);
    open(app, "A");
    app.received(&mut replay);
    app.push_history("A", &history()[..1]);
    app.release_and_wait(replay);
    assert!(app.transcript_html().contains("inspect notes"));
}

#[test]
fn a_local_refusal_does_not_hide_a_later_receipt() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    submit(&mut app, "refused", refuse());
    submit(&mut app, "inspect notes", Ok(json!({})));
    replay_received_prompt(&mut app);
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "refused");
    assert_eq!(app.visible_count("", "Review message"), 0);
    assert_eq!(app.calls(PROMPT).len(), 2);
    drop(app);
}

#[test]
fn later_history_withdraws_only_the_matching_review() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    submit(&mut app, "inspect notes", Ok(json!({})));
    open(&mut app, "A");
    assert_eq!(app.visible_count("", "Review message"), 1);
    open(&mut app, "B");
    replay_received_prompt(&mut app);
    assert_eq!(app.visible_count("", "Review message"), 0);
    assert_eq!(app.calls(PROMPT).len(), 1);
    drop(app);
}

#[test]
fn a_load_result_waits_for_queued_replay_before_offering_review() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    submit(&mut app, "inspect notes", Ok(json!({})));
    let mut replay = app.hold(LOAD);
    open(&mut app, "A");
    app.received(&mut replay);
    let mut frames = vec![
        json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"A","update":{"sessionUpdate":"session_info_update","title":"A"}}});
        151
    ];
    frames.push(json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"A","update":history()[0]}}));
    for update in &history()[4..] {
        frames.push(json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"A","update":update}}));
    }
    app.queued_replay(replay, &frames);
    assert!(app.wait_for("Failed"), "{}", app.transcript_html());
    assert!(app.wait_for("Turn outcome unknown."));
    assert!(app.transcript_html().contains("inspect notes"));
    assert_eq!(app.visible_count("", "Review message"), 0);
    assert!(app.send_enabled());
    assert_eq!(app.calls(PROMPT).len(), 1);
    drop(app);
}

#[test]
fn each_replayed_row_reconciles_only_one_matching_turn() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    for _ in 0..2 {
        submit(&mut app, "inspect notes", Ok(json!({})));
        open(&mut app, "A");
        assert_eq!(app.visible_count("", "Review message"), 1);
    }
    for _ in 0..2 {
        open(&mut app, "B");
        replay_received_prompt(&mut app);
        assert_eq!(app.visible_count("", "Review message"), 1);
    }
    app.tap("", "Review message");
    assert_eq!(app.draft(), "inspect notes");
    assert_eq!(app.visible_count("", "Review message"), 0);
    assert_eq!(app.calls(PROMPT).len(), 2);
    drop(app);
}

#[test]
fn a_later_unrelated_history_row_does_not_hide_a_received_photo() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    pick_photo(&mut app);
    submit(&mut app, "inspect notes", Ok(json!({})));
    let mut replay = app.hold(LOAD);
    open(&mut app, "A");
    app.received(&mut replay);
    app.push_history("A", &history()[..4]);
    app.push_history(
        "A",
        &[json!({"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"other"}})],
    );
    app.release_and_wait(replay);
    assert!(app.transcript_html().contains("other"));
    assert_eq!(app.visible_count("", "Review message"), 0);
    assert_eq!(app.calls(PROMPT).len(), 1);
    drop(app);
}

#[test]
fn a_partial_reconnect_cannot_confirm_the_wrong_photo_on_the_next_socket() {
    let mut app = connect(Journey::features());
    open(&mut app, "A");
    pick_photo(&mut app);
    submit(&mut app, "inspect notes", Ok(json!({})));
    let mut partial = app.hold(LOAD);
    app.drop_goose_socket();
    app.received(&mut partial);
    app.push_history("A", &history()[..2]);
    app.reply(partial, refuse());
    assert!(!app.send_enabled());
    let mut complete = app.hold(LOAD);
    app.drop_goose_socket();
    app.received(&mut complete);
    let mut updates = history();
    updates[1]["content"]["data"] = json!("YmM=");
    app.push_history("A", &updates[..2]);
    app.release_and_wait(complete);
    assert!(app.send_enabled());
    assert_eq!(app.visible_count("", "Review message"), 1);
    app.tap("", "Review message");
    assert_eq!(app.draft(), "inspect notes");
    assert_eq!(app.visible_count("", "Remove notes.jpg"), 1);
    assert_eq!(app.calls(PROMPT).len(), 1);
    drop(app);
}

#[test]
fn a_new_pick_of_the_same_photo_is_independent_of_the_preview() {
    for navigate in [true, false] {
        let mut app = connect(Journey::goose());
        open(&mut app, "A");
        pick_photo(&mut app);
        let first = submit(&mut app, "earlier", refuse());
        assert_eq!(app.visible_count("", "Remove notes.jpg"), 1);
        if navigate {
            open(&mut app, "B");
            open(&mut app, "A");
        } else {
            app.tap("", "Remove notes.jpg");
        }
        assert_eq!(app.visible_count("", "Remove notes.jpg"), 0);
        app.type_text(INPUT, "newer");
        pick_photo(&mut app);
        app.tap("", "Restore unsent message");
        assert_eq!(app.draft(), "earlier");
        let success = Ok(json!({"stopReason":"end_turn"}));
        assert_eq!(submit(&mut app, "earlier", success.clone()), first);
        app.tap("", "Restore unsent message");
        assert_eq!(app.draft(), "newer");
        assert_eq!(app.visible_count("", "Remove notes.jpg"), 1);
        let newer = submit(&mut app, "newer", success);
        assert_eq!(
            newer["prompt"],
            json!([{"type":"text","text":"newer"},first["prompt"][1]])
        );
        assert_eq!(app.visible_count("", "Restore unsent message"), 0);
        assert_eq!(app.calls(PROMPT).len(), 3);
        drop(app);
    }
}

#[test]
fn restoring_an_earlier_refusal_does_not_park_a_later_preview_twice() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    let first = submit(&mut app, "text only", refuse());
    pick_photo(&mut app);
    let second = submit(&mut app, "with photo", refuse());
    assert_eq!(app.visible_count("", "Remove notes.jpg"), 1);
    for (text, original) in [("text only", first), ("with photo", second)] {
        app.tap("", "Restore unsent message");
        assert_eq!(app.draft(), text);
        let sent = submit(&mut app, text, Ok(json!({"stopReason":"end_turn"})));
        assert_eq!(sent, original);
    }
    assert_eq!(app.visible_count("", "Restore unsent message"), 0);
    assert_eq!(app.visible_count("", "Remove notes.jpg"), 0);
    assert_eq!(app.calls(PROMPT).len(), 4);
    drop(app);
}

#[test]
fn only_sending_the_live_preview_consumes_its_backup() {
    for repick in [true, false] {
        let mut app = connect(Journey::goose());
        open(&mut app, "A");
        pick_photo(&mut app);
        let first = submit(&mut app, "", refuse());
        if repick {
            app.tap("", "Remove notes.jpg");
            pick_photo(&mut app);
        }
        let sent = submit(&mut app, "", Ok(json!({"stopReason":"end_turn"})));
        assert_eq!(sent, first);
        assert_eq!(
            app.visible_count("", "Restore unsent message"),
            usize::from(repick)
        );
        assert_eq!(app.calls(PROMPT).len(), 2);
        drop(app);
    }
}

#[test]
fn warm_reopen_and_replay_are_distinct() {
    let loads_for_a = |app: &Journey| {
        app.calls(LOAD)
            .iter()
            .filter(|params| params["sessionId"] == "A")
            .count()
    };
    let exchange = [
        json!({"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"Review notes"}}),
        json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Notes reviewed"}}),
    ];
    let assert_exchange = |app: &Journey| {
        let transcript = app.transcript_html();
        assert_eq!(transcript.matches("Review notes").count(), 1);
        assert_eq!(transcript.matches("Notes reviewed").count(), 1);
        assert!(transcript.find("Review notes") < transcript.find("Notes reviewed"));
    };
    let replay_a = |app: &mut Journey| {
        let mut load = app.hold(LOAD);
        open(app, "A");
        assert_eq!(app.received(&mut load)["sessionId"], "A");
        app.push_history("A", &exchange);
        app.release_and_wait(load);
        assert_exchange(app);
    };

    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    let mut load_counts_for_a = vec![loads_for_a(&app)];
    app.type_text(INPUT, "Review notes");
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    let sent = app.received(&mut prompt);
    assert_eq!(sent["sessionId"], "A");
    assert_eq!(sent["prompt"][0], exchange[0]["content"]);
    app.push_history("A", &exchange[1..]);
    app.reply(prompt, Ok(json!({"stopReason":"end_turn"})));
    assert_exchange(&app);

    open(&mut app, "A");
    assert_exchange(&app);
    load_counts_for_a.push(loads_for_a(&app));
    open(&mut app, "B");
    assert!(app.visible("No messages yet."));
    replay_a(&mut app);
    load_counts_for_a.push(loads_for_a(&app));

    app.relaunch();
    app = connect(app);
    app.round_trip();
    assert_eq!(loads_for_a(&app), 2);
    replay_a(&mut app);
    load_counts_for_a.push(loads_for_a(&app));
    assert_eq!(load_counts_for_a, [1, 1, 2, 3]);
    assert_eq!(app.calls(PROMPT).len(), 1);
}

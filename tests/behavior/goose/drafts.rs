use super::{connect, Journey};
use serde_json::json;

const INPUT: &str = "Message goose…";
const PROMPT: &str = "session/prompt";

fn open(app: &mut Journey, title: &str) {
    app.open_chats();
    app.tap("", title);
    app.round_trip();
}

fn pick(app: &mut Journey, name: &str) {
    let file = app.pick_file(name);
    app.finish_pick(&file);
    assert_eq!(app.visible_count("", &format!("Remove {name}")), 1);
}

#[test]
fn listed_chats_keep_their_edited_drafts_and_files() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    app.type_text(INPUT, "retain123");
    pick(&mut app, "a.txt");
    open(&mut app, "B");
    assert_eq!(app.draft(), "");
    assert_eq!(app.visible_count("", "Remove a.txt"), 0);
    app.type_text(INPUT, "draft B");
    pick(&mut app, "b.txt");

    for (a, b) in [("retain123", "draft B"), ("edited A", "edited B")] {
        open(&mut app, "A");
        assert_eq!(app.draft(), a);
        assert_eq!(app.visible_count("", "Remove a.txt"), 1);
        assert_eq!(app.visible_count("", "Remove b.txt"), 0);
        app.type_text(INPUT, "edited A");
        open(&mut app, "B");
        assert_eq!(app.draft(), b);
        assert_eq!(app.visible_count("", "Remove b.txt"), 1);
        assert_eq!(app.visible_count("", "Remove a.txt"), 0);
        app.type_text(INPUT, "edited B");
    }
    app.round_trip();
    assert!(app.calls(PROMPT).is_empty());
    assert!(app.calls("session/new").is_empty());
    drop(app);
}

#[test]
fn clearing_or_sending_a_restored_draft_leaves_an_empty_composer() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    app.type_text(INPUT, "erase");
    pick(&mut app, "a.txt");
    open(&mut app, "B");
    pick(&mut app, "b.txt");
    open(&mut app, "A");
    assert_eq!(app.draft(), "erase");
    app.type_text(INPUT, "");
    app.tap("", "Remove a.txt");
    open(&mut app, "B");
    assert_eq!(app.visible_count("", "Remove b.txt"), 1);
    app.type_text(INPUT, "send");
    open(&mut app, "A");
    assert_eq!(app.draft(), "");
    assert_eq!(app.visible_count("", "Remove a.txt"), 0);
    open(&mut app, "B");
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    assert_eq!(
        app.received(&mut prompt),
        json!({
            "sessionId":"B",
            "prompt":[{"type":"text","text":"send"},{"type":"resource","resource":{
                "uri":"attachment:b.txt","mimeType":"text/plain","text":"a"
            }}]
        })
    );
    app.reply(prompt, Ok(json!({"stopReason":"end_turn"})));
    open(&mut app, "A");
    open(&mut app, "B");
    assert_eq!(app.draft(), "");
    assert_eq!(app.visible_count("", "Remove b.txt"), 0);
    assert_eq!(app.calls(PROMPT).len(), 1);
}

#[test]
fn a_draft_on_a_later_page_never_adds_a_local_row() {
    let mut app = connect(Journey::goose());
    app.tap("", "Load more");
    assert!(app.wait_for("D"));
    open(&mut app, "D");
    app.type_text(INPUT, "older");
    open(&mut app, "A");
    app.open_chats();
    app.refresh_goose();
    assert_eq!(app.titles(), ["A", "B"]);
    app.tap("", "Load more");
    assert!(app.wait_for("D"));
    assert_eq!(app.titles(), ["A", "B", "C", "D"]);
    open(&mut app, "D");
    assert_eq!(app.draft(), "older");
    assert!(app.calls(PROMPT).is_empty());
    drop(app);
}

#[test]
fn deleting_a_background_chat_forgets_its_draft_only_on_success() {
    for accepted in [false, true] {
        let mut app = connect(Journey::goose());
        open(&mut app, "A");
        app.type_text(INPUT, "old");
        pick(&mut app, "old.txt");
        open(&mut app, "B");
        app.open_chats();
        let mut delete = app.hold("session/delete");
        app.tap("A", "Delete");
        app.tap("Delete this chat?", "Delete");
        assert_eq!(app.received(&mut delete)["sessionId"], "A");
        if accepted {
            app.release_and_wait(delete);
            assert_eq!(app.titles(), ["B"]);
            // A new row with the deleted ID must not inherit the draft.
            app.refresh_goose();
        } else {
            app.reply(delete, Err(json!({"code":-32000,"message":"read only"})));
        }
        open(&mut app, "A");
        assert_eq!(app.draft(), if accepted { "" } else { "old" });
        assert_eq!(
            app.visible_count("", "Remove old.txt"),
            usize::from(!accepted)
        );
        assert!(app.calls(PROMPT).is_empty());
        drop(app);
    }
}

#[test]
fn only_a_reconnect_within_the_same_login_keeps_background_drafts() {
    for replace in [false, true] {
        let mut app = connect(Journey::goose());
        open(&mut app, "A");
        app.type_text(INPUT, "private");
        pick(&mut app, "private.txt");
        open(&mut app, "B");
        app.open_settings();
        if replace {
            app.type_text("GOOSE_SERVER__SECRET_KEY value", "replacement");
        }
        app.tap("", "Reconnect");
        assert!(app.wait_for("A"));
        open(&mut app, "A");
        assert_eq!(app.calls("initialize").len(), 2);
        assert_eq!(app.draft(), if replace { "" } else { "private" });
        assert_eq!(
            app.visible_count("", "Remove private.txt"),
            usize::from(!replace)
        );
        assert!(app.calls(PROMPT).is_empty());
        drop(app);
    }
}

#[test]
fn switching_chats_keeps_independent_picks_separate_from_a_refusal_preview() {
    let mut app = connect(Journey::goose());
    open(&mut app, "A");
    app.type_text(INPUT, "refused");
    pick(&mut app, "old.txt");
    let mut prompt = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut prompt);
    app.reply(prompt, Err(json!({"code":-32000,"message":"refused"})));
    assert_eq!(app.visible_count("", "Remove old.txt"), 1);
    app.type_text(INPUT, "later");
    pick(&mut app, "later.txt");
    open(&mut app, "B");
    open(&mut app, "A");
    assert_eq!(app.draft(), "later");
    assert_eq!(app.visible_count("", "Remove later.txt"), 1);
    assert_eq!(app.visible_count("", "Remove old.txt"), 0);
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "refused");
    assert_eq!(app.visible_count("", "Remove old.txt"), 1);
    assert_eq!(app.visible_count("", "Remove later.txt"), 0);
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "later");
    assert_eq!(app.visible_count("", "Remove later.txt"), 1);
    assert_eq!(app.visible_count("", "Remove old.txt"), 0);
    assert_eq!(app.calls(PROMPT).len(), 1);
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[test]
fn confirming_the_desktop_first_prompt_keeps_a_parked_follow_up() {
    let mut app = super::chat_app(Journey::desktop_home());
    assert!(app.wait_for("default"));
    app.type_text("Ask goose anything…", "first");
    let mut first = app.hold(PROMPT);
    app.tap("", "Start a chat");
    assert_eq!(app.received(&mut first)["sessionId"], "s_new");
    app.type_text(INPUT, "next");
    pick(&mut app, "next.txt");
    app.tap("", "second");
    assert!(app.wait_for("second model"));
    assert_eq!(app.draft(), "");
    app.release_and_wait(first);
    app.refresh_goose();
    assert_eq!(app.titles(), ["original", "second"]);
    let mut list = app.hold("session/list");
    app.refresh_feature("chats");
    app.received(&mut list);
    app.reply(
        list,
        Ok(json!({"sessions":[
            {"sessionId":"s_new","title":"sent chat","cwd":"/demo"}
        ]})),
    );
    app.tap("", "sent chat");
    app.round_trip();
    assert_eq!(app.draft(), "next");
    assert_eq!(app.visible_count("", "Remove next.txt"), 1);
    assert_eq!(app.calls(PROMPT).len(), 1);
}

#[test]
fn a_new_blank_chat_becomes_reachable_once_it_has_unsent_input() {
    let mut app = connect(Journey::goose());
    app.tap("", "New chat");
    assert!(app.wait_for("Session"));
    app.open_chats();
    app.refresh_goose();
    assert_eq!(app.titles(), ["A", "B"]);
    app.tap("", "New chat");
    assert!(app.wait_for("Session"));
    app.type_text(INPUT, "unsent");
    pick(&mut app, "new.txt");
    app.open_chats();
    assert_eq!(app.titles(), ["A", "B", "Draft · created"]);
    open(&mut app, "A");
    assert_eq!(app.draft(), "");
    app.open_chats();
    app.refresh_goose();
    assert_eq!(app.titles(), ["A", "B", "Draft · created"]);
    open(&mut app, "Draft · created");
    assert_eq!(app.draft(), "unsent");
    assert_eq!(app.visible_count("", "Remove new.txt"), 1);
    assert!(app.calls(PROMPT).is_empty());
    drop(app);
}

#[test]
fn a_late_pick_cannot_enter_a_replacement_chat_with_the_same_id() {
    for deleted in [false, true] {
        let mut app = connect(Journey::goose());
        open(&mut app, "A");
        app.type_text(INPUT, "old draft");
        pick(&mut app, "old.txt");
        let late = app.pick_file("late.txt");
        open(&mut app, "B");
        app.open_chats();
        if deleted {
            let mut delete = app.hold("session/delete");
            app.tap("A", "Delete");
            app.tap("Delete this chat?", "Delete");
            assert_eq!(app.received(&mut delete)["sessionId"], "A");
            app.release_and_wait(delete);
            app.refresh_goose();
            open(&mut app, "A");
        } else {
            let mut create = app.hold("session/new");
            app.tap("", "New chat");
            app.received(&mut create);
            app.reply(create, Ok(json!({"sessionId":"A"})));
        }
        assert_eq!(app.draft(), "");
        assert_eq!(app.visible_count("", "Remove old.txt"), 0);
        assert!(!app.visible("Reading a file…"));
        app.finish_pick(&late);
        assert_eq!(app.visible_count("", "Remove late.txt"), 0);
        pick(&mut app, "fresh.txt");
        app.round_trip();
        assert!(app.calls(PROMPT).is_empty());
        drop(app);
    }
}

#[test]
fn confirming_a_new_chats_first_prompt_keeps_the_parked_follow_up() {
    let mut app = connect(Journey::goose());
    app.tap("", "New chat");
    assert!(app.wait_for("Session"));
    app.type_text(INPUT, "first");
    let mut first = app.hold(PROMPT);
    app.tap("", "Send");
    assert_eq!(app.received(&mut first)["sessionId"], "created");
    app.type_text(INPUT, "next");
    pick(&mut app, "next.txt");
    open(&mut app, "B");
    assert_eq!(app.draft(), "");
    assert_eq!(app.visible_count("", "Remove next.txt"), 0);
    app.reply(first, Ok(json!({"stopReason":"end_turn"})));
    app.open_chats();
    app.refresh_goose();
    assert_eq!(app.titles(), ["A", "B"]);
    let mut list = app.hold("session/list");
    app.refresh_feature("chats");
    app.received(&mut list);
    app.reply(
        list,
        Ok(json!({"sessions":[
            {"sessionId":"created","title":"sent chat","cwd":"/demo"}
        ]})),
    );
    open(&mut app, "sent chat");
    assert_eq!(app.draft(), "next");
    assert_eq!(app.visible_count("", "Remove next.txt"), 1);
    assert_eq!(app.calls(PROMPT).len(), 1);
}

#[test]
fn a_refused_first_prompt_survives_a_failed_load_of_its_unlisted_chat() {
    let mut app = connect(Journey::goose());
    app.tap("", "New chat");
    assert!(app.wait_for("Session"));
    app.type_text(INPUT, "first");
    pick(&mut app, "first.txt");
    let mut first = app.hold(PROMPT);
    app.tap("", "Send");
    assert_eq!(app.received(&mut first)["sessionId"], "created");
    open(&mut app, "B");
    app.type_text(INPUT, "other");
    let unavailable = Err(json!({"code":-32000,"message":"session unavailable"}));
    app.reply(first, unavailable.clone());
    assert_eq!(app.draft(), "other");
    assert_eq!(app.visible_count("", "Restore unsent message"), 0);
    assert_eq!(app.visible_count("", "Remove first.txt"), 0);
    app.open_chats();
    app.refresh_goose();
    let mut load = app.hold("session/load");
    app.tap("", "Draft · created");
    assert_eq!(app.received(&mut load)["sessionId"], "created");
    app.reply(load, unavailable);
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "first");
    assert_eq!(app.visible_count("", "Remove first.txt"), 1);
    open(&mut app, "B");
    assert_eq!(app.draft(), "other");
    assert_eq!(app.visible_count("", "Remove first.txt"), 0);
    assert_eq!(app.calls(PROMPT).len(), 1);
}

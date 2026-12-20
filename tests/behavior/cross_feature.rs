mod configuration;
mod connections;
mod permissions;
mod refresh;
mod session_settings;
mod standalone;
mod storage;

use crate::support::Journey;
use serde_json::json;

const KEY: &str = "GOOSE_SERVER__SECRET_KEY value";
const URL: &str = "https://goose-box.tailnet-name.ts.net";
const SET_CONFIG: &str = "session/set_config_option";

fn connected_goose() -> Journey {
    let mut app = Journey::goose_accounts();
    app.type_text(URL, &app.url());
    app.type_text(KEY, "synthetic-a");
    app.type_text("/home/you/projects", "/demo");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("A chat"));
    app
}

fn pair_with_manager(app: &mut crate::support::Journey, manager: &crate::support::Manager) {
    app.type_text("https://goose-box.tailnet-name.ts.net", &app.url());
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("/home/you/projects", "/demo");
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
}

fn change_manager(
    app: &mut crate::support::Journey,
    manager: &crate::support::Manager,
    action: &str,
) {
    app.visit_root("Settings");
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-b");
    app.tap("", action);
    if action == "Save & Connect" {
        assert!(app.wait_for("B"));
    } else {
        assert!(app.wait_for("Second chat"));
    }
    app.visit_root("Code");
    assert!(app.wait_for("Second chat"), "manager B did not replace A");
}

fn feature_app() -> Journey {
    let mut app = Journey::features();
    app.type_text(URL, &app.url());
    app.type_text(KEY, "synthetic-a");
    app.type_text("/home/you/projects", "/demo");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    app
}

#[test]
fn skill_drafts_reuse_an_open_chat_or_start_one() {
    let use_skill = |active: bool| {
        let mut app = feature_app();
        if active {
            app.tap("", "A");
        }
        app.visit_root("Skills");
        assert!(app.wait_for("B skill"));
        app.tap("", "B skill");
        app.tap("", "Use this skill");
        assert!(app.wait_for(if active { "A" } else { "Session" }));
        assert_eq!(app.draft(), "Use the B skill skill: ");
        app.type_text("Message goose…", "edited");
        assert_eq!(app.draft(), "edited");
        app.round_trip();
        (
            app.calls("session/new").len(),
            app.calls("session/prompt").len(),
        )
    };
    let (skill_reuse_creates, reuse_prompts) = use_skill(true);
    let (skill_fresh_creates, fresh_prompts) = use_skill(false);
    let draft_prompts = reuse_prompts + fresh_prompts;
    assert_eq!(
        (skill_reuse_creates, skill_fresh_creates, draft_prompts),
        (0, 1, 0)
    );
}

fn recipe_chat(with_prompt: bool) -> Journey {
    let mut app = super::goose::chat_app(Journey::chat_start());
    app.tap("", "original");
    app.type_text("Message goose…", "keep me");
    let pick = app.pick_file("a.txt");
    app.finish_pick(&pick);
    let mut listing = app.hold("recipes/list");
    app.visit_root("Recipes");
    app.received(&mut listing);
    let mut recipe = json!({"title":"Daily notes","description":"Summary"});
    if with_prompt {
        recipe["prompt"] = json!("recipe prompt");
    }
    app.reply(
        listing,
        Ok(json!({"recipes":[{
            "id":"r1","recipe":recipe,"file_path":"/demo/r1.yaml",
            "last_modified":"2026-08-23T18:42:11Z","schedule_cron":null
        }]})),
    );
    assert!(app.wait_for("Daily notes"));
    app.tap("", "Daily notes");
    app.round_trip();
    assert!(app.wait_for("Run"));
    app
}

#[test]
fn recipe_starts_an_editable_draft_and_never_submits_it() {
    let recipe_drafts = [true, false].map(|with_prompt| {
        let mut app = recipe_chat(with_prompt);
        app.tap("", "Run");
        assert!(app.wait_for("Session"));
        let draft = app.draft();
        app.type_text("Message goose…", "edited");
        assert_eq!(app.draft(), "edited");
        app.round_trip();
        let expected = json!({
            "cwd":"/demo", "mcpServers":[], "_meta":{"client":"goose-mobile","recipeId":"r1"}
        });
        assert_eq!(app.calls("session/new"), [expected]);
        assert!(app.calls("session/prompt").is_empty());
        assert_eq!(app.visible_count("", "Remove a.txt"), 0);
        draft
    });
    assert_eq!(recipe_drafts, ["recipe prompt", ""]);
}

#[test]
fn refused_recipe_keeps_the_source_session_and_tray() {
    let mut app = recipe_chat(true);
    let mut create = app.hold("session/new");
    app.tap("", "Run");
    app.received(&mut create);
    assert_eq!(app.draft(), "keep me");
    app.reply(create, Err(json!({"code":-32000,"message":"refused"})));
    assert!(app.visible("Failed to create session: refused"));
    let creation_refusal_prompts = app.calls("session/prompt").len();
    assert!(app.visible("original"));
    let restored_text = app.draft();
    assert_eq!(app.visible_count("", "Remove a.txt"), 1);
    let mut prompt = app.hold("session/prompt");
    app.tap("", "Send");
    let sent = app.received(&mut prompt);
    app.release_and_wait(prompt);
    drop(app);
    let session_after_refusal = sent["sessionId"].as_str().unwrap_or_default();
    assert_eq!(
        (creation_refusal_prompts, session_after_refusal),
        (0, "original")
    );
    let restored_files: Vec<_> = sent["prompt"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|block| {
            block["resource"]["uri"]
                .as_str()?
                .strip_prefix("attachment:")
        })
        .collect();
    assert_eq!(
        (restored_text.as_str(), restored_files.as_slice()),
        ("keep me", ["a.txt"].as_slice())
    );
    assert_eq!(sent["prompt"][0]["text"], "keep me");
}

fn select_skill(app: &mut Journey) {
    app.visit_root("Skills");
    assert!(app.wait_for("B skill"));
    app.tap("", "B skill");
    app.tap("", "Use this skill");
}

#[test]
fn skill_preparation_supersedes_a_pending_chat_start() {
    for recipe in [false, true] {
        let mut app = if recipe {
            recipe_chat(true)
        } else {
            let mut app = super::goose::chat_app(Journey::chat_start());
            app.tap("", "original");
            let pick = app.pick_file("a.txt");
            app.finish_pick(&pick);
            app
        };
        let mut create = app.hold("session/new");
        app.tap("", if recipe { "Run" } else { "New chat" });
        app.received(&mut create);
        select_skill(&mut app);
        assert_eq!(app.draft(), "Use the B skill skill: ");
        app.release_and_wait(create);
        assert_eq!(app.draft(), "Use the B skill skill: ");
        assert!(app.visible("original"));
        assert_eq!(app.visible_count("", "Remove a.txt"), 1);
        assert_eq!(app.calls("session/new").len(), 1);
        assert!(app.calls("session/prompt").is_empty());
        drop(app);
    }
}

#[test]
fn delayed_prepared_drafts_open_only_in_the_created_session() {
    for (recipe, expected) in [(true, "recipe prompt"), (false, "Use the B skill skill: ")] {
        let mut app = if recipe {
            recipe_chat(true)
        } else {
            super::goose::chat_app(Journey::chat_start())
        };
        let mut creation = app.hold("session/new");
        if recipe {
            app.tap("", "Run");
        } else {
            select_skill(&mut app);
        }
        app.received(&mut creation);
        app.open_chats();
        app.tap("", "second");
        assert!(app.wait_for("second model"));
        app.type_text("Message goose…", "B");
        let pick = app.pick_file("b.txt");
        app.finish_pick(&pick);
        app.release_and_wait(creation);
        assert_eq!(app.draft(), "B");
        assert!(app.visible("second"));
        assert_eq!(app.visible_count("", "Remove b.txt"), 1);
        assert_eq!(app.visible_count("", "Restore unsent message"), 0);
        app.open_chats();
        super::goose::open_first_chat(&mut app);
        assert_eq!(app.draft(), expected);
        assert_eq!(app.visible_count("", "Remove b.txt"), 0);
        assert_eq!(app.calls("session/new").len(), 1);
        assert!(app.calls("session/prompt").is_empty());
        drop(app);
    }
}

fn delayed_recipe() -> Journey {
    let mut app = recipe_chat(true);
    let mut creation = app.hold("session/new");
    app.tap("", "Run");
    app.received(&mut creation);
    app.open_chats();
    app.tap("", "second");
    app.release_and_wait(creation);
    assert!(app.visible("second"));
    app
}

#[test]
fn a_reused_session_id_never_recovers_the_previous_recipe() {
    let mut app = delayed_recipe();
    // An external deletion is invisible until Goose returns the same ID
    // for a distinct create. Both session/new replies return s_new.
    let mut creation = app.hold("session/new");
    app.tap("", "New chat");
    app.received(&mut creation);
    app.release_and_wait(creation);
    assert_eq!(app.draft(), "");
    app.type_text("Message goose…", "replacement");
    let mut prompt = app.hold("session/prompt");
    app.tap("", "Send");
    assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
    app.release_and_wait(prompt);
    app.open_chats();
    app.tap("", "second");
    app.open_chats();
    let mut list = app.hold("session/list");
    app.refresh_feature("chats");
    app.received(&mut list);
    app.reply(
        list,
        Ok(json!({"sessions":[
            {"sessionId":"s_new","title":"replacement","cwd":"/demo","_meta":{"messageCount":1}}
        ]})),
    );
    assert_eq!(app.titles(), ["replacement"]);
    app.tap("", "replacement");
    app.round_trip();
    assert_eq!(app.draft(), "");
    assert_eq!(app.visible_count("", "Restore unsent message"), 0);
}

#[test]
fn deleting_an_unlisted_draft_removes_its_local_row_and_text() {
    let mut app = delayed_recipe();
    app.open_chats();
    app.refresh_goose();
    assert_eq!(app.visible_count("", "Draft · s_new"), 1);
    app.tap("Draft · s_new", "Delete");
    let mut delete = app.hold("session/delete");
    app.tap("Delete this chat?", "Delete");
    assert_eq!(app.received(&mut delete)["sessionId"], "s_new");
    app.release_and_wait(delete);
    app.refresh_goose();
    assert_eq!(app.visible_count("", "Draft · s_new"), 0);
    let mut list = app.hold("session/list");
    app.refresh_feature("chats");
    app.received(&mut list);
    app.reply(
        list,
        Ok(json!({"sessions":[
            {"sessionId":"s_new","title":"replacement","cwd":"/demo","_meta":{"messageCount":1}}
        ]})),
    );
    app.tap("", "replacement");
    assert_eq!(app.draft(), "");
}

#[test]
fn a_reused_open_id_replaces_the_old_composer_and_tray() {
    let mut app = recipe_chat(true);
    let mut creation = app.hold("session/new");
    app.tap("", "Run");
    app.received(&mut creation);

    // Goose reuses this ID after an external deletion. We can still open
    // the earlier conversation before the new session reply reaches us.
    app.open_chats();
    let mut list = app.hold("session/list");
    app.refresh_feature("chats");
    app.received(&mut list);
    app.reply(
        list,
        Ok(json!({"sessions":[
            {"sessionId":"s_new","title":"older chat","cwd":"/demo","_meta":{"messageCount":1}}
        ]})),
    );
    app.tap("", "older chat");
    app.round_trip();
    app.type_text("Message goose…", "old text");
    let pick = app.pick_file("old.txt");
    app.finish_pick(&pick);
    assert_eq!(app.visible_count("", "Remove old.txt"), 1);
    app.release_and_wait(creation);
    assert_eq!(app.draft(), "recipe prompt");
    assert_eq!(app.visible_count("", "Remove old.txt"), 0);
    app.open_chats();
    super::goose::open_first_chat(&mut app);
    assert_eq!(app.draft(), "recipe prompt");
    app.open_chats();
    app.tap("", "second");
    assert_eq!(app.draft(), "");
    app.open_chats();
    super::goose::open_first_chat(&mut app);
    assert_eq!(app.draft(), "recipe prompt");
    assert_eq!(app.visible_count("", "Remove old.txt"), 0);
    assert!(app.calls("session/prompt").is_empty());
    drop(app);
}

#[test]
fn a_delete_after_the_first_prompt_still_closes_the_same_chat() {
    for replaced in [false, true] {
        let mut app = recipe_chat(true);
        app.tap("", "Run");
        assert!(app.wait_for("Session"));
        let mut prompt = app.hold("session/prompt");
        app.tap("", "Send");
        assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
        app.tap("", "More");
        app.tap("", "Delete chat");
        let mut delete = app.hold("session/delete");
        app.tap("Delete this chat?", "Delete");
        assert_eq!(app.received(&mut delete)["sessionId"], "s_new");
        app.release_and_wait(prompt);
        if replaced {
            let mut next = app.hold("session/new");
            app.tap("", "New chat");
            app.received(&mut next);
            app.release_and_wait(next);
            app.type_text("Message goose…", "replacement");
        }
        app.release_and_wait(delete);
        if replaced {
            assert_eq!(app.draft(), "replacement");
            assert_eq!(app.visible_count("", "Send"), 1);
        } else {
            assert!(app.visible("second"));
            assert_eq!(app.visible_count("", "Send"), 0);
            assert_eq!(app.visible_count("", "Draft · s_new"), 0);
        }
        assert_eq!(app.calls("session/prompt").len(), 1);
    }
}

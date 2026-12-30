use super::{feature_app, Journey, KEY, URL};
use serde_json::json;

fn switch_server(app: &mut Journey, url: &str, expected: &str) {
    app.visit_root("Settings");
    app.type_text(URL, url);
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Reconnect");
    assert!(app.wait_for(expected));
}

fn pending_turn_after_close(local: bool) -> Journey {
    let mut app = feature_app();
    let old = app.defer_close();
    let b = app.second_endpoint();
    switch_server(&mut app, &b, "B chat");
    app.tap("", "B chat");
    assert!(app.wait_for_history("B-only"));
    app.round_trip();
    let mut next = app.hold("B/next-chunk");
    app.type_text("Message goose…", "B turn");
    app.tap("", "Send");
    app.received(&mut next);
    assert!(app.wait_for("Allow once"));
    app.wait_for_saved_request("B request");
    app.finish_close(&old, local);
    assert_eq!(app.visible_count("", "Stop"), 1);
    assert_eq!(app.visible_count("", "Allow once"), 1);
    next.release();
    assert!(app.wait_for_history("B next chunk"));
    app
}

fn live_turn_after_close(local: bool) {
    let mut app = pending_turn_after_close(local);
    app.tap("", "Allow once");
    app.round_trip();
    let decisions = app.calls("B/decision");
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0]["id"], 7);
    assert_eq!(decisions[0]["result"]["outcome"]["optionId"], "once");
    assert_eq!(app.calls("B/initialize").len(), 1);
    drop(app);
}

#[test]
fn retired_connection_preserves_interrupted_approval_after_restart() {
    for local in [true, false] {
        let mut app = pending_turn_after_close(local);
        app.relaunch();
        app.assert_no_saved_credentials();
        app.type_text(KEY, "synthetic-b");
        app.tap("", "Save & Connect");
        assert!(app.wait_for("B chat"));
        app.tap("", "B chat");
        assert!(app.wait_for_history("B-only"));
        assert_eq!(app.visible_count("", "Allow once"), 0);
        assert_eq!(app.visible_count("", "Dismiss"), 1);
        assert!(app.visible(
            "B request was waiting on your answer when the app closed. Review the chat before trying again."
        ));
        assert_eq!(app.calls("B/session/prompt").len(), 1);
        assert!(app.calls("B/decision").is_empty());
        drop(app);
    }
}

#[test]
fn retired_connection_cannot_clear_replacement() {
    live_turn_after_close(true);
    live_turn_after_close(false);

    let mut app = feature_app();
    app.visit_root("Skills");
    assert!(app.wait_for("B skill"));
    let mut files = app.hold("sources/list");
    let mut builtins = app.hold("sources/list");
    app.refresh_feature("skills");
    assert_eq!(app.received(&mut files)["type"], "skill");
    app.reply(files, Ok(json!({"sources":[]})));
    assert_eq!(app.received(&mut builtins)["type"], "builtinSkill");
    let mut extensions = app.hold("config/extensions/list");
    app.visit_root("Extensions");
    app.received(&mut extensions);
    let mut poll = app.hold("schedules/list");
    app.poll_scheduler();
    app.received(&mut poll);
    let old = app.defer_close();
    let b = app.features_endpoint();
    switch_server(&mut app, &b, "B");
    app.visit_root("Skills");
    assert!(app.wait_for("B skill"));
    app.reply_on(
        &old,
        builtins,
        Err(json!({"code":-32603,"message":"A partial"})),
    );
    assert!(!app.visible("Some skills are missing: A partial"));
    assert!(app.visible("B skill"));
    app.visit_root("Extensions");
    assert!(app.wait_for("B extension"));
    app.reply_on(
        &old,
        extensions,
        Ok(json!({"extensions":[],"warnings":["A warning"]})),
    );
    assert!(!app.visible("A warning"));
    assert!(app.visible("B extension"));
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    app.reply_on(
        &old,
        poll,
        Err(json!({"code":-32601,"message":"Method not found"})),
    );
    assert!(app.visible("B job"));
    drop(app);
}

#[test]
fn scheduling_save_reaches_only_b() {
    let mut app = feature_app();
    app.visit_root("Recipes");
    assert!(app.wait_for("Daily notes"));
    app.tap("", "Daily notes");
    let mut unsupported = app.hold("recipes/schedule");
    app.tap("", "Schedule");
    app.tap("", "Save");
    assert!(app.received(&mut unsupported)["cron_schedule"].is_null());
    let old = app.defer_close();
    let b = app.features_endpoint();
    switch_server(&mut app, &b, "B");
    app.visit_root("Recipes");
    assert!(app.wait_for("Daily notes"));
    app.tap("", "Daily notes");
    app.reply_on(
        &old,
        unsupported,
        Err(json!({
            "code": -32601,
            "message": "Method not found",
            "data": "Scheduled recipe execution is not enabled"
        })),
    );
    assert_eq!(app.visible_count("", "Schedule"), 1);
    app.tap("", "Schedule");
    app.tap("", "Repeat");
    app.tap("", "Every day");
    app.tap("", "Save");
    app.round_trip();
    let method = "_goose/unstable/recipes/schedule";
    assert_eq!(old.calls(method), [json!({"id":"r1","cron_schedule":null})]);
    let saves_on_a = old
        .calls(method)
        .into_iter()
        .filter(|params| params["cron_schedule"].is_string())
        .count();
    let saves_on_b = app.calls(method);
    assert_eq!((saves_on_a, saves_on_b.len()), (0, 1));
    assert_eq!(
        saves_on_b[0],
        json!({"id":"r1","cron_schedule":"0 0 9 * * *"})
    );
    assert!(app.visible("Schedule"));
    drop(app);
}

#[test]
fn reconnect_discards_old_polls_on_either_side_of_the_next_refresh() {
    for old_first in [true, false] {
        let mut app = feature_app();
        let url = app.url();
        switch_server(&mut app, &url, "B");
        app.visit_root("Scheduler");
        assert!(app.wait_for("B job"));
        let mut poll = app.hold("schedules/list");
        app.poll_scheduler();
        app.received(&mut poll);
        let old = app.defer_close();
        let dial = app.start_dial("synthetic-b");
        let mut latest = app.hold("schedules/list");
        assert!(app.finish_dial(dial));
        app.received(&mut latest);
        if old_first {
            app.reply_on(&old, poll, Ok(json!({"jobs":[]})));
            assert!(app.refreshing());
            app.release_and_wait(latest);
        } else {
            app.release_and_wait(latest);
            app.reply_on(&old, poll, Ok(json!({"jobs":[]})));
        }
        assert!(app.visible("B job"));
        assert!(!app.refreshing());
        drop(app);
    }
}

#[test]
fn competing_refreshes_keep_the_latest_result_and_spinner() {
    let mut app = feature_app();
    app.visit_root("Extensions");
    assert!(app.wait_for("B extension"));
    let mut early = app.hold("config/extensions/list");
    app.refresh_feature("extensions");
    app.received(&mut early);
    let mut latest = app.hold("config/extensions/list");
    app.refresh_feature("extensions");
    app.received(&mut latest);
    app.reply(
        early,
        Ok(json!({"extensions":[],"warnings":["stale warning"]})),
    );
    assert!(app.refreshing());
    assert!(!app.visible("stale warning"));
    assert!(app.visible("B extension"));
    app.release_and_wait(latest);
    assert!(!app.refreshing());

    app.visit_root("Skills");
    assert!(app.wait_for("B skill"));
    let mut files = app.hold("sources/list");
    let mut builtins = app.hold("sources/list");
    app.refresh_feature("skills");
    app.received(&mut files);
    app.reply(files, Ok(json!({"sources":[]})));
    app.received(&mut builtins);
    let mut fresh_files = app.hold("sources/list");
    let mut fresh_builtin = app.hold("sources/list");
    app.refresh_feature("skills");
    app.received(&mut fresh_files);
    fresh_files.release();
    assert_eq!(app.received(&mut fresh_builtin)["type"], "builtinSkill");
    app.release_and_wait(fresh_builtin);
    app.reply(
        builtins,
        Err(json!({"code":-32603,"message":"stale skill"})),
    );
    assert!(!app.visible("Some skills are missing: stale skill"));
    assert!(app.visible("B skill"));
    drop(app);
}

#[test]
fn scheduler_poll_and_same_job_history_cannot_overwrite_a_pull() {
    let mut app = feature_app();
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    let mut poll = app.hold("schedules/list");
    app.poll_scheduler();
    app.received(&mut poll);
    let mut history = app.hold("schedules/sessions/list");
    app.tap("", "B job");
    app.received(&mut history);
    app.refresh_feature("scheduler");
    assert!(app.wait_for("B run"));
    app.reply(history, Ok(json!({"sessions":[]})));
    assert!(app.visible("B run"));
    app.reply(poll, Ok(json!({"jobs":[]})));
    assert!(app.visible("B run"));
    drop(app);
}

#[test]
fn feature_lists_retry_initial_and_refresh_failures_and_accept_empty_success() {
    let cases = [
        (
            "Recipes", "recipes", "recipes/list", "Daily notes", json!({"recipes":[]}),
            "No recipes yet. Ask goose in a chat to save one, or add one in goose Desktop.",
        ),
        (
            "Scheduler", "scheduler", "schedules/list", "B job", json!({"jobs":[]}),
            "Open Recipes",
        ),
        (
            "Skills", "skills", "sources/list", "B skill", json!({"sources":[]}),
            "No skills yet. goose loads them from SKILL.md files under ~/.agents/skills/ or .agents/skills/ in your project.",
        ),
        (
            "Extensions", "extensions", "config/extensions/list", "B extension",
            json!({"extensions":[]}), "No extensions configured yet.",
        ),
    ];
    for (destination, feature, method, row, empty, message) in cases {
        let mut app = feature_app();
        let failure = Err(json!({"code":-32603,"message":"retry later"}));
        for initial in [true, false] {
            let mut reply = app.hold(method);
            let builtin = (feature == "skills").then(|| app.hold(method));
            if initial {
                app.visit_root(destination);
            } else {
                app.refresh_feature(feature);
            }
            app.received(&mut reply);
            assert!(app.refreshing(), "{destination}");
            assert_eq!(app.visible(row), !initial, "{destination}");
            app.reply(reply, failure.clone());
            if let Some(mut second) = builtin {
                app.received(&mut second);
                app.reply(second, failure.clone());
            }
            assert!(app.wait_for("retry later"), "{destination}");
            assert_eq!(app.visible(row), !initial, "{destination}");
            assert!(!app.visible(message), "{destination}");
            assert!(!app.refreshing());
            if initial {
                app.refresh_feature(feature);
                assert!(app.wait_for(row), "{destination}");
            }
        }
        let mut reply = app.hold(method);
        app.refresh_feature(feature);
        app.received(&mut reply);
        app.reply(reply, Ok(empty));
        assert!(app.wait_for(message), "{destination}");
        assert!(!app.visible(row));
        assert!(!app.refreshing());
        drop(app);
    }
}

#[test]
fn retired_feature_edits_cannot_refresh_or_warn_on_the_replacement() {
    let mut app = feature_app();
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    let mut pause = app.hold("schedules/pause");
    app.tap("B job", "Pause");
    app.received(&mut pause);
    app.visit_root("Extensions");
    assert!(app.wait_for("B extension"));
    let mut enable = app.hold("config/extensions/set-enabled");
    app.tap("", "Enable");
    app.received(&mut enable);
    let old = app.defer_close();
    let b = app.features_endpoint();
    switch_server(&mut app, &b, "B");
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    app.reply_on(&old, pause, Ok(json!({})));
    app.reply_on(
        &old,
        enable,
        Err(json!({"code":-32603,"message":"A refused"})),
    );
    assert_eq!(app.calls("_goose/unstable/schedules/list").len(), 1);
    assert!(app
        .calls("_goose/unstable/config/extensions/list")
        .is_empty());
    assert!(app.visible("B job"));
    drop(app);
}

#[test]
fn reconnect_retires_an_active_pull_before_the_new_handshake_finishes() {
    let mut app = feature_app();
    app.visit_root("Extensions");
    assert!(app.wait_for("B extension"));
    let mut pull = app.hold("config/extensions/list");
    app.refresh_feature("extensions");
    app.received(&mut pull);
    assert!(app.refreshing());
    let mut handshake = app.hold("initialize");
    let dial = app.start_dial("synthetic-a");
    app.received(&mut handshake);
    assert!(!app.refreshing(), "the closed socket still owns a spinner");
    assert!(app.visible("B extension"));
    pull.release();
    handshake.release();
    assert!(app.finish_dial(dial));
    assert!(app.wait_for("B extension"));
    drop(app);
}

#[test]
fn scheduler_pause_supersedes_a_pull_with_a_pre_edit_snapshot() {
    let mut app = feature_app();
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    let mut before = app.hold("schedules/list");
    app.refresh_feature("scheduler");
    app.received(&mut before);
    assert!(app.refreshing());
    app.poll_scheduler();
    app.round_trip();
    assert_eq!(app.calls("_goose/unstable/schedules/list").len(), 2);

    let mut pause = app.hold("schedules/pause");
    let mut after = app.hold("schedules/list");
    app.tap("B job", "Pause");
    assert_eq!(app.received(&mut pause)["scheduleId"], "B job");
    app.release_and_wait(pause);
    app.round_trip();
    assert_eq!(app.calls("_goose/unstable/schedules/list").len(), 3);
    app.received(&mut after);
    app.reply(after, Ok(json!({"jobs":[{
        "id":"B job","source":"/demo/r1.yaml","cron":"0 0 2 * * *","currentlyRunning":false,"paused":true
    }]})));
    assert_eq!(app.visible_count("B job", "Resume"), 1);
    app.release_and_wait(before);
    assert!(!app.refreshing());
    assert_eq!(app.visible_count("B job", "Resume"), 1);
    assert_eq!(app.visible_count("B job", "Pause"), 0);
    drop(app);
}

#[test]
fn scheduler_stale_unsupported_poll_cannot_disable_the_next_pull() {
    let mut app = feature_app();
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    let mut poll = app.hold("schedules/list");
    app.poll_scheduler();
    app.received(&mut poll);
    let mut foreground = app.hold("schedules/list");
    app.refresh_feature("scheduler");
    app.received(&mut foreground);
    app.release_and_wait(foreground);
    assert!(app.visible("B job"));
    app.reply(
        poll,
        Err(json!({"code":-32601,"message":"Method not found"})),
    );
    assert!(app.visible("B job"));

    let mut next = app.hold("schedules/list");
    app.refresh_feature("scheduler");
    app.round_trip();
    app.round_trip();
    assert_eq!(app.calls("_goose/unstable/schedules/list").len(), 4);
    app.received(&mut next);
    app.release_and_wait(next);
    assert!(app.visible("B job"));
    assert!(!app.refreshing());
    drop(app);
}

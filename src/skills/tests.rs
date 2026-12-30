use super::*;

use serde_json::{json, Value};

use crate::serverkit::{ok, rpc_error, Harness, Reply};

#[test]
fn each_screen_dumps_under_a_key_of_its_own() {
    assert_ne!(dump_key(Screen::List), dump_key(Screen::Detail));
}

#[test]
fn only_an_absolute_working_directory_becomes_a_project_dir() {
    assert_eq!(
        project_dir("/Users/me/work/pilot"),
        Some("/Users/me/work/pilot")
    );
    assert_eq!(
        project_dir("  /Users/me/work/pilot  "),
        Some("/Users/me/work/pilot")
    );
    assert_eq!(project_dir(""), None);
    assert_eq!(project_dir("   "), None);
    assert_eq!(project_dir("work/pilot"), None);
    assert_eq!(project_dir("~/work/pilot"), None);
}

#[test]
fn the_draft_names_the_skill_and_leaves_room() {
    assert_eq!(draft_for("code-review"), "Use the code-review skill: ");
}

fn wire_source(name: &str, path: &str) -> Value {
    json!({
        "type": "skill",
        "name": name,
        "description": format!("What {name} does."),
        "content": format!("---\nname: {name}\n---\n\nDo the thing."),
        "path": path,
        "global": true,
    })
}

fn source(name: &str, path: &str) -> SourceEntry {
    serde_json::from_value(wire_source(name, path)).unwrap()
}

fn two_halves(_method: &str, params: &Value) -> Reply {
    match params["type"].as_str() {
        Some("skill") => ok(json!({
            "sources": [wire_source("zebra", "/z"), wire_source("Apple", "/a")],
        })),
        _ => ok(json!({ "sources": [wire_source("beta", "/b")] })),
    }
}

fn half_a_list(method: &str, params: &Value) -> Reply {
    if params["type"] == json!("builtinSkill") {
        return rpc_error(-32603, "could not decode a shipped skill");
    }
    two_halves(method, params)
}

fn no_sources_plane(_method: &str, _params: &Value) -> Reply {
    rpc_error(-32601, "Method not found")
}

fn hands_back_a_session(_method: &str, _params: &Value) -> Reply {
    ok(json!({ "sessionId": "s-new", "configOptions": [] }))
}

fn names(h: &Harness) -> Vec<String> {
    h.with(|ctx| {
        ctx.skills
            .list
            .peek()
            .items
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    })
}

#[test]
fn the_first_visit_fetches_and_a_second_one_re_reads_what_it_already_has() {
    let (mut h, server) = Harness::connected(two_halves);
    h.act(ensure_loaded);
    assert_eq!(
        server.count("sources/list"),
        2,
        "a skills fetch is two calls — filesystem skills and built-ins"
    );
    assert_eq!(
        names(&h),
        ["Apple", "beta", "zebra"],
        "the two halves did not arrive merged and sorted case-insensitively"
    );

    h.act(ensure_loaded);
    assert_eq!(
        server.count("sources/list"),
        2,
        "revisiting the tab pulled every SKILL.md down the wire again"
    );

    h.act(refresh);
    assert_eq!(server.count("sources/list"), 4);
}

#[test]
fn the_fetch_never_asks_for_other_projects_skills() {
    let (mut h, server) = Harness::connected(two_halves);
    h.set_working_dir("/Users/me/work/pilot");
    h.act(ensure_loaded);

    for n in 0..2 {
        let params = server.params("sources/list", n);
        assert_eq!(
            params["includeProjectSources"],
            json!(false),
            "call {n} asked goose to walk every project it knows about"
        );
        assert_eq!(
            params["projectDir"],
            json!("/Users/me/work/pilot"),
            "call {n} did not carry the configured project"
        );
    }
    assert_eq!(
        server.params("sources/list", 0)["type"],
        json!("skill"),
        "the filesystem half is asked for first — it is the one that \
         teaches the client whether the method exists"
    );
    assert_eq!(
        server.params("sources/list", 1)["type"],
        json!("builtinSkill")
    );
}

#[test]
fn a_relative_working_directory_is_sent_as_no_project_at_all() {
    let (mut h, server) = Harness::connected(two_halves);
    h.set_working_dir("work/pilot");
    h.act(refresh);
    assert_eq!(
        server.params("sources/list", 0)["projectDir"],
        Value::Null,
        "a relative path was sent as the project directory"
    );
    assert_eq!(
        names(&h),
        ["Apple", "beta", "zebra"],
        "no project directory is not a failure: the global skills still load"
    );
}

#[test]
fn partial_skill_load_keeps_available_skills_and_warns_by_toast() {
    let (mut h, _server) = Harness::connected(half_a_list);
    h.act(ensure_loaded);

    assert_eq!(
        names(&h),
        ["Apple", "zebra"],
        "one failing half threw the other half's skills away"
    );
    let toast = h.toast().expect("the missing half was never mentioned");
    assert!(
        toast.contains("Some skills are missing"),
        "the toast does not say part of the list is absent: {toast}"
    );
    h.with(|ctx| {
        assert_eq!(
            ctx.skills.list.peek().inline_error,
            None,
            "a partial list is not a failure to keep on screen over the \
             skills that did arrive"
        );
    });
}

#[test]
fn a_server_without_sources_is_asked_once_and_told_apart_from_an_empty_list() {
    let (mut h, server) = Harness::connected(no_sources_plane);
    h.act(ensure_loaded);

    assert_eq!(
        server.count("sources/list"),
        1,
        "the client asked a server that had already refused the method"
    );
    h.with(|ctx| {
        let list = ctx.skills.list.peek();
        assert!(
            list.unsupported(),
            "a server with no skills feature reads as an empty list, which \
             says the user has no skills"
        );
        assert!(!list.loading(), "the spinner is still turning");
    });
}

#[test]
fn a_refresh_without_a_connection_says_nothing_and_arms_nothing() {
    let mut h = Harness::offline();
    h.act(ensure_loaded);
    assert_eq!(h.toast(), None, "being offline was reported twice");
    h.with(|ctx| {
        let list = ctx.skills.list.peek();
        assert!(!list.loading(), "a disconnected fetch armed a spinner");
        assert!(list.items.is_empty() && list.inline_error.is_none());
    });
}

#[test]
fn the_open_skill_survives_the_list_being_reordered_under_it() {
    let (mut h, _server) = Harness::connected(two_halves);
    h.act(|ctx| open(ctx, source("zebra", "/z")));
    h.act(ensure_loaded);

    h.with(|ctx| {
        assert!(matches!(*ctx.skills.screen.peek(), Screen::Detail));
        assert_eq!(
            ctx.skills.open.peek().as_ref().map(|e| e.name.clone()),
            Some("zebra".to_owned()),
            "the fetch that reordered the list moved the detail onto \
             another skill"
        );
    });

    h.act(close);
    h.with(|ctx| {
        assert!(matches!(*ctx.skills.screen.peek(), Screen::List));
        assert!(
            ctx.skills.open.peek().is_none(),
            "backing out kept a copy of the whole SKILL.md off screen"
        );
    });
}

#[test]
fn using_a_skill_from_an_open_chat_fills_that_chats_composer() {
    let (mut h, server) = Harness::connected(hands_back_a_session);
    h.set_working_dir("/srv/goose");
    h.with(|ctx| {
        ctx.chats.chat.clone().set(crate::state::ChatState {
            session_id: Some("s-live".to_owned()),
            ..crate::state::ChatState::default()
        });
    });
    h.act(|ctx| prepare_skill_draft(ctx, "code-review"));

    h.with(|ctx| {
        assert_eq!(*ctx.chats.chat_draft.peek(), "Use the code-review skill: ");
        assert!(matches!(*ctx.tab.peek(), Tab::Home));
        assert!(
            matches!(*ctx.screen.peek(), HomeScreen::Chat),
            "the draft was filled into a chat the user was not taken to"
        );
    });
    assert_eq!(
        server.count("session/new"),
        0,
        "a second session was created beside the chat that was already open"
    );
}

#[test]
fn using_a_skill_with_no_chat_open_starts_one_from_the_chats_list() {
    let (mut h, server) = Harness::connected(hands_back_a_session);
    h.set_working_dir("/srv/goose");

    h.with(|ctx| {
        prepare_skill_draft(ctx, "deploy");
        assert!(
            matches!(*ctx.screen.peek(), HomeScreen::Sessions),
            "the tap left the user on a screen the failure path cannot \
             report onto"
        );
    });
    h.settle();

    assert_eq!(server.count("session/new"), 1);
    assert_eq!(server.params("session/new", 0)["cwd"], json!("/srv/goose"));
    h.with(|ctx| {
        assert_eq!(*ctx.chats.chat_draft.peek(), "Use the deploy skill: ");
        assert!(
            matches!(*ctx.screen.peek(), HomeScreen::Chat),
            "the session was created and nothing navigated to it"
        );
        assert_eq!(ctx.chats.chat.peek().session_id.as_deref(), Some("s-new"));
    });
}

#[test]
fn using_a_skill_without_a_working_directory_says_why_it_could_not() {
    let (mut h, server) = Harness::connected(hands_back_a_session);
    h.act(|ctx| prepare_skill_draft(ctx, "deploy"));

    assert_eq!(
        server.count("session/new"),
        0,
        "a session was attempted with a working directory goose refuses"
    );
    let toast = h.toast().expect("the tap did nothing and said nothing");
    assert!(
        toast.contains("absolute working directory"),
        "the toast does not say what to fix: {toast}"
    );
    h.with(|ctx| {
        assert!(
            matches!(*ctx.screen.peek(), HomeScreen::Sessions),
            "the user is left on a screen with no sign of the failure"
        );
    });
}

use crate::support::Journey;

const CONFIRM: &str = "Delete this session?";
const WARNING: &str = "The chat and its workspace both go — any work on the branch that has not been pushed goes with them.";

#[derive(Clone, Copy)]
enum Entry {
    List,
    Menu,
}

fn deletes(app: &Journey) -> Vec<String> {
    app.routes()
        .into_iter()
        .filter(|route| route.starts_with("DELETE "))
        .collect()
}

fn ask(entry: Entry, title: &str, history: &str) -> Journey {
    let mut app = Journey::code();
    assert!(app.wait_for("Quickstart"));
    assert!(app.visible("Other notes"));
    match entry {
        Entry::List => app.tap(title, "Delete"),
        Entry::Menu => {
            app.tap("", title);
            assert!(app.wait_for_bubble(history));
            app.tap("", "More");
            app.tap("", "Delete session");
        }
    }
    assert!(app.visible(CONFIRM));
    assert!(app.visible(WARNING));
    assert!(deletes(&app).is_empty());
    app
}

fn check_both_chats(app: &mut Journey) {
    assert!(app.wait_for("Quickstart"));
    assert!(app.visible("Other notes"));
    app.tap("", "Other notes");
    assert!(app.wait_for_bubble("Other history"));
}

#[test]
fn cancelling_list_or_menu_deletion_preserves_both_chats() {
    for entry in [Entry::List, Entry::Menu] {
        let mut app = ask(entry, "Quickstart", "A-only");
        app.tap(CONFIRM, "Cancel");
        assert!(!app.visible(CONFIRM));
        if matches!(entry, Entry::Menu) {
            assert!(app.bubble_visible("A-only"));
            app.visit_root("Code");
        }
        check_both_chats(&mut app);
        assert!(deletes(&app).is_empty());
        drop(app);
    }
}

#[test]
fn refused_list_or_menu_deletion_keeps_both_chats() {
    for entry in [Entry::List, Entry::Menu] {
        let mut app = ask(entry, "Quickstart", "A-only");
        app.tap(CONFIRM, "Delete");
        app.wait_for_code_error("Delete failed:");
        check_both_chats(&mut app);
        assert_eq!(deletes(&app), ["DELETE /api/chats/notes-1?purge=1"]);
        drop(app);
    }
}

#[test]
fn confirmed_list_or_menu_deletion_purges_only_the_selected_chat() {
    for entry in [Entry::List, Entry::Menu] {
        let mut app = ask(entry, "Other notes", "Other history");
        let mut delete = app.hold("DELETE /api/chats/notes-2");
        app.tap(CONFIRM, "Delete");
        app.received(&mut delete);
        let mut refresh = app.hold("GET /api/chats");
        delete.release_http("{}");
        app.received(&mut refresh);
        refresh.release_http(r#"{"chats":[{"id":"notes-1","title":"Quickstart refreshed","repo":"notes","status":"running","branch":"agent/notes","base":"main"}]}"#);
        assert!(app.wait_for("Quickstart refreshed"));
        assert!(!app.visible("Other notes"));
        app.tap("", "Quickstart refreshed");
        assert!(app.wait_for_bubble("A-only"));
        assert_eq!(deletes(&app), ["DELETE /api/chats/notes-2?purge=1"]);
        drop(app);
    }
}

#[test]
fn discarding_an_unsent_task_neither_creates_nor_deletes_a_chat() {
    let mut app = Journey::code();
    assert!(app.wait_for("Quickstart"));
    app.tap("", "New session");
    assert!(app.wait_for("notes"));
    app.type_text("Start a task in notes…", "Never submitted");
    app.tap("", "Discard this session");
    check_both_chats(&mut app);
    assert!(deletes(&app).is_empty());
    assert!(app.calls("POST /api/chats").is_empty());
    drop(app);
}

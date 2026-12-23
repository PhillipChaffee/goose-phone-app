const CREATE: &str = "POST /api/chats";
const START: &str = "Start the session";
const PROMPT: &str = "POST /chat/notes-2/session/ses_other/prompt_async";

fn new_chat_form() -> Journey {
    use serde_json::json;
    let mut app = Journey::code();
    assert!(app.wait_for("Quickstart"));
    let mut branches = app.hold("GET /api/repos/notes/branches");
    app.tap("", "New session");
    app.received(&mut branches);
    branches.release_http(
        &json!({"default":"main","branches":[{"name":"main"},{"name":"stable"}]}).to_string(),
    );
    assert!(app.wait_for("main"));
    app.tap("", "Repository");
    app.tap("Repositories (1)", "notes");
    app.tap("", "Base branch");
    app.tap("", "stable");
    app.type_text("Start a task in notes on branch stable…", "Fix notes");
    app.tap("", "Model — pick one to start");
    assert!(app.wait_for("First model"));
    app.tap("", "First model");
    let mut agents = app.hold("GET /chat/notes-1/agent");
    app.tap("", "Mode");
    app.received(&mut agents);
    agents.release_http(
        &json!([{"name":"build","mode":"primary"},{"name":"plan","mode":"primary"}]).to_string(),
    );
    assert!(app.wait_for("Plan"));
    app.tap("", "Plan");
    let file = app.pick_file("a.txt");
    app.finish_pick(&file);
    assert!(app.visible("a.txt"));
    app
}

#[test]
fn create_claims_submission_once() {
    use serde_json::json;
    let mut app = new_chat_form();
    let mut create = app.hold(CREATE);
    let submit = app.hold_click(START);
    submit(&mut app);
    submit(&mut app);
    app.received(&mut create);
    let disabled = app.start_disabled(START);
    create.release_http_status(403, r#"{"error":"denied"}"#);
    assert!(app.wait_for("Create failed: denied"));
    assert_eq!(app.calls(CREATE).len(), 1);
    assert!(disabled);
    assert!(!app.start_disabled(START));
    assert!(app.visible("a.txt"));
    let mut retry = app.hold(CREATE);
    app.tap("", START);
    let request = app.received(&mut retry);
    assert_eq!(
        request,
        json!({"repo":"notes","base":"stable","task":"Fix notes","model":"opencode/model"})
    );
    assert_eq!(app.calls(CREATE), [request.clone(), request]);
    check_first_prompt(&mut app, retry);
}

fn check_first_prompt(app: &mut Journey, create: crate::serverkit::ReplyGate) {
    let mut prompt = app.hold(PROMPT);
    create.release_http(
        r#"{"id":"notes-2","repo":"notes","title":"Fix notes","base":"stable","status":"running"}"#,
    );
    let body = app.received(&mut prompt);
    prompt.release();
    assert_eq!(body["agent"], "plan");
    assert_eq!(
        body["model"],
        serde_json::json!({"providerID":"opencode","modelID":"model"})
    );
    assert_eq!(body["parts"][0]["text"], "Fix notes");
    assert_eq!(body["parts"][1]["filename"], "a.txt");
    assert_eq!(body["parts"].as_array().map(Vec::len), Some(2));
}

#[test]
fn double_submitting_a_new_code_chat_sends_one_initial_prompt() {
    let mut app = new_chat_form();
    let mut create = app.hold(CREATE);
    let submit = app.hold_click(START);
    submit(&mut app);
    submit(&mut app);
    app.received(&mut create);
    assert!(app.start_disabled(START));
    check_first_prompt(&mut app, create);
    assert!(app.wait_for_bubble("Other history"));
    assert_eq!(app.calls(CREATE).len(), 1);
    assert_eq!(prompt_routes(&app), [PROMPT]);
}

#[test]
fn new_code_chat_reopens_blank() {
    let mut app = new_chat_form();
    let mut create = app.hold(CREATE);
    app.tap("", START);
    app.received(&mut create);
    check_first_prompt(&mut app, create);
    app.tap("", "New session");
    assert!(app.new_task_is_blank());
    assert!(!app.visible("a.txt"));
    drop(app);
}

#[test]
fn uncertain_creation_checks_the_manager_before_retry() {
    let mut app = new_chat_form();
    let mut create = app.hold(CREATE);
    let mut chats = app.hold("GET /api/chats");
    let submit = app.hold_click(START);
    submit(&mut app);
    app.received(&mut create);
    create.release_http("{}");
    app.received(&mut chats);
    assert!(app.start_disabled(START));
    app.tap("", START);
    chats.release_http_status(503, "{}");
    assert!(app.wait_for("Creation uncertain. Refresh the session list before trying again."));
    assert!(app.start_disabled(START));
    let mut refreshed = app.hold("GET /api/chats");
    app.tap("", "Refresh sessions");
    app.received(&mut refreshed);
    assert!(app.start_disabled(START));
    refreshed.release_http(
        r#"{"chats":[{"id":"new","repo":"notes","title":"Fix notes","branch":"agent/new"}]}"#,
    );
    assert!(
        app.wait_for("Creation uncertain. Check the session list before starting another session.")
    );
    assert!(app.visible("notes · agent/new"));
    assert!(app.visible("a.txt"));
    assert!(!app.new_task_is_blank());
    assert!(!app.start_disabled(START));
    submit(&mut app);
    assert_eq!(app.calls(CREATE).len(), 1);
    assert!(app.calls(PROMPT).is_empty());
    let mut retry = app.hold(CREATE);
    app.tap("", START);
    app.received(&mut retry);
    assert_eq!(app.calls(CREATE).len(), 2);
    retry.release_http_status(403, r#"{"error":"denied"}"#);
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[test]
fn desktop_home_sends_first_code_prompt_once() {
    let mut app = Journey::desktop_code_home();
    assert!(app.wait_for("Quickstart"));
    app.type_text(
        "Describe a change — it runs on its own branch…",
        "Fix notes",
    );
    app.tap("", "Model");
    assert!(app.wait_for("First model"));
    app.tap("", "First model");
    let mut create = app.hold(CREATE);
    let mut prompt = app.hold(PROMPT);
    let submit = app.hold_click("Start a session");
    submit(&mut app);
    submit(&mut app);
    app.received(&mut create);
    assert!(app.start_disabled("Start a session"));
    create
        .release_http(r#"{"id":"notes-2","repo":"notes","title":"Fix notes","status":"running"}"#);
    let body = app.received(&mut prompt);
    prompt.release();
    assert_eq!(body["parts"][0]["text"], "Fix notes");
    assert_eq!(app.calls(CREATE).len(), 1);
    assert_eq!(app.calls(PROMPT).len(), 1);
}

#[test]
fn delayed_creation_cannot_retarget_a_delete_confirmation() {
    let mut app = new_chat_form();
    let mut create = app.hold(CREATE);
    app.tap("", START);
    app.received(&mut create);
    app.tap("", "Discard this session");
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    app.tap("", "More");
    app.tap("", "Delete session");
    assert!(app.visible("Delete this session?"));
    create.release_http(r#"{"id":"notes-2","repo":"notes","title":"Fix notes","status":"running"}"#);
    assert!(app.wait_for_bubble("Other history"));
    assert!(!app.visible("Delete this session?"));
    assert!(!app.routes().iter().any(|route| route.starts_with("DELETE ")));
    drop(app);
}

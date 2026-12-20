use super::*;
use crate::state::State;

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|o| o["configId"].as_str().unwrap().to_string())
        .collect()
}

fn effort_values(v: &Value) -> usize {
    let effort = &v.as_array().unwrap()[3];
    assert_eq!(effort["configId"], "thinking_effort");
    effort["options"].as_array().unwrap().len()
}

/// Exactly the ids goose routes — no more, since the real agent answers
/// `invalid_params` to anything else, and no fewer, since the app renders
/// whatever arrives instead of naming ids of its own.
#[test]
fn offers_the_four_options_goose_routes() {
    let config = State::default().config;
    assert_eq!(
        ids(&config_options(&config)),
        ["provider", "mode", "model", "thinking_effort"]
    );
}

/// The edge case the app's fact row exists for: a model that cannot
/// reason leaves exactly one effort to "choose" between.
#[test]
fn a_non_reasoning_model_collapses_effort_to_one_value() {
    let mut config = State::default().config;
    config.model = "qwen3-coder-480b".to_string();
    assert_eq!(effort_values(&config_options(&config)), 1);

    config.model = "claude-opus-5".to_string();
    assert_eq!(effort_values(&config_options(&config)), 5);
}

fn seeded() -> Shared {
    let state: Shared = std::sync::Arc::new(std::sync::Mutex::new(State::default()));
    crate::state::seed(&state);
    state
}

/// Ids are minted from the clock, so the fixtures are named by their
/// titles here — which is also what a failure has to print to be worth
/// reading.
fn titles(page: &Value) -> Vec<String> {
    page["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["title"].as_str().unwrap_or("<untitled>").to_string())
        .collect()
}

fn session_ids(page: &Value) -> Vec<String> {
    page["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["sessionId"].as_str().unwrap().to_string())
        .collect()
}

/// Every page of a filter, walked the way a client walks them: the cursor
/// from the page before, and the same `_meta` every time.
fn walk(state: &Shared, meta: &Value) -> Vec<Value> {
    let mut params = json!({ "_meta": meta });
    let mut pages = Vec::new();
    loop {
        let page = list_sessions(&params, state).unwrap();
        let cursor = page["nextCursor"].clone();
        pages.push(page);
        let Some(cursor) = cursor.as_str() else {
            return pages;
        };
        params["cursor"] = Value::String(cursor.to_string());
        assert!(pages.len() < 20, "the cursor never ran out");
    }
}

fn walked_titles(state: &Shared, meta: &Value) -> Vec<String> {
    walk(state, meta).iter().flat_map(titles).collect()
}

/// The filter the app spent its life sending, and the sessions it hid.
#[test]
fn types_selects_the_kinds_asked_for() {
    let state = seeded();

    let users = walked_titles(&state, &json!({"types": ["user"]}));
    assert!(
        users.contains(&"Seeded example chat".to_string()),
        "{users:?}"
    );
    assert!(!users.contains(&"Nightly dependency audit".to_string()));

    let scheduled = walk(&state, &json!({"types": ["scheduled"]}));
    assert_eq!(
        titles(&scheduled[0]),
        ["Nightly dependency audit", "Weekly changelog digest"]
    );
    assert_eq!(
        scheduled[0]["sessions"][0]["_meta"]["sessionType"],
        "scheduled"
    );

    let agents = walked_titles(&state, &json!({"types": ["acp"]}));
    assert_eq!(agents, ["Sub-agent: summarise the audit"]);

    // No filter at all is all three, which is goose's reading of it.
    let all = walked_titles(&state, &json!({}));
    assert_eq!(
        all.len(),
        users.len() + scheduled[0]["sessions"].as_array().unwrap().len() + 1
    );
}

/// goose refuses a type outside the three rather than ignoring it, and a
/// mock that ignored it would let a client ship a filter the real server
/// rejects.
#[test]
fn an_unknown_type_is_invalid_params() {
    let err = list_sessions(&json!({"_meta": {"types": ["hidden"]}}), &seeded()).unwrap_err();
    assert_eq!(err.0, -32602);
    assert!(err.1.contains("user, scheduled, or acp"), "{}", err.1);
}

/// The search is over message text, case-insensitively, across every
/// kind — goose does not search titles, so neither does this.
#[test]
fn query_searches_message_text() {
    let state = seeded();

    let audit = walked_titles(&state, &json!({"query": "AUDIT"}));
    assert_eq!(
        audit,
        ["Nightly dependency audit", "Sub-agent: summarise the audit"]
    );

    // In the messages and nowhere near the title, which is the half of
    // the search a title-matching mock would quietly lose.
    let deep = walked_titles(&state, &json!({"query": "cargo.toml"}));
    assert_eq!(deep, ["Seeded example chat"]);

    // Two words are ORed, not ANDed: this is two different sessions, one
    // per term.
    let either = walked_titles(&state, &json!({"query": "certificate scrolled"}));
    assert_eq!(either.len(), 2, "{either:?}");

    let nothing = walked_titles(&state, &json!({"query": "zzz"}));
    assert!(nothing.is_empty(), "{nothing:?}");
}

/// A title matches nothing on its own: the search reads messages, and the
/// long-title fixture's words appear in both, so the *other* direction is
/// the one worth pinning.
#[test]
fn a_title_only_word_finds_nothing() {
    let state = seeded();
    // "Weekly changelog digest" says "changelog" in its title and in its
    // message; "digest" is title-only.
    assert!(walked_titles(&state, &json!({"query": "digest"})).is_empty());
    assert_eq!(
        walked_titles(&state, &json!({"query": "changelog"})),
        ["Weekly changelog digest"]
    );
}

/// The trap this feature is built around: a cursor is minted under a
/// filter set and is refused beside any other one. Reproduced here so a
/// client that carries a stale cursor fails against the mock exactly the
/// way it fails against goose, rather than at the demo.
#[test]
fn a_cursor_is_refused_beside_different_filters() {
    let state = seeded();
    let all = json!({"types": ["user", "scheduled", "acp"]});
    let first = list_sessions(&json!({"_meta": all}), &state).unwrap();
    let cursor = first["nextCursor"].as_str().unwrap().to_string();

    let second = list_sessions(&json!({"cursor": cursor, "_meta": all}), &state).unwrap();
    assert_eq!(
        second["sessions"].as_array().unwrap().len(),
        SESSION_PAGE_SIZE
    );

    let err = list_sessions(
        &json!({"cursor": cursor, "_meta": {"types": ["user"]}}),
        &state,
    )
    .unwrap_err();
    assert_eq!(err.0, -32602);
    assert!(err.1.contains("does not match filters"), "{}", err.1);

    // Same kinds, a search added: still a different filter set.
    let err = list_sessions(
        &json!({"cursor": cursor, "_meta": {"types": ["user", "scheduled", "acp"],
                                           "query": "audit"}}),
        &state,
    )
    .unwrap_err();
    assert_eq!(err.0, -32602);

    // And a cursor from nowhere is refused before it is even compared.
    let err = list_sessions(&json!({"cursor": "nonsense", "_meta": all}), &state).unwrap_err();
    assert_eq!(err.0, -32602);
    assert!(err.1.contains("malformed"), "{}", err.1);
}

/// A blank search is no search, so the cursor it mints is the unfiltered
/// one — the client trims the query before it hashes, and the two sides
/// have to agree about that or every second page 500s.
#[test]
fn a_blank_query_hashes_as_no_query() {
    let state = seeded();
    let first = list_sessions(&json!({"_meta": {"query": "   "}}), &state).unwrap();
    let cursor = first["nextCursor"].as_str().unwrap().to_string();
    assert!(list_sessions(&json!({"cursor": cursor, "_meta": {}}), &state).is_ok());
}

/// The pages tile the list: every session once, in order, and the last
/// page ends the chain rather than handing out a cursor to nothing.
#[test]
fn pages_tile_the_list_without_repeating_or_skipping() {
    let state = seeded();
    let pages = walk(&state, &json!({}));
    assert!(pages.len() > 2, "the fixtures should need three pages");

    let mut seen: Vec<String> = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        let ids = session_ids(page);
        let last = index + 1 == pages.len();
        assert!(
            if last {
                !ids.is_empty()
            } else {
                ids.len() == SESSION_PAGE_SIZE
            },
            "page {index} has {} sessions",
            ids.len()
        );
        assert_eq!(last, page["nextCursor"].is_null());
        seen.extend(ids);
    }

    let total = state.lock().unwrap().sessions.len();
    assert_eq!(seen.len(), total);
    let mut unique = seen.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), seen.len(), "a session was listed twice");
}

/// The snippet is opt-in, exactly as goose has it: asking is what a
/// client has to remember to do, so not asking has to be visible.
#[test]
fn the_snippet_is_only_sent_when_asked_for() {
    let state = seeded();
    let quiet = list_sessions(&json!({"_meta": {}}), &state).unwrap();
    assert!(quiet["sessions"][0]["_meta"]["lastMessageSnippet"].is_null());

    let asked = list_sessions(
        &json!({"_meta": {"goose": {"includeLastMessageSnippet": true}}}),
        &state,
    )
    .unwrap();
    assert!(asked["sessions"][0]["_meta"]["lastMessageSnippet"].is_string());

    let err = list_sessions(
        &json!({"_meta": {"goose": {"includeLastMessageSnippet": "yes"}}}),
        &state,
    )
    .unwrap_err();
    assert_eq!(err.0, -32602);
}

/// Rename is only real if the list agrees afterwards.
#[test]
fn a_rename_is_the_title_the_next_list_shows() {
    let state = seeded();
    let before = list_sessions(&json!({"_meta": {}}), &state).unwrap();
    let sid = session_ids(&before)[1].clone();
    assert_eq!(before["sessions"][1]["_meta"]["userSetName"], false);

    rename_session(
        &json!({"sessionId": sid, "title": "Cert rotation, again"}),
        &state,
    )
    .unwrap();

    let after = list_sessions(&json!({"_meta": {}}), &state).unwrap();
    assert_eq!(after["sessions"][1]["title"], "Cert rotation, again");
    assert_eq!(after["sessions"][1]["_meta"]["userSetName"], true);
    // Renaming touches `updated_at` but not the last message, and the
    // list sorts on the latter — so the row keeps its place. A UI that
    // assumed otherwise would scroll out from under the person typing.
    assert_eq!(session_ids(&after), session_ids(&before));
}

/// Renaming a session nobody has is the store's failure, not a silent
/// success — a client that renamed the wrong id would otherwise never
/// find out.
#[test]
fn renaming_an_unknown_session_fails() {
    let err = rename_session(
        &json!({"sessionId": "19700101_1", "title": "Nowhere"}),
        &seeded(),
    )
    .unwrap_err();
    assert_eq!(err.0, -32603);
    assert!(err.1.contains("19700101_1"), "{}", err.1);

    let err = rename_session(&json!({"sessionId": "19700101_1"}), &seeded()).unwrap_err();
    assert_eq!(err.0, -32602);
}

/// `broken` fixtures fail the first list and then behave, which is the
/// shape the app's error path needs: something to show, and a refresh
/// that clears it.
#[test]
fn broken_fixtures_fail_the_first_list_only() {
    let state: Shared = std::sync::Arc::new(std::sync::Mutex::new(State {
        fixtures: Fixtures::Broken,
        ..State::default()
    }));
    crate::state::seed(&state);

    let err = list_sessions(&json!({"_meta": {}}), &state).unwrap_err();
    assert_eq!(err.0, -32603);
    assert!(err.1.contains("session store"), "{}", err.1);

    assert!(!titles(&list_sessions(&json!({"_meta": {}}), &state).unwrap()).is_empty());
}

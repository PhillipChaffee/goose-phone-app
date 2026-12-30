use super::*;

#[test]
fn stamps_are_utc_calendar_dates() {
    assert_eq!(stamp(0).rfc3339, "1970-01-01T00:00:00Z");
    assert_eq!(stamp(1_756_000_000).rfc3339, "2025-08-24T01:46:40Z");
    assert_eq!(stamp(1_709_164_800).rfc3339, "2024-02-29T00:00:00Z");
    assert_eq!(stamp(1_767_225_599).rfc3339, "2025-12-31T23:59:59Z");
    assert_eq!(stamp(1_709_164_800).day, "20240229");
}

#[test]
fn session_ids_are_numbered_within_their_day() {
    let mut state = State::default();
    assert_eq!(state.mint_session_id("20260824"), "20260824_1");

    state
        .sessions
        .insert("20260824_1".to_string(), SessionData::default());
    state
        .sessions
        .insert("20260824_7".to_string(), SessionData::default());
    state
        .sessions
        .insert("20260823_9".to_string(), SessionData::default());
    assert_eq!(state.mint_session_id("20260824"), "20260824_8");
    assert_eq!(state.mint_session_id("20260825"), "20260825_1");
}

#[test]
fn every_fixture_has_messages_and_a_snippet() {
    for fixture in fixtures() {
        assert!(
            visible_messages(&fixture.conversation) > 0,
            "{} has no messages",
            fixture.title
        );
        assert!(
            !fixture.snippet.is_empty(),
            "{} has no snippet",
            fixture.title
        );
    }
}

#[test]
fn the_empty_fixture_seeds_nothing() {
    let state: Shared = Arc::new(Mutex::new(State {
        fixtures: Fixtures::Empty,
        ..State::default()
    }));
    seed(&state);
    assert!(state.lock().unwrap().sessions.is_empty());

    let state: Shared = Arc::new(Mutex::new(State::default()));
    seed(&state);
    assert_eq!(state.lock().unwrap().sessions.len(), fixtures().len());
}

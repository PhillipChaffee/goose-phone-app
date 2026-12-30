use super::*;

fn missing() -> AcpError {
    AcpError::Unsupported {
        feature: Feature::Scheduler,
        method: "_goose/unstable/schedules/list".to_owned(),
        reason: None,
    }
}

#[test]
fn an_unsupported_feature_is_stated_rather_than_reported() {
    let mut remote = RemoteList::<u8>::new();
    remote.begin();
    assert_eq!(remote.fail(&missing()), None, "nothing to toast");
    assert!(remote.unsupported());
    assert!(remote.inline_error.is_none());
    assert!(!remote.loading());
}

#[test]
fn a_failure_with_an_empty_list_sticks() {
    let mut remote = RemoteList::<u8>::new();
    remote.begin();
    assert_eq!(remote.fail(&AcpError::Timeout), None, "kept on screen");
    assert_eq!(remote.inline_error.as_deref(), Some("timed out"));
    assert!(!remote.unsupported());
}

#[test]
fn a_failure_over_a_loaded_list_is_a_toast() {
    let mut remote = RemoteList::new();
    remote.settle(vec![1, 2, 3]);
    remote.begin();
    assert_eq!(
        remote.fail(&AcpError::Timeout).as_deref(),
        Some("timed out")
    );
    assert!(remote.inline_error.is_none());
    assert_eq!(remote.items, vec![1, 2, 3], "the list is still readable");
}

#[test]
fn a_later_success_clears_both_the_verdict_and_the_failure() {
    let mut remote = RemoteList::new();
    remote.fail(&missing());
    remote.begin();
    remote.settle(vec![7]);
    assert!(!remote.unsupported());
    assert!(remote.inline_error.is_none());
    assert_eq!(remote.items, vec![7]);
}

#[test]
fn starting_a_load_clears_the_last_failure() {
    let mut remote = RemoteList::<u8>::new();
    remote.fail(&AcpError::Timeout);
    remote.begin();
    assert!(remote.loading());
    assert!(remote.inline_error.is_none());
}

#[test]
fn only_a_different_search_discards_the_page_after_this_one() {
    assert!(search_changed("", "deploy"));
    assert!(search_changed("deploy", ""));
    assert!(search_changed("deploy", "deployment"));

    assert!(!search_changed("deploy", "  deploy "));
    assert!(!search_changed("", "   "));
    assert!(!search_changed("deploy", "deploy"));
}

#[test]
fn a_page_from_a_superseded_fetch_is_written_nowhere() {
    let mut list = page(&["chat_1", "chat_2"], None).sessions;
    let mut next = None;
    let mut epoch = 0;

    let more = SessionListRequest::claim(epoch, true, SessionQuery::new(&SessionKind::ALL, None));
    epoch = more.generation;

    let search = SessionListRequest::claim(
        epoch,
        false,
        SessionQuery::new(&SessionKind::ALL, Some("deploy")),
    );
    epoch = search.generation;

    let landed = more.apply_if_current(
        epoch,
        page(&["chat_3"], Some("cursor-of-the-unfiltered-list")),
        &mut list,
        &mut next,
    );
    assert!(!landed, "a superseded fetch wrote to the list");
    assert_eq!(ids(&list), ["chat_1", "chat_2"], "rows of another search");
    assert_eq!(next, None, "the pre-search cursor is armed again");

    assert!(search.apply_if_current(
        epoch,
        page(&["deploy_1"], Some("cursor-of-deploy")),
        &mut list,
        &mut next
    ));
    assert_eq!(ids(&list), ["deploy_1"]);
    assert_eq!(next.as_ref().unwrap().query(), Some("deploy"));
}

#[test]
fn the_newest_fetch_still_lands_whichever_order_they_answer_in() {
    let mut list = page(&["chat_1"], None).sessions;
    let mut next = None;
    let mut epoch = 0;

    let more = SessionListRequest::claim(epoch, true, SessionQuery::new(&SessionKind::ALL, None));
    epoch = more.generation;
    let search = SessionListRequest::claim(
        epoch,
        false,
        SessionQuery::new(&SessionKind::ALL, Some("deploy")),
    );
    epoch = search.generation;

    assert!(search.apply_if_current(epoch, page(&["deploy_1"], None), &mut list, &mut next));
    assert!(!more.apply_if_current(
        epoch,
        page(&["chat_2"], Some("cursor-of-the-unfiltered-list")),
        &mut list,
        &mut next
    ));
    assert_eq!(ids(&list), ["deploy_1"], "the old page arrived late");
    assert_eq!(next, None, "and re-armed the button on its way past");
}

#[test]
fn an_uncontested_load_more_appends() {
    let mut list = page(&["chat_1"], None).sessions;
    let mut next = None;
    let more = SessionListRequest::claim(0, true, SessionQuery::new(&SessionKind::ALL, None));
    assert!(more.apply_if_current(
        more.generation,
        page(&["chat_2"], Some("cursor-2")),
        &mut list,
        &mut next
    ));
    assert_eq!(ids(&list), ["chat_1", "chat_2"]);
    assert!(
        next.is_some(),
        "there is another page and the button says so"
    );
}

#[test]
fn an_unfetched_list_shows_neither_a_spinner_nor_a_failure() {
    let fresh = RemoteList::<u8>::default();
    assert!(fresh.items.is_empty());
    assert!(
        !fresh.loading(),
        "a screen that has not asked yet is not busy"
    );
    assert!(!fresh.unsupported());
    assert!(fresh.inline_error.is_none());
}

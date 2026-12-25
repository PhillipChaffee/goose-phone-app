use super::*;

fn missing() -> AcpError {
    AcpError::Unsupported {
        feature: Feature::Scheduler,
        method: "_goose/unstable/schedules/list".to_owned(),
        reason: None,
    }
}

/// The load that finds nothing there leaves a screen that says so, not
/// one that says it failed — and offers no Retry, because there is
/// nothing on the other end to retry against.
#[test]
fn an_unsupported_feature_is_stated_rather_than_reported() {
    let mut remote = RemoteList::<u8>::new();
    remote.begin();
    assert_eq!(remote.fail(&missing()), None, "nothing to toast");
    assert!(remote.unsupported());
    assert!(remote.inline_error.is_none());
    assert!(!remote.loading());
}

/// A first load that fails leaves an empty screen behind it, so the
/// failure has to stay on it: a toast fades and takes the only
/// explanation with it.
#[test]
fn a_failure_with_an_empty_list_sticks() {
    let mut remote = RemoteList::<u8>::new();
    remote.begin();
    assert_eq!(remote.fail(&AcpError::Timeout), None, "kept on screen");
    assert_eq!(remote.inline_error.as_deref(), Some("timed out"));
    assert!(!remote.unsupported());
}

/// A refresh that fails over a list you can still read is a toast: the
/// list is the screen, and a banner would push it around to say something
/// about a call that changed nothing.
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

/// Reconnecting to a server that does have the feature has to be able to
/// take the word back — otherwise the screen stays hidden until the app
/// is restarted.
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

/// The previous failure goes when the retry starts, not when it lands:
/// a spinner under a stale error message reads as still-broken.
#[test]
fn starting_a_load_clears_the_last_failure() {
    let mut remote = RemoteList::<u8>::new();
    remote.fail(&AcpError::Timeout);
    remote.begin();
    assert!(remote.loading());
    assert!(remote.inline_error.is_none());
}

/// The predicate that decides whether the stored next page is thrown
/// away. Getting it wrong in one direction re-fetches on every space bar;
/// in the other, it pages a search that is no longer on screen.
#[test]
fn only_a_different_search_discards_the_page_after_this_one() {
    assert!(search_changed("", "deploy"));
    assert!(search_changed("deploy", ""));
    assert!(search_changed("deploy", "deployment"));

    // What the server would do with these is identical, so the list must
    // not flicker between them: `SessionQuery::new` trims and drops a
    // blank, and this has to agree with it.
    assert!(!search_changed("deploy", "  deploy "));
    assert!(!search_changed("", "   "));
    assert!(!search_changed("deploy", "deploy"));
}

/// The concurrent half of the trap `search_sessions` opens with by
/// dropping the stored next page: "Load more" is tapped, the search box is
/// typed into before that page answers, and the page arrives *after* the
/// search has claimed the list.
///
/// Allowed to land, it would file the previous search's rows under the new
/// search's — and, worse, hand its cursor back to a re-enabled button. The
/// next tap would then send that cursor beside today's filters, which is
/// the "session list cursor does not match filters" `invalid_params` the
/// whole [`SessionQuery`] design exists to make unreachable.
#[test]
fn a_page_from_a_superseded_fetch_is_written_nowhere() {
    // The list as it stands: page one of the unfiltered chats, with more
    // behind it — which is why there is a "Load more" to tap at all.
    let mut list = page(&["chat_1", "chat_2"], None).sessions;
    let mut next = None;
    let mut epoch = 0;

    // Tapped first.
    let more = SessionListRequest::claim(epoch, true, SessionQuery::new(&SessionKind::ALL, None));
    epoch = more.generation;

    // A quarter of a second of typing later, the search claims the list.
    let search = SessionListRequest::claim(
        epoch,
        false,
        SessionQuery::new(&SessionKind::ALL, Some("deploy")),
    );
    epoch = search.generation;

    // And the page from before the search is what answers first.
    let landed = more.apply_if_current(
        epoch,
        page(&["chat_3"], Some("cursor-of-the-unfiltered-list")),
        &mut list,
        &mut next,
    );
    assert!(!landed, "a superseded fetch wrote to the list");
    assert_eq!(ids(&list), ["chat_1", "chat_2"], "rows of another search");
    assert_eq!(next, None, "the pre-search cursor is armed again");

    // The search's own page still lands, and it is the one that decides
    // whether there is a page after it.
    assert!(search.apply_if_current(
        epoch,
        page(&["deploy_1"], Some("cursor-of-deploy")),
        &mut list,
        &mut next
    ));
    assert_eq!(ids(&list), ["deploy_1"]);
    assert_eq!(next.as_ref().unwrap().query(), Some("deploy"));
}

/// The other ordering of the same two fetches, because a token that
/// discarded both would pass the test above and leave the screen blank:
/// the search answers first, then the stale page.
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

/// Nothing racing: "Load more" adds to the list it was tapped on rather
/// than replacing it, and carries the chain forward.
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

/// A list nobody has fetched yet is not a list that is loading. Derived
/// `Default` cannot be used here (it would demand `T: Default`), so this
/// is hand-written and could disagree with `new` — a `loading: true` would
/// put a spinner on every feature screen before its first request.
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

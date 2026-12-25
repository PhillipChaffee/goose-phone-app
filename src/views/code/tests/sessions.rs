use super::*;

// -------------------------------------------------------- the chat list

/// Before a URL has been typed there is nothing to connect to, and the tab
/// says where to type it. An empty list here would read as "you have no
/// sessions" to someone who has plenty on a server the app cannot reach.
#[test]
fn an_unconfigured_code_tab_points_at_settings() {
    let html = render(|| rsx! { CodeSessionsView {} });
    assert!(
        html.contains("Set the code server URL and password in Settings"),
        "an offline Code tab must say what is missing: {html:.400}"
    );
    assert!(
        html.contains("conn-label\">offline<"),
        "and the badge must agree with it: {html:.400}"
    );
    assert!(
        !html.contains("New session"),
        "there is nothing to start a session on"
    );
}

/// A row is the whole of what a scroll down this list tells you: what the
/// session is, which repo and branch it is on, and what its container is
/// doing right now. `running` with no turn of ours in flight is idle, not
/// working — the manager's index cannot see inside a container.
#[test]
fn a_code_row_states_the_repo_the_branch_and_what_the_container_is_doing() {
    let html = render_seeded(
        |ctx| {
            connect(ctx);
            let mut chats = ctx.code.chats;
            chats.set(vec![
                chat_meta(
                    "c1",
                    "Rotate the Tailscale cert",
                    "acme/infra",
                    "agent/c1",
                    "running",
                ),
                chat_meta("c2", "Tidy the audit script", "acme/tools", "", "stopped"),
            ]);
        },
        || rsx! { CodeSessionsView {} },
    );
    assert!(
        html.contains("Rotate the Tailscale cert") && html.contains("Tidy the audit script"),
        "both seeded sessions have to be on screen: {html:.400}"
    );
    assert!(
        html.contains("acme/infra") && html.contains("agent/c1"),
        "a row that does not name its repo and branch cannot be told from \
             another session on the same repo: {html:.400}"
    );
    assert!(
        html.contains(">idle<"),
        "a container that is up with no turn of ours running is idle: {html:.400}"
    );
    assert!(
        html.contains(">asleep<"),
        "a stopped container reads as asleep, not as an error: {html:.400}"
    );
    assert!(
        !html.contains("No code sessions yet"),
        "the empty state rendered alongside two rows"
    );
    assert!(
        html.contains("New session"),
        "a connected list offers the way to start one"
    );
}

/// Issue #84: a row whose branch has a red build looked exactly like a row
/// whose branch is green — both said "asleep" and nothing else — so the
/// reader could not triage from the list and had to open every tree.
///
/// Three rows, three answers, from one plane-wide sweep: the red build
/// says so beside the container's own status, the landed branch names its
/// number, and the tree with no pull request gains nothing at all. The
/// last one is the assertion that matters most — it is what says the row
/// is reporting the wire rather than decorating every row alike.
#[test]
fn a_row_whose_branch_has_a_red_build_no_longer_looks_like_a_green_one() {
    let html = render_seeded(
        |ctx| {
            connect(ctx);
            let mut chats = ctx.code.chats;
            chats.set(vec![
                chat_meta(
                    "red",
                    "Add a --no-color flag",
                    "acme/app",
                    "agent/red",
                    "stopped",
                ),
                chat_meta(
                    "done",
                    "Fix the anchors",
                    "acme/notes",
                    "agent/done",
                    "stopped",
                ),
                chat_meta(
                    "bare",
                    "Tidy the audit script",
                    "acme/tools",
                    "agent/bare",
                    "stopped",
                ),
            ]);
            let mut pulls = ctx.code.pulls;
            let mut state = PullsState::default();
            state.by_chat.insert(
                "red".to_owned(),
                vec![PullRequest {
                    number: 121,
                    state: PullState::Open,
                    checks: Checks::Failing,
                    mergeable: Some(true),
                    ..PullRequest::default()
                }],
            );
            state.by_chat.insert(
                "done".to_owned(),
                vec![PullRequest {
                    number: 109,
                    state: PullState::Merged,
                    checks: Checks::Passing,
                    ..PullRequest::default()
                }],
            );
            // Asked about, and the branch has none. The row must render
            // exactly as it did before this feature existed.
            state.by_chat.insert("bare".to_owned(), Vec::new());
            pulls.set(state);
        },
        || rsx! { CodeSessionsView {} },
    );
    assert!(
        html.contains("checks failing") && html.contains("#121 open"),
        "the red branch has to say both that it is open and that its build \
             failed: {html:.400}"
    );
    assert!(
        html.contains("dot err\"></span>checks failing"),
        "and the build has to carry the error dot, not just the words: \
             {html:.400}"
    );
    assert!(
        html.contains("#109 merged"),
        "a branch that has landed says so on the row: {html:.400}"
    );
    assert!(
        !html.contains("checks passing"),
        "a merged branch's green build is history and would be three \
             words on every finished row: {html:.400}"
    );
    assert_eq!(
        html.matches("#1").count(),
        2,
        "the tree with no pull request must gain nothing: {html:.400}"
    );
}

/// A chat parked on a permission is the one thing in this list that wants
/// something from you, and the row has to say all of it: the dot on the
/// tile, the status chip, the ask itself, and how many more of ITS OWN are
/// behind it. It must not say "idle" — that line sat directly above the
/// "Approve or deny" panel until the ask outranked the container status.
#[test]
fn a_row_with_an_ask_stops_claiming_it_is_idle() {
    let html = render_seeded(
        |ctx| {
            connect(ctx);
            let mut chats = ctx.code.chats;
            chats.set(vec![chat_meta(
                "c1",
                "Rotate the cert",
                "acme/infra",
                "agent/c1",
                "running",
            )]);
            let mut asks = ctx.code.permissions;
            asks.set(vec![
                ("c1".to_owned(), permission("p1", "Write to src/main.rs")),
                ("c1".to_owned(), permission("p2", "Run cargo test")),
                ("c2".to_owned(), permission("p3", "Push the branch")),
            ]);
        },
        || rsx! { CodeSessionsView {} },
    );
    assert!(
        html.contains("Approve or deny Write to src/main.rs"),
        "the front of this chat's queue is the ask on the card: {html:.400}"
    );
    assert!(
        !html.contains("Run cargo test"),
        "a card is not the place to work through a backlog — the rest is \
             counted, not listed"
    );
    assert!(
        html.contains("+1 more waiting"),
        "the count is this chat's own, and the third ask belongs to another \
             chat entirely: {html:.400}"
    );
    assert!(
        html.contains("session-tile attention"),
        "rule 8: the tile's dot is what makes a scroll answer \"which one \
             wants me\" without reading a word"
    );
    assert!(
        html.contains(">waiting on you<") && !html.contains(">idle<"),
        "an outstanding ask outranks the container status: {html:.400}"
    );
    assert!(
        html.contains(">Deny<") && html.contains(">Approve<"),
        "the two answers you can give without reading anything else: {html:.400}"
    );
    assert!(
        !html.contains("Always allow"),
        "the third answer changes what the agent may do unattended and \
             belongs to the modal, with the conversation in front of you"
    );
}

/// A connection that failed says what failed and offers the retry. It is
/// not the offline state — that one sends you to Settings, and sending
/// someone to Settings over a dropped TLS handshake is wrong advice.
#[test]
fn a_failed_code_connection_shows_the_error_and_a_way_back() {
    let html = render_seeded(
        |ctx| {
            let mut conn = ctx.code.conn;
            conn.set(ConnState::Failed("tls handshake failed".to_owned()));
        },
        || rsx! { CodeSessionsView {} },
    );
    assert!(
        html.contains("tls handshake failed"),
        "the server's own words are the only clue there is: {html:.400}"
    );
    assert!(
        html.contains(">Retry<"),
        "a failure with no retry leaves the tab dead until the app is \
             restarted: {html:.400}"
    );
    assert!(
        html.contains("conn-label\">error<"),
        "the badge has to agree with the box below it: {html:.400}"
    );
    assert!(
        !html.contains("Set the code server URL"),
        "a configured server that refused is not an unconfigured one"
    );
}

/// Connecting is neither offline nor connected, and saying either would be
/// a claim the app cannot back yet: no Settings advice, no empty-list
/// verdict, no way to start a session against a server that has not
/// answered.
#[test]
fn a_connecting_code_tab_claims_nothing_yet() {
    let html = render_seeded(
        |ctx| {
            let mut conn = ctx.code.conn;
            conn.set(ConnState::Connecting);
        },
        || rsx! { CodeSessionsView {} },
    );
    assert!(
        html.contains("conn-label\">connecting\u{2026}<") && html.contains("dot busy"),
        "the badge is the whole of what this state says: {html:.400}"
    );
    assert!(
        !html.contains("Set the code server URL"),
        "connecting is not offline"
    );
    assert!(
        !html.contains("No code sessions yet"),
        "no verdict on a list nobody has read"
    );
    assert!(
        !html.contains("New session"),
        "nothing to create a session on until the server answers"
    );
}

/// "You have no sessions" is a verdict, and it is only true once the list
/// has been read. Rendering it while the first fetch is in flight makes
/// every cold open flash it before the rows arrive.
#[test]
fn empty_code_chat_list_shows_start_prompt_only_after_loading() {
    let settled = render_seeded(connect, || rsx! { CodeSessionsView {} });
    assert!(
        settled.contains("No code sessions yet \u{2014} start one against a repo."),
        "a settled empty list says so and says what to do: {settled:.400}"
    );

    let inflight = render_seeded(
        |ctx| {
            connect(ctx);
            let mut loading = ctx.code.chats_loading;
            loading.set(true);
        },
        || rsx! { CodeSessionsView {} },
    );
    assert!(
        !inflight.contains("No code sessions yet"),
        "the verdict was rendered while the fetch was still in flight: {inflight:.400}"
    );
    assert!(
        inflight.contains("data-refreshing=\"true\""),
        "the scroller is what the pull gesture and \u{2318}R read the \
             in-flight state off: {inflight:.400}"
    );
}

/// "Working" is the one status the manager's index cannot tell you: it
/// knows a container is up, not that a turn is in flight inside it. Only
/// the chat the app has open can say that, and only about itself.
#[test]
fn the_chat_the_app_has_open_is_the_only_one_that_can_read_as_working() {
    let html = render_seeded(
        |ctx| {
            connect(ctx);
            let mut chats = ctx.code.chats;
            chats.set(vec![
                chat_meta("c1", "Rotating", "acme/infra", "agent/c1", "running"),
                chat_meta("c2", "Idle work", "acme/tools", "agent/c2", "running"),
            ]);
            let mut chat = ctx.code.chat;
            chat.set(CodeChatState {
                chat_id: Some("c1".to_owned()),
                turn_in_progress: true,
                ..CodeChatState::default()
            });
        },
        || rsx! { CodeSessionsView {} },
    );
    assert!(
        html.contains(">working<"),
        "the open chat's turn is in flight and its row has to say so: \
             {html:.400}"
    );
    assert_eq!(
        html.matches(">idle<").count(),
        1,
        "the OTHER running container must still read as idle — nothing in \
             the index says whether it is mid-turn"
    );
}

use super::*;

/// The tiles count what is there, and exactly one of them can be urgent.
///
/// Urgency is the reader's cue to act, so spending it on more than the
/// blocked-agent count is spending it on nothing.
#[test]
fn the_code_tiles_count_what_the_context_holds() {
    let tiles = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                opencode_client::ChatMeta {
                    id: "a".to_owned(),
                    repo: "one".to_owned(),
                    title: "a".to_owned(),
                    branch: String::new(),
                    base: String::new(),
                    status: "running".to_owned(),
                    model: None,
                    last_active: 0.0,
                    stat: None,
                },
                opencode_client::ChatMeta {
                    id: "b".to_owned(),
                    repo: "one".to_owned(),
                    title: "b".to_owned(),
                    branch: String::new(),
                    base: String::new(),
                    status: "stopped".to_owned(),
                    model: None,
                    last_active: 0.0,
                    stat: None,
                },
                opencode_client::ChatMeta {
                    id: "c".to_owned(),
                    repo: "two".to_owned(),
                    title: "c".to_owned(),
                    branch: String::new(),
                    base: String::new(),
                    status: "stopped".to_owned(),
                    model: None,
                    last_active: 0.0,
                    stat: None,
                },
            ]);
        },
        code_tiles,
    );
    let by = |label: &str| {
        tiles
            .iter()
            .find(|t| t.label == label)
            .map_or(usize::MAX, |t| t.value)
    };
    assert_eq!(by("working trees"), 3);
    // "awake" and not "running now": `ChatMeta.status` is the container's
    // lifecycle and not a turn's, and `code::status_label` calls the same
    // state "idle". The tile was over-claiming — see `code_tiles`.
    assert_eq!(by("awake"), 1);
    assert_eq!(
        tiles
            .iter()
            .find(|t| t.label == "awake")
            .and_then(|t| t.sub.clone()),
        Some("2 asleep".to_owned()),
        "the tile's second line should account for the trees that are not awake"
    );
    assert_eq!(by("repos"), 2, "two trees in one repo counted twice");
    assert_eq!(by("waiting on you"), 0);
    assert_eq!(
        tiles.iter().filter(|t| t.urgent).count(),
        0,
        "nothing is blocked, so nothing should be shouting"
    );
    // NO PULL-REQUEST TILE, because the sweep has answered for none of
    // these three trees. Flattening `by_chat` here would have printed `0`
    // over a plane whose pull requests nobody has asked about yet — see
    // `pull_tile`.
    assert_eq!(
        tiles.iter().filter(|t| t.label == "pull requests").count(),
        0,
        "the plane claimed a pull-request count before the sweep had \
         answered for a single tree"
    );
}

/// THE PULL-REQUEST TILE IS ABSENT UNTIL EVERY TREE HAS BEEN ASKED
/// ABOUT, and present the moment they all have — #77.
///
/// The two directions are one test because the interesting half is the
/// first: `by_chat` fills one chat at a time and is capped at 24, so a
/// tile built by flattening it would print a number that is silently
/// short and then creep upward while the reader watches. `pull_tile`
/// refuses instead, which is #77's own second option — "leave the tile off
/// past the cap".
///
/// REPRODUCED: drop the `all(contains_key)` guard in `pull_tile` and the
/// first half fails with a tile reading `1` over a plane with two trees.
#[test]
fn the_pull_request_tile_waits_until_every_tree_has_answered() {
    let short = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                meta("a", "repo", "stopped", 2.0),
                meta("b", "repo", "stopped", 1.0),
            ]);
            let mut pulls = ctx.code_pulls;
            pulls.write().by_chat.insert(
                "a".to_owned(),
                vec![pull(7, opencode_client::PullState::Open)],
            );
        },
        code_tiles,
    );
    assert!(
        !short.iter().any(|t| t.label == "pull requests"),
        "the tile counted one tree's pull requests and called it the \
         plane's, while the second tree had never been asked about"
    );

    let whole = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                meta("a", "repo", "stopped", 2.0),
                meta("b", "repo", "stopped", 1.0),
            ]);
            let mut pulls = ctx.code_pulls;
            let mut w = pulls.write();
            w.by_chat.insert(
                "a".to_owned(),
                vec![opencode_client::PullRequest {
                    draft: true,
                    checks: opencode_client::Checks::Failing,
                    ..pull(7, opencode_client::PullState::Open)
                }],
            );
            // Asked, and has none. An answer, not a gap.
            w.by_chat.insert("b".to_owned(), Vec::new());
        },
        code_tiles,
    );
    let tile = whole
        .iter()
        .find(|t| t.label == "pull requests")
        .expect("every tree answered, so the plane can say how many");
    assert_eq!(tile.value, 1);
    assert_eq!(
        tile.sub.as_deref(),
        Some("1 draft \u{b7} 1 red"),
        "the mockup's own sub-line is `1 draft \u{b7} 1 red` and both \
         facts are on the wire"
    );
    assert_eq!(
        tile.press(),
        None,
        "the pull-request tile filtered the board, which counts trees \
         rather than pull requests — see `Tile::filter`"
    );
}

/// A MERGED PULL REQUEST IS NOT AN OPEN ONE, and its red build is nobody's
/// problem.
///
/// `code::row_checks_label` already drops the build for a pull request
/// that is not open, one screen down; a tile that counted it would be the
/// app disagreeing with itself about the same pull request in one window.
#[test]
fn the_pull_request_tile_counts_only_what_is_open() {
    let tiles = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![meta("a", "repo", "stopped", 1.0)]);
            let mut pulls = ctx.code_pulls;
            pulls.write().by_chat.insert(
                "a".to_owned(),
                vec![
                    opencode_client::PullRequest {
                        checks: opencode_client::Checks::Failing,
                        ..pull(9, opencode_client::PullState::Merged)
                    },
                    pull(8, opencode_client::PullState::Closed),
                ],
            );
        },
        code_tiles,
    );
    let tile = tiles
        .iter()
        .find(|t| t.label == "pull requests")
        .expect("the tree answered, so the tile is owed");
    assert_eq!(tile.value, 0, "a merged and a closed pull counted as open");
    assert_eq!(
        tile.sub, None,
        "a merged pull request's red build was counted as a plane that \
         has something red waiting for it"
    );
}

/// And with something blocked, exactly that tile is the urgent one.
#[test]
fn only_the_blocked_count_is_urgent() {
    let tiles = crate::testkit::with_ctx(
        |ctx| {
            let mut perms = ctx.code_permissions;
            perms.set(vec![(
                "chat-1".to_owned(),
                opencode_client::CodePermission::default(),
            )]);
        },
        code_tiles,
    );
    let urgent: Vec<&str> = tiles.iter().filter(|t| t.urgent).map(|t| t.label).collect();
    assert_eq!(urgent, ["waiting on you"]);
}

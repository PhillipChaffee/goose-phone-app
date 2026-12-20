use super::*;

/// THE BOARD GROUPS BY REPO, and a question outranks a running container.
///
/// The mockup's board is per-repo groups of working trees, which is the
/// shape a fleet has: a tree belongs to a repo and you look for it there.
/// `TreeState`'s precedence is `sidebar::Mark`'s, deliberately — one tree
/// shows a mark in the sidebar and a word on the board, and the two
/// disagreeing about it in one window would be worse than either being
/// wrong.
///
/// REPRODUCED: swap the `Waiting`/`Awake` arms in `code_board` and the
/// third assertion fails; drop the grouping and the first two do.
#[test]
fn the_board_groups_by_repo_and_a_question_outranks_a_container() {
    let groups = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                meta("c1", "goose-phone-app", "running", 300.0),
                meta("c2", "goose-phone-app", "stopped", 200.0),
                meta("c3", "personal-ai-setup", "running", 100.0),
            ]);
            // c1's container is up AND it is asking. The ask wins.
            let mut perms = ctx.code_permissions;
            perms.set(vec![(
                "c1".to_owned(),
                opencode_client::CodePermission {
                    title: "Run cargo clippy?".to_owned(),
                    ..opencode_client::CodePermission::default()
                },
            )]);
        },
        |ctx| code_board(ctx, 2_000_000_000, BoardFilter::All),
    );
    assert_eq!(groups.len(), 2, "two repos, two groups");
    assert_eq!(groups[0].repo, "goose-phone-app");
    assert_eq!(groups[0].trees.len(), 2);
    assert_eq!(
        groups[0].trees[0].state,
        TreeState::Waiting,
        "a tree whose container is up AND which is blocked on the reader \
         read as merely awake — the one state that is about THEM"
    );
    assert_eq!(groups[0].waiting, 1);
    assert_eq!(
        groups[0].awake, 0,
        "the waiting tree is not also counted awake"
    );
    assert_eq!(groups[1].awake, 1);
    assert_eq!(
        groups[0].trees[0].say.as_deref(),
        Some("Run cargo clippy?"),
        "the row should carry the question it is blocked on"
    );
}

/// A repo heading names a base only when every tree in it shares one.
///
/// Two bases in one repo is a fact about the trees and not about the repo,
/// so the heading says nothing rather than picking one of them.
#[test]
fn a_repo_heading_claims_a_base_only_when_they_all_share_it() {
    let same = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                based("c1", "repo", "main"),
                based("c2", "repo", "main"),
            ]);
        },
        |ctx| code_board(ctx, 2_000_000_000, BoardFilter::All),
    );
    assert_eq!(same[0].base.as_deref(), Some("from main"));

    let mixed = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                based("c1", "repo", "main"),
                based("c2", "repo", "release"),
            ]);
        },
        |ctx| code_board(ctx, 2_000_000_000, BoardFilter::All),
    );
    assert_eq!(
        mixed[0].base, None,
        "the heading picked one of two bases and presented it as the repo's"
    );
}

/// A ROW DRAWS THE NUMBERS IT WAS SENT AND NOT ONE MORE — #81, #82.
///
/// Five trees, and every one of them is a shape the code fake serves or a
/// real manager can produce on a bad minute. The middle three are the
/// point: a size arrives on the TREE now (`ChatMeta::stat`, one
/// container-free compare), so a branch nobody opened a pull request for
/// is measured, and a pull request whose detail form the manager could not
/// read no longer costs the row its numbers — the two measurements are
/// orthogonal and come off different GitHub calls.
///
/// `Option<u32>` on the wire only helps if the renderer keeps the
/// distinction, and an `unwrap_or(0)` anywhere on this path would put
/// `+0 \u{2212}0` on the unmeasured row — a claim that the branch changed
/// nothing.
///
/// REPRODUCED: read `num` off the pull request again and both the
/// stat-only rows lose their numbers; drop the `behind_word` guard and the
/// level tree reads `\u{2193}0 behind`.
/// The five shapes, seeded once. Its own function so the assertions below
/// read as a table rather than as a page of `ChatMeta` literals — the same
/// reason `seed_board` is one.
fn seed_five_shapes(ctx: &crate::state::AppCtx) {
    let mut chats = ctx.code_chats;
    chats.set(vec![
        // Measured, with a pull request, and behind its base.
        statted("both", stat(3, 7, 2, 23, 2)),
        // Measured, no pull request — the case that had no numbers at all
        // until the compare landed.
        opencode_client::ChatMeta {
            last_active: 2.0,
            ..statted("stat-only", stat(2, 5, 1, 18, 4))
        },
        // A pull request the manager could not read a detail form for, on
        // a tree the sweep DID compare. The fake's #126.
        opencode_client::ChatMeta {
            last_active: 3.0,
            ..statted("pull-unmeasured", stat(4, 0, 3, 77, 33))
        },
        // No compare, and a pull request carrying its own commit count —
        // an older manager, and the one path on which the pull request is
        // still the source of a number.
        opencode_client::ChatMeta {
            last_active: 4.0,
            ..based("old-manager", "repo", "main")
        },
        // Never pushed: no compare, no pull request, nothing.
        opencode_client::ChatMeta {
            last_active: 5.0,
            ..based("bare", "repo", "main")
        },
    ]);
    let mut pulls = ctx.code_pulls;
    let mut w = pulls.write();
    w.by_chat.insert(
        "both".to_owned(),
        vec![pull(118, opencode_client::PullState::Open)],
    );
    w.by_chat.insert(
        "pull-unmeasured".to_owned(),
        vec![pull(126, opencode_client::PullState::Open)],
    );
    w.by_chat.insert(
        "old-manager".to_owned(),
        vec![opencode_client::PullRequest {
            commits: Some(4),
            additions: Some(77),
            deletions: Some(33),
            changed_files: Some(3),
            ..pull(121, opencode_client::PullState::Open)
        }],
    );
    w.by_chat.insert("bare".to_owned(), Vec::new());
}

#[test]
fn a_row_carries_only_the_numbers_a_server_sent() {
    let groups = crate::testkit::with_ctx(seed_five_shapes, |ctx| {
        code_board(ctx, 2_000_000_000, BoardFilter::All)
    });
    let tree = |id: &str| {
        groups[0]
            .trees
            .iter()
            .find(|t| t.id == id)
            .expect("every seeded tree is on the board")
            .clone()
    };

    let both = tree("both");
    assert_eq!(both.num, Some((23, 2)));
    assert_eq!(both.files, Some(2));
    assert_eq!(
        both.branch_sub.as_deref(),
        Some("3 commits \u{2193}7 \u{b7} #118 open"),
        "the three facts of a branch that is ahead, behind and reviewed, \
         and `\u{2191}3 ahead` is not a fourth \u{2014} it is `3 commits` \
         said twice. The behind count is a glyph and shares the commits \
         clause because the worded form ellipsised the pull request away; \
         `moved_word` carries the two measurements"
    );

    let stat_only = tree("stat-only");
    assert_eq!(
        stat_only.num,
        Some((18, 4)),
        "a tree with no pull request is measured now, and this is the case \
         the whole compare exists for"
    );
    assert_eq!(stat_only.files, Some(1));
    assert_eq!(
        stat_only.branch_sub.as_deref(),
        Some("2 commits \u{2193}5"),
        "no pull request is not no news"
    );

    let orphan = tree("pull-unmeasured");
    assert_eq!(
        orphan.num,
        Some((77, 33)),
        "the compare answered for this tree even though the pull \
         request's detail form did not, and the row reads the compare"
    );
    assert_eq!(
        orphan.branch_sub.as_deref(),
        Some("4 commits \u{b7} #126 open"),
        "`behind: 0` is a measured level branch and says nothing, and the \
         pull request is still real without its own counts"
    );

    let old = tree("old-manager");
    assert_eq!(
        old.num, None,
        "a manager that sends no compare sends no size, and the pull \
         request's own counts are not a substitute \u{2014} the group \
         total would then be summing two different measurements"
    );
    assert_eq!(old.files, None);
    assert_eq!(
        old.branch_sub.as_deref(),
        Some("4 commits \u{b7} #121 open"),
        "the pull request's commit count is still a count, and it is what \
         this row said before the compare existed"
    );

    let bare = tree("bare");
    assert_eq!(bare.num, None);
    assert_eq!(
        bare.branch_sub.as_deref(),
        Some("from main"),
        "a branch nobody has pushed has no compare and no pull request, \
         and the base ref is the only thing anybody knows about it"
    );
}

/// A CAPPED COMPARE IS A FLOOR, AND THE ROW SAYS SO WITH ONE GLYPH.
///
/// GitHub stops listing files at 300, so past the cap `files`, `additions`
/// and `deletions` are lower bounds while `ahead` and `behind` stay exact.
/// The row may still draw the pair — the reader can see whose tree it is —
/// on the condition that it marks it, and the mark is the `+` on the file
/// count. With no file count there is nothing to mark, so there is no pair
/// either.
///
/// REPRODUCED: drop the `filter` on the stat in `tree_of` and the second
/// tree draws `+900 \u{2212}40` as a total.
#[test]
fn a_capped_compare_marks_its_floor_or_draws_no_pair_at_all() {
    let groups = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                statted(
                    "capped",
                    opencode_client::ChatStat {
                        truncated: true,
                        ..stat(9, 0, 300, 900, 40)
                    },
                ),
                opencode_client::ChatMeta {
                    last_active: 2.0,
                    ..statted(
                        "capped-countless",
                        opencode_client::ChatStat {
                            files: None,
                            truncated: true,
                            ..stat(9, 0, 300, 900, 40)
                        },
                    )
                },
            ]);
        },
        |ctx| code_board(ctx, 2_000_000_000, BoardFilter::All),
    );
    let tree = |id: &str| {
        groups[0]
            .trees
            .iter()
            .find(|t| t.id == id)
            .expect("every seeded tree is on the board")
            .clone()
    };

    let capped = tree("capped");
    assert_eq!(capped.num, Some((900, 40)));
    assert!(capped.capped);
    assert_eq!(
        files_word(
            capped.files.expect("a capped stat carries its cap"),
            capped.capped
        ),
        "300+ files",
        "the cap is a cap on the file list, so the `+` goes on the number \
         it was applied to"
    );
    assert_eq!(
        capped.total, None,
        "a floor may be a row's own number and may never be part of a sum"
    );

    let countless = tree("capped-countless");
    assert_eq!(
        countless.num, None,
        "a capped compare with no file count has nowhere to put the `+`, \
         so `+900 \u{2212}40` would read as a total"
    );
    assert_eq!(countless.total, None);
}

/// THE GROUP TOTAL REFUSES A GROUP HOLDING A TREE IT CANNOT ADD, and it is
/// `group_total` that refuses rather than this file.
///
/// The mockup's `.rhead .rt` reads `+108 \u{2212}30` — a sum over every
/// tree in the repo. Summing only the ones that happen to be measured
/// would put a plausible figure on a heading, and the reader has no way to
/// tell a total of three trees from a total of one. So the heading says
/// nothing until every tree under it can be added, and the compare landing
/// is what turned that from almost never into almost always.
///
/// Two reasons a tree cannot be added, and only one of them is an absence:
/// nobody compared it, or the compare hit the cap and its numbers are
/// floors.
#[test]
fn a_repo_heading_totals_only_a_group_it_can_measure_whole() {
    let groups = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                statted_in("solo", "measured-repo", stat(1, 0, 5, 84, 0)),
                opencode_client::ChatMeta {
                    last_active: 2.0,
                    ..statted_in("first", "whole-repo", stat(3, 0, 2, 23, 2))
                },
                opencode_client::ChatMeta {
                    last_active: 3.0,
                    ..statted_in("second", "whole-repo", stat(4, 0, 3, 77, 33))
                },
                opencode_client::ChatMeta {
                    last_active: 4.0,
                    ..statted_in("measured", "mixed-repo", stat(1, 0, 5, 84, 0))
                },
                opencode_client::ChatMeta {
                    last_active: 5.0,
                    ..based("never-pushed", "mixed-repo", "main")
                },
                opencode_client::ChatMeta {
                    last_active: 6.0,
                    ..statted_in("small", "capped-repo", stat(1, 0, 5, 84, 0))
                },
                opencode_client::ChatMeta {
                    last_active: 7.0,
                    ..statted_in(
                        "enormous",
                        "capped-repo",
                        opencode_client::ChatStat {
                            truncated: true,
                            ..stat(9, 0, 300, 900, 40)
                        },
                    )
                },
            ]);
        },
        |ctx| code_board(ctx, 2_000_000_000, BoardFilter::All),
    );
    let group = |repo: &str| {
        groups
            .iter()
            .find(|g| g.repo == repo)
            .expect("every seeded repo is on the board")
            .num
    };
    assert_eq!(
        group("measured-repo"),
        Some((84, 0)),
        "a group of one measured tree is that tree's own numbers, and `0` \
         deletions is a measurement rather than an absence"
    );
    assert_eq!(
        group("whole-repo"),
        Some((100, 35)),
        "every tree compared is a real total, which is the case that was \
         unreachable while the size came off a pull request"
    );
    assert_eq!(
        group("mixed-repo"),
        None,
        "the heading totalled the one tree that had been measured and \
         presented it as the repo's"
    );
    assert_eq!(
        group("capped-repo"),
        None,
        "one floor in the group and the sum is a number with no name"
    );
}

/// A TILE SELECTS EXACTLY ITS OWN NUMBER OF ROWS — #203, and this is the
/// assertion the whole filter design exists to satisfy.
///
/// The trap is `awake`. `c1`'s container is up AND it is blocked on the
/// reader, so its ROW is `Waiting` — waiting outranks awake — while the
/// awake TILE counts it, because the container really is up. A filter
/// written against `TreeState::Awake` would show one row under a tile
/// reading two, and a reader would have no way to tell which number lied.
///
/// REPRODUCED: change `BoardFilter::Awake`'s arm in `code_board` to
/// `state == TreeState::Awake` and this fails on the awake tile with 1 row
/// against a value of 2.
#[test]
fn every_pressable_tile_selects_exactly_the_rows_it_counts() {
    let (tiles, boards) = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                meta("c1", "one", "running", 300.0),
                meta("c2", "one", "running", 200.0),
                meta("c3", "two", "stopped", 100.0),
            ]);
            let mut perms = ctx.code_permissions;
            perms.set(vec![(
                "c1".to_owned(),
                opencode_client::CodePermission::default(),
            )]);
        },
        |ctx| {
            let boards: Vec<(BoardFilter, usize)> =
                [BoardFilter::All, BoardFilter::Waiting, BoardFilter::Awake]
                    .into_iter()
                    .map(|f| {
                        (
                            f,
                            code_board(ctx, 2_000_000_000, f)
                                .iter()
                                .map(|g| g.trees.len())
                                .sum(),
                        )
                    })
                    .collect();
            (code_tiles(ctx), boards)
        },
    );
    let mut checked = 0;
    for tile in &tiles {
        let Some(pick) = tile.press() else { continue };
        let rows = boards
            .iter()
            .find(|(f, _)| *f == pick)
            .map(|(_, n)| *n)
            .expect("every filter a tile can press is walked above");
        assert_eq!(
            rows, tile.value,
            "the `{}` tile reads {} and selects {rows} row(s) — a control \
             whose number disagrees with what it shows is worse than one \
             that does not press",
            tile.label, tile.value
        );
        checked += 1;
    }
    assert_eq!(
        checked, 3,
        "three of the five tiles are meant to press; a change to that set \
         wants this assertion looked at rather than bumped"
    );
    // And the two that do not press say so, rather than pressing to
    // nowhere. `pull requests` is absent here: nothing has been swept.
    assert_eq!(
        tiles
            .iter()
            .filter(|t| t.press().is_none())
            .map(|t| t.label)
            .collect::<Vec<_>>(),
        ["repos"]
    );
}

/// A FILTER WITH NOTHING LEFT IN IT IS NOT A FILTER, so a tile whose count
/// has fallen to zero cannot be pressed and cannot stay pressed.
///
/// `Home` reads `Tile::press` for both, which is why the rule lives on the
/// tile: the board can never be handed a filter that empties it.
#[test]
fn a_count_of_zero_is_not_a_control() {
    let tiles = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![meta("c1", "one", "stopped", 1.0)]);
        },
        code_tiles,
    );
    let by = |label: &str| {
        tiles
            .iter()
            .find(|t| t.label == label)
            .and_then(Tile::press)
    };
    assert_eq!(by("working trees"), Some(BoardFilter::All));
    assert_eq!(
        by("waiting on you"),
        None,
        "nothing is blocked, so the amber tile would filter the board to \
         nothing at all"
    );
    assert_eq!(by("awake"), None, "no container is up");
}

/// THE SPARKLINE IS A RATIO, AND IT NEVER DRAWS AN EMPTY CELL.
///
/// The mockup's fifth cell is a grey filler, and a grey filler is a
/// background-painted mark carrying no meaning — which is the exact shape
/// `docs/audit.js`'s indicator walk exists to catch, at about 1.2:1. So
/// the five cells are split between the two real kinds and both are
/// painted.
///
/// The clamps are the honest half of the rounding: 84 added against 1
/// removed still shows the deletion, because rounding it away would say
/// the branch removed nothing.
#[test]
fn the_sparkline_divides_five_cells_and_leaves_none_blank() {
    assert_eq!(spark(0, 0), Vec::<bool>::new(), "nothing to divide");
    for (add, del) in [(77_u32, 33_u32), (84, 0), (0, 12), (23, 2), (1, 1)] {
        let cells = spark(add, del);
        assert_eq!(cells.len(), 5, "+{add} \u{2212}{del} drew {cells:?}");
        assert_eq!(
            cells.iter().filter(|c| **c).count() > 0,
            add > 0,
            "+{add} \u{2212}{del}: an addition with no cell, or a cell \
             with no addition"
        );
        assert_eq!(
            cells.iter().filter(|c| !**c).count() > 0,
            del > 0,
            "+{add} \u{2212}{del}: a deletion with no cell, or a cell \
             with no deletion"
        );
    }
    assert_eq!(spark(84, 0), [true; 5]);
    assert_eq!(spark(0, 84), [false; 5]);
    assert_eq!(
        spark(84, 1),
        [true, true, true, true, false],
        "one line removed out of 85 rounded away to nothing, which says \
         the branch removed nothing"
    );
    assert_eq!(spark(1, 84), [true, false, false, false, false]);
}

/// A tree the manager sent with no repo is filed rather than dropped.
///
/// `ChatMeta.repo` is `serde(default)`, so an empty one is reachable, and
/// a working tree missing from the board is worse than one filed oddly.
#[test]
fn a_tree_with_no_repo_still_appears() {
    let groups = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![meta("c1", "  ", "stopped", 1.0)]);
        },
        |ctx| code_board(ctx, 2_000_000_000, BoardFilter::All),
    );
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].repo, "no repo");
    assert_eq!(groups[0].trees.len(), 1);
}

/// THE CODE HOME HAS A SHELL OF ITS OWN, AND THE COMPOSER IS UNDER THE
/// BOARD — #76, which is the whole reason this wave exists.
///
/// Seven rules in `assets/desktop/97-home-code.css` were correct and
/// emitted by nothing from `c5db8a0` until now, because `home.rs` rendered
/// one `main { class: "scroll home" }` for both halves: the code half wore
/// the chat half's geometry and no CSS could fix that, since there was no
/// class on the element to hang a rule on.
///
/// ORDER IS HALF THE ASSERTION and it is the half a `contains` check would
/// miss. `.home-dock` is `flex: 0 0 auto` under a `.home-board` that takes
/// the slack, so the dock is only welded to the bottom edge if it comes
/// LAST. Emitted first — which is where the composer was — it is a region
/// pinned to the top with the board under it, which is the shipped layout
/// wearing new class names.
///
/// REPRODUCED: swap the two `div`s in the `Plane::Code` branch and the
/// third assertion fails; drop the `home-code` from the `main`'s class and
/// the first does.
#[test]
fn the_code_home_docks_its_composer_under_its_own_board() {
    let html = crate::testkit::render(|| rsx! { Home { plane: Plane::Code } });
    for needle in ["home-board", "home-dock", "home-tiles", "home-compose"] {
        assert!(
            html.contains(needle),
            "the code home renders no `{needle}`, so the ordering \
             assertions below would be about nothing: {html}"
        );
    }
    // Safe against the loop above, which is why it runs first: a needle
    // that is not there fails there rather than comparing two sentinels.
    let at = |needle: &str| html.find(needle).unwrap_or(usize::MAX);
    assert!(
        html.contains("scroll home home-code"),
        "the code half's `main` does not carry `home-code`, so every rule \
         in `97-home-code.css` that scopes to it paints nothing: {html}"
    );
    assert!(
        at("home-board") < at("home-tiles"),
        "the counts are outside the board, so they do not scroll with the \
         rows they count"
    );
    assert!(
        at("home-board") < at("home-dock"),
        "the dock is emitted before the board, so `flex: 0 0 auto` pins the \
         composer to the TOP of the pane and the board scrolls under it — \
         which is the layout this issue is about, wearing new names"
    );
    assert!(
        at("home-dock") < at("home-compose"),
        "the composer is not inside the dock"
    );
}

/// A board with a measured tree and an unmeasured one — the fixture set
/// `mock-opencode-server` ships, in the two shapes it keeps furthest
/// apart. The blocked tree is the one nobody has pushed, so nothing
/// compared it and nothing opened a pull request on it.
fn seed_board(ctx: &crate::state::AppCtx) {
    let mut chats = ctx.code_chats;
    chats.set(vec![
        opencode_client::ChatMeta {
            branch: "agent/blocked".to_owned(),
            ..based("blocked-tree", "repo", "main")
        },
        opencode_client::ChatMeta {
            last_active: 2.0,
            branch: "agent/quiet".to_owned(),
            ..statted("quiet-tree", stat(4, 0, 3, 77, 33))
        },
    ]);
    let mut perms = ctx.code_permissions;
    perms.set(vec![(
        "blocked-tree".to_owned(),
        opencode_client::CodePermission {
            title: "Run cargo clippy?".to_owned(),
            ..opencode_client::CodePermission::default()
        },
    )]);
    let mut pulls = ctx.code_pulls;
    let mut w = pulls.write();
    w.by_chat.insert(
        "quiet-tree".to_owned(),
        vec![pull(121, opencode_client::PullState::Open)],
    );
    w.by_chat.insert("blocked-tree".to_owned(), Vec::new());
}

/// THE 84px NUMBERS COLUMN IS ON THE ROW — #81, #82, in the markup the
/// window really produces.
///
/// Two rows, and only one of them has been measured: the assertions below
/// are as much about what the OTHER row does not say. A `+0 −0` on the
/// blocked tree would be the app claiming its branch changed nothing, and
/// a `.tree-bars` there would be five cells dividing zero.
///
/// REPRODUCED: drop the `if let Some((add, del))` guard round the number
/// column and the last two assertions fail together.
#[test]
fn a_board_row_draws_its_numbers_and_the_unmeasured_row_draws_none() {
    let html = crate::testkit::render_seeded(seed_board, || rsx! { Home { plane: Plane::Code } });
    assert!(
        html.contains("class=\"tree-add\">+77<") && html.contains("class=\"tree-del\">\u{2212}33<"),
        "the measured tree drew no `+77 \u{2212}33`: {html}"
    );
    assert!(
        html.contains("class=\"tree-files\">3 files<"),
        "no file count on a tree whose compare listed three"
    );
    assert!(
        html.contains("4 commits \u{b7} #121 open"),
        "the second branch line still reads `from main` on a tree that has \
         been compared, which is the fact the heading above it repeats"
    );
    assert!(
        html.contains("from main"),
        "the tree with no pull request lost its base ref as well"
    );
    // The unmeasured row's cell is EMITTED and EMPTY: it is a grid column,
    // and a row that skipped it would slide its state and its age left.
    assert!(
        html.contains("<span class=\"tree-num\"></span>"),
        "the row with no numbers dropped its grid cell rather than \
         leaving it empty, so the board stops lining up: {html}"
    );
    assert_eq!(
        html.matches("class=\"tree-num\"").count(),
        2,
        "one numbers cell per row, measured or not"
    );
    assert_eq!(
        html.matches("tree-bar tree-").count(),
        5,
        "the sparkline is five cells on the one measured row and none \
         anywhere else"
    );
}

/// PRESSING THE AMBER TILE FILTERS THE BOARD, AND PRESSING IT AGAIN
/// CLEARS IT — #203, and the owner's words: "these things aren't clickable
/// at all. I feel like they should be."
///
/// The tile counting the questions the agents are blocked on is the only
/// one painted urgent, so it is the loudest object on the screen, and it
/// was the one that did nothing.
///
/// REPRODUCED: render the tiles as `div`s again and `press` panics with
/// "nothing matching \"home-tile urgent\" carries an click listener".
#[test]
fn the_amber_tile_filters_the_board_to_what_is_waiting() {
    let _guard = crate::views::press::alone();
    let mut screen = Pressable::mount(seed_board, CodeHome);
    screen.settle();

    let all = screen.markup();
    assert!(
        all.contains("blocked-tree") && all.contains("quiet-tree"),
        "both trees should be on an unfiltered board: {all}"
    );

    screen.press("class=\"home-tile urgent\"");
    let waiting = screen.markup();
    assert!(
        waiting.contains("blocked-tree"),
        "the tree the reader is blocked on left the board it filtered TO"
    );
    assert!(
        !waiting.contains("quiet-tree"),
        "pressing `waiting on you` left the quiet tree on the board, so \
         the tile is decoration: {waiting}"
    );
    assert!(
        waiting.contains("aria-pressed=\"true\""),
        "nothing on screen says which filter is engaged"
    );

    screen.press("class=\"home-tile urgent\"");
    assert!(
        screen.markup().contains("quiet-tree"),
        "pressing the engaged tile again did not clear it, so the reader \
         is stranded on a filtered board"
    );
}

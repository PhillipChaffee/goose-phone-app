use super::{
    band_of, band_of_stamp, chat_rows, code_rows, empty_line, Band, Mark, SidebarList, Stat,
};
use crate::nav::Plane;
use crate::views::press::Pressable;
use dioxus::prelude::*;

/// 2026-08-31T12:00:00Z, so every stamp below is a readable date rather
/// than a number nobody can check by eye.
const NOW: i64 = 1_788_177_600;
const DAY: i64 = 86_400;

fn session(id: &str, title: &str, updated: Option<&str>) -> goose_acp_client::SessionInfo {
    goose_acp_client::SessionInfo {
        session_id: id.to_owned(),
        cwd: None,
        title: Some(title.to_owned()),
        updated_at: updated.map(ToOwned::to_owned),
        meta: None,
    }
}

/// The bands are CALENDAR days, not 24-hour windows, and that is the whole
/// reason `band_of` takes `now` instead of reading the clock.
///
/// 23:30 yesterday and 00:30 today are an hour apart and belong in
/// different bands, because the reader's question is "did I do this today"
/// and not "was this within 86400 seconds". A duration-based version passes
/// a naive test and puts last night's work under Today every morning.
#[test]
fn the_bands_are_calendar_days_and_not_rolling_windows() {
    assert_eq!(band_of(NOW, NOW), Band::Today);
    assert_eq!(band_of(NOW - DAY, NOW), Band::Yesterday);
    assert_eq!(band_of(NOW - 6 * DAY, NOW), Band::Earlier);

    // The pair that separates the two definitions: 90 minutes apart,
    // straddling midnight.
    let just_after_midnight = NOW - 12 * 3_600 + 1_800;
    let just_before_midnight = NOW - 12 * 3_600 - 1_800;
    assert_eq!(band_of(just_after_midnight, NOW), Band::Today);
    assert_eq!(
        band_of(just_before_midnight, NOW),
        Band::Yesterday,
        "an hour and a half earlier fell on the other side of midnight, so \
         it is yesterday's work however recent it is"
    );
}

/// A row the server sent no usable timestamp for still has to be reachable.
/// Both ways of having none are real — the field absent, and the field
/// present but unparseable — and a `None` that silently became Today would
/// put undated rows above everything the reader did this morning.
#[test]
fn a_row_with_no_usable_stamp_is_still_reachable() {
    assert_eq!(band_of_stamp(None, NOW), Band::Undated);
    assert_eq!(band_of_stamp(Some("not a date"), NOW), Band::Undated);
    assert_eq!(band_of_stamp(Some(""), NOW), Band::Undated);
    assert_eq!(
        band_of_stamp(Some("2026-08-31T09:00:00Z"), NOW),
        Band::Today
    );
}

/// `Band::Undated` renders no heading, and that is deliberate rather than
/// an oversight: "Undated" is a fact about our parsing, not about the
/// reader's work. Every other band names itself, or its rows arrive under
/// nothing.
#[test]
fn every_band_but_the_undated_one_names_itself() {
    for band in Band::ALL {
        assert_eq!(
            band.header().is_none(),
            band == Band::Undated,
            "{band:?} disagrees with the rule that only the undated band is \
             headless"
        );
    }
}

/// The mark is the only thing on a row that says what state it is in —
/// there is no room for a word — so each state needs its own class AND its
/// own accessible name. Two states sharing either is a state nobody can
/// tell apart, by eye or by screen reader.
#[test]
fn every_mark_is_distinguishable_two_ways() {
    let marks = [Mark::Waiting, Mark::Running, Mark::Idle];
    let mut classes: Vec<&str> = marks.iter().map(|m| m.class()).collect();
    let mut labels: Vec<&str> = marks.iter().map(|m| m.label()).collect();
    classes.sort_unstable();
    classes.dedup();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(classes.len(), marks.len(), "two marks share a class");
    assert_eq!(labels.len(), marks.len(), "two marks share a name");
    for mark in marks {
        assert!(
            mark.class().starts_with("mark "),
            "{mark:?} does not carry the base class the sheet sizes it with"
        );
    }
}

/// Waiting outranks running, and that ordering is the point of the mark.
///
/// A session can be both — the agent is mid-turn AND blocked on a
/// permission ask — and the one the reader must act on is the ask. Showing
/// it as merely running is how a blocked agent sits unnoticed, which is the
/// failure the whole cross-plane count exists to prevent one level up.
fn seed_running_and_asking(ctx: &crate::state::AppCtx) {
    let mut sessions = ctx.sessions;
    sessions.set(vec![session("s1", "Blocked", Some("2026-08-31T09:00:00Z"))]);
    let mut running = ctx.running_sessions;
    running.set(std::iter::once("s1".to_owned()).collect());
    let mut permission = ctx.goose_pending_permissions;
    permission.set(vec![goose_acp_client::PermissionRequest {
        request_id: serde_json::Value::from(7),
        session_id: "s1".to_owned(),
        tool_call: goose_acp_client::ToolCallUpdate {
            tool_call_id: "call-1".to_owned(),
            ..goose_acp_client::ToolCallUpdate::default()
        },
        options: Vec::new(),
    }]);
}

#[test]
fn a_session_that_is_running_and_asking_reads_as_asking() {
    let rows = crate::testkit::with_ctx(seed_running_and_asking, |ctx| chat_rows(ctx, NOW, None));
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].mark,
        Mark::Waiting,
        "a session that is running and also has an ask outstanding read as \
         running, so the question it is blocked on is invisible"
    );
}

/// Newest first. A list ordered by whatever the server happened to send is
/// a list the reader has to search rather than scan.
///
/// THE UNDATED ROW IS THE FOURTH BECAUSE THE FALLBACK IS PART OF THE
/// ORDER. `Row::epoch` is an `Option` and the sort folds `None` to
/// `i64::MIN` — the same fold the key it replaced ended with (#311) — so
/// a session the server sent no usable stamp for lands after everything
/// it can date. Held both ways round: this assertion passes on either
/// implementation, which is what makes it worth having.
#[test]
fn the_newest_row_is_the_first_one() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![
                session("old", "Older", Some("2026-08-25T09:00:00Z")),
                session("new", "Newer", Some("2026-08-31T09:00:00Z")),
                session("undated", "No stamp", None),
                session("mid", "Middle", Some("2026-08-30T09:00:00Z")),
            ]);
        },
        |ctx| chat_rows(ctx, NOW, None),
    );
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["new", "mid", "old", "undated"]);
    assert_eq!(rows[0].band, Band::Today);
    assert_eq!(rows[1].band, Band::Yesterday);
    assert_eq!(rows[2].band, Band::Earlier);
    assert_eq!(rows[3].band, Band::Undated);
}

/// An untitled session still needs a name on screen. A row rendering an
/// empty string is a row that looks like a rendering bug.
#[test]
fn a_session_with_no_title_still_has_a_name() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![
                goose_acp_client::SessionInfo {
                    session_id: "a".to_owned(),
                    cwd: None,
                    title: None,
                    updated_at: None,
                    meta: None,
                },
                session("b", "   ", None),
            ]);
        },
        |ctx| chat_rows(ctx, NOW, None),
    );
    for row in &rows {
        assert!(
            !row.title.trim().is_empty(),
            "a row rendered a blank title, which reads as a broken row"
        );
    }
}

/// Newest first on the code half too, and the tree nobody has run after
/// all of them.
///
/// The chat plane has asserted its own order since the sidebar landed and
/// this half asserted nothing about its, so `code_rows` could have been
/// re-sorted — or lost its sort outright — with the whole module still
/// green. The list arrives scrambled here for that reason: a version that
/// merely kept the manager's order would pass a fixture handed over in the
/// order it expects.
///
/// THE DORMANT TREE IS THE ROW THE SORT IS ACTUALLY ABOUT. `last_active`
/// is a plain `f64` and the manager sends `0.0` for a tree it has never
/// run, so there is no `Option` to make the fallback obvious; a fallback
/// that read as "unknown, therefore first" would push every live tree
/// below one nobody has touched.
#[test]
fn the_newest_tree_is_the_first_one() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                active("old", NOW - 6 * DAY),
                active("never", 0),
                active("new", NOW),
                active("mid", NOW - DAY),
            ]);
        },
        |ctx| code_rows(ctx, NOW, None),
    );
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["new", "mid", "old", "never"]);
    assert_eq!(rows[0].band, Band::Today);
    assert_eq!(rows[1].band, Band::Yesterday);
    assert_eq!(rows[2].band, Band::Earlier);
    assert_eq!(rows[3].band, Band::Undated);
}

/// The code plane's rows carry the repo AND the branch, because neither
/// alone says which tree it is: three repos can hold the same branch name,
/// and one repo holds a tree per branch. Both are identifiers, so the row
/// marks them for the mono face.
#[test]
fn a_code_row_says_which_tree_it_is() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![opencode_client::ChatMeta {
                id: "c1".to_owned(),
                repo: "goose-phone-app".to_owned(),
                title: "inbox-triage".to_owned(),
                branch: "agent/x".to_owned(),
                base: String::new(),
                status: "running".to_owned(),
                model: None,
                last_active: 1_788_177_600.0,
                stat: None,
            }]);
        },
        |ctx| code_rows(ctx, NOW, None),
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "inbox-triage");
    assert_eq!(
        rows[0].subtitle.as_deref(),
        Some("goose-phone-app \u{b7} agent/x"),
        "a working tree is a repo and a branch; naming one of them makes \
         two trees of the same repo indistinguishable in the list"
    );
    assert!(
        rows[0].subtitle_mono,
        "a repo and a branch are things the reader compares character by \
         character, and this sheet sets those in mono"
    );
    assert_eq!(rows[0].mark, Mark::Running);
}

/// AND IT DEGRADES A FIELD AT A TIME rather than rendering a stray
/// separator. A tree with no branch is reachable — `ChatMeta.branch` is a
/// plain `String` and the manager sends `""` for a session that has not
/// cut one yet — and "goose-phone-app · " reads as a truncation bug.
#[test]
fn a_tree_missing_half_its_name_still_reads_as_a_name() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                tree("c1", "goose-phone-app", ""),
                tree("c2", "", "agent/y"),
                tree("c3", "", ""),
            ]);
        },
        |ctx| code_rows(ctx, NOW, None),
    );
    let subs: Vec<Option<&str>> = rows.iter().map(|r| r.subtitle.as_deref()).collect();
    assert!(
        subs.contains(&Some("goose-phone-app")) && subs.contains(&Some("agent/y")),
        "a missing half should drop out, not leave its separator: {subs:?}"
    );
    assert!(
        subs.contains(&None),
        "a tree with neither should render no second line at all: {subs:?}"
    );
    assert!(
        !subs
            .iter()
            .flatten()
            .any(|s| s.contains(" \u{b7} ") && s.split(" \u{b7} ").any(str::is_empty)),
        "a separator was painted with nothing on one side of it: {subs:?}"
    );
}

/// The rows' sizes, and the two ways of not having one. #83.
///
/// A `+0 −0` is the failure this is written against: it is a claim that a
/// branch changed nothing, and neither absence says that. Only the first
/// row here was measured — the second's compare never answered, and the
/// third's answered with half a pair.
///
/// THE FOURTH ROW IS THE SWAP ITSELF. `has-pull` carries a pull request
/// with both counts on it and no `ChatMeta::stat`, which is what every row
/// on this list looked like before `personal-ai-setup#29` part 1 — and it
/// must now draw NOTHING.
///
/// REPRODUCED, three mutations, all on this tree:
///
/// * `stat: tree_size(chat).or(Some(Stat { added: 0, removed: 0, floor:
///   false }))` — the loop fails on the first of the two: "`never-compared`
///   was never measured, and a row that draws `+0 −0` for it is claiming a
///   branch changed nothing", `left: Some("+0 −0")`.
/// * `stat:` back at the old
///   `pulls.plane_pull(&chat.id).and_then(PullRequest::diffstat)` — FOUR
///   tests in this module go red, this one on its first assertion, because
///   every fixture's size now sits on its tree. That is the whole module
///   anchored to the new source, and it is why `has-pull` is here rather
///   than merely implied by the others.
/// * `tree_size(chat).or_else(|| pulls.plane_pull(…))` — a `code_rows`
///   that reads BOTH, which is the shape the other two mutations cannot
///   catch. Only `has-pull` fails, on the last assertion below, `left:
///   Some("+77 −33")`.
#[test]
fn a_tree_says_how_big_it_is_only_where_a_server_measured_it() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                sized("measured", compare(Some(23), Some(2), false)),
                // No compare at all: the branch has never been pushed, so
                // there is nothing to compare it against. The whole block
                // is absent and not a block of zeroes.
                tree("never-compared", "goose-phone-app", "agent/never"),
                // A manager that sent one half of the pair. `diffstat`
                // refuses it rather than reading the missing half as 0.
                sized("half-measured", compare(Some(65), None, false)),
                tree("has-pull", "goose-phone-app", "agent/has-pull"),
            ]);
            // The old source, still full, and no longer consulted.
            let mut pulls = ctx.code_pulls;
            pulls
                .write()
                .by_chat
                .insert("has-pull".to_owned(), vec![sized_pull(Some((77, 33)))]);
        },
        |ctx| code_rows(ctx, NOW, None),
    );
    let stat = |id: &str| {
        rows.iter()
            .find(|r| r.id == id)
            .and_then(|r| r.stat)
            .map(|s| format!("{} {}", s.add_text(), s.del_text()))
    };
    assert_eq!(stat("measured").as_deref(), Some("+23 \u{2212}2"));
    for id in ["never-compared", "half-measured"] {
        assert_eq!(
            stat(id),
            None,
            "`{id}` was never measured, and a row that draws `+0 −0` for it \
             is claiming a branch changed nothing"
        );
    }
    assert_eq!(
        stat("has-pull"),
        None,
        "the row took its size off the pull request again — that is the \
         wire #83 replaced, and a tree with no compare has no size however \
         many pull requests are open on it"
    );
}

/// A MEASURED ZERO IS A MEASUREMENT and has to survive as one. The mock's
/// merged `notes-public` tree compares as `additions: 84, deletions: 0`,
/// and a row that dropped the `−0` would be indistinguishable from the two
/// rows above that were never measured at all.
#[test]
fn a_measured_zero_is_not_an_absence() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![sized("c1", compare(Some(84), Some(0), false))]);
        },
        |ctx| code_rows(ctx, NOW, None),
    );
    assert_eq!(
        rows[0].stat,
        Some(Stat {
            added: 84,
            removed: 0,
            floor: false,
        })
    );
}

/// A CAPPED COMPARE IS A FLOOR, and the row has to say so.
///
/// GitHub stops listing files at 300 and the manager sums both counts over
/// that list, so `truncated` means the numbers are as far as it counted.
/// Drawn as `+300… −120…`: the sign stays where a scanning eye expects it
/// and the mark trails each number, because both of them are bounds. See
/// `Stat::add_text` for why the mark is an ellipsis and not a `≥`, which
/// is measured rather than preferred.
///
/// The `title` is the prose a glyph in a 10.5px cell cannot carry, and it
/// is absent on an exact row rather than saying "this is exact" — see
/// `Stat::title`.
#[test]
fn a_capped_compare_is_drawn_as_a_floor_and_not_as_a_count() {
    let exact = Stat {
        added: 300,
        removed: 120,
        floor: false,
    };
    let floor = Stat {
        floor: true,
        ..exact
    };
    assert_eq!(exact.add_text(), "+300");
    assert_eq!(exact.del_text(), "\u{2212}120");
    assert_eq!(floor.add_text(), "+300\u{2026}");
    assert_eq!(floor.del_text(), "\u{2212}120\u{2026}");
    assert!(exact.title().is_none());
    assert!(floor.title().is_some_and(|t| t.contains("lower bounds")));

    let html = crate::testkit::render_seeded(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![sized("capped", compare(Some(300), Some(120), true))]);
        },
        || rsx! { SidebarList { plane: Plane::Code } },
    );
    assert!(
        html.contains("+300\u{2026}") && html.contains("\u{2212}120\u{2026}"),
        "a capped compare was drawn as though it were an exact count: {html}"
    );
    assert!(
        html.contains("lower bounds"),
        "the floor has no prose anywhere on the row, so the glyph is the \
         only carrier: {html}"
    );
}

/// The chat half has no working tree, so it has no size — and the field is
/// on the shared `Row`, which is exactly where a stray `Some` would go
/// unnoticed.
#[test]
fn a_conversation_has_no_diff_to_be_the_size_of() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![session(
                "s1",
                "First thread",
                Some("2026-08-31T09:00:00Z"),
            )]);
        },
        |ctx| chat_rows(ctx, NOW, None),
    );
    assert_eq!(rows[0].stat, None);
}

/// AND THE ROW PAINTS IT, which is the half `code_rows` cannot answer for.
///
/// Both directions in one render: the measured tree puts `+23` and `−2` on
/// screen, and the unmeasured one beside it puts nothing — no `+0`, and no
/// empty `.nav-row-stat` box taking the gap its siblings sit in.
#[test]
fn the_measured_row_draws_its_size_and_the_others_draw_nothing() {
    let html = crate::testkit::render_seeded(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                sized("measured", compare(Some(23), Some(2), false)),
                tree("unmeasured", "goose-phone-app", "agent/unmeasured"),
            ]);
        },
        || rsx! { SidebarList { plane: Plane::Code } },
    );
    assert!(
        html.contains(&format!(
            "<span class=\"nav-row-stat\"><span class=\"add\">+23</span>\
             <span class=\"del\">{}2</span></span>",
            '\u{2212}'
        )),
        "the measured tree drew no size, or drew the removed half with an \
         ASCII hyphen where the app's diff cells use U+2212: {html}"
    );
    assert_eq!(
        html.matches("nav-row-stat").count(),
        1,
        "two rows are on screen and one was measured, so there is exactly \
         one size box: {html}"
    );
    assert!(
        !html.contains(">+0<") && !html.contains("\u{2212}0<"),
        "the unmeasured row drew a zero, which is a claim that its branch \
         changed nothing: {html}"
    );
}

/// One tree's compare, as `GET /api/chats` carries it.
///
/// `ahead` / `behind` / `commits` / `files` are filled with values nothing
/// in this file draws, deliberately: a row that started drawing one of
/// them would be a row this file's tests could not see, and the numbers
/// are all distinct from the two that are drawn so a renderer that reached
/// for the wrong field could not land on a matching one.
const fn compare(
    additions: Option<u32>,
    deletions: Option<u32>,
    truncated: bool,
) -> opencode_client::ChatStat {
    opencode_client::ChatStat {
        ahead: Some(3),
        behind: Some(7),
        commits: Some(3),
        files: Some(2),
        additions,
        deletions,
        truncated,
    }
}

/// A tree the manager measured. The repo and branch are the same shape
/// [`tree`] gives, because neither is what these tests are about.
fn sized(id: &str, stat: opencode_client::ChatStat) -> opencode_client::ChatMeta {
    opencode_client::ChatMeta {
        stat: Some(stat),
        ..tree(id, "goose-phone-app", &format!("agent/{id}"))
    }
}

/// A pull request with, or without, the four counts the manager sends off
/// GitHub's detail form. `None` is the shape the fake's `#126` fixture has
/// and the shape an older manager sends on every pull.
///
/// STILL HERE THOUGH THE ROW NO LONGER READS ONE: it is what
/// `a_tree_says_how_big_it_is_only_where_a_server_measured_it` fills the
/// old source with, to prove the row has stopped looking there.
fn sized_pull(size: Option<(u32, u32)>) -> opencode_client::PullRequest {
    opencode_client::PullRequest {
        number: 118,
        state: opencode_client::PullState::Open,
        additions: size.map(|(plus, _)| plus),
        deletions: size.map(|(_, minus)| minus),
        ..opencode_client::PullRequest::default()
    }
}

/// A tree the manager last ran at `at`, in the code plane's own units:
/// `ChatMeta::last_active` is seconds in an `f64` where the chat plane's
/// `updated_at` is an RFC 3339 string, so a test about ordering has to say
/// which wire it is on.
#[expect(
    clippy::cast_precision_loss,
    reason = "the mirror of the two casts `code_rows` already carries and \
              for the same reason: an epoch in seconds is far inside the \
              range f64 represents integers exactly (2^53), so every stamp \
              this suite uses survives the trip"
)]
fn active(id: &str, at: i64) -> opencode_client::ChatMeta {
    opencode_client::ChatMeta {
        last_active: at as f64,
        ..tree(id, "goose-phone-app", &format!("agent/{id}"))
    }
}

fn tree(id: &str, repo: &str, branch: &str) -> opencode_client::ChatMeta {
    opencode_client::ChatMeta {
        id: id.to_owned(),
        repo: repo.to_owned(),
        title: id.to_owned(),
        branch: branch.to_owned(),
        base: String::new(),
        status: "stopped".to_owned(),
        model: None,
        last_active: 1_788_177_600.0,
        stat: None,
    }
}

/// The two halves keep their own vocabulary down to the empty state. A
/// shared "Nothing here" would be the one place they leaked into each
/// other, and it would also be less use: what is missing is different.
#[test]
fn each_half_says_its_own_name_for_nothing() {
    assert_ne!(empty_line(Plane::Chat), empty_line(Plane::Code));
    assert!(empty_line(Plane::Code).contains("tree"));
}

#[component]
fn ChatSidebar() -> Element {
    rsx! { SidebarList { plane: Plane::Chat } }
}

/// The list renders its bands, its rows and nothing it does not have.
///
/// A band with no rows must not paint a heading — a heading over a gap is
/// the app promising a section it does not have, which is the rule
/// `shell::render_group` already states for the drawer.
#[test]
fn the_list_paints_only_the_bands_it_has_rows_for() {
    let html = crate::testkit::render_seeded(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![goose_acp_client::SessionInfo {
                session_id: "s1".to_owned(),
                cwd: None,
                title: Some("Only an old one".to_owned()),
                updated_at: Some("2020-01-02T09:00:00Z".to_owned()),
                meta: None,
            }]);
        },
        || rsx! { SidebarList { plane: Plane::Chat } },
    );
    assert!(html.contains("Only an old one"), "the row never rendered");
    assert!(html.contains("Earlier"), "its band did not name itself");
    assert!(
        !html.contains("Yesterday"),
        "a band with no rows in it painted a heading anyway"
    );
    assert!(
        !html.contains("No chats yet"),
        "the list rendered rows AND its empty state at once"
    );
}

/// With nothing to show it says so, per plane.
#[test]
fn an_empty_list_says_which_half_is_empty() {
    let html = crate::testkit::render(|| rsx! { SidebarList { plane: Plane::Code } });
    assert!(html.contains("No working trees yet"));
    assert!(
        !html.contains("No chats yet"),
        "the code half borrowed the chat half's words"
    );
}

/// PRESSING A ROW OPENS IT, and this test exists because it did not.
///
/// The list shipped once with the markup complete and no `onclick` at all:
/// bands, marks, titles, ages, every class the sheet styles — and clicking
/// a row did nothing. Nothing caught it, because every other test here
/// asks what the list PAINTS, and it painted correctly. It was found by
/// driving the real app and noticing the screen did not change.
///
/// So this asks the other question. A list you cannot open is not a list,
/// and "it renders" is not "it works".
#[test]
fn pressing_a_row_opens_that_session() {
    let _guard = crate::views::press::alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![
                session("s1", "First thread", Some("2026-08-31T09:00:00Z")),
                session("s2", "Second thread", Some("2026-08-30T09:00:00Z")),
            ]);
        },
        ChatSidebar,
    );

    assert!(
        screen.with(|ctx| (ctx.screen)() == crate::state::Screen::Settings),
        "the harness did not start where the app starts"
    );

    screen.press("Second thread");
    screen.settle();

    assert!(
        screen.with(|ctx| (ctx.screen)() == crate::state::Screen::Chat),
        "pressing a row did not open a chat — the row renders but does \
         nothing, which is the defect this test was written for"
    );
    assert_eq!(
        screen.with(|ctx| (ctx.chat)().session_id),
        Some("s2".to_owned()),
        "pressing the second row opened a different session than the one \
         under the pointer"
    );
}

/// The row the pane is showing says so, on both planes.
///
/// The three-column layout marked its list and the restructure dropped it.
/// It matters more in the sidebar than it did in a pane, because the
/// sidebar is on screen at every width and in every state — an unmarked
/// list is permanently silent about what you are looking at.
///
/// Both halves are here, and they are one line each now that the id is a
/// parameter (#313) rather than a read each function did for itself.
/// WHICH SIGNAL the id came out of is the component's question, and
/// `the_marked_row_carries_the_class_the_sheet_paints` below is what asks
/// it.
#[test]
fn the_open_row_is_the_marked_one() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![
                session("s1", "First", Some("2026-08-31T09:00:00Z")),
                session("s2", "Second", Some("2026-08-30T09:00:00Z")),
            ]);
        },
        |ctx| chat_rows(ctx, NOW, Some("s2")),
    );
    let marked: Vec<&str> = rows
        .iter()
        .filter(|r| r.selected)
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(
        marked,
        ["s2"],
        "exactly the open session should be marked; the sidebar is on \
         screen always and an unmarked list never says what is open"
    );

    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![
                tree("c1", "goose-phone-app", "agent/x"),
                tree("c2", "goose-phone-app", "agent/y"),
            ]);
        },
        |ctx| code_rows(ctx, NOW, Some("c2")),
    );
    let marked: Vec<&str> = rows
        .iter()
        .filter(|r| r.selected)
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(
        marked,
        ["c2"],
        "the code half marked nothing, so the sidebar says which row is \
         open on one plane and stays silent on the other"
    );
}

/// And it reaches the markup, not just the struct — through the component,
/// which is the half `the_open_row_is_the_marked_one` cannot see.
///
/// SINCE #313 THIS IS ALSO THE ONLY TEST OF THE MEMO. Nothing below
/// `SidebarList` reads `ctx.chat` any more, so a memo that returned the
/// wrong field, or read the other plane's signal, or was never wired to
/// the call at all, shows up here and nowhere else in the module.
///
/// Two sessions rather than one for the same reason: with a single row, a
/// mark on the RIGHT row and a mark on EVERY row are the same markup.
#[test]
fn the_marked_row_carries_the_class_the_sheet_paints() {
    let html = crate::testkit::render_seeded(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![
                session("s1", "The other one", Some("2026-08-31T09:00:00Z")),
                session("s2", "The open one", Some("2026-08-30T09:00:00Z")),
            ]);
            let mut chat = ctx.chat;
            chat.write().session_id = Some("s2".to_owned());
        },
        || rsx! { SidebarList { plane: Plane::Chat } },
    );
    // Each row, from its wrapping div to the next one, keeping the ones
    // the modifier is on. Split rather than `contains`, because the row's
    // own children are `nav-row-open`, `nav-row-text` and
    // `nav-row-actions` — a substring test for the base class would match
    // all three, and one for `nav-row on` could not say which row it
    // landed on.
    let marked: Vec<&str> = html
        .split(r#"<div class="nav-row"#)
        .filter(|row| row.starts_with(" on\""))
        .collect();
    assert_eq!(
        marked.len(),
        1,
        "{} rows carry `nav-row on` — either assets/desktop/ has nothing \
         to paint the selection with, or it paints all of it: {}",
        marked.len(),
        &html[..html.len().min(500)]
    );
    assert!(
        marked[0].contains(r#"title="The open one""#),
        "the mark is on the row the pane does NOT have open"
    );
    assert!(
        marked[0].contains(r#"aria-current="true""#),
        "the selection is colour only — a reader who cannot see the fill \
         is told nothing about which row is open"
    );
}

/// Rename and delete are on the row, and search is above the list.
///
/// Both used to live in `views::sessions::SessionsView`, which the desktop
/// stops mounting once the pane becomes a home screen. Losing them would
/// be the same class of regression the "Nothing open" placeholder already
/// caused once — a restructure may move a control, not drop it.
#[test]
fn the_chat_rows_carry_the_controls_the_pane_used_to() {
    let html = crate::testkit::render_seeded(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![session(
                "s1",
                "Renamable",
                Some("2026-08-31T09:00:00Z"),
            )]);
        },
        || rsx! { SidebarList { plane: Plane::Chat } },
    );
    assert!(
        html.contains("nav-row-actions"),
        "the row has no actions, so there is nowhere on the desktop left \
         to rename or delete a chat"
    );
    assert!(
        html.contains("Rename Renamable"),
        "rename has no accessible name"
    );
    assert!(
        html.contains("Delete Renamable"),
        "delete has no accessible name"
    );
    assert!(
        html.contains("Search messages"),
        "the list has no search field, and the pane that used to carry one \
         is about to become a home screen"
    );
}

/// The code plane gets neither, and that is a decision rather than an
/// oversight.
///
/// Its equivalents are a container stop and a working-tree delete — a
/// different and more destructive pair than "rename this thread" — and
/// `ctx.sessions_query` is the chat plane's filter with no code-side
/// counterpart to drive. Sharing the markup would mean shipping buttons
/// that either do nothing or do something the label does not say.
#[test]
fn the_code_plane_does_not_borrow_the_chat_planes_controls() {
    let html = crate::testkit::render_seeded(
        |ctx| {
            let mut chats = ctx.code_chats;
            chats.set(vec![opencode_client::ChatMeta {
                id: "c1".to_owned(),
                repo: "repo".to_owned(),
                title: "a tree".to_owned(),
                branch: "agent/x".to_owned(),
                base: String::new(),
                status: "stopped".to_owned(),
                model: None,
                last_active: 1_788_177_600.0,
                stat: None,
            }]);
        },
        || rsx! { SidebarList { plane: Plane::Code } },
    );
    assert!(html.contains("a tree"), "the code row never rendered");
    assert!(
        !html.contains("nav-row-actions"),
        "the code plane borrowed the chat plane's row actions, which are \
         worded for a thread and would be wired to a working tree"
    );
    assert!(
        !html.contains("Search messages"),
        "the code plane rendered the chat plane's search field, which \
         drives `ctx.sessions_query` and would filter nothing here"
    );
}

/// NO INTERACTIVE ELEMENT INSIDE ANOTHER ONE, which is not a style rule.
///
/// A `<button>` takes phrasing content. Put a `<div>` or a second
/// `<button>` in one and an HTML parser closes the first and HOISTS the
/// rest out — the tree it yields is not the tree that was written. Dioxus
/// builds the real DOM through API calls and never parses, so the running
/// app looked perfect while every consumer of the captured markup saw
/// something else.
///
/// This row shipped exactly that: `button.nav-row` wrapping
/// `div.nav-row-actions` and two more buttons. `docs/audit.js` re-parses,
/// and reported **1600 CHROME-SLOT findings** — `.pane-main` re-parented
/// to sit directly under `<body>`, on top of the traffic lights. A pile of
/// findings about the wrong element is what an invalid tree looks like
/// from the outside, and it cost far more to read than this test costs to
/// run.
///
/// Shown to fail: nest the actions back inside the open button.
#[test]
fn no_control_is_nested_inside_another_control() {
    let html = crate::testkit::render_seeded(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![session("s1", "A row", Some("2026-08-31T09:00:00Z"))]);
        },
        || rsx! { SidebarList { plane: Plane::Chat } },
    );
    // Walk the tags and keep a depth count of open buttons. Crude on
    // purpose: this markup is machine-written, never hand-edited, and has
    // no `<button/>` self-closing form to confuse the count.
    let mut depth = 0_i32;
    let mut rest = html.as_str();
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        if rest.starts_with("</button>") {
            depth -= 1;
            rest = &rest[9..];
        } else if rest.starts_with("<button") {
            assert!(
                depth == 0,
                "a <button> is nested inside another <button>; an HTML \
                 parser will hoist it out and the tree that reaches the \
                 gallery, the audit and any snapshot is not the one this \
                 renders"
            );
            depth += 1;
            rest = &rest[7..];
        } else {
            rest = &rest[1..];
        }
    }
    assert_eq!(depth, 0, "the markup opens a <button> it never closes");
}

/// Pressing an action must not ALSO open the row it sits on.
///
/// The buttons are children of the row's own button, so without
/// `stop_propagation` a press bubbles: you would ask to rename a chat and
/// be moved into it, with the sheet opening over a screen you did not
/// choose. Cheap to get wrong, invisible in a render test.
#[test]
fn pressing_an_action_does_not_open_the_row_under_it() {
    let _guard = crate::views::press::alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![session(
                "s1",
                "Leave me shut",
                Some("2026-08-31T09:00:00Z"),
            )]);
        },
        ChatSidebar,
    );

    screen.press("Rename Leave me shut");
    screen.settle();

    assert!(
        screen.with(|ctx| (ctx.chat)().session_id.is_none()),
        "pressing Rename opened the chat as well — the press bubbled from \
         the action to the row it sits on"
    );
    assert!(
        screen.markup().contains("Rename chat"),
        "pressing Rename did not raise the rename sheet"
    );
}

/// AND IT OPENS FROM ANYWHERE, which is the half the first version of this
/// test could not see.
///
/// The sidebar is the first place in this app where a session row is
/// reachable while another destination is on screen — on a phone the list
/// is only visible when you are already in its tab. `open_session` sets
/// `ctx.screen` and not `ctx.tab`, and `nav::current` reads the tab first,
/// so from Skills or Recipes the row set the screen, the library
/// destination went on winning, and clicking a chat did visibly nothing.
///
/// The first test missed it because `Pressable` mounts with the default
/// context, which is already on the chat plane — the one starting point
/// where the bug cannot show. It was found by driving the real app. This
/// starts somewhere else on purpose.
///
/// Shown to fail: drop the `(nav::primary(plane).go)(&ctx)` line from the
/// row's handler and this goes red while the test above stays green.
#[test]
fn a_row_opens_even_when_another_destination_is_showing() {
    let _guard = crate::views::press::alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![session(
                "s1",
                "Reachable from Skills",
                Some("2026-08-31T09:00:00Z"),
            )]);
            // Somewhere that is NOT the chat plane's primary.
            let mut tab = ctx.tab;
            tab.set(crate::state::Tab::Skills);
        },
        ChatSidebar,
    );

    assert_eq!(
        screen.with(|ctx| crate::nav::current(ctx).id),
        "skills",
        "the harness did not start on another destination, so this test \
         cannot see the defect it exists for"
    );

    screen.press("Reachable from Skills");
    screen.settle();

    assert_eq!(
        screen.with(|ctx| crate::nav::current(ctx).id),
        "chats",
        "pressing a session row from Skills left the window on Skills — \
         the row set the screen but not the tab, and `nav::current` reads \
         the tab first, so the chat never came up"
    );
    assert!(
        screen.with(|ctx| (ctx.screen)() == crate::state::Screen::Chat),
        "the plane was entered but the session was not opened"
    );
}

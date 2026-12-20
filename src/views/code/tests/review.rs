use super::*;

// ------------------------------------------------------ the review screen

const METADATA_ONLY_PATCH: &str = "@@ -0,0 +0,0 @@\n";

const TRUNCATED_LINE_PATCH: &str = "@@ -1,1 +1,1 @@\n-old\n+new\n\\ No newline at end of file\n";

/// A band's head is the whole of what a scroll down a twenty-file review
/// tells you, and its body is the change itself.
#[test]
fn a_diff_band_shows_the_path_the_counts_and_the_lines() {
    let html = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![diff_file(
                    "src/main.rs",
                    FileStatus::Modified,
                    1,
                    1,
                    MODIFIED_PATCH,
                )]),
                ..DiffState::default()
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        html.contains("diff-dir\">src/<") && html.contains("diff-name\">main.rs<"),
        "the filename is what a reader scans for and the directory is the \
             part allowed to give way: {html:.400}"
    );
    assert!(
        html.contains("add\">+1<") && html.contains("del\">\u{2212}1<"),
        "the head carries the file's own counts: {html:.400}"
    );
    assert!(
        html.contains("diff-line add")
            && html.contains("diff-line del")
            && html.contains("diff-line ctx"),
        "an open band renders all three kinds of row: {html:.400}"
    );
    assert!(
        html.contains("diff-code\">    new();<"),
        "the changed line itself has to be on screen: {html:.400}"
    );
    assert!(
        html.contains("aria-pressed=\"false\"") && html.contains("Viewed"),
        "unreviewed is an empty labelled box, not a bare tick that is \
             present either way: {html:.400}"
    );
    assert!(
        html.contains("subtitle ellipsis\">1 file \u{b7} +1 \u{2212}1<"),
        "one file is counted in the singular: {html:.400}"
    );
    assert!(
        !html.contains("diff-progress"),
        "a one-file review has no progress to report"
    );
}

/// The window's bar and the review pane must count the same diff. Two call
/// sites of one expression, with nothing in the compiler holding them
/// together.
fn diff_crumb_probe() -> Element {
    let ctx = use_app_ctx();
    let crumb = diff_crumb(&ctx);
    let subtitle = crumb.subtitle.clone().unwrap_or_default();
    rsx! {
        span { class: "probe", "{crumb.title}|{subtitle}" }
        CodeDiffView {}
    }
}

/// A multi-file review keeps score, folds what you have finished with, and
/// offers the bulk mark only while there is something left to mark. The
/// window's bar carries the same count.
#[test]
fn a_multi_file_review_keeps_score_and_folds_what_is_done() {
    let html = render_seeded(seed_three_files, diff_crumb_probe);
    assert!(
        html.contains("1 of 3 files reviewed"),
        "the progress line is how a long review stays finishable: {html:.400}"
    );
    assert!(
        html.contains("style=\"width: 33%\""),
        "the bar has to follow the count it sits under: {html:.400}"
    );
    assert!(
        html.contains(">Mark all<"),
        "with files left unreviewed the bulk action is offered: {html:.400}"
    );
    assert!(
        html.contains("probe\">Review|3 files \u{b7} +6 \u{2212}2<"),
        "the window's bar has stopped counting the diff the pane is \
             showing: {html:.400}"
    );
    assert_eq!(
        html.matches("diff-body").count(),
        2,
        "marking a file reviewed folds it away, which is what stops a long \
             diff making you scroll past work you have finished with"
    );
    assert!(
        html.contains("aria-pressed=\"true\""),
        "the reviewed file's box is ticked: {html:.400}"
    );
}

/// Nothing left to mark, no button to mark it with — rule 11. The progress
/// line still reports, because "2 of 2" is the answer the reader came for.
#[test]
fn a_finished_review_stops_offering_the_bulk_mark() {
    let html = render_seeded(
        |ctx| {
            let files = vec![
                diff_file("src/a.rs", FileStatus::Modified, 1, 1, MODIFIED_PATCH),
                diff_file("src/b.rs", FileStatus::Modified, 1, 1, MODIFIED_PATCH),
            ];
            let mut view = std::collections::HashMap::new();
            for file in &files {
                view.insert(
                    file.info.file.clone(),
                    FileView {
                        reviewed_fingerprint: Some(file.fingerprint),
                        ..FileView::default()
                    },
                );
            }
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(files),
                view,
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        html.contains("2 of 2 files reviewed") && html.contains("style=\"width: 100%\""),
        "a finished review still reports: {html:.400}"
    );
    assert!(
        !html.contains(">Mark all<"),
        "a control that can do nothing must not be on screen"
    );
}

/// The three kinds of file nobody reviews line by line, each with the note
/// that stands in for a body — and the deleted one with the way to see it
/// anyway, because "not shown by default" is not "not available".
#[test]
fn the_bodies_not_worth_rendering_say_so_in_their_own_words() {
    let html = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![
                    diff_file("assets/logo.png", FileStatus::Modified, 0, 0, ""),
                    diff_file("src/old.rs", FileStatus::Deleted, 0, 2, DELETED_PATCH),
                    diff_file(
                        "src/moved.rs",
                        FileStatus::Modified,
                        0,
                        0,
                        METADATA_ONLY_PATCH,
                    ),
                ]),
                ..DiffState::default()
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        html.contains("Binary file \u{2014} not shown.") && html.contains("diff-badge\">binary<"),
        "a binary file's badge IS its stat — there are no counts to show: {html:.400}"
    );
    assert!(
        html.contains("File deleted \u{b7} 2 lines removed")
            && html.contains("diff-badge\">deleted<"),
        "a deletion's patch is one `-` row per line of the file that used to \
             be there, and nobody reviews that: {html:.400}"
    );
    assert!(
        html.contains("Show removed lines"),
        "not shown by default is not unavailable: {html:.400}"
    );
    assert!(
        html.contains("No line changes \u{2014} file metadata only."),
        "a file whose patch carries no rows still needs a body that says \
             something: {html:.400}"
    );
    assert!(
        !html.contains("gone one"),
        "the deleted file's lines were rendered without being asked for"
    );
}

/// Asking for a deletion's lines gives them, and the note that stood in for
/// them goes.
#[test]
fn a_deletion_hands_its_lines_over_when_they_are_asked_for() {
    let html = render_seeded(
        |ctx| {
            let mut view = std::collections::HashMap::new();
            view.insert(
                "src/old.rs".to_owned(),
                FileView {
                    show_removed: true,
                    ..FileView::default()
                },
            );
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![diff_file(
                    "src/old.rs",
                    FileStatus::Deleted,
                    0,
                    2,
                    DELETED_PATCH,
                )]),
                view,
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        html.contains("diff-code\">gone one<") && html.contains("diff-code\">gone two<"),
        "the removed lines are what the reveal is for: {html:.400}"
    );
    assert!(
        !html.contains("Show removed lines"),
        "the reveal is still offered after it has been taken"
    );
}

/// The added badge and the no-newline note: two facts about a file that
/// nothing else on the row carries.
#[test]
fn an_added_file_and_a_file_with_no_trailing_newline_both_say_so() {
    let html = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![diff_file(
                    "src/new.rs",
                    FileStatus::Added,
                    1,
                    1,
                    TRUNCATED_LINE_PATCH,
                )]),
                ..DiffState::default()
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        html.contains("diff-badge\">added<"),
        "a new file is a different reading from a heavily edited one: {html:.400}"
    );
    assert!(
        html.contains("No newline at end of file"),
        "the patch's own note about the line above it: {html:.400}"
    );
}

/// `Snapshot.diffFull` sends the WHOLE file in one hunk, so a three-line
/// change arrives as twelve hundred rows. The band standing in for the
/// untouched middle is what makes that readable, and it has to say how much
/// it is hiding.
#[test]
fn an_untouched_middle_collapses_into_a_band_that_says_how_much() {
    let html = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![diff_file(
                    "src/wide.rs",
                    FileStatus::Modified,
                    2,
                    0,
                    &gapped_patch(),
                )]),
                ..DiffState::default()
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        html.contains("\u{22ef} 14 unchanged lines"),
        "the band has to say how much it is hiding: {html:.400}"
    );
    assert!(
        html.contains("added at the top") && html.contains("added at the bottom"),
        "the changes either side of the band are the point of it: {html:.400}"
    );
    assert!(
        !html.contains("diff-code\">context line 10<"),
        "the middle of the band was rendered after all"
    );
}

/// Expanding a band gives lines back from BOTH ends, so the context grows
/// towards the changes either side of it rather than out of one of them.
#[test]
fn expanding_a_band_gives_lines_back_from_both_of_its_ends() {
    let html = render_seeded(
        |ctx| {
            let mut expanded = std::collections::HashMap::new();
            expanded.insert(4_usize, 6_usize);
            let mut view = std::collections::HashMap::new();
            view.insert(
                "src/wide.rs".to_owned(),
                FileView {
                    expanded,
                    ..FileView::default()
                },
            );
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![diff_file(
                    "src/wide.rs",
                    FileStatus::Modified,
                    2,
                    0,
                    &gapped_patch(),
                )]),
                view,
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        html.contains("\u{22ef} 8 unchanged lines"),
        "the band has to shrink by what it gave back: {html:.400}"
    );
    assert!(
        html.contains("diff-code\">context line 3<"),
        "the top of the band grew towards the change above it: {html:.400}"
    );
    assert!(
        html.contains("diff-code\">context line 16<"),
        "and the bottom towards the change below it: {html:.400}"
    );
}

/// One capped file, rendered. The patch travels through a thread-local
/// because a seed is a plain `fn` pointer and cannot carry one.
fn render_capped(patch: String) -> String {
    CAPPED_PATCH.with(|slot| slot.replace(patch));
    render_seeded(
        |ctx| {
            let patch = CAPPED_PATCH.with(|slot| slot.borrow().clone());
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![diff_file(
                    "src/huge.rs",
                    FileStatus::Modified,
                    900,
                    0,
                    &patch,
                )]),
                ..DiffState::default()
            });
        },
        || rsx! { CodeDiffView {} },
    )
}

thread_local! {
    static CAPPED_PATCH: std::cell::RefCell<String> =
        const { std::cell::RefCell::new(String::new()) };
}

/// A file too long to render in one screen is capped, and the note has to
/// say whether the screen is hiding EDITS or only context. The cap fills in
/// document order, so a file whose changes are scattered through it can
/// exhaust the budget early and lose changes off the end — "too long to
/// render" would describe that as mere overflow.
#[test]
fn a_capped_render_says_whether_it_dropped_changes_or_only_context() {
    let mut all_changes = String::from("@@ -1,900 +1,900 @@\n");
    for i in 0..900 {
        all_changes.push_str("+added ");
        all_changes.push_str(&i.to_string());
        all_changes.push('\n');
    }
    let html = render_capped(all_changes);
    assert!(
        html.contains("100 more lines, 100 of them changes"),
        "a reader has to know the screen is hiding edits, not just lines: {html:.400}"
    );

    let mut context_tail = String::from("@@ -1,900 +1,900 @@\n");
    for i in 0..800 {
        context_tail.push_str("+added ");
        context_tail.push_str(&i.to_string());
        context_tail.push('\n');
    }
    for i in 0..100 {
        context_tail.push_str(" tail ");
        context_tail.push_str(&i.to_string());
        context_tail.push('\n');
    }
    let html = render_capped(context_tail);
    assert!(
        html.contains("100 more unchanged lines"),
        "dropping only context is a milder claim and gets its own sentence: {html:.400}"
    );
}

/// The review screen has three ways to have nothing on it and they are not
/// the same: the fetch failed, the fetch is running, or the branch really
/// has no changes. Only the last is good news.
#[test]
fn an_empty_review_says_which_kind_of_empty_it_is() {
    let broken = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Failed("container is not responding".to_owned()),
                ..DiffState::default()
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        broken.contains("container is not responding"),
        "the failure's own words: {broken:.400}"
    );
    assert!(
        !broken.contains("Nothing has changed on this branch yet."),
        "a failed fetch was reported as a clean branch, which is the one \
             wrong answer here"
    );

    let inflight = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Loading,
                ..DiffState::default()
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        inflight.contains(
            "Reading the working tree \u{2014} waking the container if it \
                 was asleep\u{2026}"
        ),
        "reading a diff can wake a container, which is why the wait is \
             explained: {inflight:.400}"
    );
    assert!(
        !inflight.contains("Nothing has changed on this branch yet."),
        "a verdict was given before the answer arrived"
    );

    let clean = render_seeded(
        |ctx| {
            ctx.code_diff.clone().set(DiffState {
                last_good: Some(Vec::new()),
                status: DiffStatus::Ready,
                ..DiffState::default()
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        clean.contains("Nothing has changed on this branch yet."),
        "a settled empty diff is the good case and says so: {clean:.400}"
    );
}

/// The soft-wrap toggle is the reader's and the body has to follow it — a
/// no-wrap body is its own horizontal scrollport. The control names what
/// pressing it will do, not what is already true.
#[test]
fn the_wrap_toggle_reaches_the_body_and_the_control_names_the_other_way() {
    let wrapped = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![diff_file(
                    "src/main.rs",
                    FileStatus::Modified,
                    1,
                    1,
                    MODIFIED_PATCH,
                )]),
                ..DiffState::default()
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        wrapped.contains("class=\"diff-body\"") && !wrapped.contains("diff-body nowrap"),
        "the app wraps by default: {wrapped:.400}"
    );
    assert!(
        wrapped.contains("title=\"Scroll long lines instead of wrapping\""),
        "the control names the other way, not the way it already is: {wrapped:.400}"
    );

    let scrolling = render_seeded(
        |ctx| {
            let mut wrap = ctx.code_diff_wrap;
            wrap.set(false);
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![diff_file(
                    "src/main.rs",
                    FileStatus::Modified,
                    1,
                    1,
                    MODIFIED_PATCH,
                )]),
                ..DiffState::default()
            });
        },
        || rsx! { CodeDiffView {} },
    );
    assert!(
        scrolling.contains("diff-body nowrap"),
        "the toggle has to reach the body: {scrolling:.400}"
    );
    assert!(
        scrolling.contains("title=\"Wrap long lines\""),
        "and the title flips with it: {scrolling:.400}"
    );
}

/// With no diff read there is nothing to count, so the review screen falls
/// back to naming the chat it belongs to rather than reporting "0 files".
#[test]
fn a_review_with_no_diff_read_names_the_chat_instead() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                title: "Rotate the cert".to_owned(),
                ..CodeChatState::default()
            });
        },
        diff_crumb_probe,
    );
    assert!(
        html.contains("probe\">Review|Rotate the cert<"),
        "a count of nothing is not a subtitle: {html:.400}"
    );
    assert!(
        html.contains("subtitle ellipsis\">Rotate the cert<"),
        "and the pane below the bar says the same: {html:.400}"
    );
    assert!(
        !html.contains("0 files"),
        "the count was reported before there was anything to count"
    );
}

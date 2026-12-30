use super::*;

fn seed_review(ctx: &AppCtx) {
    open_chat(ctx);
    ctx.code.screen.clone().set(CodeScreen::Diff);
    seed_three_files(ctx);
}

fn seed_deleted_file(ctx: &AppCtx) {
    ctx.code.screen.clone().set(CodeScreen::Diff);
    let mut diff = ctx.code.diff;
    diff.set(DiffState {
        status: DiffStatus::Ready,
        last_good: Some(vec![diff_file(
            "src/old.rs",
            FileStatus::Deleted,
            0,
            2,
            DELETED_PATCH,
        )]),
        ..DiffState::default()
    });
}

fn seed_gapped_file(ctx: &AppCtx) {
    ctx.code.screen.clone().set(CodeScreen::Diff);
    let mut diff = ctx.code.diff;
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
}

#[test]
fn the_reviews_back_arrow_returns_to_the_chat() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_review, diff_probe);

    screen.press("class=\"icon-btn back\"");
    let said = screen.markup();
    assert!(
        said.contains("probe\">chat|"),
        "the review has no way back to the chat: {said:.400}",
    );
}

#[test]
fn the_wrap_toggle_reaches_every_body_and_renames_itself() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_review, diff_probe);
    let wrapped = screen.markup();
    assert!(
        wrapped.contains("aria-pressed=\"true\"") && !wrapped.contains("diff-body nowrap"),
        "the review soft-wraps until somebody turns it off: {wrapped:.400}"
    );

    screen.press("title=\"Scroll long lines instead of wrapping\"");
    let scrolled = screen.markup();
    assert_eq!(
        scrolled.matches("diff-body nowrap").count(),
        2,
        "the toggle reached one open body and not the other: {scrolled:.400}"
    );
    assert!(
        scrolled.contains("title=\"Wrap long lines\""),
        "the control still offers the state it is already in: {scrolled:.400}"
    );
}

#[test]
fn marking_every_file_reviewed_finishes_the_review() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_review, diff_probe);
    assert!(
        screen.markup().contains("1 of 3 files reviewed"),
        "one of the three starts marked"
    );

    screen.press("class=\"btn small secondary\"");
    let html = screen.markup();
    assert!(
        html.contains("3 of 3 files reviewed") && html.contains("style=\"width: 100%\""),
        "Mark all did not mark them all: {html:.400}"
    );
    assert!(
        !html.contains(">Mark all<"),
        "there is nothing left to mark and the button is still there: \
             {html:.400}"
    );
    assert!(
        !html.contains("diff-body"),
        "marking a file reviewed folds it, which is what stops a long diff \
             making you scroll past work you have finished with: {html:.400}"
    );
}

#[test]
fn a_bands_head_folds_it_and_unfolds_it_again() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_review, diff_probe);
    assert_eq!(
        screen.markup().matches("diff-body").count(),
        2,
        "the reviewed file starts folded and the other two open"
    );

    screen.press("a.rs");
    let said = screen.markup();
    assert_eq!(
        said.matches("diff-body").count(),
        3,
        "the reviewed file's head did not unfold it: {said:.400}",
    );

    screen.press("a.rs");
    let said = screen.markup();
    assert_eq!(
        said.matches("diff-body").count(),
        2,
        "the same head did not fold it again: {said:.400}",
    );
}

#[test]
fn ticking_a_file_marks_it_reviewed_and_folds_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_review, diff_probe);

    screen.press_in("b.rs", "class=\"diff-seen\"");
    let html = screen.markup();
    assert!(
        html.contains("2 of 3 files reviewed"),
        "ticking a file did not move the count: {html:.400}"
    );
    assert_eq!(
        html.matches("aria-pressed=\"true\"").count(),
        3,
        "the wrap toggle plus two ticked boxes — a different number means \
             the press landed on the wrong file: {html:.400}"
    );
    assert_eq!(
        html.matches("diff-body").count(),
        1,
        "the file that was just marked reviewed stayed open: {html:.400}"
    );
}

#[test]
fn a_deletions_lines_come_back_when_the_band_is_pressed() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_deleted_file, diff_probe);
    assert!(
        !screen.markup().contains("gone one"),
        "a deletion's lines are not rendered until they are asked for"
    );

    screen.press("class=\"diff-skip\"");
    let html = screen.markup();
    assert!(
        html.contains("diff-code\">gone one<") && html.contains("diff-code\">gone two<"),
        "the reveal handed nothing back: {html:.400}"
    );
    assert!(
        !html.contains("Show removed lines"),
        "the reveal is still being offered after it was taken: {html:.400}"
    );
}

#[test]
fn expanding_a_band_gives_back_the_lines_it_stood_for() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_gapped_file, diff_probe);
    assert!(
        screen.markup().contains("\u{22ef} 14 unchanged lines"),
        "the middle starts collapsed"
    );

    screen.press("class=\"diff-skip\"");
    let html = screen.markup();
    assert!(
        html.contains("diff-code\">context line 3<"),
        "expanding the band gave nothing back: {html:.400}"
    );
    assert!(
        !html.contains("\u{22ef} 14 unchanged lines"),
        "the band still claims to be hiding what it just revealed: \
             {html:.400}"
    );
}

use super::*;

fn seed_pulls(ctx: &AppCtx) {
    open_chat(ctx);
    ctx.code.screen.clone().set(CodeScreen::Pulls);
    let mut pulls = ctx.code.pulls;
    pulls.set(PullsState {
        pulls: vec![pull(
            42,
            "Rotate the cert",
            PullState::Open,
            Checks::Passing,
            Some(true),
        )],
        loaded: true,
        ..PullsState::default()
    });
}

fn seed_pull_without_a_url(ctx: &AppCtx) {
    seed_pulls(ctx);
    let mut pulls = ctx.code.pulls;
    pulls.write().pulls[0].url = String::new();
}

// ------------------------------------------------ the pull-request screen

/// The pull-request screen is a screen too.
#[test]
fn the_pull_screens_back_arrow_returns_to_the_chat() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_pulls, pulls_probe);

    screen.press("class=\"icon-btn back\"");
    let said = screen.markup();
    assert!(
        said.contains("probe\">chat|"),
        "the pull-request screen has no way back: {said:.400}",
    );
}

/// Merge is the last thing between a thumb and a commit on GitHub, so it
/// asks — and the question carries the two facts that decide whether
/// merging NOW is right, neither of which is on the button.
#[test]
fn merging_asks_first_and_names_where_it_lands() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_pulls, pulls_probe);
    assert!(
        !screen.markup().contains("Merge #42?"),
        "nothing has been asked yet"
    );

    screen.press("class=\"btn small primary\"");
    let asked = screen.markup();
    assert!(
        asked.contains("Merge #42?"),
        "Merge went straight to GitHub with no confirmation: {asked:.400}"
    );
    assert!(
        asked.contains("merges into main on GitHub, straight away")
            && asked.contains("Its checks have passed."),
        "the confirm has to say where it lands and what the checks said: \
             {asked:.400}"
    );

    screen.press("class=\"btn secondary\"");
    let after = screen.markup();
    assert!(
        !after.contains("Merge #42?"),
        "Cancel left the question up: {after:.400}"
    );
    assert!(
        after.contains(">Merge<"),
        "Cancel took the button away with the question: {after:.400}"
    );
}

/// Answering yes hands it to the manager. With nothing behind the manager
/// the merge cannot happen, and saying so is the difference between a
/// merge that failed and a tap that did nothing.
#[test]
fn disconnected_code_merge_reports_connection_error_and_closes_confirmation() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_pulls, pulls_probe);

    screen.press("class=\"btn small primary\"");
    screen.press("class=\"btn primary\"");
    let html = screen.markup();
    assert!(
        html.contains("Code server not connected"),
        "a merge that never left said nothing: {html:.400}"
    );
    assert!(
        !html.contains("Merge #42?"),
        "the confirm stayed up after it was answered: {html:.400}"
    );
}

/// The row opens GitHub, the way a session row opens its session — and a
/// pull request the manager sent without a web address says so instead of
/// swallowing the tap. The URL is checked before it is opened because
/// `javascript:` through `window.open` runs rather than opens.
#[test]
fn a_pull_row_opens_github_and_says_when_it_cannot() {
    let _alone = alone();
    let mut good = Pressable::mount(seed_pulls, pulls_probe);
    good.press("title=\"Open on GitHub\"");
    let said = good.markup();
    assert!(
        said.contains("probe\">pulls||"),
        "opening a real pull request should say nothing at all: {said:.400}",
    );

    let mut bare = Pressable::mount(seed_pull_without_a_url, pulls_probe);
    bare.press("title=\"Open on GitHub\"");
    let said = bare.markup();
    assert!(
        said.contains("This pull request came without a web address"),
        "a row with nowhere to go swallowed the tap silently: {said:.400}",
    );
}
// PRESS-APPEND-HERE

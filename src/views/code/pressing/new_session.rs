use super::*;

// ---------------------------------------------- the new-session screen

/// Four pills, four sheets, and nothing else on the screen opens any of
/// them. The tap beside a sheet is the only way back out — this screen has
/// no Cancel row — so a lost `onclose` would trap the reader in a picker.
#[test]
fn each_pill_opens_its_own_sheet_and_a_tap_beside_it_closes_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_new, new_probe);
    assert!(
        !screen.markup().contains("modal sheet picker"),
        "a sheet is up before any pill was pressed"
    );

    for (pill, heading, row) in [
        (
            "title=\"Repository\"",
            "Repositories (2)",
            "personal-ai-setup",
        ),
        ("title=\"Base branch\"", "Choose base branch", "release/2.x"),
        ("title=\"Model", "Select model", "Claude Sonnet 4.5"),
        ("title=\"Mode\"", "Select mode", "Plan"),
    ] {
        screen.press(pill);
        let open = screen.markup();
        assert!(
            open.contains(heading) && open.contains(row),
            "the {pill} pill did not open a sheet offering {row}: {open:.400}"
        );

        screen.press("class=\"modal-backdrop\"");
        let closed = screen.markup();
        assert!(
            !closed.contains(heading),
            "a tap beside the {pill} sheet left it on screen, which is the \
                 only way out of it: {closed:.400}"
        );
    }
}

/// Choosing a repo moves the branch with it. The sentence in the
/// placeholder is the screen's own statement of what it is about to do, so
/// a base branch read from the old repo surviving the move would make it
/// name a branch the new repo may not even have.
#[test]
fn choosing_a_repo_rewrites_the_sentence_and_drops_the_branch_with_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_new, new_probe);
    assert!(
        screen
            .markup()
            .contains("Start a task in PhillipChaffee/personal-ai-setup on branch main\u{2026}"),
        "the screen starts settled on the first allowlisted repo"
    );

    screen.press("title=\"Repository\"");
    screen.press("scratch");
    let html = screen.markup();
    assert!(
        html.contains("Start a task in PhillipChaffee/scratch\u{2026}"),
        "picking a repo did not reach the sentence that names it: {html:.400}"
    );
    assert!(
        !html.contains("on branch main"),
        "the old repo's branch rode into the new one: {html:.400}"
    );
    assert!(
        !html.contains("Repositories (2)"),
        "the sheet stayed open over the choice it had just taken: {html:.400}"
    );
}

/// The branch is the other half of that sentence, and picking one has to
/// reach it — otherwise the screen goes on promising the repo's default
/// while the session is cut from something else.
#[test]
fn choosing_a_branch_names_it_in_the_sentence() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_new, new_probe);

    screen.press("title=\"Base branch\"");
    screen.press("release/2.x");
    let html = screen.markup();
    assert!(
        html.contains("on branch release/2.x\u{2026}"),
        "the chosen branch never reached the placeholder: {html:.400}"
    );
    assert!(
        html.contains("chip-name\">release/2.x<"),
        "and the pill has to agree with it: {html:.400}"
    );
}

/// A model is chosen, never defaulted into: it decides what the work
/// costs, how good it is and — through privacy hard rule 1 — who gets to
/// see the code. The send button stays shut until one is picked, and the
/// task text alone does not open it.
#[test]
fn a_session_cannot_be_started_until_a_model_is_picked() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_new, new_probe);
    let said = screen.markup();
    assert!(
        said.contains("title=\"Start the session\" disabled=true"),
        "an empty draft cannot start a session: {said:.400}",
    );

    screen.type_into("placeholder=\"Start a task", "rotate the certificate");
    let typed = screen.markup();
    assert!(
        typed.contains("title=\"Start the session\" disabled=true"),
        "a task with no model behind it started a session anyway: {typed:.400}"
    );
    assert!(
        typed.contains("composer-chip action model needed"),
        "rule 8: the pill that is why the button is shut wears the dot: \
             {typed:.400}"
    );

    screen.press("title=\"Model");
    screen.press("Claude Sonnet 4.5");
    let picked = screen.markup();
    assert!(
        picked.contains("chip-model\">Claude Sonnet 4.5<"),
        "the picked model never reached its pill: {picked:.400}"
    );
    assert!(
        !picked.contains("title=\"Start the session\" disabled=true"),
        "every pill is answered and the button is still shut: {picked:.400}"
    );
    assert!(
        !picked.contains("composer-chip action model needed"),
        "the pill kept its dot after it was answered: {picked:.400}"
    );

    screen.press("title=\"Start the session\"");
    let sent = screen.markup();
    assert!(
        sent.contains("Code server not connected"),
        "a create with no client behind it went silently nowhere: {sent:.400}"
    );
}

/// The mode pill is the agent the first turn runs as, and the picker is
/// the only thing that can change it.
#[test]
fn choosing_a_mode_renames_the_pill() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_new, new_probe);
    assert!(
        screen.markup().contains("chip-label\">Build<"),
        "a turn naming no agent runs as build, and the pill says so"
    );

    screen.press("title=\"Mode\"");
    screen.press("Plan");
    let html = screen.markup();
    assert!(
        html.contains("chip-label\">Plan<"),
        "the picked agent never reached the pill, so the chip and the \
             session would disagree about what the first turn runs as: \
             {html:.400}"
    );
}

/// Discard means discard, and the photos picked beside the draft go with
/// it. They live in a tray of their own — leaving them behind would put
/// them in the NEXT new session, on whatever repo that one is pointed at.
#[test]
fn discarding_a_draft_takes_the_photos_with_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            seed_new(ctx);
            ctx.code
                .new_attachments
                .clone()
                .set(vec![crate::attach::PendingAttachment {
                    record: crate::attach::Attachment {
                        name: "screenshot.png".to_owned(),
                        mime: "image/png".to_owned(),
                        size: 128,
                        thumb: String::new(),
                    },
                    data: "AAAA".to_owned(),
                    text: None,
                }]);
        },
        new_probe,
    );
    assert!(
        screen.markup().contains("new:1"),
        "the draft starts with a photo beside it"
    );

    screen.press("title=\"Discard this session\"");
    let html = screen.markup();
    assert!(
        html.contains("probe\">list|"),
        "discarding the draft did not leave the screen: {html:.400}"
    );
    assert!(
        html.contains("new:0"),
        "the discarded draft's photo survived into the next session's \
             tray: {html:.400}"
    );
}

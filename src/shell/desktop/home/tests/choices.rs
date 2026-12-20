use super::*;

/// THE CODE COMPOSER NAMES WHERE THE TREE GETS CUT — #79.
///
/// Two bare facts became two controls: the repo the session runs on and
/// the ref its own branch is cut from. The `N repos` chip they replace was
/// a count of a list the reader could not open — it said how many choices
/// there were and offered none of them.
///
/// `render_settled` rather than `render`, because the first pass is where
/// the composer writes the default repo into the carrier: rendered once,
/// the chip still reads `Repository`.
#[test]
fn the_code_composer_offers_the_repo_and_the_base_rather_than_counting_them() {
    let html = crate::testkit::render_settled(
        |ctx| {
            let mut repos = ctx.code_repos;
            repos.set(vec![allowed("acme/infra"), allowed("acme/web")]);
        },
        || rsx! { Home { plane: Plane::Code } },
    );
    assert!(
        html.contains("home-chip picker"),
        "the composer's chips are all still facts, so nothing on this \
         screen says where the session will be cut: {html}"
    );
    assert!(
        html.contains(r#"aria-label="Repository""#) && html.contains(r#"aria-label="Base branch""#),
        "one of the two controls #79 asks for is missing: {html}"
    );
    assert!(
        html.contains("infra"),
        "the repo control does not name the repo it is pointed at, so the \
         destination is still invisible while you type: {html}"
    );
    assert!(
        !html.contains("2 repos"),
        "the count chip the two controls replace is still on the row, so \
         the same fact is said twice and one of the two is not pressable"
    );
}

/// WITH NO ALLOWLIST THERE ARE NO CONTROLS, only the reason.
///
/// A picker over an empty manager list opens a sheet saying there is
/// nothing in it, on a screen whose standing line is already saying the
/// gateway is not connected. `N repos` was gated on the same count.
#[test]
fn an_empty_allowlist_offers_nothing_to_pick() {
    let html = crate::testkit::render_settled(|_| {}, || rsx! { Home { plane: Plane::Code } });
    assert!(
        !html.contains("picker"),
        "the code home offered a repo picker with no repos to pick: {html}"
    );
    assert!(
        html.contains("home-standing"),
        "and it did not say why either: {html}"
    );
}

/// WHAT YOU PICK ON THE HOME SCREEN IS WHERE THE NEW SESSION OPENS — the
/// half of #79 that makes the two-step honest.
///
/// The issue's own objection to a picker that still routes onward is that
/// it "leaves two places to choose a repo and ignores the one you used".
/// `ctx.new_where` is what stops that being true, and this is the
/// assertion on it: `views::code::CodeNewView` seeds from the carrier and
/// only falls back to the first allowlisted repo when it is empty.
///
/// The needle is `class="choice"` WITH its closing quote, which is the
/// only way to name the second row: the first is `class="choice selected"`
/// because it is the repo the composer defaulted to, and a press on that
/// would assert nothing.
///
/// REPRODUCED: point the sheet's `onchoose` at a local signal instead of
/// `choose_new_repo` and the first assertion fails with `acme/infra`.
#[test]
fn the_repo_picked_on_the_home_screen_is_the_one_carried_forward() {
    let _guard = crate::views::press::alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut repos = ctx.code_repos;
            repos.set(vec![allowed("acme/infra"), allowed("acme/web")]);
        },
        CodeHome,
    );
    screen.settle();

    screen.press("Repository");
    screen.settle();
    assert!(
        screen.markup().contains("Repositories (2)"),
        "the repo control did not open a picker: {}",
        screen.markup()
    );

    screen.press(r#"class="choice""#);
    screen.settle();

    assert_eq!(
        screen.with(|ctx| (ctx.new_where)().repo),
        "acme/web",
        "the repo chosen on the home screen was not written to the carrier \
         the new-session screen seeds from, so that screen will open on the \
         first repo of the allowlist and ask again"
    );
    assert!(
        !screen.markup().contains("Repositories (2)"),
        "the sheet stayed open over the choice it had just taken"
    );
    assert!(
        screen.markup().contains("web"),
        "the chip still names the old repo: {}",
        screen.markup()
    );
}

/// CHANGING THE REPO DROPS THE BASE WITH IT.
///
/// `views::code::choose_repo` draws the same line for the same reason: a
/// branch of the repo you just left does not exist on the one you just
/// chose, and carrying the name over would put a base on the wire that the
/// manager has to refuse.
#[test]
fn choosing_another_repo_does_not_keep_the_old_ones_branch() {
    let (repo, base) = crate::testkit::with_ctx(
        |ctx| {
            crate::code::choose_new_repo(ctx, "acme/infra");
            crate::code::choose_new_base(ctx, Some("release-4".to_owned()));
            crate::code::choose_new_repo(ctx, "acme/web");
        },
        |ctx| {
            let held = (ctx.new_where)();
            (held.repo, held.base_branch)
        },
    );
    assert_eq!(repo, "acme/web");
    assert_eq!(
        base, None,
        "the base branch of the repo the reader just left is still selected"
    );
}

/// THE MODEL IS A CONTROL ON THE HOME COMPOSER — #194, reported by the
/// owner against a real server: "i can't actually change the model or
/// anything else from this thing."
///
/// And it is drawn as one. `assets/desktop/40-home-chat.css` states the
/// rule this satisfies: a chip that is clickable but drawn like the
/// read-only chips beside it is worse than either, because nothing on the
/// row says what responds.
#[test]
fn the_model_can_be_changed_before_the_conversation_exists() {
    let html = crate::testkit::render_settled(
        |ctx| {
            let mut config = ctx.config_options;
            config.set(vec![option(
                "model",
                "gpt-5.2",
                &[("gpt-5.2", "GPT-5.2"), ("claude-opus-5", "Claude Opus 5")],
            )]);
        },
        || rsx! { Home { plane: Plane::Chat } },
    );
    assert!(
        html.contains(r#"aria-label="Model""#) && html.contains("home-chip picker"),
        "the model is still a read-only chip on the one screen where \
         choosing one is the natural thing to do: {html}"
    );
    assert!(html.contains("GPT-5.2"), "the chip does not name the model");
}

/// A SETTING WITH ONE VALUE IS A FACT, not a menu.
///
/// `ConfigOption::is_adjustable` is the same guard `views::chat`'s mode
/// chip applies, for design rule 11's reason: offering a list of one is a
/// control that decides nothing.
#[test]
fn a_model_with_nothing_to_choose_between_stays_bare() {
    let chips = crate::testkit::with_ctx(
        |ctx| {
            let mut config = ctx.config_options;
            config.set(vec![option("model", "gpt-5.2", &[("gpt-5.2", "GPT-5.2")])]);
        },
        |ctx| compose_chips(ctx, Plane::Chat, None),
    );
    assert_eq!(chips.len(), 1);
    assert_eq!(chips[0].text, "GPT-5.2");
    assert!(
        chips[0].pick.is_none(),
        "a one-value select was offered as a picker"
    );
}

/// AND THE CHIP SAYS WHAT WAS JUST PICKED, not what the server still holds.
///
/// The two can differ for exactly as long as there is no session to write
/// the choice to — which is the whole of the home screen. A chip that went
/// on naming `currentValue` after a pick would be a control the reader
/// pressed with nothing visibly happening, which is the defect #194 is
/// about arriving one layer down.
#[test]
fn the_chip_names_the_model_the_reader_just_chose() {
    let chips = crate::testkit::with_ctx(
        |ctx| {
            let mut config = ctx.config_options;
            config.set(vec![option(
                "model",
                "gpt-5.2",
                &[("gpt-5.2", "GPT-5.2"), ("claude-opus-5", "Claude Opus 5")],
            )]);
        },
        |ctx| compose_chips(ctx, Plane::Chat, Some("claude-opus-5")),
    );
    assert_eq!(
        chips[0].text, "Claude Opus 5",
        "the chip is still reporting the server's model over the one the \
         reader chose, and the catalogue's own name is what it should say"
    );
}

/// A REFERENCE THE CATALOGUE DOES NOT CARRY IS PRINTED AS IT IS.
///
/// `current_label` falls back the same way for the server's own value.
/// Empty is not a special case: nothing offers it, and inventing a word
/// for it here would be a name for a model that has none.
#[test]
fn a_model_the_server_has_not_described_is_named_by_its_reference() {
    let chips = crate::testkit::with_ctx(
        |ctx| {
            let mut config = ctx.config_options;
            config.set(vec![option(
                "model",
                "gpt-5.2",
                &[("gpt-5.2", "GPT-5.2"), ("claude-opus-5", "Claude Opus 5")],
            )]);
        },
        |ctx| compose_chips(ctx, Plane::Chat, Some("qwen3-coder-480b")),
    );
    assert_eq!(chips[0].text, "qwen3-coder-480b");
}

/// BEFORE ANYTHING IS CHOSEN THE CONTROL ASKS FOR THE THING IT SETS.
///
/// The one render where the carrier is still empty — the composer seeds it
/// on its first pass — and the one place a chip in this app may name its
/// own control rather than a value. `views::code`'s model pill draws the
/// same distinction in the same words.
///
/// The host was on this row too and is gone from it (#287), which is why
/// the assertion is the WHOLE list rather than a `contains`: the code
/// half's row is two controls and nothing else now, and the gateway is
/// named by the band above, per plane.
#[test]
fn the_code_controls_name_themselves_until_they_have_a_value() {
    let chips = crate::testkit::with_ctx(
        |ctx| {
            let mut repos = ctx.code_repos;
            repos.set(vec![allowed("acme/infra")]);
            let mut settings = ctx.settings;
            settings.write().code_server_url = "http://brain.ts.net:4399".to_owned();
        },
        |ctx| compose_chips(ctx, Plane::Code, None),
    );
    let text: Vec<&str> = chips.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(text, ["Repository", "Default"]);
    assert!(
        chips.iter().all(|c| c.pick.is_some()),
        "every chip left on the code row is a control, so the read-only \
         form has no user on this half and `Chip::fact`'s `mono` is the \
         chat half's alone"
    );
}

/// THE MODEL PICKER OPENS AND WHAT IT PICKS STICKS — #194 end to end.
///
/// The sheet is `ChoicePickerSheet`, which is `views::chat`'s and
/// `views::code`'s, so this asserts the wiring rather than the widget: that
/// the chip opens it, that it is built from the agent's own catalogue, and
/// that choosing writes somewhere the send button will read.
///
/// The needle is `class="choice"` WITH its closing quote, which is the only
/// way to name a row that is not the current one: the model the server
/// holds renders as `class="choice selected"`.
#[test]
fn the_model_picked_on_the_home_screen_is_the_one_the_chip_then_names() {
    let _guard = crate::views::press::alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut config = ctx.config_options;
            config.set(vec![option(
                "model",
                "gpt-5.2",
                &[("gpt-5.2", "GPT-5.2"), ("claude-opus-5", "Claude Opus 5")],
            )]);
        },
        ChatHome,
    );
    screen.settle();

    screen.press("Model");
    screen.settle();
    assert!(
        screen.markup().contains("Select model") && screen.markup().contains("Claude Opus 5"),
        "the model chip did not open a picker over the agent's own \
         catalogue: {}",
        screen.markup()
    );

    screen.press(r#"class="choice""#);
    screen.settle();
    assert!(
        !screen.markup().contains("Select model"),
        "the sheet stayed open over the choice it had just taken"
    );
    assert!(
        screen
            .markup()
            .contains(r#"aria-label="Model">Claude Opus 5"#),
        "the chip is still naming the model the server holds after a \
         choice was made, so the control looks like it did nothing: {}",
        screen.markup()
    );
}

/// AND SO DOES THE BASE BRANCH — the second half of #79.
///
/// The sheet is `views::code`'s own: the same `branch_choices`, the same
/// `Default` marking, and the same note about a list the manager cut short
/// at 500. With a filter over a truncated list, "Nothing matches" about a
/// branch that exists is a lie the reader has no way to catch, so it is
/// said above the rows on both screens or on neither.
#[test]
fn the_base_branch_can_be_changed_from_the_home_composer() {
    let _guard = crate::views::press::alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut repos = ctx.code_repos;
            repos.set(vec![allowed("acme/infra")]);
            let mut branches = ctx.code_branches;
            branches.set(crate::code::BranchList {
                repo: "acme/infra".to_owned(),
                default: Some("main".to_owned()),
                names: vec!["main".to_owned(), "release-4".to_owned()],
                truncated: true,
                status: crate::code::PickerStatus::Loaded,
            });
        },
        CodeHome,
    );
    screen.settle();
    assert!(
        screen.markup().contains(r#"aria-label="Base branch">"#),
        "no base control: {}",
        screen.markup()
    );

    screen.press("Base branch");
    screen.settle();
    assert!(
        screen.markup().contains("Choose base branch") && screen.markup().contains("release-4"),
        "the base chip did not open the repo's branch list: {}",
        screen.markup()
    );
    assert!(
        screen.markup().contains("more than the manager will"),
        "a list the manager cut short is being presented as complete, so a \
         filter over it would report a branch that exists as missing: {}",
        screen.markup()
    );

    screen.press(r#"class="choice""#);
    screen.settle();
    assert_eq!(
        screen.with(|ctx| (ctx.new_where)().base_branch),
        Some("release-4".to_owned()),
        "the base chosen on the home screen was not written to the carrier \
         the new-session screen seeds from"
    );
    assert!(
        !screen.markup().contains("Choose base branch"),
        "the sheet stayed open over the choice it had just taken"
    );
}

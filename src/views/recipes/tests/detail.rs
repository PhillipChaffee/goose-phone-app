use super::*;

// ----------------------------------------------------------- the detail

/// The open recipe and the Detail screen are set and cleared together, so
/// this arm should be unreachable — but rendering nothing would be a
/// screen with no way off it, which is worse than a sentence nobody reads.
#[test]
fn a_detail_with_no_recipe_still_has_a_way_back() {
    let html = render(|| rsx! { RecipeDetailView {} });
    assert!(
        html.contains("That recipe is no longer open."),
        "the empty detail says nothing at all: {html}"
    );
    assert!(
        html.contains(icon("chevron-left")),
        "the dead-end detail has no back control, so the screen is a trap: \
         {html}"
    );
    assert!(
        html.contains(">Recipe<"),
        "the bar names nothing, so the desktop window's own chrome would \
         name nothing either: {html}"
    );
}

/// The bar's two lines both come from [`crumb`], which the desktop
/// window's chrome reads as well — so a recipe cannot be called one thing
/// in the pane and another in the title bar.
#[test]
fn the_bar_names_the_recipe_and_the_slash_command_it_answers_to() {
    let html = render_seeded(open_plain, || rsx! { RecipeDetailView {} });
    assert!(
        html.contains(r#"<h1 class="title ellipsis">Morning standup</h1>"#),
        "the open recipe's title is not the bar's title: {html}"
    );
    assert!(
        html.contains(r#"<span class="subtitle ellipsis">/standup</span>"#),
        "the slash command is missing its slash or missing entirely, so \
         the subtitle does not name something you could type: {html}"
    );
}

/// Two taps is the whole flow and this is the second one. The `has-fab`
/// class is the room the button sits in: without it the card ends
/// underneath it.
#[test]
fn a_clean_recipe_offers_one_button_and_the_room_for_it() {
    let html = render_seeded(open_plain, || rsx! { RecipeDetailView {} });
    assert!(
        html.contains(r#"<button class="fab">"#),
        "the recipe screen has no Run button on it: {html}"
    );
    assert!(
        html.contains(icon("play")),
        "the Run button carries no play icon: {html}"
    );
    assert!(
        html.contains(r#"class="scroll has-fab""#),
        "the page did not reserve room for the button, so the card runs \
         under it: {html}"
    );
    assert!(
        !html.contains("hidden characters"),
        "an unflagged recipe is carrying the scan warning: {html}"
    );
}

/// The banner is the reason the button below asks twice, so it has to be
/// on the page rather than in a toast that is gone by the time a thumb
/// gets there.
#[test]
fn a_flagged_recipe_carries_its_warning_next_to_the_button() {
    let html = render_seeded(open_and_flagged, || rsx! { RecipeDetailView {} });
    assert!(
        html.contains("This recipe contains hidden characters. Read it before running it."),
        "goose's scan verdict never reached the screen: {html}"
    );
    assert!(
        html.contains("error-box"),
        "the warning is set as ordinary prose rather than as a warning: {html}"
    );
    assert!(
        html.contains(r#"<button class="fab">"#),
        "a flagged recipe lost its Run button entirely — it belongs behind \
         a confirm, not gone: {html}"
    );
}

/// The rule the whole feature turns on. This client answers `-32601` to
/// the parameter callback, so a run it could start would hang; rule 11
/// says the answer is no button rather than a disabled one, and the facts
/// card is where the missing button gets explained.
#[test]
fn a_recipe_that_would_ask_for_values_has_no_button_and_no_room_for_one() {
    let html = render_seeded(open_and_asking_for_values, || {
        rsx! { RecipeDetailView {} }
    });
    assert!(
        !html.contains(r#"class="fab""#),
        "a recipe this client cannot launch is offering to launch it: {html}"
    );
    assert!(
        !html.contains("has-fab"),
        "the page reserved room for a button it does not draw: {html}"
    );
    assert!(
        html.contains("1 input · asked for at launch"),
        "the Inputs fact is missing, so the button is absent with no \
         explanation anywhere on the screen: {html}"
    );
    assert!(
        html.contains("has to be started from goose Desktop"),
        "the note does not say where the recipe can be run instead: {html}"
    );
}

/// A recipe's three pieces of prose are three different things — what it
/// is, what it tells goose, and what will be sitting in the composer — and
/// only the last is labelled, because only it is about to become a message
/// you send.
#[test]
fn the_detail_prints_the_recipe_in_its_own_words() {
    let html = render_seeded(open_with_everything_pinned, || {
        rsx! { RecipeDetailView {} }
    });
    assert!(
        html.contains("<p>Runs the gate.</p>"),
        "the description did not go through the markdown renderer: {html}"
    );
    assert!(
        html.contains("<code>cargo clippy</code>"),
        "the instructions are missing, or reached the page as raw \
         markdown: {html}"
    );
    assert!(
        html.contains("Opens with"),
        "the prompt is on the page with nothing saying it is what the \
         composer will hold: {html}"
    );
    assert!(
        html.contains("<p>Start with the workspace lint gate.</p>"),
        "the recipe's prompt never reached the screen: {html}"
    );
}

/// A recipe with no prompt of its own opens an empty composer, and
/// labelling nothing would promise text that is not coming.
#[test]
fn a_recipe_with_no_prompt_carries_no_label_for_one() {
    let html = render_seeded(open_plain, || rsx! { RecipeDetailView {} });
    assert!(
        !html.contains("Opens with"),
        "a recipe with no prompt still labelled one: {html}"
    );
}

/// The card is what you read before pressing Run: which model the recipe
/// pins, how long it may go on for, and how many extra tool servers it
/// switches on. Every one is read-only here, so every one is a fact row
/// rather than a control (rule 11).
#[test]
fn the_facts_card_states_what_a_run_would_bring_with_it() {
    let html = render_seeded(open_with_everything_pinned, || {
        rsx! { RecipeDetailView {} }
    });
    for fact in [
        "claude-sonnet-4-5",
        "anthropic · pinned by the recipe, not by the session.",
        "Max turns",
        "1 extension",
        "Tool servers the recipe switches on for its run.",
    ] {
        assert!(
            html.contains(fact),
            "the facts card is missing {fact:?}, so a run brings something \
             with it that the screen never mentioned: {html}"
        );
    }
    assert!(
        html.contains(r#"class="setting-row fact""#),
        "the facts are drawn as controls, so they look pressable: {html}"
    );
}

/// The one thing on this screen that can be changed, and so the only row
/// on the card that earns a chevron.
#[test]
fn the_schedule_row_is_the_one_control_on_the_card() {
    let html = render_seeded(open_plain, || rsx! { RecipeDetailView {} });
    assert!(
        html.contains(r#"<button class="setting-row">"#),
        "the Schedule row is not pressable, so nothing on this screen can \
         put a recipe on a timer: {html}"
    );
    assert!(
        html.contains("Not scheduled"),
        "a recipe on no timer does not say so: {html}"
    );
    assert_eq!(
        html.matches(icon("chevron-right")).count(),
        1,
        "exactly one row on this card drills in, and it is Schedule; a \
         second chevron means a fact is pretending to be a control: {html}"
    );
}

/// goose only says the scheduler is off when it is asked, so the first
/// refusal is what teaches the app. After that, rule 11 does not let the
/// row go on offering something that has already been refused.
#[test]
fn a_scheduler_less_server_turns_the_schedule_row_into_a_fact() {
    let html = render_seeded(open_on_a_scheduler_less_server, || {
        rsx! { RecipeDetailView {} }
    });
    assert!(
        html.contains("--enable-scheduler"),
        "the row does not say why it cannot be pressed: {html}"
    );
    assert!(
        !html.contains(icon("chevron-right")),
        "a server that answered \"scheduler not enabled\" is still being \
         offered the schedule sheet: {html}"
    );
}

/// A cron this grammar cannot hold is evidence, not state. Rewriting it
/// into the nearest thing the sheet can express would lose a schedule the
/// app never understood; showing it raw is the only way to recognise it on
/// the machine that can edit it.
#[test]
fn a_cron_this_phone_cannot_edit_is_shown_as_itself_and_left_alone() {
    let html = render_seeded(open_with_a_cron_this_phone_cannot_hold, || {
        rsx! { RecipeDetailView {} }
    });
    assert!(
        html.contains("*/15 9-17 * * 1-5"),
        "the schedule set from another client is not on the screen, so \
         there is no way to recognise it elsewhere: {html}"
    );
    assert!(
        html.contains("change it there"),
        "the row does not say where the schedule can be changed: {html}"
    );
    assert!(
        !html.contains(icon("chevron-right")),
        "a cron this sheet cannot express is still offering the sheet, \
         which could only overwrite it: {html}"
    );
}

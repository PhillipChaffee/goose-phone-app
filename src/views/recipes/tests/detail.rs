use super::*;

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
        "the fallback title is missing: {html}"
    );
}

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

#[test]
fn a_recipe_with_no_prompt_carries_no_label_for_one() {
    let html = render_seeded(open_plain, || rsx! { RecipeDetailView {} });
    assert!(
        !html.contains("Opens with"),
        "a recipe with no prompt still labelled one: {html}"
    );
}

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

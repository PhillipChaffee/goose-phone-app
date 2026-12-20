use super::*;

/// The schedule sheet is the one overlay on the detail screen, and nothing
/// in the context opens it — a press does. It has to arrive already
/// carrying the recipe it will reschedule.
#[test]
fn pressing_the_schedule_row_opens_the_sheet_on_this_recipe() {
    let mut screen = Mounted::mount(open_plain, || rsx! { RecipeDetailView {} });
    assert!(
        !screen.html().contains("modal sheet"),
        "the sheet is on screen before anything asked for it"
    );

    screen.press("Not scheduled");
    let html = screen.html();
    assert!(
        html.contains("modal sheet"),
        "pressing the Schedule row opened nothing: {html}"
    );
    assert!(
        html.contains(r#"<p class="modal-session">Morning standup</p>"#),
        "the sheet does not name the recipe it is about to put on a \
         timer: {html}"
    );

    screen.press_last();
    assert!(
        !screen.html().contains("modal sheet"),
        "Save left the sheet up, so the schedule looks unsaved and the \
         next press sends it again: {}",
        screen.html()
    );
}

/// The same exit, from the sheet the detail owns rather than one mounted
/// on its own: a tap outside puts the screen back with the recipe's
/// schedule untouched.
#[test]
fn a_tap_outside_the_detail_sheet_leaves_the_schedule_alone() {
    let mut screen = Mounted::mount(open_plain, || rsx! { RecipeDetailView {} });
    screen.press("Not scheduled");
    assert!(
        screen.html().contains("modal sheet"),
        "the sheet never opened, so there is nothing to dismiss"
    );

    screen.press_first();
    let html = screen.html();
    assert!(
        !html.contains("modal sheet"),
        "a tap outside the sheet did not close it: {html}"
    );
    assert!(
        html.contains("Not scheduled"),
        "dismissing the sheet put the recipe on a timer anyway: {html}"
    );
}

/// The back chevron leaves the recipe as well as the screen: the open
/// recipe is what the list marks a row from and what the desktop window's
/// bar is named after, and a screen that went back without clearing it
/// would leave both pointing at something nobody is looking at.
#[test]
fn the_back_chevron_closes_the_recipe_it_came_from() {
    let mut screen = Mounted::mount(open_plain, || rsx! { RecipeDetailView {} });
    assert!(
        screen.html().contains("Morning standup"),
        "the recipe was not open to begin with"
    );

    screen.press_first();
    assert!(
        screen.html().contains("That recipe is no longer open."),
        "the back control left the recipe open behind it: {}",
        screen.html()
    );
}

/// goose's scan is advice, not a gate — it runs a flagged recipe from any
/// client — so the app's answer is a second question rather than a
/// refusal. The words have to say what a run costs: this recipe gets the
/// user's own tools on the user's own machine.
#[test]
fn a_flagged_recipe_asks_a_second_time_before_it_runs() {
    let mut screen = Mounted::mount(open_and_flagged, || rsx! { RecipeDetailView {} });
    screen.press_last();
    let html = screen.html();

    assert!(
        html.contains("Run this recipe anyway?"),
        "the Run button on a flagged recipe fired straight into a run: {html}"
    );
    assert!(
        html.contains("A recipe runs with your tools, on your machine."),
        "the confirm does not say what running it costs: {html}"
    );
    assert!(
        html.contains(">Run anyway<"),
        "the confirm's button says something other than what it does: {html}"
    );

    screen.press("Run anyway");
    let after = screen.html();
    assert!(
        !after.contains("Run this recipe anyway?"),
        "the confirm stayed up after it was answered, so the screen is \
         stuck behind a modal: {after}"
    );
    assert!(
        after.contains(r#"<button class="fab">"#),
        "the screen did not come back after the confirm: {after}"
    );
}

/// A confirm that cannot be declined is not a confirm. Cancel has to put
/// the screen back exactly as it was, with the recipe unrun.
#[test]
fn the_run_confirm_can_be_declined() {
    let mut screen = Mounted::mount(open_and_flagged, || rsx! { RecipeDetailView {} });
    screen.press_last();
    assert!(
        screen.html().contains("Run this recipe anyway?"),
        "the confirm never opened, so there is nothing to decline"
    );

    screen.press_first();
    let html = screen.html();
    assert!(
        !html.contains("Run this recipe anyway?"),
        "Cancel left the question on screen: {html}"
    );
    assert!(
        html.contains(r#"<button class="fab">"#),
        "declining the run cost the screen its button: {html}"
    );
}

/// The other half of the same rule: a recipe goose found nothing in runs
/// on the first press. A confirm on every run would train the tap that
/// dismisses it.
#[test]
fn an_unflagged_recipe_runs_without_being_asked_twice() {
    let mut screen = Mounted::mount(open_plain, || rsx! { RecipeDetailView {} });
    screen.press_last();
    let html = screen.html();
    assert!(
        !html.contains("modal"),
        "an unflagged recipe put a question between the button and the \
         run: {html}"
    );
}

// ------------------------------------------- what a press does to a list

fn a_list_the_nav_is_looking_at(ctx: &AppCtx) {
    one_plain_row(ctx);
    let mut tab = ctx.tab;
    tab.set(Tab::Recipes);
}

/// A tap on a row OPENS the recipe; it does not run it. Running one starts
/// an agent with the user's tools on the user's machine, and a thumb
/// brushing a list while scrolling must not be able to do that.
///
/// Pressed by the row's own class rather than by its title, because the
/// title is a child of the element that carries the tap and the class is
/// on the element itself. There is one row in the fixture, so there is one
/// of them.
#[test]
fn a_tap_on_a_row_opens_the_recipe_rather_than_running_it() {
    let mut screen = Mounted::mount(a_list_the_nav_is_looking_at, || rsx! { RecipesView {} });
    assert!(
        !screen.html().contains("session-item on"),
        "a row is already marked as open before anything was pressed"
    );

    screen.press("session-item");
    let html = screen.html();
    assert!(
        html.contains(r#"class="session-item on""#),
        "a tap on the row left nothing open, so either the row does not \
         open a recipe or it opened one the list cannot recognise: {html}"
    );
}

/// goose's delete unlinks the file and there is no undo, so a drag or a
/// click on an always-visible icon is not consent on its own. The sentence
/// has to say the file goes from the server, because the recipe is not on
/// the phone in the first place.
#[test]
fn deleting_a_recipe_is_asked_before_it_is_done() {
    let mut screen = Mounted::mount(one_plain_row, || rsx! { RecipesView {} });
    assert!(
        !screen.html().contains("Delete this recipe?"),
        "the delete confirm is up before anything asked for it"
    );

    screen.press("Delete");
    let html = screen.html();
    assert!(
        html.contains("Delete this recipe?"),
        "the row's delete went straight to the server with no question \
         in between: {html}"
    );
    assert!(
        html.contains("The recipe file goes from the goose server. This cannot be undone."),
        "the confirm does not say what is about to be destroyed or where: {html}"
    );

    screen.press("Delete");
    let after = screen.html();
    assert!(
        !after.contains("Delete this recipe?"),
        "the confirm stayed up after it was answered: {after}"
    );
    assert!(
        after.contains("Morning standup"),
        "the row left the list before the server said the file had gone, \
         so a failed delete would show a recipe that is still there as \
         deleted: {after}"
    );
}

/// The other half: a delete confirm that cannot be backed out of is a
/// destructive control with no way off it.
#[test]
fn the_delete_confirm_can_be_declined() {
    let mut screen = Mounted::mount(one_plain_row, || rsx! { RecipesView {} });
    screen.press("Delete");
    assert!(
        screen.html().contains("Delete this recipe?"),
        "the confirm never opened, so there is nothing to decline"
    );

    screen.press_first();
    let html = screen.html();
    assert!(
        !html.contains("Delete this recipe?"),
        "Cancel left the question on screen: {html}"
    );
    assert!(
        html.contains("Morning standup"),
        "declining the delete took the row anyway: {html}"
    );
}

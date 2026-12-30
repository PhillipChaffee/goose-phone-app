use super::*;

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

fn a_list_the_nav_is_looking_at(ctx: &AppCtx) {
    one_plain_row(ctx);
    let mut tab = ctx.tab;
    tab.set(Tab::Recipes);
}

#[test]
fn a_tap_on_a_row_opens_the_recipe_rather_than_running_it() {
    let _guard = crate::views::press::alone();
    let mut screen = crate::views::press::Pressable::mount(a_list_the_nav_is_looking_at, || {
        let ctx = use_app_ctx();
        match (ctx.recipes.screen)() {
            Screen::List => rsx! { RecipesView {} },
            Screen::Detail => rsx! { RecipeDetailView {} },
        }
    });
    assert!(screen.markup().contains(r#"class="session-item""#));
    screen.press("Morning standup");
    let html = screen.markup();
    assert!(
        html.contains(r#"<h1 class="title ellipsis">Morning standup</h1>"#),
        "{html}"
    );
    assert!(html.contains("Not scheduled"), "{html}");
}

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

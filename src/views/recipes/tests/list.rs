use super::*;

// ------------------------------------------------------------- the list

/// A server built without the recipes methods is not a broken one, and
/// rule 11 says the app must not offer a Retry for something retrying
/// cannot fix. If this arm ever picked up `error-box` the screen would be
/// tinted red and read as a fault the user could clear.
#[test]
fn a_server_without_recipes_is_stated_rather_than_blamed() {
    let html = render_seeded(unsupported_server, || rsx! { RecipesView {} });
    assert!(
        html.contains("This goose server does not have recipes."),
        "the unsupported arm did not name the server as the reason: {html}"
    );
    assert!(
        !html.contains("error-box"),
        "a server that never had recipes is drawn as a failure, so the \
         screen reads as something a retry could fix: {html}"
    );
}

/// Offline and empty draw the same blank screen and mean opposite things.
/// The wrong sentence here tells someone their recipes are gone when the
/// phone simply cannot see the server.
#[test]
fn an_unreachable_server_is_not_reported_as_an_empty_shelf() {
    let html = render(|| rsx! { RecipesView {} });
    assert!(
        html.contains("Not connected. Recipes live on your goose server."),
        "a disconnected list did not say so: {html}"
    );
    assert!(
        !html.contains("No recipes yet"),
        "the offline list claimed the server has no recipes on it"
    );
}

/// `RemoteList::fail` keeps a first-load failure on screen instead of toasting
/// it away, and this is the only place that decision becomes visible: a
/// swallowed `inline_error` leaves a blank screen with no reason on it.
#[test]
fn a_failed_first_load_keeps_its_reason_on_the_screen() {
    let html = render_seeded(failed_fetch, || rsx! { RecipesView {} });
    assert!(
        html.contains("recipes/list timed out after 15s"),
        "the failure the fetch recorded never reached the screen: {html}"
    );
    assert!(
        html.contains("error-box"),
        "a real failure is drawn as an ordinary empty state, so nothing \
         marks it as wrong: {html}"
    );
}

/// The first fetch of a connected session and a genuinely empty shelf are
/// the same markup a moment apart. Saying "no recipes yet" while the list
/// is still in flight invites someone to go and make one.
#[test]
fn a_fetch_in_flight_does_not_announce_an_empty_shelf() {
    let html = render_seeded(first_fetch_in_flight, || rsx! { RecipesView {} });
    assert!(
        html.contains("Loading recipes…"),
        "a list still loading did not say so: {html}"
    );
    assert!(
        !html.contains("No recipes yet"),
        "the loading list already claimed the shelf is empty"
    );
    assert!(
        html.contains(r#"data-refreshing="true""#),
        "the scroller does not report that a fetch is in flight, so \
         pull-to-refresh has nothing to drive its spinner from: {html}"
    );
}

/// The empty state is the one place that says where a recipe comes from.
/// This app cannot author one, so an empty screen with no instructions on
/// it is a dead end.
///
/// It names the PRODUCT, which is #161: "your desktop" meant the goose
/// Desktop application and read as the reader's own machine, so on the
/// shell that IS a desktop the sentence told them to go where they already
/// are.
#[test]
fn an_empty_shelf_says_where_recipes_come_from() {
    let html = render_seeded(connect, || rsx! { RecipesView {} });
    assert!(
        html.contains(
            "No recipes yet. Ask goose in a chat to save one, or add one in goose Desktop."
        ),
        "the empty list does not say how to get a recipe onto it: {html}"
    );
}

/// Everything a row is for: which recipe it is, what it is about, and how
/// old the file is.
#[test]
fn a_row_names_its_recipe_and_dates_its_file() {
    let html = render_seeded(one_plain_row, || rsx! { RecipesView {} });
    assert!(
        html.contains("Morning standup"),
        "the row is missing the recipe's title: {html}"
    );
    assert!(
        html.contains("What happened **yesterday**."),
        "the row's second line is not the recipe's description: {html}"
    );
    assert!(
        html.contains(r#"<span class="session-age">Jan 5</span>"#),
        "the row does not date the recipe file, so a list of them cannot \
         be read newest-first: {html}"
    );
    assert!(
        html.contains(icon("book")),
        "the row's tile is not the recipes icon: {html}"
    );
}

/// Design rule 8: a dot is a *state*, and "not on a timer" is the absence
/// of one. A row that always drew the dot would say every recipe is
/// scheduled.
#[test]
fn only_a_scheduled_row_wears_the_dot() {
    let quiet = render_seeded(one_plain_row, || rsx! { RecipesView {} });
    assert!(
        !quiet.contains("recipe-meta"),
        "an unscheduled recipe that takes no inputs still drew a meta \
         line, so the row is claiming to have something to say: {quiet}"
    );

    let busy = render_seeded(one_busy_row, || rsx! { RecipesView {} });
    assert!(
        busy.contains(r#"<span class="dot on">"#),
        "a scheduled recipe lost the dot that is the only thing marking \
         it as running on a timer: {busy}"
    );
    assert!(
        busy.contains("Runs every weekday at 8:30 AM"),
        "the row printed no schedule sentence, so the cron either did not \
         reach it or reached it raw: {busy}"
    );
    assert!(
        busy.contains("2 inputs"),
        "the row does not say the recipe takes values: {busy}"
    );
}

/// goose reports `last_modified` as the file's mtime, and a server that
/// hands back something unparseable must cost the row its age, not the
/// whole row.
#[test]
fn an_unreadable_timestamp_costs_the_row_its_age_and_nothing_else() {
    let html = render_seeded(one_row_with_an_unreadable_date, || {
        rsx! { RecipesView {} }
    });
    assert!(
        html.contains("Morning standup"),
        "an unreadable date took the whole row with it: {html}"
    );
    assert!(
        !html.contains("session-age"),
        "the row printed an age it could not compute: {html}"
    );
}

/// The desktop shows the list beside the detail column, and the highlight
/// is the only thing saying which row the pane is showing. It is keyed off
/// the open recipe's id rather than off a click, so a row opened from
/// anywhere still marks itself — and a list with nothing open beside it
/// marks nothing.
#[test]
fn the_open_recipes_row_is_the_marked_one() {
    let marked = render_seeded(a_row_and_its_detail_open, || rsx! { RecipesView {} });
    assert!(
        marked.contains(r#"class="session-item on""#),
        "the row whose recipe the detail column has open is not marked, \
         so the two columns say nothing about each other: {marked}"
    );

    let unmarked = render_seeded(one_plain_row, || rsx! { RecipesView {} });
    assert!(
        !unmarked.contains("session-item on"),
        "a row painted itself as the open one with nothing open beside \
         it: {unmarked}"
    );
}

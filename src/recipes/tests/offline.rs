use super::*;
use crate::serverkit::Harness;

#[test]
fn a_recipes_tab_starts_with_nothing_assumed_about_the_server() {
    let h = Harness::offline();
    h.with(|ctx| {
        assert!(
            *ctx.recipes.screen.peek() == Screen::List,
            "the tab opened on a detail screen with no recipe behind it"
        );
        assert!(
            ctx.recipes.open.peek().is_none(),
            "the tab opened holding a recipe nobody chose"
        );
        assert_eq!(
            *ctx.recipes.scan.peek(),
            ScanState::Unknown,
            "a fresh tab is claiming a verdict goose has not given"
        );
        assert!(
            !*ctx.recipes.scheduling_unsupported.peek(),
            "the Schedule row is gone before any server has refused one"
        );
        assert_eq!(
            list_state(&ctx.recipes.list.peek(), true),
            ListState::Empty,
            "a tab that has never fetched must read as empty, not as \
             loading or as a server without the feature"
        );
    });
}

#[test]
fn going_back_to_the_list_lets_go_of_the_recipe_it_was_showing() {
    let mut h = Harness::offline();
    h.act(|ctx| open(ctx, entry(&plain(), &Value::Null)));
    h.with(|ctx| {
        close(ctx);
        assert!(
            *ctx.recipes.screen.peek() == Screen::List,
            "Back did not return to the list"
        );
        assert!(
            ctx.recipes.open.peek().is_none(),
            "the closed detail screen is still holding its recipe"
        );
    });
}

#[test]
fn opening_a_recipe_shows_it_and_starts_nothing() {
    let h = Harness::offline();
    h.with(|ctx| {
        let (mut draft, mut tab) = (ctx.chats.chat_draft, ctx.tab);
        draft.set("half a message to someone else".to_owned());
        tab.set(Tab::Recipes);
    });
    h.with(|ctx| open(ctx, entry_id("abc123", &plain(), &Value::Null)));

    h.with(|ctx| {
        assert!(
            *ctx.recipes.screen.peek() == Screen::Detail,
            "the tap did not open the recipe"
        );
        assert_eq!(
            ctx.recipes.open.peek().as_ref().map(|e| e.id.clone()),
            Some("abc123".to_owned()),
            "the detail screen opened on a different recipe than the one \
             tapped"
        );
        assert_eq!(
            *ctx.recipes.scan.peek(),
            ScanState::Pending,
            "the screen is claiming a verdict before the scan was asked \
             for"
        );
        assert_eq!(
            ctx.chats.chat_draft.peek().as_str(),
            "half a message to someone else",
            "opening a recipe overwrote the composer — that is what \
             running one does"
        );
        assert!(
            *ctx.tab.peek() == Tab::Recipes,
            "opening a recipe navigated away from the recipes tab"
        );
    });
}

#[test]
fn a_scan_that_cannot_be_asked_for_settles_instead_of_spinning() {
    let mut h = Harness::offline();
    h.act(|ctx| open(ctx, entry(&plain(), &Value::Null)));
    h.with(|ctx| {
        assert_eq!(
            *ctx.recipes.scan.peek(),
            ScanState::Unknown,
            "the scan never resolved, so the detail screen is still \
             spinning at a reader who is simply offline"
        );
        assert_eq!(
            run_offer(false, *ctx.recipes.scan.peek()),
            RunOffer::Run,
            "a verdict nobody could get must read as clean, or the Run \
             button disappears on every server without the method"
        );
    });
}

#[test]
fn refreshing_with_no_connection_does_not_start_a_spinner_that_cannot_stop() {
    let mut h = Harness::offline();
    h.with(|ctx| {
        let mut list = ctx.recipes.list;
        list.write().settle(vec![
            entry(&plain(), &Value::Null),
            entry(&plain(), &json!("0 9 * * *")),
        ]);
        list.write().inline_error = Some("transport error: no route".to_owned());
    });
    h.act(refresh);
    h.with(|ctx| {
        let list = ctx.recipes.list.peek();
        assert_eq!(list.items.len(), 2, "the offline refresh emptied the list");
        assert!(
            !list.loading(),
            "the offline refresh left the pull-to-refresh spinner running, \
             and nothing is coming back to stop it"
        );
        assert_eq!(
            list.inline_error.as_deref(),
            Some("transport error: no route"),
            "the offline refresh cleared the last failure without \
             attempting one of its own"
        );
        assert_eq!(
            list_state(&list, false),
            ListState::Rows,
            "the list that was already readable stopped being readable"
        );
    });
}

#[test]
fn a_delete_that_never_reached_the_server_keeps_the_row() {
    let mut h = Harness::offline();
    h.with(|ctx| {
        let mut list = ctx.recipes.list;
        list.write().settle(vec![
            entry_id("keep-me", &plain(), &Value::Null),
            entry_id("delete-me", &plain(), &Value::Null),
        ]);
    });
    h.act(|ctx| delete(ctx, "delete-me"));
    h.with(|ctx| {
        let ids: Vec<String> = ctx
            .recipes
            .list
            .peek()
            .items
            .iter()
            .map(|entry| entry.id.clone())
            .collect();
        assert_eq!(
            ids,
            ["keep-me", "delete-me"],
            "a delete that never reached goose took the row off the \
             screen anyway"
        );
        assert_eq!(
            ctx.toast.peek().as_deref(),
            Some("Not connected — reconnect in Settings"),
            "the delete did nothing and said nothing"
        );
    });
}

#[test]
fn a_schedule_that_never_reached_the_server_is_not_shown_as_set() {
    let mut h = Harness::offline();
    h.with(|ctx| {
        let (mut list, mut open) = (ctx.recipes.list, ctx.recipes.open);
        list.write()
            .settle(vec![entry_id("r1", &plain(), &Value::Null)]);
        open.set(Some(entry_id("r1", &plain(), &Value::Null)));
    });
    h.act(|ctx| set_schedule(ctx, "r1", Some("0 0 9 * * *".to_owned())));
    h.with(|ctx| {
        assert_eq!(
            row_meta(&ctx.recipes.list.peek().items[0]).schedule,
            None,
            "the row is advertising a schedule the server never took"
        );
        assert_eq!(
            ctx.recipes
                .open
                .peek()
                .as_ref()
                .and_then(|e| e.schedule_cron.clone()),
            None,
            "the detail screen is showing a schedule the server never took"
        );
        assert!(
            !*ctx.recipes.scheduling_unsupported.peek(),
            "a phone that was merely offline has concluded the server has \
             no scheduler, and nothing ever sets that back"
        );
        assert_eq!(
            ctx.toast.peek().as_deref(),
            Some("Not connected — reconnect in Settings")
        );
    });
}

#[test]
fn an_accepted_schedule_lands_on_the_row_and_on_the_open_recipe() {
    let h = Harness::offline();
    h.with(|ctx| {
        let (mut list, mut open) = (ctx.recipes.list, ctx.recipes.open);
        list.write().settle(vec![
            entry_id("r1", &plain(), &Value::Null),
            entry_id("r2", &plain(), &Value::Null),
        ]);
        open.set(Some(entry_id("r1", &plain(), &Value::Null)));
    });

    h.with(|ctx| {
        apply_schedule(ctx, "r1", Some("0 30 8 * * 1-5"));
        let list = ctx.recipes.list.peek();
        assert_eq!(
            row_meta(&list.items[0]).schedule.as_deref(),
            Some("Runs every weekday at 8:30 AM"),
            "the list row never learned about the schedule that was just \
             saved, so backing out of the sheet loses it"
        );
        assert_eq!(
            row_meta(&list.items[1]).schedule,
            None,
            "scheduling one recipe scheduled another"
        );
        assert_eq!(
            ctx.recipes
                .open
                .peek()
                .as_ref()
                .and_then(|e| e.schedule_cron.clone())
                .as_deref(),
            Some("0 30 8 * * 1-5"),
            "the screen the reader is looking at did not change"
        );
    });

    h.with(|ctx| {
        apply_schedule(ctx, "r2", Some("0 0 * * * *"));
        assert_eq!(
            ctx.recipes
                .open
                .peek()
                .as_ref()
                .and_then(|e| e.schedule_cron.clone())
                .as_deref(),
            Some("0 30 8 * * 1-5"),
            "another recipe's new schedule was written onto the open one"
        );
    });

    h.with(|ctx| {
        apply_schedule(ctx, "r1", None);
        assert_eq!(
            row_meta(&ctx.recipes.list.peek().items[0]).schedule,
            None,
            "the row is still showing a schedule that was turned off"
        );
        assert_eq!(
            ctx.recipes
                .open
                .peek()
                .as_ref()
                .and_then(|e| e.schedule_cron.clone()),
            None,
            "the detail screen is still showing a schedule that was \
             turned off"
        );
    });

    h.with(|ctx| {
        close(ctx);
        apply_schedule(ctx, "r1", Some("0 30 8 * * 1-5"));
        assert_eq!(
            row_meta(&ctx.recipes.list.peek().items[0])
                .schedule
                .as_deref(),
            Some("Runs every weekday at 8:30 AM"),
            "a schedule goose accepted after the reader went back was \
             dropped, so the list says the recipe is on no timer while \
             the server runs it every weekday"
        );
    });
}

#[test]
fn running_a_recipe_pre_fills_the_composer_and_follows_the_chat() {
    let mut h = Harness::offline();
    let entry = entry(
        &json!({
            "title": "Draft release notes",
            "description": "Notes since the last tag.",
            "prompt": "Summarise {{ repo }} since {{ tag }}.",
        }),
        &Value::Null,
    );
    h.with(|ctx| {
        let mut tab = ctx.tab;
        tab.set(Tab::Recipes);
    });
    h.act(|ctx| start_chat_from_recipe(ctx, &entry));
    h.with(|ctx| {
        assert_eq!(
            ctx.chats.chat_draft.peek().as_str(),
            "Summarise {{ repo }} since {{ tag }}.",
            "the prompt reached the composer changed, so the reader is \
             not reading what the recipe actually says"
        );
        assert!(
            *ctx.tab.peek() == Tab::Home,
            "the recipe's chat opens in the Home stack, and the drawer \
             stayed on Recipes"
        );
    });
}

#[test]
fn a_recipe_with_no_prompt_does_not_inherit_the_last_thing_you_typed() {
    let mut h = Harness::offline();
    let entry = entry(&plain(), &Value::Null);
    h.with(|ctx| {
        let mut draft = ctx.chats.chat_draft;
        draft.set("rm -rf the staging bucket".to_owned());
    });
    h.act(|ctx| start_chat_from_recipe(ctx, &entry));
    h.with(|ctx| {
        assert_eq!(
            ctx.chats.chat_draft.peek().as_str(),
            "",
            "a recipe with no prompt opened its session with someone \
             else's half-written message in the composer"
        );
    });
}

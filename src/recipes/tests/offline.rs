use super::*;
use crate::serverkit::Harness;

/// A recipes tab nobody has opened yet must not look like one that is
/// mid-scan, or one whose server has already refused to schedule.
///
/// Both of those are states the detail screen draws differently and
/// neither is recoverable from the UI, because nothing in this file ever
/// sets them back: a `Warned` default puts every recipe behind a confirm
/// it never earned, and a `scheduling_unsupported` default deletes the Schedule
/// row outright (rule 11) on a server that would happily have taken one.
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

/// Going back has to let go of the recipe, not just change screens.
///
/// The detail screen renders from `open`, and `delete` drops rows from
/// the list without touching it. Leave the recipe behind and the reader
/// who deletes one, backs out, and opens another arrives at a detail
/// screen still showing the deleted recipe — with a Run button on it.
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

/// The first of this file's two rules, run rather than read: **a tap on a
/// row opens the recipe, it does not run it.**
///
/// Running one starts an agent on the reader's own machine with their own
/// tools. The two things `start_chat_from_recipe` does that `open` must not — replace the
/// composer's draft and move the drawer to Home — are both silent and
/// both destructive, so this seeds a draft and a tab that would visibly
/// change if a tap ever started doing double duty.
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

/// A phone that cannot ask for a verdict has to stop asking.
///
/// `Pending` is the state the detail screen spins in. Drop the
/// `ScanState::Unknown` on the no-client path and every recipe opened
/// while offline — the common case, since this app reaches its server
/// over a tailnet — spins forever on a screen whose Run button is
/// perfectly usable.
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

/// A refresh with no connection has to be a no-op, and the flag that
/// proves it is `loading`.
///
/// `refresh` is called from the pull gesture and from an effect that runs
/// whenever this screen is mounted, so it fires while offline all the
/// time. `RemoteList::begin` is what `views/recipes.rs` hangs
/// `data-refreshing` off, and it clears `inline_error` on the way past. Start
/// the fetch before checking for a client and the reader who walks out of
/// Wi-Fi and pulls down gets a spinner that spins until the app is
/// restarted, having first wiped the sentence that said why the last
/// load failed.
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

/// Nothing is dropped from the list until goose says it dropped the file.
///
/// The row goes locally on success rather than by refetching, which is
/// only safe because the removal is on the *`Ok`* arm. Move it out and a
/// delete tapped with no connection removes the recipe from the screen
/// while the file is still on the server — and the list is refetched on
/// every return to it, so it comes back, which reads as the app having
/// undone the delete.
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

/// A schedule the server never accepted must not appear on the row.
///
/// `apply_schedule` writes the cron into both copies of the recipe, and
/// the row's dot and its second line are drawn from that. Call it before
/// the RPC and a phone with no connection paints "Runs every day at 9:00
/// AM" on a recipe goose has never heard of a schedule for — a claim that
/// something will run unattended, made on the strength of nothing.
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

/// An accepted schedule has to land on both copies of the recipe, and on
/// no others.
///
/// The open recipe is a clone of its row, not a pointer into the list,
/// and goose pushes nothing when a schedule changes. Write only the open
/// copy and the sheet's confirmation is gone the moment the reader goes
/// back; write only the list and the screen they are looking at never
/// changes at all.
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

    // Scheduling a recipe that is not the open one must leave the open
    // one alone: the two ids are compared for a reason.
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

    // Off is the same path, and it has to clear both copies too.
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

    // And the reply can land after the reader has already gone back:
    // `set_schedule` spawns, and `close` empties `open` while the call is
    // still in flight. The row is then the only copy left, so it is the
    // one that must not be missed.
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

/// Run puts the recipe's prompt in the composer, exactly as stored, and
/// moves to the stack the chat will appear in.
///
/// Verbatim is the point: the template markers are what tell the reader
/// this prompt has holes in it, and the second tap of a two-tap flow is
/// their last chance to read it before an agent acts. And the chat lives
/// in the Home stack — drop the `tab.set` and launching a recipe leaves
/// the drawer on Recipes while the chat opens out of sight behind it, so
/// the reader sees the list they started from and assumes nothing
/// happened.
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

/// A recipe with no prompt of its own opens an **empty** composer.
///
/// The draft lives on the context, so it holds whatever was last typed
/// anywhere in the app. Set it only when the recipe has a prompt and a
/// prompt-less recipe opens its session with a stranger's half-written
/// message already in the box, looking exactly like something the recipe
/// put there — one tap from being sent to an agent.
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

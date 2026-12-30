use super::*;

#[test]
fn the_scheduler_opens_on_the_list_with_nothing_claimed() {
    let h = Harness::offline();
    h.with(|ctx| {
        let s = ctx.scheduler;
        assert!(
            matches!(*s.screen.peek(), Screen::List),
            "the tab opened straight into a detail, which has no job to show"
        );
        assert_eq!(s.open.peek().as_deref(), None);
        assert_eq!(s.history_of.peek().as_deref(), None);
        assert!(!s.sheet.peek().is_open());
        assert_eq!(*s.poll.peek(), 0);
        assert!(s.started_here.peek().is_empty());
        let list = s.list.peek();
        assert!(
            list.items.is_empty() && !list.loading() && !list.unsupported(),
            "a list that starts loading has a spinner nothing will ever stop"
        );
    });
}

#[test]
fn opening_a_job_marks_its_history_as_asked_for_before_the_screen_paints() {
    let h = Harness::offline();
    h.with(|ctx| open(ctx, "nightly"));
    h.with(|ctx| {
        assert!(matches!(*ctx.scheduler.screen.peek(), Screen::Detail));
        assert_eq!(ctx.scheduler.open.peek().as_deref(), Some("nightly"));
        assert!(
            ctx.scheduler.history.peek().loading(),
            "the detail paints one frame of \"No runs yet\" before its own \
             fetch is even armed"
        );
    });
}

#[test]
fn closing_the_detail_lets_go_of_the_job_and_of_its_runs() {
    let h = Harness::offline();
    h.with(|ctx| {
        open(ctx, "nightly");
        let (mut sheet, mut history, mut of) = (
            ctx.scheduler.sheet,
            ctx.scheduler.history,
            ctx.scheduler.history_of,
        );
        sheet.set(Sheet::Cadence);
        history
            .write()
            .settle(vec![session("run-1", Some("/home/demo"))]);
        of.set(Some("nightly".to_owned()));
    });
    h.with(close);
    h.with(|ctx| {
        assert!(matches!(*ctx.scheduler.screen.peek(), Screen::List));
        assert_eq!(ctx.scheduler.open.peek().as_deref(), None);
        assert!(
            !ctx.scheduler.sheet.peek().is_open(),
            "a confirm left open over the list is a question about a job \
             that is no longer on screen"
        );
        assert!(ctx.scheduler.history.peek().items.is_empty());
        assert_eq!(
            ctx.scheduler.history_of.peek().as_deref(),
            None,
            "the identity check is still armed against a job nobody has open"
        );
    });
}

#[test]
fn watching_a_run_moves_to_the_tab_that_draws_the_transcript() {
    let h = Harness::offline();
    h.with(|ctx| {
        let mut tab = ctx.tab;
        tab.set(Tab::Scheduler);
        watch(ctx, session("run-1", Some("/home/demo")));
    });
    h.with(|ctx| {
        assert!(
            matches!(*ctx.tab.peek(), Tab::Home),
            "the chat was opened on the Scheduler tab, which does not draw it"
        );
        assert!(matches!(*ctx.screen.peek(), HomeScreen::Chat));
        let chat = ctx.chats.chat.peek();
        assert_eq!(chat.session_id.as_deref(), Some("run-1"));
        assert_eq!(
            chat.cwd, "/home/demo",
            "the transcript would replay against the wrong directory"
        );
    });
}

#[test]
fn offline_schedule_mutations_prompt_reconnect_and_leave_runs_idle() {
    const OFFLINE: &str = "Not connected — reconnect in Settings";
    let mut h = Harness::offline();

    h.with(|ctx| set_cadence(ctx, "nightly", "0 0 2 * * *"));
    h.settle();
    assert_eq!(h.toast().as_deref(), Some(OFFLINE), "saving a cadence");
    h.with(|ctx| ctx.toast.clone().set(None));

    h.with(|ctx| set_paused(ctx, "nightly", true));
    h.settle();
    assert_eq!(h.toast().as_deref(), Some(OFFLINE), "pausing");
    h.with(|ctx| ctx.toast.clone().set(None));

    h.with(|ctx| delete(ctx, "nightly"));
    h.settle();
    assert_eq!(h.toast().as_deref(), Some(OFFLINE), "deleting");
    h.with(|ctx| ctx.toast.clone().set(None));

    h.with(|ctx| kill(ctx, "nightly"));
    h.settle();
    assert_eq!(h.toast().as_deref(), Some(OFFLINE), "killing a run");
    h.with(|ctx| ctx.toast.clone().set(None));

    h.with(|ctx| run_now(ctx, "nightly"));
    h.settle();
    assert_eq!(h.toast().as_deref(), Some(OFFLINE), "running now");
    h.with(|ctx| {
        assert!(
            ctx.scheduler.started_here.peek().is_empty(),
            "the busy dot was lit for a request that was never sent, and \
             nothing will ever take it off: the flag's life is the \
             request's, and there was no request"
        );
    });
}

#[test]
fn the_fetches_say_nothing_when_there_is_no_socket_and_spoil_nothing() {
    let mut h = Harness::offline();
    h.with(|ctx| {
        let (mut list, mut history) = (ctx.scheduler.list, ctx.scheduler.history);
        list.write()
            .settle(vec![job("nightly", "0 0 2 * * *", false, false)]);
        open(ctx, "nightly");
        history
            .write()
            .settle(vec![session("run-1", Some("/home"))]);
        refresh(ctx);
        load_history(ctx, "nightly");
    });
    h.poll();

    assert_eq!(
        h.toast(),
        None,
        "a fetch with no socket said what the connection badge is already saying"
    );
    assert_eq!(
        h.jobs(),
        ["nightly"],
        "a fetch that never left the device emptied the list it could not replace"
    );
    assert_eq!(h.runs(), ["run-1"]);
    h.with(|ctx| {
        assert!(
            !ctx.scheduler.list.peek().loading() && !ctx.scheduler.history.peek().loading(),
            "the spinner is armed with no request behind it to ever stop it"
        );
    });
}

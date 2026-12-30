use super::*;

#[test]
fn the_heading_names_the_open_job_and_what_it_is_doing() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
        },
        HeadingProbe,
    );
    assert!(
        html.contains("<p>Nightly dependency audit</p>"),
        "the heading lost the open job name: {html}"
    );
    assert!(
        html.contains(&format!("<p>{DAILY_3AM_WORDS}</p>")),
        "the heading lost the state line, so the bar names the job without \
         saying what it is doing: {html}"
    );
}

#[test]
fn the_heading_still_answers_for_a_job_that_is_gone() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            opened(ctx, JOB);
        },
        HeadingProbe,
    );
    assert!(
        html.contains("<p>Scheduled job</p><p>—</p>"),
        "a job deleted from another client leaves the heading with no name \
         or a stale one: {html}"
    );
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component"
)]
fn HeadingProbe() -> Element {
    let ctx = crate::state::use_app_ctx();
    let heading = heading(&ctx);
    let subtitle = heading.subtitle.unwrap_or_else(|| "—".to_owned());
    rsx! {
        p { "{heading.title}" }
        p { "{subtitle}" }
    }
}

#[test]
fn every_detail_button_reaches_the_call_it_is_labelled_with() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
        },
        ActProbe,
    );
    assert!(
        html.contains("<p>watch: home/chat/sess-42</p>"),
        "\"Watch it run\" no longer opens the run's transcript: {html}"
    );
    assert!(
        html.contains("<p>watch with nothing to watch: scheduler</p>"),
        "\"Watch it run\" fired without a session to open, which lands \
         on a chat built from nothing: {html}"
    );
    assert!(
        html.contains("<p>kill: kill nightly-dependency-audit</p>"),
        "Kill no longer opens its confirmation, so either nothing \
         happens or a run is stopped without being asked about: {html}"
    );
    for left in [
        "closed",
        "cadence",
        "delete nightly-dependency-audit",
        "kill weekly-changelog-digest",
    ] {
        assert!(
            html.contains(&format!("<p>an id from nowhere leaves: {left}</p>")),
            "an id this table has no arm for changed what was on screen \
             — `{left}` should have survived it untouched: {html}"
        );
    }
    assert!(
        html.contains("<p>run: Not connected — reconnect in Settings</p>"),
        "Run now is not reaching `run_now`, which is the one detail \
         button whose failure is silent: {html}"
    );
}

fn sheet_word(sheet: &Sheet) -> String {
    match sheet {
        Sheet::Closed => "closed".to_owned(),
        Sheet::Cadence => "cadence".to_owned(),
        Sheet::ConfirmKill(id) => format!("kill {id}"),
        Sheet::ConfirmDelete(id) => format!("delete {id}"),
    }
}

fn place_word(ctx: &AppCtx) -> String {
    if (ctx.tab)() == Tab::Home && (ctx.screen)() == crate::state::Screen::Chat {
        let chat = ctx.chats.chat.peek();
        return format!(
            "home/chat/{}",
            chat.session_id.as_deref().unwrap_or("nothing")
        );
    }
    "scheduler".to_owned()
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component"
)]
fn ActProbe() -> Element {
    let ctx = crate::state::use_app_ctx();
    let lines = use_hook(move || {
        let mut lines = Vec::new();

        act(&ctx, "watch", JOB, Some(a_run("sess-42", Some("/repo"))));
        lines.push(format!("watch: {}", place_word(&ctx)));

        let mut tab = ctx.tab;
        tab.set(Tab::Scheduler);
        let mut screen = ctx.screen;
        screen.set(crate::state::Screen::Sessions);
        act(&ctx, "watch", JOB, None);
        lines.push(format!("watch with nothing to watch: {}", place_word(&ctx)));

        act(&ctx, "kill", JOB, None);
        lines.push(format!("kill: {}", sheet_word(&ctx.scheduler.sheet.peek())));

        for state in [
            Sheet::Closed,
            Sheet::Cadence,
            Sheet::ConfirmDelete(JOB.to_owned()),
            Sheet::ConfirmKill(OTHER.to_owned()),
        ] {
            let mut sheet = ctx.scheduler.sheet;
            sheet.set(state);
            act(&ctx, "definitely-not-an-action", JOB, None);
            lines.push(format!(
                "an id from nowhere leaves: {}",
                sheet_word(&ctx.scheduler.sheet.peek())
            ));
        }
        let mut sheet = ctx.scheduler.sheet;
        sheet.set(Sheet::Closed);

        act(&ctx, "run", JOB, None);
        let toast = ctx.toast.peek().clone();
        lines.push(format!(
            "run: {}",
            toast.unwrap_or_else(|| "said nothing".to_owned())
        ));

        lines
    });
    rsx! {
        for line in lines.iter() {
            p { "{line}" }
        }
    }
}

#[test]
fn the_list_takes_the_poll_epoch() {
    let list = render_settled(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
        },
        PollProbe,
    );
    assert!(
        list.contains("<p>poll=1</p>"),
        "the Scheduler list mounted without claiming the poll epoch, so \
         nothing is polling: the dots and the run history are frozen at \
         whatever they were when the screen opened: {list}"
    );
}

#[test]
fn the_phone_still_polls_from_whichever_screen_is_up() {
    let detail = render_settled(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
        },
        DetailPollProbe,
    );
    assert!(
        detail.contains("<p>poll=1</p>"),
        "the detail never claimed its poll epoch: {detail}"
    );
}

#[test]
fn a_connection_is_what_makes_the_open_job_fetch_its_runs() {
    let online = render_settled(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
        },
        DetailPollProbe,
    );
    assert!(
        online.contains("<p>history-of=nightly-dependency-audit</p>"),
        "opening a job over a live connection never asked for its runs, \
         so the screen says \"No runs yet\" about a job with runs until \
         somebody happens to pull: {online}"
    );

    let offline = render_settled(
        |ctx| {
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
        },
        DetailPollProbe,
    );
    assert!(
        offline.contains("<p>history-of=nothing</p>"),
        "a fetch was dispatched with no client to make it on, which \
         claims the history slot for a request that can never answer: \
         {offline}"
    );
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component"
)]
fn PollProbe() -> Element {
    let ctx = crate::state::use_app_ctx();
    let generation = (ctx.scheduler.poll)();
    rsx! {
        super::SchedulerView {}
        p { "poll={generation}" }
    }
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component"
)]
fn DetailPollProbe() -> Element {
    let ctx = crate::state::use_app_ctx();
    let generation = (ctx.scheduler.poll)();
    let claimed = (ctx.scheduler.history_of)().unwrap_or_else(|| "nothing".to_owned());
    rsx! {
        super::ScheduledJobView {}
        p { "poll={generation}" }
        p { "history-of={claimed}" }
    }
}

use crate::views::chat::pressing::{alone, Pressable};

fn tab_word(tab: Tab) -> &'static str {
    match tab {
        Tab::Home => "home",
        Tab::Code => "code",
        Tab::Recipes => "recipes",
        Tab::Skills => "skills",
        Tab::Scheduler => "scheduler",
        Tab::Extensions => "extensions",
    }
}

fn state_lines(ctx: &AppCtx) -> Vec<String> {
    let screen = match (ctx.scheduler.screen)() {
        Screen::List => "list",
        Screen::Detail => "detail",
    };
    vec![
        format!("sheet={}", sheet_word(&(ctx.scheduler.sheet)())),
        format!("screen={screen}"),
        format!(
            "open={}",
            (ctx.scheduler.open)().unwrap_or_else(|| "nothing".to_owned())
        ),
        format!("tab={}", tab_word((ctx.tab)())),
        format!("toast={}", (ctx.toast)().unwrap_or_default()),
        format!(
            "chat={}",
            (ctx.chats.chat)()
                .session_id
                .unwrap_or_else(|| "nothing".to_owned())
        ),
    ]
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component"
)]
fn ListProbe() -> Element {
    let ctx = crate::state::use_app_ctx();
    let lines = state_lines(&ctx);
    rsx! {
        for line in lines.iter() {
            p { class: "probe", "{line}" }
        }
        super::SchedulerView {}
    }
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component"
)]
fn DetailProbe() -> Element {
    let ctx = crate::state::use_app_ctx();
    let lines = state_lines(&ctx);
    rsx! {
        for line in lines.iter() {
            p { class: "probe", "{line}" }
        }
        super::ScheduledJobView {}
    }
}

fn says(html: &str, line: &str) -> bool {
    html.contains(&format!("<p class=\"probe\">{line}</p>"))
}

fn online_with_one_job(ctx: &AppCtx) {
    go_online(ctx);
    hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
}

fn one_job_open(ctx: &AppCtx) {
    online_with_one_job(ctx);
    opened(ctx, JOB);
}

fn one_job_running(ctx: &AppCtx) {
    go_online(ctx);
    let mut job = a_job(JOB, DAILY_3AM);
    job.currently_running = true;
    hold(ctx, vec![job]);
    opened(ctx, JOB);
}

fn a_job_that_vanished(ctx: &AppCtx) {
    go_online(ctx);
    opened(ctx, JOB);
}

fn one_job_with_a_run(ctx: &AppCtx) {
    one_job_open(ctx);
    let mut history = ctx.scheduler.history;
    history.set(settled(vec![a_run("sess-42", Some("/repo"))]));
}

fn confirming_a_delete(ctx: &AppCtx) {
    online_with_one_job(ctx);
    let mut sheet = ctx.scheduler.sheet;
    sheet.set(Sheet::ConfirmDelete(JOB.to_owned()));
}

fn confirming_a_kill(ctx: &AppCtx) {
    online_with_one_job(ctx);
    let mut sheet = ctx.scheduler.sheet;
    sheet.set(Sheet::ConfirmKill(JOB.to_owned()));
}

fn editing_the_cadence(ctx: &AppCtx) {
    one_job_open(ctx);
    let mut sheet = ctx.scheduler.sheet;
    sheet.set(Sheet::Cadence);
}

#[test]
fn the_empty_states_button_really_moves_to_recipes() {
    let _alone = alone();
    let mut screen = Pressable::mount(go_online, ListProbe);
    assert!(
        says(&screen.markup(), "tab=scheduler"),
        "the probe is not on the Scheduler tab to begin with: {}",
        screen.markup()
    );

    screen.press(r#"class="btn secondary""#);
    assert!(
        says(&screen.markup(), "tab=recipes"),
        "\"Open Recipes\" did not move the drawer, so the empty Scheduler \
         is a dead end with a button on it: {}",
        screen.markup()
    );
}

#[test]
fn the_rows_tray_reaches_the_pause_and_the_delete_it_is_labelled_with() {
    let _alone = alone();
    let mut deleting = Pressable::mount(online_with_one_job, ListProbe);
    assert!(says(&deleting.markup(), "sheet=closed"));

    deleting.press("Delete");
    assert!(
        says(&deleting.markup(), &format!("sheet=delete {JOB}")),
        "the row's Delete opened no confirmation, so either nothing \
         happens or a schedule goes without being asked about: {}",
        deleting.markup()
    );

    let mut pausing = Pressable::mount(online_with_one_job, ListProbe);
    pausing.press("Pause");
    pausing.settle();
    assert!(
        says(
            &pausing.markup(),
            "toast=Not connected — reconnect in Settings"
        ),
        "the row's Pause never reached the call behind it: the button \
         highlights and the row goes on saying exactly what it said: {}",
        pausing.markup()
    );
}

#[test]
fn answering_a_confirm_closes_it_and_acts_on_the_job_it_named() {
    let _alone = alone();

    let mut delete = Pressable::mount(confirming_a_delete, ListProbe);
    delete.press(r#"class="btn danger""#);
    delete.settle();
    let html = delete.markup();
    assert!(
        says(&html, "sheet=closed"),
        "the delete confirmation stayed up after it was answered: {html}"
    );
    assert!(
        says(&html, "toast=Not connected — reconnect in Settings"),
        "confirming a delete reached nothing, so the schedule is still on \
         the server and the sheet closed as though it were not: {html}"
    );

    let mut kill = Pressable::mount(confirming_a_kill, ListProbe);
    kill.press(r#"class="btn danger""#);
    kill.settle();
    let html = kill.markup();
    assert!(
        says(&html, "sheet=closed") && says(&html, "toast=Not connected — reconnect in Settings"),
        "confirming a kill left the run going and the dialog gone: {html}"
    );
}

#[test]
fn the_cadence_sheet_saves_on_save_and_writes_nothing_on_cancel() {
    let _alone = alone();

    let mut saved = Pressable::mount(editing_the_cadence, ListProbe);
    assert!(says(&saved.markup(), "sheet=cadence"));
    saved.press(r#"class="btn primary""#);
    saved.settle();
    let html = saved.markup();
    assert!(
        says(&html, "sheet=closed"),
        "Save left the sheet open, which reads as a save that did not \
         take: {html}"
    );
    assert!(
        says(&html, "toast=Not connected — reconnect in Settings"),
        "Save closed the sheet without sending the cadence anywhere, so \
         the job keeps its old one and nothing says so: {html}"
    );

    let mut cancelled = Pressable::mount(editing_the_cadence, ListProbe);
    cancelled.press(r#"class="btn secondary""#);
    cancelled.settle();
    let html = cancelled.markup();
    assert!(
        says(&html, "sheet=closed"),
        "Cancel left the cadence sheet on screen: {html}"
    );
    assert!(
        says(&html, "toast="),
        "Cancel sent the cadence anyway, so backing out of the sheet moves \
         the job to whatever it happened to be showing: {html}"
    );
}

#[test]
fn the_detail_chevron_goes_back_from_a_job_and_from_the_absence_of_one() {
    let _alone = alone();

    let mut present = Pressable::mount(one_job_open, DetailProbe);
    assert!(says(&present.markup(), "screen=detail"));
    present.press(r#"class="icon-btn back""#);
    let html = present.markup();
    assert!(
        says(&html, "screen=list") && says(&html, "open=nothing"),
        "Back did not leave the detail, or left it still holding the job \
         it was showing: {html}"
    );

    let mut gone = Pressable::mount(a_job_that_vanished, DetailProbe);
    gone.press(r#"class="icon-btn back""#);
    assert!(
        says(&gone.markup(), "screen=list"),
        "the detail of a job that is no longer on the server is a screen \
         with nothing on it and no way off: {}",
        gone.markup()
    );
}

#[test]
fn the_detail_button_row_reaches_the_calls_behind_it() {
    let _alone = alone();

    let mut screen = Pressable::mount(one_job_running, DetailProbe);
    assert!(says(&screen.markup(), "sheet=closed"));

    screen.press(r#"class="btn danger-outline""#);
    assert!(
        says(&screen.markup(), &format!("sheet=kill {JOB}")),
        "Kill opened no confirmation, so a run in flight either cannot be \
         stopped at all or is stopped without being asked about: {}",
        screen.markup()
    );
}

#[test]
fn the_cadence_row_is_the_way_into_the_sheet() {
    let _alone = alone();
    let mut screen = Pressable::mount(one_job_open, DetailProbe);
    screen.press(r#"class="setting-row""#);
    assert!(
        says(&screen.markup(), "sheet=cadence"),
        "the Cadence row did not open the sheet, so an editable cadence \
         is as unchangeable as one this app cannot express: {}",
        screen.markup()
    );
}

#[test]
fn tapping_a_run_opens_it_as_the_chat_it_is() {
    let _alone = alone();

    let mut screen = Pressable::mount(one_job_with_a_run, DetailProbe);
    assert!(says(&screen.markup(), "chat=nothing"));

    screen.press(r#"class="session-open""#);
    let html = screen.markup();
    assert!(
        says(&html, "chat=sess-42"),
        "tapping a run opened no transcript: {html}"
    );
    assert!(
        says(&html, "tab=home"),
        "the run's transcript was opened on the Scheduler tab, which does \
         not draw it — so the tap reads as a row that does nothing: {html}"
    );
}

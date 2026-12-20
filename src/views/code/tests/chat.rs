use super::*;

// -------------------------------------------------------- the chat screen

/// The heading, the subtitle and the window bar's crumb are three readings
/// of one chat, and the pane's own heading is literally `chat_crumb`'s
/// title. This mounts the crumb beside the pane so a change to either half
/// shows up as a disagreement between them.
fn chat_crumb_probe() -> Element {
    let ctx = use_app_ctx();
    let crumb = chat_crumb(&ctx);
    let subtitle = crumb.subtitle.clone().unwrap_or_default();
    rsx! {
        span { class: "probe", "{crumb.title}|{subtitle}" }
        CodeChatView {}
    }
}

fn seed_open_chat(ctx: &AppCtx) {
    let mut chat = ctx.code_chat;
    chat.set(CodeChatState {
        chat_id: Some("c1".to_owned()),
        title: "Rotate the Tailscale cert".to_owned(),
        repo: "acme/infra".to_owned(),
        branch: "agent/c1".to_owned(),
        items: vec![
            ChatItem::User {
                text: "rotate the cert".to_owned(),
                attachments: Vec::new(),
            },
            ChatItem::Assistant {
                message_id: None,
                text: "Rotated it.".to_owned(),
            },
        ],
        ..CodeChatState::default()
    });
}

/// A code chat names itself and says where it is, in the pane and in the
/// window's bar, from one expression — and the transcript under it is the
/// conversation, not a placeholder.
#[test]
fn an_open_code_chat_names_itself_and_where_it_is() {
    let html = render_seeded(seed_open_chat, chat_crumb_probe);
    assert!(
        html.contains("probe\">Rotate the Tailscale cert|acme/infra \u{b7} agent/c1<"),
        "the window's bar has stopped describing the chat the pane has \
             open: {html:.400}"
    );
    assert!(
        html.contains("<h1 class=\"title ellipsis\">Rotate the Tailscale cert</h1>"),
        "the pane's own heading is the crumb's title: {html:.400}"
    );
    assert!(
        html.contains("acme/infra") && html.contains("agent/c1"),
        "the subtitle carries the repo and the branch: {html:.400}"
    );
    assert!(
        html.contains("rotate the cert") && html.contains("Rotated it."),
        "the transcript is the screen: {html:.400}"
    );
    assert!(
        !html.contains("Loading history\u{2026}"),
        "a loaded transcript must not also claim to be loading"
    );
    assert!(
        !html.contains("dot-anim"),
        "nothing is running, so there is no typing indicator"
    );
}

/// A container that is asleep is woken behind the cached transcript, and
/// the screen has to say so — otherwise cached history reads as a live
/// conversation that has stopped answering. The composer is closed while it
/// wakes, because a cached transcript is read-only until the server is
/// authoritative.
#[test]
fn a_waking_chat_says_the_transcript_is_cached_and_closes_the_composer() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                chat_id: Some("c1".to_owned()),
                title: "Rotate the cert".to_owned(),
                waking: true,
                ..CodeChatState::default()
            });
        },
        || rsx! { CodeChatView {} },
    );
    assert!(
        html.contains("Waking the container \u{2014} showing the cached transcript\u{2026}"),
        "a cached transcript passed off as live is the whole failure this \
             banner exists for: {html:.400}"
    );
    assert!(
        html.contains("placeholder=\"Waking\u{2026}\""),
        "the field says why it is closed: {html:.400}"
    );
}

/// An empty transcript that is still loading says so; one that has items
/// already must not, or every open of a cached chat flashes "Loading
/// history" over history that is on screen.
#[test]
fn loading_history_is_said_only_when_there_is_nothing_to_show() {
    let cold = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                chat_id: Some("c1".to_owned()),
                loading: true,
                ..CodeChatState::default()
            });
        },
        || rsx! { CodeChatView {} },
    );
    assert!(
        cold.contains("Loading history\u{2026}"),
        "a cold open with nothing cached has to say what it is doing: {cold:.400}"
    );

    let warm = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                chat_id: Some("c1".to_owned()),
                loading: true,
                items: vec![ChatItem::Assistant {
                    message_id: None,
                    text: "Cached answer.".to_owned(),
                }],
                ..CodeChatState::default()
            });
        },
        || rsx! { CodeChatView {} },
    );
    assert!(
        warm.contains("Cached answer.") && !warm.contains("Loading history\u{2026}"),
        "a cached transcript is shown instantly and the loading line stays \
             out of its way: {warm:.400}"
    );
}

/// A turn in flight replaces send with stop. Both at once would offer to
/// queue a message the container cannot take; neither would leave a running
/// turn unstoppable.
#[test]
fn a_running_turn_swaps_send_for_stop() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                chat_id: Some("c1".to_owned()),
                turn_in_progress: true,
                ..CodeChatState::default()
            });
        },
        || rsx! { CodeChatView {} },
    );
    assert!(
        html.contains("dot-anim"),
        "a running turn shows the transcript is alive: {html:.400}"
    );
    assert!(
        html.contains("send stop") && html.contains("title=\"Stop\""),
        "a running turn has to be stoppable: {html:.400}"
    );
    assert!(
        !html.contains("title=\"Send\""),
        "send and stop were offered at the same time"
    );
}

/// "+0 −0" and a pull-request count of 0 are claims, and before either
/// fetch lands the app cannot back them — so the chips carry no numbers at
/// all until there is an answer, and the real ones once there is.
///
/// The unanswered half of it is also #284's anti-flicker rule under its
/// own name: an open whose two fetches are still in flight is the row this
/// screen has always drawn, because a chip that arrives after the screen
/// moves the composer under a reader already reaching for it.
#[test]
fn the_action_chips_carry_numbers_only_once_there_is_an_answer() {
    let silent = render(|| rsx! { CodeChatView {} });
    assert!(
        silent.contains("Diff</button>") && silent.contains("Pull requests</button>"),
        "both chips are always offered — the pull chip is answered from \
             GitHub and works on a chat that is fast asleep: {silent:.400}"
    );
    assert!(
        !silent.contains("stat add") && !silent.contains("stat count"),
        "a count nobody has read is not zero: {silent:.400}"
    );

    let answered = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![
                    diff_file("src/a.rs", FileStatus::Modified, 9, 2, MODIFIED_PATCH),
                    diff_file("src/b.rs", FileStatus::Added, 3, 1, MODIFIED_PATCH),
                ]),
                ..DiffState::default()
            });
            let mut pulls = ctx.code_pulls;
            pulls.set(PullsState {
                pulls: vec![
                    pull(42, "Rotate", PullState::Open, Checks::Passing, Some(true)),
                    pull(43, "Retry", PullState::Merged, Checks::Passing, None),
                ],
                loaded: true,
                ..PullsState::default()
            });
        },
        || rsx! { CodeChatView {} },
    );
    assert!(
        answered.contains("stat add\">+12<") && answered.contains("stat del\">\u{2212}3<"),
        "the diff chip totals every file in the session's diff: {answered:.400}"
    );
    assert!(
        answered.contains("stat count\">2<"),
        "the pull chip counts what GitHub answered for this branch: {answered:.400}"
    );
}

/// #284's truth table, away from the renderer.
///
/// The diagonal is the fix — an answered-and-empty half loses its chip —
/// and the whole top row is the anti-flicker rule: one unanswered half
/// keeps BOTH chips, so nothing can appear late even on the side that has
/// already come back.
#[test]
fn a_half_that_answered_empty_loses_its_chip_and_an_unanswered_one_never_does() {
    assert_eq!(action_chips(None, None), (true, true));
    assert_eq!(action_chips(None, Some(false)), (true, true));
    assert_eq!(action_chips(Some(false), None), (true, true));

    assert_eq!(action_chips(Some(true), Some(true)), (true, true));
    assert_eq!(action_chips(Some(true), Some(false)), (true, false));
    assert_eq!(action_chips(Some(false), Some(true)), (false, true));
    assert_eq!(action_chips(Some(false), Some(false)), (false, false));
}

/// The owner's three sentences, rendered (#284): *"If there's no diff and
/// there are no pull requests, I want them to just disappear. If there's
/// only a diff, only the diff. If there are only pull requests and no
/// current diff, then only pull requests."*
///
/// The empty case checks for the ROW and not just the chips, because
/// `.action-row` carries `--measure`'s gutter and 2px of its own padding
/// (`assets/desktop/80-measure.css`): left behind empty it is 12px of
/// nothing holding the composer off the transcript.
#[test]
fn a_session_that_has_produced_nothing_loses_the_row_that_leads_to_nothing() {
    let nothing = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(Vec::new()),
                ..DiffState::default()
            });
            let mut pulls = ctx.code_pulls;
            pulls.set(PullsState {
                loaded: true,
                ..PullsState::default()
            });
        },
        || rsx! { CodeChatView {} },
    );
    assert!(
        !nothing.contains("action-row"),
        "a chat that has changed nothing and opened nothing still offered \
             two controls leading to two empty screens: {nothing:.400}"
    );

    let only_diff = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(vec![diff_file(
                    "src/a.rs",
                    FileStatus::Modified,
                    9,
                    2,
                    MODIFIED_PATCH,
                )]),
                ..DiffState::default()
            });
            let mut pulls = ctx.code_pulls;
            pulls.set(PullsState {
                loaded: true,
                ..PullsState::default()
            });
        },
        || rsx! { CodeChatView {} },
    );
    assert!(
        only_diff.contains("action-row") && only_diff.contains("stat add\">+9<"),
        "the half with something behind it keeps its chip and its numbers: \
             {only_diff:.400}"
    );
    assert!(
        !only_diff.contains("Pull requests"),
        "`Pull requests \u{b7} 0` prints the very zero the count's own rule \
             refuses: {only_diff:.400}"
    );

    let only_pulls = render_seeded(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(DiffState {
                status: DiffStatus::Ready,
                last_good: Some(Vec::new()),
                ..DiffState::default()
            });
            let mut pulls = ctx.code_pulls;
            pulls.set(PullsState {
                pulls: vec![pull(
                    42,
                    "Rotate",
                    PullState::Open,
                    Checks::Passing,
                    Some(true),
                )],
                loaded: true,
                ..PullsState::default()
            });
        },
        || rsx! { CodeChatView {} },
    );
    assert!(
        only_pulls.contains("stat count\">1<"),
        "a branch with a pull request open keeps the chip that reaches it: \
             {only_pulls:.400}"
    );
    assert!(
        !only_pulls.contains("Diff</button>"),
        "a session whose working tree is clean still offered a review of \
             nothing: {only_pulls:.400}"
    );
}

/// The composer's two chips name what the NEXT message will run on. The
/// model comes from the catalogue when it is known, the tier is shortened
/// to fit beside it, and the mode is the resolved agent — the same
/// resolution the picker ticks.
#[test]
fn the_composer_chips_name_what_the_next_message_runs_on() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code_models;
            models.set(vec![sonnet()]);
            let mut agents = ctx.code_agents;
            agents.set(vec![agent("plan", AgentMode::Primary, None)]);
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                chat_id: Some("c1".to_owned()),
                model: Some("anthropic/claude-sonnet-4-5".to_owned()),
                effort: Some("medium".to_owned()),
                agent: Some("plan".to_owned()),
                ..CodeChatState::default()
            });
        },
        || rsx! { CodeChatView {} },
    );
    assert!(
        html.contains("chip-model\">Claude Sonnet 4.5<"),
        "the chip names the model, not its reference: {html:.400}"
    );
    assert!(
        html.contains("chip-effort\">Med<"),
        "`medium` is shortened because the model name beside it needs the \
             room: {html:.400}"
    );
    assert!(
        html.contains("chip-label\">Plan<"),
        "the mode chip names the resolved agent: {html:.400}"
    );

    let bare = render(|| rsx! { CodeChatView {} });
    assert!(
        bare.contains("chip-model\">Default<"),
        "with no model known the chip states what will happen rather than \
             naming the control: {bare:.400}"
    );
    assert!(
        !bare.contains("chip-effort"),
        "a default tier is not worth saying — spelling it out turns the one \
             place effort is visible at a glance into noise"
    );
}

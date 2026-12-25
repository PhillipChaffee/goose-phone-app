use super::*;

/// The readout costs a chip in a row that has none to spare, so it only
/// appears when it is the most useful thing there — and a turn that
/// overran its own window reads as full rather than as 103%.
#[test]
fn the_context_chip_speaks_up_only_near_the_end_of_the_window() {
    assert_eq!(crowding(None), None);
    assert_eq!(crowding(Some((128_000, 200_000))), None); // 64%, not yet
    assert_eq!(crowding(Some((150_000, 200_000))), Some(75));
    assert_eq!(crowding(Some((190_000, 200_000))), Some(95));
    // Overran, and clamped rather than reading 103%.
    assert_eq!(crowding(Some((206_000, 200_000))), Some(100));
    // A server that has not said what the window is says nothing here.
    assert_eq!(crowding(Some((1, 0))), None);
    // No overflow on a window the size of a whole model's training set.
    assert_eq!(crowding(Some((u64::MAX, u64::MAX))), Some(100));
}

fn option(config_id: &str, category: Option<&str>, values: &[&str]) -> ConfigOption {
    ConfigOption {
        config_id: config_id.to_owned(),
        name: config_id.to_owned(),
        description: None,
        category: category.map(str::to_owned),
        kind: Some("select".to_owned()),
        current_value: values.first().map(|v| (*v).to_owned()),
        options: values.iter().map(|v| choice(v, v, None)).collect(),
    }
}

fn row_ids(config: &[ConfigOption]) -> Vec<String> {
    goose_setting_rows(config, None, None)
        .into_iter()
        .map(|r| r.id)
        .collect()
}

/// Mode has a chip and a picker of its own, so the sheet must not carry
/// it as well — and everything else keeps the agent's own order.
#[test]
fn mode_leaves_the_sheet_it_has_a_chip_in() {
    let config = [
        option("provider", None, &["anthropic", "openai"]),
        option("mode", Some("mode"), &["auto", "approve"]),
        option("model", Some("model"), &["opus", "sonnet"]),
        option("thinking_effort", Some("thought_level"), &["off", "high"]),
    ];
    assert_eq!(
        row_ids(&config),
        ["provider", "model", "thinking_effort", "context_length"]
    );
}

/// The agent may say which option is the mode with the spec's category
/// rather than the id goose happens to use, and either has to be enough.
#[test]
fn the_mode_is_found_by_category_as_well_as_by_id() {
    assert!(is_mode_chip(&option(
        "session_mode",
        Some("mode"),
        &["auto", "approve"]
    )));
    assert!(is_mode_chip(&option("mode", None, &["auto", "approve"])));
    assert!(!is_mode_chip(&option("model", Some("model"), &["a", "b"])));
}

/// One value is not a choice, so it earns no chip — and it stays in the
/// sheet as a fact rather than leaving the app altogether.
#[test]
fn a_mode_with_one_value_stays_in_the_sheet() {
    let config = [option("mode", Some("mode"), &["auto"])];
    assert!(!is_mode_chip(&config[0]));
    assert_eq!(row_ids(&config), ["mode", "context_length"]);
}

/// A goose that sends no mode at all has nothing to put on a chip, and
/// nothing else about the sheet changes.
#[test]
fn a_goose_with_no_mode_option_has_nothing_to_pick() {
    let config = [option("model", Some("model"), &["opus", "sonnet"])];
    assert!(!config.iter().any(is_mode_chip));
    assert_eq!(row_ids(&config), ["model", "context_length"]);
}

/// Context length is a row before the first turn as well as after it: one
/// that appears partway through a conversation reads as the app having
/// found something rather than the agent having said it.
#[test]
fn context_length_is_stated_before_the_agent_has_reported_one() {
    let config = [option("model", Some("model"), &["opus", "sonnet"])];
    let rows = goose_setting_rows(&config, None, None);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].value, "—");
    assert_eq!(
        goose_setting_rows(&config, Some((1_000, 200_000)), None)[1].value,
        "200k tokens"
    );
}

/// AND IT IS STATED ONCE. A goose that grows a `context_length` option of
/// its own must not produce two rows under one id.
///
/// The sheet renders every option the agent sends, by id, so a fifth one
/// upstream arrives with no app change — and this is the id where that
/// meets a row this file appends on its own. `render_row` keys a row by
/// `row.id`, so the collision is a duplicate Dioxus key as well as a
/// duplicate row, and Dioxus reuses nodes by key. The agent's version
/// wins: it carries choices and a description, where ours is a fact whose
/// content is that there is nothing to choose.
///
/// Nothing in goose sends this today (#205: `session/set_config_option`
/// routes four ids and rejects the rest), which is exactly why the hazard
/// needs a test rather than a demonstration.
#[test]
fn a_context_length_the_agent_sends_replaces_the_one_this_sheet_appends() {
    let config = [
        option("model", Some("model"), &["opus", "sonnet"]),
        option("context_length", None, &["200k", "1M"]),
    ];
    assert_eq!(row_ids(&config), ["model", "context_length"]);
    // Not merely deduped — it is the AGENT's row that survived, with the
    // choices this app could not have invented.
    let rows = goose_setting_rows(&config, Some((1_000, 200_000)), None);
    assert_eq!(rows[1].value, "200k");
    assert_eq!(
        rows[1]
            .choices
            .iter()
            .map(|c| c.value.as_str())
            .collect::<Vec<_>>(),
        ["200k", "1M"],
        "the agent's own control was replaced by the app's fact, so an id \
         goose grew a route for reads as unchangeable"
    );
}

/// Nothing to report is nothing to open: with no config, no turn yet and
/// no session to name, the sheet has no rows and the composer has no chip.
#[test]
fn a_session_with_nothing_to_report_has_no_rows() {
    assert!(goose_setting_rows(&[], None, None).is_empty());
    assert_eq!(
        goose_setting_rows(&[], Some((1_000, 200_000)), None).len(),
        1
    );
}

/// A name is something to report. The title leads, and it is the one row
/// that hands itself back to the caller instead of drilling into values.
#[test]
fn a_named_session_leads_with_the_row_that_renames_it() {
    let config = [option("model", Some("model"), &["opus", "sonnet"])];
    let rows = goose_setting_rows(&config, None, Some("Deploy the thing"));
    assert_eq!(
        rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["title", "model", "context_length"]
    );
    assert_eq!(rows[0].value, "Deploy the thing");
    assert!(rows[0].action);
    // A chat that has not been opened has no title, and no row for one.
    assert!(!row_ids(&config).contains(&"title".to_owned()));
    // The name alone is enough to open the sheet on a session that has
    // told the app nothing else yet.
    assert_eq!(
        goose_setting_rows(&[], None, Some("Standup")).len(),
        2,
        "the title and the unknown context length"
    );
}

/// The picker's rows carry the agent's own words, and a mark each.
#[test]
fn mode_choices_keep_the_agents_descriptions() {
    let mut mode = option("mode", Some("mode"), &["auto", "approve"]);
    mode.options = vec![
        choice("auto", "Auto", Some("Run tools without asking.")),
        choice("approve", "Manual approval", None),
    ];
    let choices = mode_choices(&mode);
    assert_eq!(choices[0].label, "Auto");
    assert_eq!(
        choices[0].note.as_deref(),
        Some("Run tools without asking.")
    );
    assert_eq!(choices[0].icon.as_deref(), Some("bolt"));
    assert_eq!(choices[1].label, "Manual approval");
    assert_eq!(choices[1].note, None);
    assert_eq!(choices[1].icon.as_deref(), Some("shield-check"));
}

/// A count keeps its decimal only where the decimal is a real difference.
/// Above ten thousand it is a hundred tokens, and it is spent on the one
/// row in the app that has no width to spare.
#[test]
fn token_counts_use_decimals_for_single_digit_thousands_and_millions() {
    assert_eq!(format_tokens(0), "0");
    assert_eq!(format_tokens(842), "842");
    assert_eq!(format_tokens(1_200), "1.2k");
    assert_eq!(format_tokens(9_400), "9.4k");
    assert_eq!(format_tokens(10_000), "10k");
    assert_eq!(format_tokens(128_400), "128k");
    assert_eq!(format_tokens(200_000), "200k");
    assert_eq!(format_tokens(1_500_000), "1.5M");
}

/// `values` short of two makes the option a fact rather than a control,
/// which is the branch the effort chip is filtered on.
fn effort_option(values: &[&str]) -> ConfigOption {
    let mut effort = option("thinking_effort", Some("thought_level"), values);
    effort.current_value = values.last().map(|v| (*v).to_owned());
    effort
}

/// History arrives over the wire, and a chat that shows an empty
/// transcript while it is still coming reads as a chat that lost it. The
/// send button is disabled for the same window, because a prompt sent
/// into a session whose transcript is half-loaded lands in the middle of
/// it.
#[test]
fn loading_replay_shows_history_message_and_disables_send() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                replay: Some(crate::state::ReplayStatus::Loading),
                ..ChatState::default()
            });
        },
        chat(),
    );
    assert!(
        html.contains("<p class=\"empty\">Loading history…</p>"),
        "a chat fetching its history shows nothing about it, so an empty \
         transcript is indistinguishable from a lost one: {html}"
    );
    assert!(
        html.contains("<button class=\"send\" title=\"Send\" disabled"),
        "the send button is live while the history is still arriving: {}",
        &html[html.find("composer-row").unwrap_or(0)..]
    );

    let idle = render(chat());
    assert!(
        !idle.contains("Loading history…"),
        "an idle chat claims to be loading"
    );
    assert!(
        idle.contains("<button class=\"send\" title=\"Send\">"),
        "an idle chat cannot be sent to at all: {idle}"
    );
}

/// While the agent is answering there is nothing to send and everything
/// to stop. Losing the swap would leave a Send button that queues a
/// second turn into a session already running one; losing the dots would
/// leave a screen that looks finished while the answer is still coming.
#[test]
fn a_running_turn_shows_the_dots_and_offers_stop_in_place_of_send() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                running: true,
                ..ChatState::default()
            });
        },
        chat(),
    );
    assert_eq!(
        html.matches("class=\"dot-anim\"").count(),
        3,
        "the typing indicator is not three dots, so a turn in flight \
         reads as a screen that has stopped: {html}"
    );
    assert!(
        html.contains("<button class=\"send stop\" title=\"Stop\">"),
        "a running turn offers no way to stop it: {html}"
    );
    assert!(
        !html.contains("title=\"Send\""),
        "Send is still on screen during a running turn, so a second \
         prompt can be queued into a session already answering: {html}"
    );

    let idle = render(chat());
    assert!(
        !idle.contains("dot-anim"),
        "an idle chat is drawing the typing indicator"
    );
}

/// The composer chip is the only place the model and its effort tier are
/// visible without opening a sheet, and both come off whatever the agent
/// happens to offer rather than off ids this app hard-codes. The mode is
/// a chip of its own beside it.
#[test]
fn the_composer_names_the_model_its_effort_and_the_mode() {
    let html = render_seeded(
        |ctx| {
            let mut config = ctx.chats.config_options;
            config.set(vec![
                model_option(),
                mode_option(),
                effort_option(&["off", "high"]),
            ]);
        },
        chat(),
    );
    assert!(
        html.contains("<span class=\"chip-model\">Claude Sonnet 5</span>"),
        "the chip shows the raw model id, or the word Session, instead of \
         the label the agent sent: {html}"
    );
    assert!(
        html.contains("<span class=\"chip-effort\">High</span>"),
        "the thinking effort is not on the chip, so the one setting that \
         changes what the next message costs is invisible: {html}"
    );
    assert!(
        html.contains("class=\"composer-chip action mode\"")
            && html.contains("<span class=\"chip-label\">Auto</span>"),
        "the mode chip is missing or unnamed, and mode is filtered out of \
         the settings sheet precisely because this chip is where it \
         lives: {html}"
    );
}

/// THE CHIP AND THE PICKER SAY THE SAME WORDS, in all three cases the
/// wire can produce — and it said different ones in two of them.
///
/// The fixture above is the fake's shape, where every mode carries a
/// label of its own, and that is exactly why nothing here could see
/// either fault. Real goose 1.46.0 names its mode options after their
/// values (`crates/goose-acp-client/src/types/config/tests.rs:55`), and it
/// reports values its own list does not enumerate.
#[test]
fn the_mode_chip_speaks_the_apps_words_whatever_the_wire_sent() {
    let mut named_after_its_value = mode_option();
    named_after_its_value.options = vec![
        choice("auto", "auto", Some("Automatically approve tool calls")),
        choice("approve", "approve", Some("Ask before every tool call")),
    ];
    assert_eq!(
        mode_chip_label(&named_after_its_value),
        "Auto",
        "the chip printed goose's own lowercase id while the picker row \
         under it read \"Auto\" — one value, two renderings, in the shape \
         the real server actually sends"
    );

    let mut off_the_list = mode_option();
    off_the_list.current_value = Some("smart_approve".to_owned());
    assert_eq!(
        mode_chip_label(&off_the_list),
        "Smart approve",
        "a mode set elsewhere — from config, or by another client — is \
         not in the option list goose sends, and the chip printed the \
         wire enum. `SettingRow::select` has always title-cased the same \
         fallback (`a_current_value_outside_the_choices_still_shows`)"
    );

    for missing in [None, Some(String::new()), Some("   ".to_owned())] {
        let mut unset = mode_option();
        unset.current_value = missing.clone();
        assert_eq!(
            mode_chip_label(&unset),
            "Mode",
            "with {missing:?} on the wire the chip has to name its own \
             control: hiding it would hide the picker with it, because \
             mode is filtered out of the settings sheet precisely because \
             this chip is where it lives"
        );
    }

    assert_eq!(
        mode_chip_label(&mode_option()),
        "Auto",
        "a backend that does send labels of its own must still get them \
         through unchanged"
    );
}

/// goose ships `thinking_effort` as a lone `off` whenever the session's
/// model cannot reason. "Claude Sonnet 5 Off" reads as something switched
/// off rather than as something the model never had, so a one-value
/// effort earns no chip — while the model name it rides on stays.
#[test]
fn an_effort_the_model_never_had_stays_off_the_chip() {
    let html = render_seeded(
        |ctx| {
            let mut config = ctx.chats.config_options;
            config.set(vec![model_option(), effort_option(&["off"])]);
        },
        chat(),
    );
    assert!(
        html.contains("<span class=\"chip-model\">Claude Sonnet 5</span>"),
        "the chip vanished entirely rather than dropping the effort: {html}"
    );
    assert!(
        !html.contains("chip-effort"),
        "a model that cannot reason is labelled \"Off\", which reads as a \
         setting somebody turned down: {html}"
    );
    assert!(
        !html.contains("class=\"composer-chip action mode\""),
        "a goose that sent no mode grew a mode chip with nothing behind \
         it: {html}"
    );
}

/// The percentage costs a chip in a row that has none to spare, so it
/// only appears once it is the most useful thing there. A chip that was
/// always on screen is what left the model name rendered in six pixels.
#[test]
fn the_context_readout_reaches_the_composer_only_when_the_window_is_nearly_full() {
    let crowded = render_seeded(
        |ctx| {
            let mut usage = ctx.chats.usage;
            usage.set(Some((190_000, 200_000)));
        },
        chat(),
    );
    assert!(
        crowded.contains("<span class=\"composer-chip warn\" title=\"Context used\">95%</span>"),
        "a window 95% full says nothing about it: {crowded}"
    );

    let roomy = render_seeded(
        |ctx| {
            let mut usage = ctx.chats.usage;
            usage.set(Some((20_000, 200_000)));
        },
        chat(),
    );
    assert!(
        !roomy.contains("composer-chip warn"),
        "the context chip is spending a slot in the composer row on \"10% \
         used\", which is not a fact anyone acts on: {roomy}"
    );
    assert!(
        roomy.contains("composer-chip action model"),
        "the usage that reached the context length row did not open the \
         settings chip: {roomy}"
    );
}

/// Nothing to report is nothing to open. A chat with no config, no turn
/// and no name would otherwise offer a sheet holding one dash.
#[test]
fn a_chat_with_nothing_to_report_offers_no_settings_chip() {
    let html = render(chat());
    assert!(
        !html.contains("composer-chip action model"),
        "the settings chip is on a composer whose sheet has no rows: {html}"
    );
    assert!(
        html.contains("class=\"composer-chip action attach\""),
        "the composer lost its attach button, so this test is passing on \
         an empty render: {html}"
    );
}

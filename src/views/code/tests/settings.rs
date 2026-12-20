use super::*;

// ------------------------------------------------ the chat settings sheet

/// The code tab's settings sheet, mounted exactly as `CodeChatView` mounts
/// it, so the rows under test are the rows the reader gets. The sheet's own
/// open/closed state is local to the chat view and no seed can reach it.
fn settings_sheet_probe() -> Element {
    let ctx = use_app_ctx();
    let models = (ctx.code_models)();
    let loading = (ctx.code_models_loading)();
    rsx! {
        SessionSettingsSheet {
            backend: "code agent",
            rows: code_setting_rows(&ctx, &models, loading),
            onchoose: move |_: (String, String)| {},
            onclose: move |()| {},
        }
    }
}

/// With no catalogue and no model recorded, all three rows have to state
/// what is unknown rather than showing blanks — and the effort and context
/// rows must give the SAME reason as each other, because they are missing
/// for the same one.
#[test]
fn a_settings_sheet_with_no_catalogue_states_what_it_does_not_know() {
    let html = render(settings_sheet_probe);
    assert!(
        html.contains("The chat server did not offer a model list."),
        "a settled empty catalogue is not a wait: {html:.400}"
    );
    assert!(
        html.contains("setting-value\">Default<"),
        "\"Default\" is the real value OpenCode records for a turn that \
             asked for no variant: {html:.400}"
    );
    assert!(
        html.contains("Thinking effort") && html.contains("Context length"),
        "all three rows are always present: {html:.400}"
    );
    assert!(
        html.contains("setting-value\">\u{2014}<"),
        "an unknown value is an em dash, not an empty span: {html:.400}"
    );
}

/// While the catalogue is in flight the same rows say so, which is a
/// different instruction from "this server has no list".
#[test]
fn a_settings_sheet_waiting_on_the_catalogue_says_it_is_waiting() {
    let html = render_seeded(
        |ctx| {
            let mut loading = ctx.code_models_loading;
            loading.set(true);
        },
        settings_sheet_probe,
    );
    assert!(
        html.contains("Available once the model list has loaded."),
        "a fetch in flight must not read as a server that cannot answer: {html:.400}"
    );
}

/// With a model recognised in the catalogue every row has a real answer:
/// its catalogue name, the tier the next turn will really ask for, and the
/// context window the model is fixed at.
#[test]
fn a_recognised_model_fills_in_all_three_rows() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code_models;
            models.set(vec![sonnet(), model("opencode", "kimi-k2", "Kimi K2")]);
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                model: Some("anthropic/claude-sonnet-4-5".to_owned()),
                effort: Some("high".to_owned()),
                ..CodeChatState::default()
            });
        },
        settings_sheet_probe,
    );
    assert!(
        html.contains("setting-value\">Claude Sonnet 4.5<"),
        "the catalogue name, not the bare reference: {html:.400}"
    );
    assert!(
        html.contains("setting-value\">High<"),
        "the tier is shown as UI copy rather than as the wire's own word: {html:.400}"
    );
    assert!(
        html.contains("setting-value\">200k tokens<"),
        "the context window is catalogue metadata and is reported, not \
             offered: {html:.400}"
    );
    assert!(
        html.contains(super::CODE_CONTEXT_NOTE),
        "and the row says why it is not a control ON THIS HALF — a note \
             that only said it was not one would be design rule 11 unmet \
             (#257): {html:.400}"
    );
    assert!(
        !html.contains("not in the chat server's catalogue"),
        "a model that IS in the catalogue was reported as missing from it"
    );
}

/// A model with no thinking-effort tiers says so. `OpenCode` returns no
/// variants at all for several whole model families, so this is a normal
/// answer and not a failure — and it must not borrow the wording for a
/// catalogue that could not be read.
#[test]
fn a_model_without_tiers_says_it_has_none() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code_models;
            let mut kimi = model("opencode", "kimi-k2", "Kimi K2");
            kimi.limit = ModelLimit { context: 128_000.0 };
            models.set(vec![kimi]);
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                model: Some("opencode/kimi-k2".to_owned()),
                ..CodeChatState::default()
            });
        },
        settings_sheet_probe,
    );
    assert!(
        html.contains("This model has no thinking-effort tiers."),
        "an empty variant list is a fact about the model, not a gap in the \
             catalogue: {html:.400}"
    );
    assert!(
        html.contains("setting-value\">128k tokens<"),
        "and the rest of the row still reports: {html:.400}"
    );
}

/// A chat running on a model the catalogue does not list is a real state —
/// the session record names it and `/config/providers` never mentioned it —
/// and the effort row is the one that has to explain why it can offer
/// nothing.
#[test]
fn a_model_outside_the_catalogue_is_named_as_such() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code_models;
            models.set(vec![sonnet()]);
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                model: Some("opencode/ghost-model".to_owned()),
                ..CodeChatState::default()
            });
        },
        settings_sheet_probe,
    );
    assert!(
        html.contains("This model is not in the chat server's catalogue."),
        "the reader is told the app cannot resolve what is running, rather \
             than being shown a blank: {html:.400}"
    );
    assert!(
        html.contains("setting-value\">Opencode/ghost-model<"),
        "and the row still names what the session record says is running: {html:.400}"
    );
}

/// The chip says "Default" and this row is where that gets explained: the
/// chat was created without a model, has never been prompted, and
/// `GET /config` could not be read either. Only reachable with the
/// catalogue in hand, which is what makes it a statement rather than a
/// guess.
#[test]
fn a_chat_with_no_model_named_explains_what_will_run() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code_models;
            models.set(vec![sonnet()]);
        },
        settings_sheet_probe,
    );
    assert!(
        html.contains("Running on the model this chat's container is configured with."),
        "the sheet has to account for a chip that says Default: {html:.400}"
    );
}

/// The withheld-models sentence outranks every other note on the Model row,
/// because it is the only one that says the list itself is short.
#[test]
fn the_withheld_sentence_outranks_the_other_model_notes() {
    let html = render_seeded(
        |ctx| {
            let mut repos = ctx.code_repos;
            repos.set(vec![repo("acme/infra", false)]);
            let mut models = ctx.code_models;
            models.set(vec![
                sonnet(),
                model("opencode", "big-pickle", "Big Pickle"),
            ]);
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                repo: "acme/infra".to_owned(),
                ..CodeChatState::default()
            });
        },
        settings_sheet_probe,
    );
    assert!(
        html.contains("1 free model is hidden"),
        "the sheet has to admit the list is short: {html:.400}"
    );
    assert!(
        !html.contains("Running on the model this chat's container is configured with."),
        "two notes on one row is how a row ends up with more explanation \
             than value"
    );
}

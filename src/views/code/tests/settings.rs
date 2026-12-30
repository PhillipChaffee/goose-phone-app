use super::*;

fn settings_sheet_probe() -> Element {
    let ctx = use_app_ctx();
    let models = (ctx.code.models)();
    let loading = (ctx.code.models_loading)();
    rsx! {
        SessionSettingsSheet {
            backend: "code agent",
            rows: code_setting_rows(&ctx, &models, loading),
            onchoose: move |_: (String, String)| {},
            onclose: move |()| {},
        }
    }
}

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

#[test]
fn a_settings_sheet_waiting_on_the_catalogue_says_it_is_waiting() {
    let html = render_seeded(
        |ctx| {
            let mut loading = ctx.code.models_loading;
            loading.set(true);
        },
        settings_sheet_probe,
    );
    assert!(
        html.contains("Available once the model list has loaded."),
        "a fetch in flight must not read as a server that cannot answer: {html:.400}"
    );
}

#[test]
fn a_recognised_model_fills_in_all_three_rows() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code.models;
            models.set(vec![sonnet(), model("opencode", "kimi-k2", "Kimi K2")]);
            let mut chat = ctx.code.chat;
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

#[test]
fn a_model_without_tiers_says_it_has_none() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code.models;
            let mut kimi = model("opencode", "kimi-k2", "Kimi K2");
            kimi.limit = ModelLimit { context: 128_000.0 };
            models.set(vec![kimi]);
            let mut chat = ctx.code.chat;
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

#[test]
fn a_model_outside_the_catalogue_is_named_as_such() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code.models;
            models.set(vec![sonnet()]);
            let mut chat = ctx.code.chat;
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

#[test]
fn a_chat_with_no_model_named_explains_what_will_run() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code.models;
            models.set(vec![sonnet()]);
        },
        settings_sheet_probe,
    );
    assert!(
        html.contains("Running on the model this chat's container is configured with."),
        "the sheet has to account for a chip that says Default: {html:.400}"
    );
}

#[test]
fn the_withheld_sentence_outranks_the_other_model_notes() {
    let html = render_seeded(
        |ctx| {
            let mut repos = ctx.code.repos;
            repos.set(vec![repo("acme/infra", false)]);
            let mut models = ctx.code.models;
            models.set(vec![
                sonnet(),
                model("opencode", "big-pickle", "Big Pickle"),
            ]);
            let mut chat = ctx.code.chat;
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

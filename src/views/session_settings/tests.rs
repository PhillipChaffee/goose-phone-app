use super::*;

#[test]
fn both_context_length_notes_lead_alike_and_then_say_their_own_why() {
    use crate::views::chat::GOOSE_CONTEXT_NOTE;
    use crate::views::code::CODE_CONTEXT_NOTE;

    const LEAD: &str = "Fixed by the model. ";

    for (note, half) in [(GOOSE_CONTEXT_NOTE, "goose"), (CODE_CONTEXT_NOTE, "code")] {
        assert!(
            note.starts_with(LEAD),
            "the {half} sheet's Context length note opens {note:?}, so the \
                 two sheets no longer speak in one voice — docs/design.md \
                 requires the pair to lead the same way"
        );
        let why = note.strip_prefix(LEAD).unwrap_or_default();
        assert!(
            why.len() > 20,
            "the {half} sheet's Context length note is the lead and \
                 nothing else, which tells the reader THAT the row is not a \
                 control and never why (design rule 11)"
        );
    }

    assert_ne!(
        GOOSE_CONTEXT_NOTE, CODE_CONTEXT_NOTE,
        "both halves give the same reason, and the reasons are different \
             facts: goose has no route for this at all, OpenCode has one and \
             declines it. One sentence over both is the state #257 was filed \
             about."
    );
    assert!(
        GOOSE_CONTEXT_NOTE.contains("upstream"),
        "the goose note no longer points at the only place this can \
             change — a fifth id on session/set_config_option: \
             {GOOSE_CONTEXT_NOTE:?}"
    );
    assert!(
        CODE_CONTEXT_NOTE.contains("restarts"),
        "the code note no longer names the cost that makes PATCH /config \
             not worth taking: {CODE_CONTEXT_NOTE:?}"
    );
    assert!(
        CODE_CONTEXT_NOTE.contains("ceiling"),
        "\"Context length\" is two questions — the model's own window, and \
             a ceiling the reader sets under it to bound cost — and the row \
             answers only the first. Saying which one it is answering is the \
             whole of what #289 could honestly ship: {CODE_CONTEXT_NOTE:?}"
    );
}

#[test]
fn one_value_is_a_fact_not_a_control() {
    let row = SettingRow::select(
        "thinking_effort",
        "Thinking effort",
        Some("off"),
        vec![SettingChoice::new("off", "Off")],
        Some("Only reasoning models take an effort.".to_owned()),
    );
    assert!(!row.is_control());
    assert_eq!(row.value, "Off");
}

#[test]
fn a_control_that_became_a_fact_says_why_it_is_stuck() {
    let bare = SettingRow::select(
        "thinking_effort",
        "Thinking effort",
        Some("off"),
        vec![SettingChoice::new("off", "Off")],
        None,
    );
    assert!(!bare.is_control());
    let note = bare.note.unwrap_or_default();
    assert!(
        note.contains("Nothing else is on offer"),
        "an empty note slot under a flat row is design rule 11 unmet: {note:?}"
    );

    let described = SettingRow::select(
        "thinking_effort",
        "Thinking effort",
        Some("off"),
        vec![SettingChoice::new("off", "Off")],
        Some("Controls reasoning effort for models that support extended thinking.".to_owned()),
    );
    let note = described.note.unwrap_or_default();
    assert!(
        note.starts_with("Controls reasoning effort") && note.contains("Nothing else is on offer"),
        "the backend's sentence is context for the reason, not a rival to \
             it — dropping either leaves half an answer: {note:?}"
    );
}

#[test]
fn a_row_that_can_still_be_chosen_between_is_left_alone() {
    let row = SettingRow::select(
        "mode",
        "Mode",
        Some("auto"),
        vec![
            SettingChoice::new("auto", "Auto"),
            SettingChoice::new("approve", "Manual approval"),
        ],
        Some("How much it asks first.".to_owned()),
    );
    assert_eq!(row.note.as_deref(), Some("How much it asks first."));
}

#[test]
fn an_empty_choice_list_is_not_described_as_one_value() {
    let row = SettingRow::select("model", "Model", Some("retired_model"), Vec::new(), None);
    let note = row.note.unwrap_or_default();
    assert!(
        !note.contains("one value"),
        "there were no values at all here: {note:?}"
    );
    assert!(note.contains("Nothing else is on offer"), "{note:?}");
}

#[test]
fn an_action_row_is_pressable_but_never_drills() {
    let row = SettingRow::action("title", "Title", "Deploy the thing");
    assert!(row.is_control());
    assert!(!row.drills());
    assert_eq!(row.value, "Deploy the thing");
}

#[test]
fn two_values_is_a_control() {
    let row = SettingRow::select(
        "mode",
        "Mode",
        Some("auto"),
        vec![
            SettingChoice::new("auto", "Auto"),
            SettingChoice::new("approve", "Manual approval"),
        ],
        None,
    );
    assert!(row.is_control());
    assert_eq!(row.value, "Auto");
}

#[test]
fn a_current_value_outside_the_choices_still_shows() {
    let row = SettingRow::select("model", "Model", Some("retired_model"), Vec::new(), None);
    assert_eq!(row.value, "Retired model");
}

#[test]
fn every_mode_icon_is_a_real_icon() {
    for mode in [
        "auto",
        "approve",
        "smart_approve",
        "chat",
        "build",
        "plan",
        "general",
        "explore",
        "",
        "something-upstream-invented",
    ] {
        let name = mode_icon(mode);
        assert!(
            crate::icons::path_for(name).is_some(),
            "mode {mode} asks for a missing icon: {name}"
        );
    }
}

#[test]
fn a_default_effort_is_not_worth_a_chip() {
    assert_eq!(chip_effort(None), None);
    assert_eq!(chip_effort(Some("")), None);
    assert_eq!(chip_effort(Some("   ")), None);
    assert_eq!(chip_effort(Some("default")), None);
}

#[test]
fn a_chosen_effort_reaches_the_chip_as_copy() {
    assert_eq!(chip_effort(Some("max")), Some("Max".to_owned()));
    assert_eq!(chip_effort(Some("xhigh")), Some("Xhigh".to_owned()));
    assert_eq!(chip_effort(Some("off")), Some("Off".to_owned()));
}

#[test]
fn every_tier_a_backend_serves_fits_the_chip() {
    assert_eq!(chip_effort(Some("medium")), Some("Med".to_owned()));
    assert_eq!(chip_effort(Some("minimal")), Some("Min".to_owned()));
    for tier in [
        "off", "low", "medium", "high", "max", "none", "minimal", "xhigh",
    ] {
        let shown = chip_effort(Some(tier)).unwrap_or_default();
        assert!(
            shown.chars().count() <= 5,
            "{tier} reaches the chip as {shown}"
        );
    }
}

#[test]
fn an_unknown_mode_falls_back_to_the_bolt() {
    assert_eq!(mode_icon("auto"), "bolt");
    assert_eq!(mode_icon("wander"), "bolt");
    assert_eq!(mode_icon("Plan"), "list");
    assert_eq!(mode_icon("smart_approve"), "shield-check");
}

#[test]
fn an_empty_description_is_not_a_note() {
    assert_eq!(
        SettingChoice::new("auto", "Auto")
            .with_note(Some("   ".to_owned()))
            .note,
        None
    );
    assert_eq!(
        SettingChoice::new("auto", "Auto").with_note(None).note,
        None
    );
}

#[test]
fn the_filter_folds_case_and_searches_the_note() {
    let choices = vec![
        SettingChoice::new("PhillipChaffee/personal-ai-setup", "personal-ai-setup")
            .with_note(Some("PhillipChaffee".to_owned())),
        SettingChoice::new("jaegertracing/artwork", "artwork")
            .with_note(Some("jaegertracing".to_owned())),
    ];
    let by_owner = matching(&choices, "JAEGER");
    assert_eq!(by_owner.len(), 1);
    assert_eq!(by_owner[0].label, "artwork");
    assert_eq!(matching(&choices, "SETUP").len(), 1);
    assert_eq!(
        matching(&choices, "").len(),
        2,
        "an empty needle matches all"
    );
    assert!(matching(&choices, "nothing-like-this").is_empty());
}

#[test]
fn only_a_label_that_is_its_own_id_gets_rewritten() {
    assert_eq!(choice_label("low", "low"), "Low");
    assert_eq!(
        choice_label("Claude Opus 5", "claude-opus-5"),
        "Claude Opus 5"
    );
    assert_eq!(choice_label("", "thinking_hard"), "Thinking hard");
}

fn catalogue() -> Vec<SettingChoice> {
    let mut out: Vec<String> = [
        "Hcompany/Holo3-35B-A3B",
        "MiniMaxAI/MiniMax-M1-40k",
        "MiniMaxAI/MiniMax-M1-80k",
        "MiniMaxAI/MiniMax-M2",
        "MiniMaxAI/MiniMax-M2.5-FP4",
        "MiniMaxAI/MiniMax-M2.7",
        "MiniMaxAI/MiniMax-M3",
        "NousResearch/Nous-Hermes-2-Mixtral-8x7B-DPO",
        "Prism-ML/Ternary-Bonsai-27B",
        "Qwen/QwQ-32B",
        "Qwen/Qwen2-1.5B-Instruct",
    ]
    .map(str::to_owned)
    .into();
    for n in 0..(40 - out.len()) {
        out.push(format!("meta-llama/Llama-4-{n}B"));
    }
    out.into_iter()
        .map(|id| SettingChoice::new(id.clone(), id))
        .collect()
}

fn model_sheet() -> Element {
    rsx! {
        SessionSettingsSheet {
            backend: "goose",
            rows: vec![SettingRow::select(
                "model",
                "Model",
                Some("Qwen/QwQ-32B"),
                catalogue(),
                None,
            )],
            onchoose: move |_: (String, String)| {},
            onclose: move |()| {},
        }
    }
}

fn mode_sheet() -> Element {
    rsx! {
        SessionSettingsSheet {
            backend: "goose",
            rows: vec![SettingRow::select(
                "mode",
                "Mode",
                Some("auto"),
                vec![
                    SettingChoice::new("auto", "Auto"),
                    SettingChoice::new("approve", "Manual approval"),
                ],
                None,
            )],
            onchoose: move |_: (String, String)| {},
            onclose: move |()| {},
        }
    }
}

#[test]
fn drilling_into_a_long_row_gets_the_field_the_picker_already_had() {
    let _guard = crate::views::press::alone();
    let mut screen = crate::views::press::Pressable::mount(|_| {}, model_sheet);
    assert!(
        !screen.markup().contains("sheet-search"),
        "the row list itself is short and must not carry a field: {:.400}",
        screen.markup()
    );

    screen.press("Model");
    let opened = screen.markup();
    assert!(
        opened.contains("sheet-search"),
        "a forty-model list drilled into from the settings sheet still \
             has no way to type: {opened:.600}"
    );
    assert!(
        opened.contains("MiniMaxAI/MiniMax-M2.7") && opened.contains("Qwen/QwQ-32B"),
        "the unfiltered list is the whole catalogue: {opened:.600}"
    );

    screen.type_into("placeholder=\"Search\"", "m2.7");
    let filtered = screen.markup();
    assert!(
        filtered.contains("MiniMaxAI/MiniMax-M2.7"),
        "the needle from the issue finds its model: {filtered:.600}"
    );
    assert!(
        !filtered.contains("Qwen/QwQ-32B"),
        "a row the needle does not match is still on screen, so the field \
             narrows nothing: {filtered:.600}"
    );
    assert!(
        filtered.contains("sheet-search"),
        "the field that narrowed the list took itself away with it: \
             {filtered:.600}"
    );
}

#[test]
fn a_short_drill_down_is_left_alone() {
    let _guard = crate::views::press::alone();
    let mut screen = crate::views::press::Pressable::mount(|_| {}, mode_sheet);
    screen.press("Mode");
    let opened = screen.markup();
    assert!(
        opened.contains("Manual approval"),
        "the drill-down opened: {opened:.400}"
    );
    assert!(
        !opened.contains("sheet-search"),
        "a two-item list got a filter, which is a control that does \
             nothing: {opened:.400}"
    );
}

#[test]
fn a_needle_that_matches_nothing_blames_the_needle() {
    let _guard = crate::views::press::alone();
    let mut screen = crate::views::press::Pressable::mount(|_| {}, model_sheet);
    screen.press("Model");
    screen.type_into("placeholder=\"Search\"", "gpt-5");
    let empty = screen.markup();
    assert!(
        empty.contains("Nothing matches"),
        "an unmatched needle says so: {empty:.400}"
    );
    assert!(
        !empty.contains("MiniMaxAI"),
        "nothing survived the needle: {empty:.400}"
    );
}

#[test]
fn backing_out_of_a_drill_down_forgets_what_was_typed() {
    let _guard = crate::views::press::alone();
    let mut screen = crate::views::press::Pressable::mount(|_| {}, model_sheet);
    screen.press("Model");
    screen.type_into("placeholder=\"Search\"", "m2.7");
    screen.press("title=\"Back\"");
    assert!(
        !screen.markup().contains("sheet-search"),
        "Back returned to the row list: {:.400}",
        screen.markup()
    );

    screen.press("Model");
    let again = screen.markup();
    assert!(
        again.contains("Qwen/QwQ-32B"),
        "the row reopened still filtered by the last row's needle: \
             {again:.600}"
    );
}

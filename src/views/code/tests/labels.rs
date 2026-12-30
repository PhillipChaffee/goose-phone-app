use super::*;

#[test]
fn the_reviewed_tooltip_names_the_gesture_the_reader_can_actually_make() {
    let mobile = DIFF_SEEN_TITLE;
    assert!(
        mobile.contains("tap") && !mobile.contains("click"),
        "the phone's reviewed tooltip is {mobile:?}"
    );
}

#[test]
fn a_code_chat_says_where_it_is_the_way_its_header_does() {
    assert_eq!(chat_where("", ""), None);
    assert_eq!(chat_where("", "goose/x"), None, "no repo, no sentence");
    assert_eq!(chat_where("acme/w", ""), Some("acme/w".to_owned()));
    assert_eq!(
        chat_where("acme/w", "goose/x"),
        Some("acme/w \u{b7} goose/x".to_owned()),
    );
}

#[test]
fn only_agents_a_session_can_run_on_are_offered() {
    let agents = [
        agent("build", AgentMode::Primary, Some("Full tool access.")),
        agent("reviewer", AgentMode::Subagent, Some("Reviews a diff.")),
        agent("general", AgentMode::All, None),
    ];
    let choices = agent_choices(&agents);
    let values: Vec<&str> = choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(values, ["build", "general"]);
    assert_eq!(choices[0].label, "Build");
    assert_eq!(choices[0].note.as_deref(), Some("Full tool access."));
    assert_eq!(choices[0].icon.as_deref(), Some("wrench"));
    assert_eq!(choices[1].note, None);
}

#[test]
fn the_mode_chip_always_names_an_agent() {
    assert_eq!(code_mode_label(None), "Build");
    assert_eq!(code_mode_label(Some("plan")), "Plan");
    let custom = code_mode_label(Some("accept-edits"));
    assert!(!custom.is_empty());
    assert_ne!(custom, "Mode", "the chip must never name the control");
}

#[test]
fn the_mode_chip_never_wears_the_generic_mark() {
    assert_eq!(mode_icon(DEFAULT_AGENT), "wrench");
}

#[test]
fn two_providers_offering_one_name_get_told_apart() {
    let a = model("anthropic", "claude-sonnet-4-5", "Claude Sonnet 4.5");
    let b = model("opencode", "claude-sonnet-4-5", "Claude Sonnet 4.5");
    let choices = model_choices(&[&a, &b]);
    let labels: Vec<&str> = choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(
        labels,
        ["anthropic/claude-sonnet-4-5", "opencode/claude-sonnet-4-5"],
        "identical names must fall back to the full reference"
    );
    assert!(
        choices.iter().all(|c| c.note.is_none()),
        "the provider is said once per row, and the label already said it"
    );
}

#[test]
fn one_name_on_two_ids_is_ambiguous_too() {
    let a = model("opencode", "sonnet-4-5", "Claude Sonnet 4.5");
    let b = model("opencode", "sonnet-4-5-thinking", "Claude Sonnet 4.5");
    let labels: Vec<String> = model_choices(&[&a, &b])
        .into_iter()
        .map(|c| c.label)
        .collect();
    assert_eq!(
        labels,
        ["opencode/sonnet-4-5", "opencode/sonnet-4-5-thinking"]
    );
}

#[test]
fn distinct_names_are_left_alone_and_still_say_whose_they_are() {
    let a = model("anthropic", "claude-opus-4-1", "Claude Opus 4.1");
    let b = model("opencode", "claude-sonnet-4-5", "Claude Sonnet 4.5");
    let choices = model_choices(&[&a, &b]);
    let labels: Vec<&str> = choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Claude Opus 4.1", "Claude Sonnet 4.5"]);
    let notes: Vec<Option<&str>> = choices.iter().map(|c| c.note.as_deref()).collect();
    assert_eq!(
        notes,
        [Some("anthropic"), Some("opencode")],
        "a catalogue with more than one provider says whose each model is"
    );
}

#[test]
fn a_lone_provider_is_not_printed_under_every_model() {
    let a = model("opencode", "claude-sonnet-4-5", "Claude Sonnet 4.5");
    let b = model("opencode", "claude-opus-4-1", "Claude Opus 4.1");
    let c = model("opencode", "minimax-m2.7", "MiniMax M2.7");
    let choices = model_choices(&[&a, &b, &c]);
    assert!(
        choices.iter().all(|c| c.note.is_none()),
        "one provider answers nothing, so it is not said: {:?}",
        choices.iter().map(|c| c.note.clone()).collect::<Vec<_>>()
    );
    assert_eq!(
        choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
        ["Claude Sonnet 4.5", "Claude Opus 4.1", "MiniMax M2.7"]
    );
}

#[test]
fn a_provider_that_labels_its_build_differently_is_still_told_apart() {
    let a = model("togetherai", "qwen3-coder", "Qwen3 Coder");
    let b = model("zen", "qwen3-coder", "Qwen 3 Coder");
    let choices = model_choices(&[&a, &b]);
    assert_eq!(
        choices
            .iter()
            .map(|c| (c.label.as_str(), c.note.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("Qwen3 Coder", Some("togetherai")),
            ("Qwen 3 Coder", Some("zen")),
        ],
        "neither name collides, so the collide-only rule left both rows \
             silent about the one thing that differs"
    );
}

#[test]
fn the_chip_falls_back_to_the_bare_id() {
    assert_eq!(code_chip_label(None, &[]), "Default");
    assert_eq!(
        code_chip_label(Some("opencode/deepseek-v4-flash"), &[]),
        "deepseek-v4-flash"
    );
    let known = model("opencode", "deepseek-v4-flash", "DeepSeek V4 Flash");
    assert_eq!(
        code_chip_label(Some("opencode/deepseek-v4-flash"), &[known]),
        "DeepSeek V4 Flash"
    );
}

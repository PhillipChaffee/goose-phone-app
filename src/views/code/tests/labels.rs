use super::*;

/// Both arms of the reviewed tooltip, which is the whole point of taking
/// the `Shell` rather than reading `Shell::CURRENT` inside the function:
/// this host is always [`Shell::Desktop`], so an ambient read would leave
/// the phone's arm asserted by nothing. #161's last site.
///
/// The gesture word is what is asserted, not the whole sentence — a
/// rewrite of the copy is allowed, a tooltip that tells a pointer to tap
/// is not.
#[test]
fn the_reviewed_tooltip_names_the_gesture_the_reader_can_actually_make() {
    let mobile = diff_seen_title(Shell::Mobile);
    let desktop = diff_seen_title(Shell::Desktop);
    assert!(
        mobile.contains("tap") && !mobile.contains("click"),
        "the phone's reviewed tooltip is {mobile:?}"
    );
    assert!(
        desktop.contains("click") && !desktop.contains("tap"),
        "a `title` is a hover tooltip, so the desktop is the only shell \
             that ever reads this one — and it is {desktop:?}"
    );
}

/// The sentence the window's bar puts beside a code chat's title, which
/// the header below it builds out of three rsx nodes instead. Written
/// twice because collapsing those three into one interpolation would
/// change the phone's DOM (see [`super::chat_where`]), so the shape of the
/// two is all a test can hold — and the empty cases are where they would
/// drift.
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

/// A subagent is invoked by another agent, never chosen by a person —
/// offering one would put the chat on an agent that cannot hold it.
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

/// A chat is always running as *some* agent — `OpenCode` has no "no agent"
/// state — so the chip always names one. Before any list has landed it
/// says `Build`, which is not a guess: the prompt body carries no `agent`
/// field until there is a resolved name to put in it, and a turn that
/// names none runs as `build`.
#[test]
fn the_mode_chip_always_names_an_agent() {
    assert_eq!(code_mode_label(None), "Build");
    assert_eq!(code_mode_label(Some("plan")), "Plan");
    let custom = code_mode_label(Some("accept-edits"));
    assert!(!custom.is_empty());
    assert_ne!(custom, "Mode", "the chip must never name the control");
}

/// A rename of the default must not silently drop the chip back to the
/// generic bolt: `Build` is a mode that edits, and the wrench is what says
/// so beside the word.
#[test]
fn the_mode_chip_never_wears_the_generic_mark() {
    assert_eq!(mode_icon(DEFAULT_AGENT), "wrench");
}

/// The same display name from two providers is the case the label test
/// exists for: one is the vendor direct, the other a proxy, and which one
/// runs decides who sees the code.
///
/// The label carries the provider here, so the note must not: one row
/// reading "opencode/claude-sonnet-4-5" over "opencode" is the same word
/// stacked on itself.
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

/// Two different models that merely share a name are also ambiguous.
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

/// Distinct names stay readable — the fallback is for collisions only.
///
/// **And the provider is under each of them (#282).** The owner's question
/// was "I can't choose between Zen and Together AI", and under the old rule
/// two providers were told apart only when their names collided EXACTLY:
/// these two rows differ in who runs them and in nothing a reader could
/// see, which is the case a name collision never catches.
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

/// The case the fake produces and the case a single-key deployment
/// produces: one provider, and its name under every row would be a column
/// of the same word standing where the distinguishing fact belongs.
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

/// The case the old rule could never catch, and the one the owner hit:
/// two providers serving ONE model under labels that differ by a space.
/// No name collides, so nothing fell back to a reference, and the sheet
/// drew two rows that looked like two models and routed to two companies.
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

/// The chip names the model before the catalogue has loaded, and after a
/// model the catalogue does not list. With no model known at all it states
/// what will happen — the container's own default runs — rather than
/// naming the control.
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

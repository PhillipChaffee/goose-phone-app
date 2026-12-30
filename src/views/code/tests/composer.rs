use super::*;

#[test]
fn the_new_session_pills_name_real_icons() {
    assert!(crate::icons::path_for("repo").is_some());
    assert!(crate::icons::path_for("git-branch").is_some());
}

#[test]
fn the_placeholder_names_whatever_is_settled() {
    assert_eq!(compose_placeholder("", None), "Start a task…");
    assert_eq!(
        compose_placeholder("personal-ai-setup", None),
        "Start a task in personal-ai-setup…"
    );
    assert_eq!(
        compose_placeholder("personal-ai-setup", Some("main")),
        "Start a task in personal-ai-setup on branch main…"
    );
}

#[test]
fn the_repo_pill_drops_the_owner() {
    assert_eq!(
        repo_chip_label("PhillipChaffee/personal-ai-setup"),
        "personal-ai-setup"
    );
    assert_eq!(repo_chip_label("testrepo"), "testrepo");
    assert_eq!(repo_chip_label("owner/"), "owner/", "never an empty pill");
}

#[test]
fn the_branch_pill_states_the_default_as_a_value() {
    assert_eq!(branch_chip_label(None), "Default");
    assert_eq!(branch_chip_label(Some("")), "Default");
    assert_eq!(branch_chip_label(Some("release/2.x")), "release/2.x");
}

#[test]
fn the_new_model_pill_says_what_is_settled() {
    assert_eq!(new_model_label(None, &[]), "Model");
    assert_eq!(new_model_label(Some(""), &[]), "Default");
    let known = model("opencode", "deepseek-v4-flash", "DeepSeek V4 Flash");
    assert_eq!(
        new_model_label(Some("opencode/deepseek-v4-flash"), &[known]),
        "DeepSeek V4 Flash"
    );
}

#[test]
fn a_session_cannot_start_without_a_model() {
    assert!(!can_start("repo", None, "do the thing"));
    assert!(!can_start("", Some("opencode/x"), "do the thing"));
    assert!(!can_start("repo", Some("opencode/x"), "   "));
    assert!(can_start("repo", Some("opencode/x"), "do the thing"));
    assert!(can_start("repo", Some(""), "do the thing"));
}

#[test]
fn a_repo_row_carries_its_owner_and_its_flag() {
    let rows = repo_choices(&[
        repo("PhillipChaffee/personal-ai-setup", false),
        repo("scratch", true),
    ]);
    assert_eq!(rows[0].label, "personal-ai-setup");
    assert_eq!(rows[0].value, "PhillipChaffee/personal-ai-setup");
    assert_eq!(rows[0].note.as_deref(), Some("PhillipChaffee"));
    assert_eq!(rows[1].note.as_deref(), Some("public throwaway"));
}

#[test]
fn the_default_branch_is_listed_once_and_marked() {
    let list = BranchList {
        repo: "r".to_owned(),
        default: Some("main".to_owned()),
        names: vec!["main".to_owned(), "release/2.x".to_owned()],
        truncated: false,
        status: crate::code::catalogue::PickerStatus::Loaded,
    };
    let rows = branch_choices(&list);
    let values: Vec<&str> = rows.iter().map(|r| r.value.as_str()).collect();
    assert_eq!(values, ["main", "release/2.x"]);
    assert_eq!(rows[0].note.as_deref(), Some("Default"));
    assert_eq!(rows[1].note, None);
}

#[test]
fn a_branch_list_with_no_default_still_lists() {
    let list = BranchList {
        repo: "r".to_owned(),
        default: None,
        names: vec!["main".to_owned()],
        truncated: false,
        status: crate::code::catalogue::PickerStatus::Loaded,
    };
    assert_eq!(branch_choices(&list).len(), 1);
}

#[test]
fn an_empty_catalogue_still_offers_a_choice() {
    let (rows, withheld) = model_sheet_choices(&[], false, false);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].value, "",
        "the empty reference is the manager's default"
    );
    assert!(rows[0].note.is_some(), "and it says who picks it");
    assert_eq!(withheld, 0);
}

#[test]
fn free_models_reach_a_throwaway_and_nothing_else() {
    let catalogue = [
        model("opencode", "deepseek-v4-flash", "DeepSeek V4 Flash"),
        model("opencode", "big-pickle", "Big Pickle"),
    ];
    let (private, withheld) = model_sheet_choices(&catalogue, false, false);
    assert_eq!(private.len(), 1);
    assert_eq!(private[0].label, "DeepSeek V4 Flash");
    assert_eq!(withheld, 1);

    let (throwaway, none_held) = model_sheet_choices(&catalogue, true, false);
    assert_eq!(throwaway.len(), 2);
    assert_eq!(none_held, 0);
}

#[test]
fn a_catalogue_in_flight_offers_nothing_yet() {
    let (rows, withheld) = model_sheet_choices(&[], false, true);
    assert!(rows.is_empty(), "the default is not offered while loading");
    assert_eq!(withheld, 0);
    assert_eq!(model_sheet_choices(&[], false, false).0.len(), 1);
}

#[test]
fn the_new_session_mode_chip_agrees_with_its_picker() {
    let list = [
        agent("general", AgentMode::Subagent, None),
        agent("plan", AgentMode::Primary, None),
        agent("review", AgentMode::Primary, None),
    ];
    let resolved = resolve_agent(None, &list);
    assert_eq!(resolved, Some("plan"), "no build on this server");
    assert_eq!(code_mode_label(resolved), "Plan");
    let rows = agent_choices(&list);
    assert!(
        rows.iter().any(|r| r.value == "plan"),
        "the ticked row is one the picker really offers"
    );
    assert!(
        !rows.iter().any(|r| r.value == DEFAULT_AGENT),
        "and the chip must not have named one it does not"
    );
}

#[test]
fn a_missing_catalogue_says_which_kind_of_missing_it_is() {
    assert_eq!(
        unknown_model_note(&[], true, false),
        "Available once the model list has loaded."
    );
    assert_eq!(
        unknown_model_note(&[], false, false),
        "The chat server did not offer a model list."
    );
    let known = [model("opencode", "sonnet", "Sonnet")];
    assert_eq!(
        unknown_model_note(&known, false, true),
        "This model is not in the chat server's catalogue."
    );
    assert_eq!(
        unknown_model_note(&known, false, false),
        "Pick a model above and this follows from it."
    );
}

#[test]
fn withheld_models_are_counted_in_english_or_not_mentioned() {
    assert_eq!(withheld_note(0), None);
    assert_eq!(
        withheld_note(1).as_deref(),
        Some(
            "1 free model is hidden \u{2014} they train on their input, and \
                 this repo is not a public throwaway."
        )
    );
    assert_eq!(
        withheld_note(3).as_deref(),
        Some(
            "3 free models are hidden \u{2014} they train on their input, and \
                 this repo is not a public throwaway."
        )
    );
}

#[test]
fn a_private_repo_is_offered_only_the_models_that_do_not_train() {
    let catalogue = [
        model("opencode", "claude-sonnet-4-5", "Claude Sonnet 4.5"),
        model("opencode", "big-pickle", "Big Pickle"),
        model("opencode", "grok-code-free", "Grok Code Free"),
    ];
    let (offered, withheld) = offered_models(&catalogue, false);
    assert_eq!(withheld, 2);
    let ids: Vec<&str> = offered.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        ids,
        ["claude-sonnet-4-5"],
        "both the named free model and the one caught by the `free` \
             substring net have to go"
    );

    let (everything, none_held) = offered_models(&catalogue, true);
    assert_eq!(everything.len(), 3, "a throwaway repo sees the lot");
    assert_eq!(none_held, 0);
}

const DEFAULT_LABEL: &str = "Build";

#[test]
fn a_new_session_starts_with_no_agent_chosen() {
    assert_eq!(initial_mode(), None);
    assert_eq!(code_mode_label(initial_mode().as_deref()), DEFAULT_LABEL);
}

fn moved_to_a_private_repo() -> Element {
    let ctx = use_app_ctx();
    let repo = use_signal(|| "PhillipChaffee/scratch".to_owned());
    let branch = use_signal(|| Some("release/2.x".to_owned()));
    let model = use_signal(|| Some("opencode/big-pickle".to_owned()));
    choose_repo(&ctx, "acme/infra", repo, branch, model);
    let (name, base, chosen) = (repo(), branch(), model());
    rsx! { span { class: "probe", "{name}|{base:?}|{chosen:?}" } }
}

fn moved_to_a_throwaway_repo() -> Element {
    let ctx = use_app_ctx();
    let repo = use_signal(|| "acme/infra".to_owned());
    let branch = use_signal(|| Some("release/2.x".to_owned()));
    let model = use_signal(|| Some("opencode/big-pickle".to_owned()));
    choose_repo(&ctx, "PhillipChaffee/scratch", repo, branch, model);
    let (name, base, chosen) = (repo(), branch(), model());
    rsx! { span { class: "probe", "{name}|{base:?}|{chosen:?}" } }
}

fn moved_to_the_repo_it_is_already_on() -> Element {
    let ctx = use_app_ctx();
    let repo = use_signal(|| "acme/infra".to_owned());
    let branch = use_signal(|| Some("release/2.x".to_owned()));
    let model = use_signal(|| Some("opencode/big-pickle".to_owned()));
    choose_repo(&ctx, "acme/infra", repo, branch, model);
    let (name, base, chosen) = (repo(), branch(), model());
    rsx! { span { class: "probe", "{name}|{base:?}|{chosen:?}" } }
}

fn seed_two_repos(ctx: &AppCtx) {
    let mut repos = ctx.code.repos;
    repos.set(vec![
        repo("acme/infra", false),
        repo("PhillipChaffee/scratch", true),
    ]);
}

#[test]
fn moving_a_draft_to_a_private_repo_clears_a_model_that_trains() {
    let html = render_seeded(seed_two_repos, moved_to_a_private_repo);
    assert!(
        html.contains("probe\">acme/infra|None|None<"),
        "the repo moved, its branch went with it, and the free model was \
             cleared: {html:.400}"
    );

    let toast = render_seeded(seed_two_repos, moved_to_a_private_repo_toast);
    assert!(
        toast.contains("That model trains on its input"),
        "a pill that empties itself without saying why is the app changing \
             a decision behind your back: {toast:.400}"
    );
}

fn moved_to_a_private_repo_toast() -> Element {
    let ctx = use_app_ctx();
    let repo = use_signal(|| "PhillipChaffee/scratch".to_owned());
    let branch = use_signal(|| Some("release/2.x".to_owned()));
    let model = use_signal(|| Some("opencode/big-pickle".to_owned()));
    choose_repo(&ctx, "acme/infra", repo, branch, model);
    let said = ctx.toast.peek().clone().unwrap_or_default();
    rsx! { span { class: "probe", "{said}" } }
}

#[test]
fn moving_a_draft_to_a_throwaway_keeps_the_model_and_still_drops_the_branch() {
    let html = render_seeded(seed_two_repos, moved_to_a_throwaway_repo);
    assert!(
        html.contains("probe\">PhillipChaffee/scratch|None|Some(\"opencode/big-pickle\")<"),
        "a public throwaway is exactly where a model that trains on its \
             input is allowed: {html:.400}"
    );
}

#[test]
fn choosing_the_repo_already_selected_throws_nothing_away() {
    let html = render_seeded(seed_two_repos, moved_to_the_repo_it_is_already_on);
    assert!(
        html.contains("probe\">acme/infra|Some(\"release/2.x\")|Some(\"opencode/big-pickle\")<"),
        "a no-op move cleared the branch and the model: {html:.400}"
    );
}

#[test]
fn a_repo_with_nothing_to_add_carries_no_note() {
    let rows = repo_choices(&[repo("testrepo", false)]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].label, "testrepo");
    assert_eq!(rows[0].note, None);
}

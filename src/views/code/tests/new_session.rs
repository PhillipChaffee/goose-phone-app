use super::*;

#[test]
fn the_new_screen_settles_a_repo_and_a_branch_before_anything_is_tapped() {
    let html = render_seeded(
        |ctx| {
            seed_repos(ctx);
            let mut branches = ctx.code.branches;
            branches.set(BranchList {
                repo: "PhillipChaffee/personal-ai-setup".to_owned(),
                default: Some("main".to_owned()),
                names: vec!["main".to_owned(), "release/2.x".to_owned()],
                truncated: false,
                status: crate::code::catalogue::PickerStatus::Loaded,
            });
        },
        || rsx! { NewCodeChatView {} },
    );
    assert!(
        html.contains("Start a task in PhillipChaffee/personal-ai-setup on branch main\u{2026}"),
        "the first allowlisted repo and its default branch are what the \
             sentence is built from: {html:.400}"
    );
    assert!(
        html.contains("chip-name\">personal-ai-setup<"),
        "the repo pill drops the owner the placeholder above spells out: {html:.400}"
    );
    assert!(
        html.contains("chip-name\">main<"),
        "the branch pill says the resolved default rather than the word \
             \"Default\": {html:.400}"
    );
    assert!(
        html.contains("composer-chip action model needed"),
        "the one pill still holding the session back wears the dot, because \
             a disabled send button says nothing about which of three it is: {html:.400}"
    );
    assert!(
        html.contains("chip-model\">Model<"),
        "and it is the one place a chip may name its own control: {html:.400}"
    );
}

#[test]
fn the_new_screens_mode_pill_names_an_agent_the_server_really_has() {
    let html = render_seeded(
        |ctx| {
            seed_repos(ctx);
            let mut agents = ctx.code.agents;
            agents.set(vec![
                agent("plan", AgentMode::Primary, None),
                agent("review", AgentMode::Primary, None),
            ]);
        },
        || rsx! { NewCodeChatView {} },
    );
    assert!(
        html.contains("chip-label\">Plan<"),
        "the pill has to name the first primary agent this server offers: {html:.400}"
    );
    assert!(
        !html.contains("chip-label\">Build<"),
        "the pill named an agent the picker beside it cannot offer"
    );
}

fn new_sheet(pill: Option<NewPill>, repo: &str) -> NewSheet {
    let repo = repo.to_owned();
    NewSheet {
        sheet: use_signal(move || pill),
        repo: use_signal(move || repo),
        branch: use_signal(|| None),
        model: use_signal(|| None),
        agent: use_signal(|| None),
    }
}

fn repo_sheet_probe() -> Element {
    let ctx = use_app_ctx();
    let sheet = new_sheet(Some(NewPill::Repo), "PhillipChaffee/personal-ai-setup");
    let repos = (ctx.code.repos)();
    let branches = BranchList::default();
    new_session_sheet(
        &ctx,
        sheet,
        &NewLists {
            repos: &repos,
            models: &[],
            agents: &[],
            branches: &branches,
        },
        false,
        false,
    )
}

fn branch_sheet_probe() -> Element {
    let ctx = use_app_ctx();
    let sheet = new_sheet(Some(NewPill::Branch), "acme/infra");
    let branches = (ctx.code.branches)();
    new_session_sheet(
        &ctx,
        sheet,
        &NewLists {
            repos: &[],
            models: &[],
            agents: &[],
            branches: &branches,
        },
        false,
        false,
    )
}

fn model_sheet_probe() -> Element {
    let ctx = use_app_ctx();
    let sheet = new_sheet(Some(NewPill::Model), "acme/infra");
    let models = (ctx.code.models)();
    let loading = (ctx.code.models_loading)();
    let branches = BranchList::default();
    new_session_sheet(
        &ctx,
        sheet,
        &NewLists {
            repos: &[],
            models: &models,
            agents: &[],
            branches: &branches,
        },
        loading,
        false,
    )
}

fn mode_sheet_probe() -> Element {
    let ctx = use_app_ctx();
    let sheet = new_sheet(Some(NewPill::Mode), "acme/infra");
    let agents = (ctx.code.agents)();
    let loading = (ctx.code.agents_loading)();
    let branches = BranchList::default();
    new_session_sheet(
        &ctx,
        sheet,
        &NewLists {
            repos: &[],
            models: &[],
            agents: &agents,
            branches: &branches,
        },
        false,
        loading,
    )
}

fn closed_sheet_probe() -> Element {
    let ctx = use_app_ctx();
    let sheet = new_sheet(None, "acme/infra");
    let branches = BranchList::default();
    new_session_sheet(
        &ctx,
        sheet,
        &NewLists {
            repos: &[],
            models: &[],
            agents: &[],
            branches: &branches,
        },
        false,
        false,
    )
}

#[test]
fn no_pill_open_means_no_sheet_at_all() {
    assert_eq!(render(closed_sheet_probe), "");
}

#[test]
fn the_repo_sheet_counts_the_allowlist_and_states_each_owner() {
    let html = render_seeded(seed_repos, repo_sheet_probe);
    assert!(
        html.contains("Repositories (2)"),
        "the title carries the count: {html:.400}"
    );
    assert!(
        html.contains("from the brain's allowlist"),
        "whose list this is, said in place of \"applies from your next \
             message\" — there is no next message on this screen: {html:.400}"
    );
    assert!(
        html.contains(">personal-ai-setup<") && html.contains(">PhillipChaffee<"),
        "the bare name with the owner under it: {html:.400}"
    );
    assert!(
        html.contains("PhillipChaffee \u{b7} public throwaway"),
        "the one flag this app acts on is stated on the row it decides the \
             model list for: {html:.400}"
    );
}

#[test]
fn a_truncated_branch_list_says_it_is_truncated() {
    let html = render_seeded(
        |ctx| {
            let mut branches = ctx.code.branches;
            branches.set(BranchList {
                repo: "acme/infra".to_owned(),
                default: Some("main".to_owned()),
                names: vec!["main".to_owned(), "release/2.x".to_owned()],
                truncated: true,
                status: crate::code::catalogue::PickerStatus::Loaded,
            });
        },
        branch_sheet_probe,
    );
    assert!(
        html.contains("Choose base branch"),
        "the branch pill's sheet: {html:.400}"
    );
    assert!(
        html.contains(
            "2 branches \u{2014} this repo has more than the manager will \
                 read, so one that is missing here may still exist."
        ),
        "a short list that looks complete is worse than no list: {html:.400}"
    );
    assert!(
        html.contains(">release/2.x<"),
        "the tail of the list is still offered: {html:.400}"
    );
}

#[test]
fn an_empty_branch_sheet_tells_a_wait_from_a_dead_end() {
    let inflight = render_seeded(
        |ctx| {
            let mut branches = ctx.code.branches;
            branches.set(BranchList {
                repo: "acme/infra".to_owned(),
                status: crate::code::catalogue::PickerStatus::Loading,
                ..BranchList::default()
            });
        },
        branch_sheet_probe,
    );
    assert!(
        inflight.contains("Asking GitHub for this repo's branches\u{2026}"),
        "a fetch in flight reads as a wait: {inflight:.400}"
    );

    let settled = render_seeded(
        |ctx| {
            let mut branches = ctx.code.branches;
            branches.set(BranchList {
                repo: "acme/infra".to_owned(),
                status: crate::code::catalogue::PickerStatus::Unsupported,
                ..BranchList::default()
            });
        },
        branch_sheet_probe,
    );
    assert!(
        settled.contains(
            "This manager cannot list branches \u{2014} the session starts \
                 on the repo's default."
        ),
        "and a settled empty list says what happens instead: {settled:.400}"
    );
}

#[test]
fn a_model_sheet_in_flight_offers_nothing_and_says_why() {
    let html = render_seeded(
        |ctx| {
            let mut loading = ctx.code.models_loading;
            loading.set(true);
        },
        model_sheet_probe,
    );
    assert!(
        html.contains("Asking a session's container for its model catalogue\u{2026}"),
        "the sheet has to account for its own empty list: {html:.400}"
    );
    assert!(
        !html.contains("The server's default model"),
        "the escape hatch must not be offered while the catalogue is still \
             coming"
    );
}

#[test]
fn a_catalogue_a_private_repo_may_not_see_names_the_way_out() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code.models;
            models.set(vec![
                model("opencode", "big-pickle", "Big Pickle"),
                model("opencode", "grok-code-free", "Grok Code Free"),
            ]);
        },
        model_sheet_probe,
    );
    assert!(
        html.contains("start this session on a repo flagged public_throwaway"),
        "a dead end has to say how to get out of it: {html:.400}"
    );
    assert!(
        !html.contains("The server's default model"),
        "the escape hatch would be one of the withheld models with the rule \
             not applied"
    );
}

#[test]
fn a_part_withheld_catalogue_lists_the_rest_and_says_what_went() {
    let html = render_seeded(
        |ctx| {
            let mut models = ctx.code.models;
            models.set(vec![
                model("anthropic", "claude-sonnet-4-5", "Claude Sonnet 4.5"),
                model("opencode", "big-pickle", "Big Pickle"),
            ]);
        },
        model_sheet_probe,
    );
    assert!(
        html.contains(">Claude Sonnet 4.5<"),
        "the models this repo may see are still offered: {html:.400}"
    );
    assert!(
        !html.contains(">Big Pickle<"),
        "a model that trains on its input reached a repo that is not a \
             public throwaway"
    );
    assert!(
        html.contains("1 free model is hidden"),
        "a list that is silently short reads as a server with less to \
             offer: {html:.400}"
    );
}

#[test]
fn a_borrowed_agent_list_says_whose_it_is() {
    let borrowed = render_seeded(
        |ctx| {
            let mut agents = ctx.code.agents;
            agents.set(vec![
                agent("build", AgentMode::Primary, Some("Full tool access.")),
                agent("reviewer", AgentMode::Subagent, None),
            ]);
            let mut from = ctx.code.agents_from;
            from.set("c9".to_owned());
            let mut chats = ctx.code.chats;
            chats.set(vec![chat_meta(
                "c9",
                "Other work",
                "other/x",
                "",
                "running",
            )]);
        },
        mode_sheet_probe,
    );
    assert!(
        borrowed.contains("Borrowed from other/x"),
        "a list from another repo passed off as this repo's is a claim the \
             app cannot back: {borrowed:.400}"
    );
    assert!(
        borrowed.contains(">Build<"),
        "the primary agents are still the choices: {borrowed:.400}"
    );
    assert!(
        !borrowed.contains(">Reviewer<"),
        "a subagent cannot hold a session and must not be offered"
    );

    let own = render_seeded(
        |ctx| {
            let mut agents = ctx.code.agents;
            agents.set(vec![agent("build", AgentMode::Primary, None)]);
        },
        mode_sheet_probe,
    );
    assert!(
        !own.contains("Borrowed from"),
        "a list that IS this repo's must not apologise for itself: {own:.400}"
    );
}

#[test]
fn an_empty_mode_sheet_tells_a_wait_from_a_server_with_none() {
    let inflight = render_seeded(
        |ctx| {
            let mut loading = ctx.code.agents_loading;
            loading.set(true);
        },
        mode_sheet_probe,
    );
    assert!(
        inflight.contains("Asking a session's container which agents it has\u{2026}"),
        "a fetch in flight reads as a wait: {inflight:.400}"
    );

    let settled = render(mode_sheet_probe);
    assert!(
        settled.contains(
            "No agent list yet \u{2014} the session starts on the server's \
                 default."
        ),
        "and no list at all still leaves the session startable: {settled:.400}"
    );
}

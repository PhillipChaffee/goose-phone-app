use super::*;

// ------------------------------------------------ the new-session screen

/// The field's placeholder is a SENTENCE naming the repo and the branch, so
/// both have to be settled before anything is tapped — otherwise the screen
/// cannot describe itself until you have opened two sheets, which is the
/// form this composer replaced.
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

/// The pill and the picker it opens are built from ONE resolution, so on a
/// server whose list has no `build` the pill must name an agent that list
/// really has — not the default it would fall back to if the list were
/// empty, which is how the chip came to say `Build` over a picker with no
/// Build row in it.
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

// ----------------------------------------------- the new-session sheets

/// One screen's worth of new-session state, built where a renderer can hold
/// it. `NewCodeChatView`'s own five signals are local to it and no seed can
/// reach them, so the sheets are mounted from here instead — this is the
/// same struct the composer hands `new_session_sheet`.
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

/// With no pill tapped there is no sheet. A backdrop rendered over the
/// composer with nothing in it would swallow every tap on the screen.
#[test]
fn no_pill_open_means_no_sheet_at_all() {
    assert_eq!(render(closed_sheet_probe), "");
}

/// The repo sheet counts what it is offering in its own title, says whose
/// list it is, and puts the owner under each name — the app's grammar is
/// name-then-explanation, and the owner is what tells two forks apart.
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

/// The manager stops reading at 500 branches, and a filter over a list that
/// has been cut short would answer "Nothing matches" about a branch that
/// exists. Said above the rows so it is read before the filter is believed.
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

/// "Asking GitHub" and "this manager cannot answer" want opposite responses
/// — wait, or accept the repo's default — so the empty branch sheet has to
/// know which one it is in.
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

/// The model sheet offers nothing while the catalogue is in flight, and
/// says so. The escape hatch — the manager's own default — is deliberately
/// withheld then: the fetch starts on the tap that opens this sheet, so
/// offering it would make it the fastest row on screen every single time.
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

/// A catalogue every model of which this repo may not see is a dead end,
/// and the sheet says the two ways out. The manager's own default is NOT
/// offered here — it would be one of these same models with the rule not
/// applied to it.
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

/// When only SOME models are withheld the sheet lists the rest and says
/// what went, in the same sentence the settings sheet uses.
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

/// `GET /agent` is a route on a chat's own server, and a repo with no chat
/// on it has none to ask — so the app borrows another repo's list. A
/// repository can define agents of its own, which makes a borrowed list a
/// good guess rather than an answer, and the sheet says whose it is.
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

/// An empty agent list is not an error, and the two ways it can be empty
/// want different words: one is a wait, the other is a server that has no
/// agent to run a session on, in which case the session still starts.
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

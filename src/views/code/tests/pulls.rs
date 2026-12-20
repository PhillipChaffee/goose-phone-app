use super::*;

// ------------------------------------------------------- merging a pull

/// The merge sheet is the last thing between a tap and a commit on GitHub,
/// and neither fact that decides whether merging *now* is right is on the
/// button: where it lands, and what the checks said.
#[test]
fn the_merge_confirm_names_the_base_and_the_checks() {
    let body = merge_confirm_body(&pull(
        7,
        "Rotate the cert",
        PullState::Open,
        Checks::Pending,
        Some(true),
    ));
    assert!(
        body.contains("\u{201c}Rotate the cert\u{201d}"),
        "the sheet must quote the pull request it is about: {body}"
    );
    assert!(
        body.contains("merges into main on GitHub, straight away."),
        "the base branch is where the merge lands and it is nowhere else \
             on screen: {body}"
    );
    assert!(
        body.contains("Its checks are still running."),
        "the merge is offered WHILE checks run, so this is the only place a \
             reader learns they have not answered yet: {body}"
    );
    assert!(
        body.contains("It cannot be undone from here."),
        "a one-way action has to say so: {body}"
    );
}

/// Each check state gets a sentence of its own — "nothing runs checks here"
/// and "the checks could not be read" are opposite advice — and a pull
/// request whose base the manager did not send still reads as English
/// rather than as "merges into  on GitHub".
#[test]
fn every_check_state_has_its_own_sentence_and_a_missing_base_still_reads() {
    for (checks, sentence) in [
        (Checks::Passing, "Its checks have passed."),
        (Checks::Failing, "Its checks are failing."),
        (Checks::None, "Nothing runs checks on this repo."),
        (Checks::Unknown, "Its check results could not be read."),
    ] {
        let mut subject = pull(7, "t", PullState::Open, checks, Some(true));
        subject.base = String::new();
        let body = merge_confirm_body(&subject);
        assert!(
            body.contains(sentence),
            "this check state is being described as some other one: {body}"
        );
        assert!(
            body.contains("merges into the base branch on GitHub"),
            "a pull request with no base named still has to read as a \
                 sentence: {body}"
        );
    }
}

// ------------------------------------------------ the pull-request screen

fn pulls_crumb_probe() -> Element {
    let ctx = use_app_ctx();
    let crumb = pulls_crumb(&ctx);
    let subtitle = crumb.subtitle.clone().unwrap_or_default();
    rsx! {
        span { class: "probe", "{crumb.title}|{subtitle}" }
        CodePullsView {}
    }
}

/// A row says where the pull request stands, what its checks said, and the
/// one reason for not offering the merge that neither of those chips can
/// carry. The merge itself is offered only where it would work.
#[test]
fn a_pull_row_states_where_it_stands_and_offers_merge_only_where_it_works() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                repo: "acme/infra".to_owned(),
                branch: "agent/c1".to_owned(),
                ..CodeChatState::default()
            });
            let mut pulls = ctx.code_pulls;
            pulls.set(PullsState {
                pulls: vec![
                    pull(
                        42,
                        "Rotate the cert",
                        PullState::Open,
                        Checks::Passing,
                        Some(true),
                    ),
                    pull(
                        43,
                        "Retry logic",
                        PullState::Open,
                        Checks::Pending,
                        Some(false),
                    ),
                ],
                loaded: true,
                ..PullsState::default()
            });
        },
        pulls_crumb_probe,
    );
    assert!(
        html.contains("probe\">Pull requests|acme/infra \u{b7} agent/c1<"),
        "the screen is scoped to this branch and both places have to say \
             so: {html:.400}"
    );
    assert!(
        html.contains("Rotate the cert") && html.contains("session-age\">#42<"),
        "a pull request is identified by its number: {html:.400}"
    );
    assert!(
        html.contains(">open<") && html.contains(">checks passing<"),
        "state and checks are the two chips every row carries: {html:.400}"
    );
    assert!(
        html.contains(">conflicts<"),
        "an open pull request GitHub says conflicts renders exactly like one \
             it says can merge, minus the button — this chip is that fact: {html:.400}"
    );
    assert_eq!(
        html.matches("pull-actions").count(),
        1,
        "merge was offered on a pull request that cannot take it"
    );
    assert!(
        html.contains(">Merge<"),
        "the mergeable one is offered the merge: {html:.400}"
    );
}

/// A merge in flight says so on the button that started it, and on that
/// button alone — the other rows stay usable.
#[test]
fn a_merge_in_flight_is_reported_on_its_own_row() {
    let html = render_seeded(
        |ctx| {
            let mut pulls = ctx.code_pulls;
            pulls.set(PullsState {
                pulls: vec![
                    pull(42, "Rotate", PullState::Open, Checks::Passing, Some(true)),
                    pull(44, "Tidy", PullState::Open, Checks::None, Some(true)),
                ],
                loaded: true,
                merging: Some(42),
                ..PullsState::default()
            });
        },
        || rsx! { CodePullsView {} },
    );
    assert!(
        html.contains("Merging\u{2026}"),
        "the row that is merging has to say it is: {html:.400}"
    );
    assert_eq!(
        html.matches(">Merge<").count(),
        1,
        "the other row's merge button was taken away by somebody else's \
             merge"
    );
    assert!(
        html.contains(">no checks<"),
        "\"nothing runs checks here\" is a different fact from \"the checks \
             could not be read\": {html:.400}"
    );
}

/// GitHub computes mergeability asynchronously, and a `null` answer is a
/// wait rather than a refusal — the row says which, because the merge
/// button's absence alone cannot.
#[test]
fn a_mergeability_github_has_not_worked_out_reads_as_a_wait() {
    let html = render_seeded(
        |ctx| {
            let mut pulls = ctx.code_pulls;
            pulls.set(PullsState {
                pulls: vec![
                    pull(42, "Rotate", PullState::Open, Checks::Unknown, None),
                    pull(43, "Old work", PullState::Merged, Checks::Passing, None),
                    pull(
                        44,
                        "Sketch",
                        PullState::Unknown,
                        Checks::Failing,
                        Some(true),
                    ),
                ],
                loaded: true,
                ..PullsState::default()
            });
        },
        || rsx! { CodePullsView {} },
    );
    assert!(
        html.contains(">mergeability pending<"),
        "a wait must not read as a refusal: {html:.400}"
    );
    assert!(
        html.contains(">checks unknown<"),
        "the manager's PAT cannot read check runs on a private repo, and \
             that is a real answer rather than a parse failure: {html:.400}"
    );
    assert!(
        html.contains(">merged<") && html.contains(">state unknown<"),
        "a state this client has not heard of must not read as anything \
             reassuring: {html:.400}"
    );
    assert!(
        !html.contains("pull-actions"),
        "none of these three can be merged from here"
    );
}

/// Three ways for this screen to be empty, and only one of them means the
/// agent has not pushed yet.
#[test]
fn an_empty_pull_screen_says_which_kind_of_empty_it_is() {
    let broken = render_seeded(
        |ctx| {
            let mut pulls = ctx.code_pulls;
            pulls.set(PullsState {
                error: Some("GitHub said 403".to_owned()),
                ..PullsState::default()
            });
        },
        || rsx! { CodePullsView {} },
    );
    assert!(
        broken.contains("GitHub said 403"),
        "the failure's own words: {broken:.400}"
    );
    assert!(
        !broken.contains("Nothing from this branch yet"),
        "a refused request was reported as a branch with no pull requests"
    );

    let inflight = render_seeded(
        |ctx| {
            let mut pulls = ctx.code_pulls;
            pulls.set(PullsState {
                loading: true,
                ..PullsState::default()
            });
        },
        || rsx! { CodePullsView {} },
    );
    assert!(
        inflight.contains("Asking GitHub\u{2026}")
            && !inflight.contains("Nothing from this branch yet"),
        "a verdict was given before GitHub answered: {inflight:.400}"
    );

    let settled = render(|| rsx! { CodePullsView {} });
    assert!(
        settled.contains("the push is permission-gated, so it will ask you first"),
        "the empty state says what to do next and what that will cost: {settled:.400}"
    );
}

/// The screen is scoped to one branch and names it, in all four states the
/// open chat can be in. A repo's other pull requests have nothing to do
/// with this conversation, so a subtitle that lost the branch would make
/// the chip's count read as a number about the repo.
fn pulls_subtitle_probe() -> Element {
    let ctx = use_app_ctx();
    rsx! { span { class: "probe", "{pulls_subtitle(&ctx)}" } }
}

#[test]
fn the_pull_screen_names_whatever_it_can_of_the_branch_it_is_scoped_to() {
    let both = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                repo: "acme/infra".to_owned(),
                branch: "agent/c1".to_owned(),
                ..CodeChatState::default()
            });
        },
        pulls_subtitle_probe,
    );
    assert!(
        both.contains("probe\">acme/infra \u{b7} agent/c1<"),
        "repo and branch, joined: {both:.400}"
    );

    let repo_only = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                repo: "acme/infra".to_owned(),
                ..CodeChatState::default()
            });
        },
        pulls_subtitle_probe,
    );
    assert!(
        repo_only.contains("probe\">acme/infra<"),
        "a chat with no branch yet still says where it is: {repo_only:.400}"
    );

    let branch_only = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                branch: "agent/c1".to_owned(),
                ..CodeChatState::default()
            });
        },
        pulls_subtitle_probe,
    );
    assert!(
        branch_only.contains("probe\">agent/c1<"),
        "and so does one whose repo the app has not been told: {branch_only:.400}"
    );

    let neither = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                title: "Rotate the cert".to_owned(),
                ..CodeChatState::default()
            });
        },
        pulls_subtitle_probe,
    );
    assert!(
        neither.contains("probe\">Rotate the cert<"),
        "with neither known the chat's own name is the last thing left to \
             say: {neither:.400}"
    );
}

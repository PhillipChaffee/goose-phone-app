use crate::code::review::{
    can_offer_merge, checks_label, merge_pull, mergeability_label, pull_state_label,
};
use crate::code::CodeScreen;
use crate::external_links::open_external;
use crate::icons::Icon;
use crate::state::{use_app_ctx, AppCtx};
use crate::views::Confirm;
use dioxus::prelude::*;
use opencode_client::{Checks, PullRequest};

/// The pull-request screen: what this chat's branch has on GitHub.
///
/// **Scoped to the branch, and it says so.** A repo has pull requests that
/// have nothing to do with this conversation — someone else's, an earlier
/// chat's, your own from last week — and a screen that listed them would make
/// the count on the chip a number about the repo rather than about this work.
/// The subtitle names the branch for the same reason.
///
/// Nothing here goes near the chat's container: the manager answers both
/// routes from GitHub with its own credential, so this screen works on a chat
/// that is fast asleep and does not wake it by being looked at.
/// Which branch's pull requests these are.
pub(super) fn pulls_subtitle(ctx: &AppCtx) -> String {
    let chat = ctx.code.chat.read();
    match (chat.repo.as_str(), chat.branch.as_str()) {
        ("", "") => chat.title.clone(),
        (repo, "") => repo.to_owned(),
        ("", branch) => branch.to_owned(),
        (repo, branch) => format!("{repo} · {branch}"),
    }
}

#[component]
pub fn CodePullsView() -> Element {
    let ctx = use_app_ctx();
    let state = (ctx.code.pulls)();
    let mut confirm = use_signal(|| None::<u64>);

    let subtitle = pulls_subtitle(&ctx);
    let show_empty = !state.loading && state.pulls.is_empty() && state.error.is_none();
    let confirming = confirm().filter(|_| !state.loading).and_then(|number| {
        state
            .pulls
            .iter()
            .find(|pull| pull.number == number && can_offer_merge(pull))
            .cloned()
    });
    let rows = state
        .pulls
        .iter()
        .map(|pull| render_pull(&ctx, pull, state.merging, state.loading, confirm));

    rsx! {
        header { class: "topbar",
            button {
                class: "icon-btn back",
                onclick: move |_| {
                    let mut screen = ctx.code.screen;
                    screen.set(CodeScreen::ChatDetail);
                },
                Icon { name: "chevron-left" }
            }
            div { class: "titlegroup",
                h1 { class: "title ellipsis", "Pull requests" }
                span { class: "subtitle ellipsis", "{subtitle}" }
            }
        }

        main {
            class: "scroll",
            "data-refresh": "pulls",
            "data-refreshing": "{state.loading}",
            if let Some(error) = state.error.as_ref() {
                p { class: "error-box", "{error}" }
            }
            if state.loading && state.pulls.is_empty() {
                p { class: "empty", "Asking GitHub…" }
            }
            if show_empty {
                p { class: "empty",
                    "Nothing from this branch yet. Ask the agent to push and open one — "
                    "the push is permission-gated, so it will ask you first."
                }
            }
            ul { class: "session-list", {rows} }
        }

        if let Some(pull) = confirming {
            Confirm {
                title: "Merge #{pull.number}?",
                body: merge_confirm_body(&pull),
                confirm_label: "Merge",
                danger: false,
                on_cancel: move |()| confirm.set(None),
                on_confirm: move |()| {
                    confirm.set(None);
                    merge_pull(&ctx, pull.number);
                },
            }
        }
    }
}

/// One pull request: what it is, where it stands, and the one thing that can
/// be done to it from a phone.
///
/// The row itself opens GitHub, the way a session row opens its session
/// (design rule 9) — everything a pull request is for beyond merging it lives
/// there, and none of it belongs in a 402px column. Merge stops the click so
/// the two do not fight.
fn render_pull(
    ctx: &AppCtx,
    pull: &PullRequest,
    merging: Option<u64>,
    loading: bool,
    mut confirm: Signal<Option<u64>>,
) -> Element {
    let ctx = *ctx;
    let number = pull.number;
    let url = pull.url.clone();
    let (state_dot, state_word) = pull_state_label(pull);
    let (checks_dot, checks_word) = checks_label(pull.checks);
    let merge_block = mergeability_label(pull);
    let offer_merge = !loading && can_offer_merge(pull);
    let busy = merging == Some(number);

    rsx! {
        li {
            key: "{number}",
            class: "session-item",
            title: "Open on GitHub",
            onclick: move |_| {
                if crate::external_links::is_web_url(&url) {
                    open_external(&url);
                } else {
                    crate::state::show_toast(&ctx, "This pull request came without a web address");
                }
            },
            div { class: "session-swipe",
                div { class: "session-tile", Icon { name: "pull-request" } }
                div { class: "session-main",
                    div { class: "session-head",
                        div { class: "session-title", "{pull.title}" }
                        span { class: "session-age", "#{number}" }
                    }
                    div { class: "session-meta",
                        span { class: "chip",
                            span { class: "{state_dot}" }
                            "{state_word}"
                        }
                        span { class: "chip",
                            span { class: "{checks_dot}" }
                            "{checks_word}"
                        }
                        // The fourth reason merging is not offered, and the
                        // only one the two chips above cannot say. A chip
                        // rather than the paragraph this used to be: rule 11
                        // says do not render a control that does nothing, not
                        // that the reader must guess — and the row already has
                        // a grammar for a one-word fact.
                        if let Some((dot, word)) = merge_block {
                            span { class: "chip",
                                span { class: "{dot}" }
                                "{word}"
                            }
                        }
                    }
                    if offer_merge {
                        div { class: "pull-actions",
                            button {
                                class: "btn small primary",
                                disabled: merging.is_some(),
                                onclick: move |e: Event<MouseData>| {
                                    e.stop_propagation();
                                    confirm.set(Some(number));
                                },
                                if busy { "Merging…" } else { "Merge" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// What the merge confirm says out loud.
///
/// The base branch and the check status are both in it because they are the
/// two facts that decide whether merging *now* is a good idea, and neither is
/// on the button. Pending checks especially: the merge is offered while they
/// run — they are checks that have not answered, not checks that said no —
/// and this is where that gets said.
pub(super) fn merge_confirm_body(pull: &PullRequest) -> String {
    let base = if pull.base.is_empty() {
        "the base branch"
    } else {
        pull.base.as_str()
    };
    let checks = match pull.checks {
        Checks::Passing => "Its checks have passed.",
        Checks::Pending => "Its checks are still running.",
        Checks::None => "Nothing runs checks on this repo.",
        Checks::Unknown => "Its check results could not be read.",
        Checks::Failing => "Its checks are failing.",
    };
    format!(
        "“{}” merges into {base} on GitHub, straight away. {checks} \
         It cannot be undone from here.",
        pull.title
    )
}

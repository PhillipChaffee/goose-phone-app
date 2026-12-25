//! Code tab views: the chat list (with lifecycle status), the new-session
//! form, the chat screen (cached-instant open, live streaming), the review
//! screen, the pull-request screen, and the permission modal for code chats.
//! Transcript items render through the same `chat::render_transcript` — and so
//! the same per-item `chat::TranscriptItem` — the Home tab uses.

mod chat;
mod diff;
mod list;
mod new;

pub(crate) use chat::CodeChatView;
pub(crate) use diff::CodeDiffView;
pub(crate) use list::CodeChatListView;
pub(crate) use new::NewCodeChatView;

use crate::code::catalogue::is_free_model;
use crate::code::review::{
    can_offer_merge, checks_label, merge_pull, mergeability_label, pull_state_label,
};
use crate::code::{answer_code_permission, ask_label, permission_target, CodeDecision, CodeScreen};
use crate::external::open_external;
use crate::icons::Icon;
use crate::state::{use_app_ctx, AppCtx};
use crate::views::session_settings::{choice_label, mode_icon, SettingChoice};
use crate::views::Confirm;
use dioxus::prelude::*;
use opencode_client::{Agent, Checks, CodePermission, ModelInfo, PullRequest, DEFAULT_AGENT};

fn permission_click(
    ctx: &AppCtx,
    chat: &str,
    ask: &CodePermission,
    decision: CodeDecision,
) -> impl FnMut(MouseEvent) + 'static {
    let (target, id) = permission_target(ctx, chat, ask);
    let ctx = *ctx;
    move |event| {
        // A list answer must not also open its row.
        event.stop_propagation();
        answer_code_permission(&ctx, target.clone(), id.clone(), decision);
    }
}

/// The sheet reports the model's fixed window. Changing the Code server
/// configuration to impose a ceiling would restart its event stream.
pub(crate) const CODE_CONTEXT_NOTE: &str =
    "Fixed by the model. This is the window it comes with rather than a \
     ceiling set under it, and the one route that would move it restarts this \
     chat's server.";

/// The chip's face: the model the next message will run on, by its catalogue
/// name once that has loaded and by its bare id before then.
fn code_chip_label(reference: Option<&str>, models: &[ModelInfo]) -> String {
    let Some(reference) = reference else {
        // The last-resort face, and still a statement rather than the name of
        // the control. The app has not been told which model this chat's
        // container is configured with — after `resolve_default_model` this is
        // only reached when `GET /config` was unavailable — so the turn will
        // carry no model and the container's own default runs. That is what
        // the word says. "Model" was the name of the control, which is the one
        // thing a chip must never be.
        return "Default".to_owned();
    };
    models
        .iter()
        .find(|m| m.reference() == reference)
        .map_or_else(
            || reference.rsplit('/').next().unwrap_or(reference).to_owned(),
            |m| m.name.clone(),
        )
}

/// The mode chip's face: the agent the next turn will run as.
///
/// Always a name, because a chat is always running as some agent — `OpenCode`
/// has no "no agent" state — so `Mode` was the app declining to answer a
/// question that always has an answer.
///
/// What it says now is the agent that *will* run: the reader's pick, the
/// session record's, or the one [`opencode_client::resolve_agent`] found in this server's own
/// list. Before that list lands it says `Build`, and that is not a guess
/// either — the prompt body carries no `agent` field until there is a resolved
/// name to put in it, and a turn that names none runs as
/// [`DEFAULT_AGENT`].
pub(crate) fn code_mode_label(agent: Option<&str>) -> String {
    let name = agent.unwrap_or(DEFAULT_AGENT);
    choice_label(name, name)
}

/// The selectable agents, in the order the server listed them.
///
/// Subagents are dropped: they exist to be invoked by another agent for a
/// sub-task, so pointing a chat at one would put the session on an agent that
/// cannot hold it. Each row carries the agent's own description — the field
/// its definition is meant to answer "when would I use this" with — and a row
/// whose author left it out is simply a name.
pub(crate) fn agent_choices(agents: &[Agent]) -> Vec<SettingChoice> {
    agents
        .iter()
        .filter(|a| a.is_primary())
        .map(|a| {
            SettingChoice::new(&a.name, choice_label(&a.name, &a.name))
                .with_note(a.description.clone())
                .with_icon(mode_icon(&a.name))
        })
        .collect()
}

/// The models a repo may see, and how many were withheld from it.
///
/// Zen's free models train on their input (privacy hard rule 1). The manager
/// refuses them when a chat is created against a repo that is not a public
/// throwaway, and a per-turn model rides through its transparent proxy with no
/// such check — so both the new-session picker and the session sheet filter
/// here rather than each having its own idea of the rule.
fn offered_models(models: &[ModelInfo], allow_free: bool) -> (Vec<&ModelInfo>, usize) {
    let offered: Vec<&ModelInfo> = models
        .iter()
        .filter(|m| allow_free || !is_free_model(&m.reference()))
        .collect();
    let withheld = models.len() - offered.len();
    (offered, withheld)
}

/// Why the list is shorter than the catalogue. Said plainly rather than
/// letting models silently go missing — in one voice, from one place.
pub(crate) fn withheld_note(withheld: usize) -> Option<String> {
    if withheld == 0 {
        return None;
    }
    let (count, verb) = if withheld == 1 {
        ("1 free model".to_owned(), "is")
    } else {
        (format!("{withheld} free models"), "are")
    };
    Some(format!(
        "{count} {verb} hidden — they train on their input, and this repo is \
         not a public throwaway."
    ))
}

/// Catalogue entries as choices: the model's name, and — when there is more
/// than one provider to choose between — whose it is, underneath.
///
/// **The name alone was never the choice (#282).** A model is addressed
/// `provider/model` everywhere the app speaks to the manager, and two
/// providers serving one model differ in price, latency, region and, through
/// privacy hard rule 1, who sees the code. Until now the provider surfaced
/// only on an EXACT name collision, so a provider that labels its build even
/// slightly differently produced two rows that looked like two models and
/// routed to two companies.
///
/// Under the name rather than beside it, because that is where
/// [`new::repo_choices`] puts a repo's owner and where every settings row puts its
/// explanation — one grammar, not two.
///
/// **Only when there is more than one provider in the offered list.** A
/// lone-provider server — which is what `mock-opencode-server` is, and what a
/// single-key deployment is — would otherwise print the same word under every
/// row, which is noise standing exactly where the one distinguishing fact is
/// supposed to be.
///
/// The provider is said once per row and never twice: where the name alone
/// does not identify the model the LABEL falls back to the full reference, and
/// that row has no note, because "opencode/claude-sonnet-4-5" over "opencode"
/// is the same word stacked on itself.
fn model_choices(offered: &[&ModelInfo]) -> Vec<SettingChoice> {
    let mut providers: Vec<&str> = offered.iter().map(|m| m.provider_id.as_str()).collect();
    providers.sort_unstable();
    providers.dedup();
    let choosing_provider = providers.len() > 1;
    offered
        .iter()
        .map(|m| {
            // Compare the whole reference, not just the id: `anthropic` and
            // the `opencode` zen proxy both offer `claude-sonnet-4-5` under
            // the same display name, and `o.id != m.id` is false for that
            // pair — so the one case this test exists for was the one it
            // called unambiguous, and the picker drew two identical rows for
            // two different providers.
            let ambiguous = offered
                .iter()
                .any(|o| o.name == m.name && (o.provider_id != m.provider_id || o.id != m.id));
            let label = if ambiguous || m.name.is_empty() {
                m.reference()
            } else {
                m.name.clone()
            };
            // `label == m.name` is exactly "the label is the bare name", which
            // is the only shape that leaves the provider unsaid.
            let note = (choosing_provider && label == m.name).then(|| m.provider_id.clone());
            SettingChoice::new(m.reference(), label).with_note(note)
        })
        .collect()
}

/// The ask for the chat you have open, over whatever screen you are on.
///
/// Scoped to that one chat since the manager's aggregate started filling the
/// queue for every running container: a modal is an interruption, and being
/// interrupted about a conversation you are not in — possibly several, in a
/// row — is what the card in the list exists to avoid. Those are answered
/// there; this stays what it was.
#[component]
pub fn CodePermissionModal() -> Element {
    let ctx = use_app_ctx();
    let queue = (ctx.code.permissions)();
    // peek, not read: the modal is remounted when the queue changes, and
    // subscribing to the open chat would rebuild it on every streamed token.
    let open = ctx.code.chat.peek().chat_id.clone();
    let mut mine = queue
        .iter()
        .filter(|(cid, _)| Some(cid.as_str()) == open.as_deref());
    let Some((chat_id, perm)) = mine.next().cloned() else {
        return rsx! {};
    };
    let pending_more = mine.count();

    let detail = if perm.metadata.is_null() {
        String::new()
    } else {
        serde_json::to_string_pretty(&perm.metadata).unwrap_or_default()
    };
    let chat_label = {
        let chats = ctx.code.chats.read();
        chats
            .iter()
            .find(|c| c.id == chat_id)
            .map_or_else(|| chat_id.clone(), |c| c.title.clone())
    };
    let title = ask_label(&perm);

    rsx! {
        div { class: "modal-backdrop",
            div { class: "modal",
                h2 { "Code agent asks" }
                p { class: "modal-session", "Session: {chat_label}" }
                p { class: "modal-tool", "{title}" }
                if !detail.is_empty() {
                    details { class: "tool-output",
                        summary { "Details" }
                        pre { "{detail}" }
                    }
                }
                div { class: "modal-actions",
                    button {
                        class: "btn primary",
                        onclick: permission_click(&ctx, &chat_id, &perm, CodeDecision::Once),
                        "Allow once"
                    }
                    button {
                        class: "btn primary",
                        onclick: permission_click(&ctx, &chat_id, &perm, CodeDecision::Always),
                        "Always allow"
                    }
                    button {
                        class: "btn danger-outline",
                        onclick: permission_click(&ctx, &chat_id, &perm, CodeDecision::Reject),
                        "Reject"
                    }
                }
                if pending_more > 0 {
                    p { class: "modal-pending", "+{pending_more} more waiting" }
                }
            }
        }
    }
}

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
fn pulls_subtitle(ctx: &AppCtx) -> String {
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
                if crate::external::is_web_url(&url) {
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
fn merge_confirm_body(pull: &PullRequest) -> String {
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

#[cfg(test)]
mod tests;

/// Pressing the code tab, because everything left unmeasured in this file is
/// a handler.
///
/// The module above mounts a view and reads its markup back, which reaches
/// every arm the context decides and none of the ones the READER decides. Two
/// hundred lines of this file are closures a render never runs: the four pills
/// and their sheets, the composer's send and its Enter key, the review's fold,
/// tick, reveal and expand bands, both confirms, the overflow menu, the three
/// answers on a permission modal and the two on a card. A suite that stopped
/// at markup would report all of them as covered by nothing — which is what
/// they were.
///
/// So this dispatches real events into a live `VirtualDom` and renders again.
/// WHAT A PRESS IS ALLOWED TO REACH. Every handler here ends in
/// `crate::code`, and every one of those functions goes through
/// `ctx.code.client`. Left `None`, each has a documented refusal — a toast, an
/// error written into the screen's own state — and that refusal is a thing a
/// reader sees, so it is asserted rather than avoided. Where a press has to
/// get PAST that guard, [`stub_client`] puts a real `CodeClient` in the slot
/// pointed at a base that is not a URL: `CodeClient::new` only checks that the
/// string is non-empty, so the request fails inside `reqwest`'s builder,
/// immediately, with no socket and no name lookup. Nothing in this module
/// talks to anything.
#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test scaffolding: a press that cannot find its button has \
              nothing to assert, so failing loudly there IS the check"
)]
mod pressing;

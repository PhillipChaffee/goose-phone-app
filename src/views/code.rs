//! Code tab views: the chat list (with lifecycle status), the new-session
//! form, the chat screen (cached-instant open, live streaming), the review
//! screen, the pull-request screen, and the permission modal for code chats.
//! Transcript items render through the same `chat::render_transcript` — and so
//! the same per-item `chat::TranscriptItem` — the Home tab uses.

use std::collections::HashMap;

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use opencode_client::{Checks, FileStatus, PullRequest};

use crate::attach::AttachTarget;
use crate::code::{
    answer_code_permission, ask_label, borrowed_agents_from, can_offer_merge, checks_label,
    delete_code_chat_and_workspace, ensure_code_agent_list, ensure_code_agents,
    ensure_code_branches, ensure_code_catalogue, ensure_code_models, expand_diff_gap,
    is_free_model, mark_all_diff_reviewed, merge_pull, mergeability_label, new_code_chat,
    open_chat_allows_free_models, open_code_chat, open_code_diff, open_code_pulls,
    permission_target, pull_state_label, refresh_code_chats, refresh_code_diff,
    refresh_code_permissions, repo_allows_free_models, reveal_removed_lines, row_checks_label,
    row_pull_word, send_code_prompt, set_code_agent, set_code_effort, set_code_model,
    start_code_poll, status_label, stop_code_turn, toggle_diff_file, toggle_diff_reviewed,
    BranchList, CodeDecision, CodeScreen, DiffFile, DiffState, DiffStatus, NewCodeChatSpec,
    NEW_CONVERSATION,
};
use crate::diff::Block;
use crate::external::open_external;
use crate::icons::Icon;
use crate::nav::Crumb;
use crate::shell::Shell;
use crate::state::{relative_time_secs, use_app_ctx, AppCtx, ConnState};
use crate::views::attach::{AttachButton, AttachTray};
use crate::views::chat::{format_tokens, render_transcript};
use crate::views::session_settings::{
    chip_effort, choice_label, mode_icon, ChoicePickerSheet, SessionSettingsSheet, SettingChoice,
    SettingRow,
};
use crate::views::{
    Confirm, ConfirmDelete, MenuItem, OverflowButton, OverflowSheet, ScrollToBottom, SwipeDelete,
};
use opencode_client::{
    resolve_agent, Agent, ChatMeta, CodePermission, ModelInfo, RepoEntry, DEFAULT_AGENT,
};

#[component]
pub fn CodeSessionsView() -> Element {
    let ctx = use_app_ctx();
    let chats = (ctx.code_chats)();
    let loading = (ctx.code_chats_loading)();
    let conn = (ctx.code_conn)();
    let mut confirm_delete = use_signal(|| None::<String>);

    // First visit: connect with saved settings and start the list poll.
    use_hook(|| {
        if ctx.code_client.peek().is_none()
            && !ctx.settings.peek().code_server_url.trim().is_empty()
        {
            spawn_forever(async move {
                if crate::code::code_connect(&ctx).await {
                    start_code_poll(&ctx);
                }
            });
        }
    });

    let selected_chat_id = ctx.code_chat.read().chat_id.clone();
    let turn_in_progress = ctx.code_chat.read().turn_in_progress;
    let asks = (ctx.code_permissions)();
    // Read once for the whole list rather than once per row, and read here
    // rather than inside `render_code_row` so that the row stays a function of
    // its arguments. This is also what subscribes the list to the plane-wide
    // sweep, so a build that turns red repaints the rows without a navigation.
    let plane_pulls = (ctx.code_pulls)();

    rsx! {
        header { class: "topbar",
            button {
                class: "icon-btn menu",
                onclick: move |_| {
                    let mut open = ctx.drawer_open;
                    open.set(true);
                },
                Icon { name: "menu" }
            }
            h1 { class: "title", "Code" }
            span { class: "conn-badge",
                match &conn {
                    ConnState::Connected { agent } => rsx! {
                        span { class: "dot on" }
                        span { class: "conn-label", "{agent}" }
                    },
                    ConnState::Connecting => rsx! {
                        span { class: "dot busy" }
                        span { class: "conn-label", "connecting…" }
                    },
                    ConnState::Failed(_) => rsx! {
                        span { class: "dot err" }
                        span { class: "conn-label", "error" }
                    },
                    ConnState::Disconnected => rsx! {
                        span { class: "dot off" }
                        span { class: "conn-label", "offline" }
                    },
                }
            }
        }
        main {
            class: "scroll has-fab",
            // Named, so the three things that refresh a list know this one
            // has something to fetch and which fetch it is: the phone's pull
            // gesture, and on the desktop ⌘R and arriving here. They meet in
            // `viewport::refresh_named`.
            "data-refresh": "code",
            "data-refreshing": "{loading}",
            if let ConnState::Failed(error) = &conn {
                p { class: "error-box", "{error}" }
                if crate::code::needs_code_settings(&ctx) {
                    p { class: "hint", "Check Code connection details in Settings." }
                } else {
                    div { class: "btn-row",
                        button {
                            class: "btn primary grow",
                            onclick: move |_| {
                                spawn_forever(async move {
                                    if crate::code::code_connect(&ctx).await {
                                        start_code_poll(&ctx);
                                    }
                                });
                            },
                            "Retry"
                        }
                    }
                }
            }
            if matches!(conn, ConnState::Disconnected) {
                p { class: "empty",
                    "Set the code server URL and password in Settings, then come back."
                }
            }

            if conn.is_connected() {
                if chats.is_empty() && !loading {
                    p { class: "empty", "No code sessions yet — start one against a repo." }
                }

                ul { class: "session-list",
                    {
                        chats.iter().map(|meta| {
                            let turn = selected_chat_id.as_deref() == Some(meta.id.as_str())
                                && turn_in_progress;
                            render_code_row(
                                &ctx,
                                meta,
                                turn,
                                chat_ask(&asks, &meta.id),
                                plane_pulls.plane_pull(&meta.id),
                                confirm_delete,
                            )
                        })
                    }
                }
            }
        }

        if conn.is_connected() {
            button {
                class: "fab",
                onclick: move |_| {
                    let mut screen = ctx.code_screen;
                    screen.set(CodeScreen::New);
                },
                Icon { name: "plus" }
                "New session"
            }
        }

        if let Some(chat_id) = confirm_delete() {
            ConfirmDelete {
                title: "Delete this session?",
                body: "The chat and its workspace both go — any work on the \
                       branch that has not been pushed goes with them.",
                on_cancel: move |()| confirm_delete.set(None),
                on_confirm: move |()| {
                    confirm_delete.set(None);
                    delete_code_chat_and_workspace(&ctx, chat_id.clone());
                },
            }
        }
    }
}

/// The ask a chat's card should carry, and how many of its own are behind it.
///
/// Front of the queue plus a count, the same shape the permission modal has
/// always used: a card is not the place to work through a backlog, and the
/// count is what says there is one.
fn chat_ask(queue: &[(String, CodePermission)], chat_id: &str) -> Option<(CodePermission, usize)> {
    let mut mine = queue.iter().filter(|(cid, _)| cid == chat_id);
    let front = mine.next()?.1.clone();
    Some((front, mine.count()))
}

/// One chat's row: what it is, what its container is doing, what its branch
/// has open on GitHub, and — when it is parked on a permission — the ask
/// itself.
///
/// `pull` is the newest pull request off this branch, from the plane-wide
/// sweep (`code::refresh_plane_pulls`), or `None` when the sweep has not
/// reached this chat or the branch has none. Passed in rather than read here
/// so that the row stays a function of its arguments — the list already reads
/// the signal once for the whole list rather than once per row.
///
/// **What this row does not draw yet, and why** (issues #81, #82). The
/// mockups' working tree row also carries `+34 −11`, a file count, a commit
/// count and an ahead-count. Three of those are now on this wire and one is
/// not. `PhillipChaffee/personal-ai-setup#47` stopped `pull_to_wire`
/// discarding `commits`/`additions`/`deletions`/`changed_files`, so `pull`
/// carries them whenever the branch has a pull request the manager could read
/// a detail form for — `PullRequest::diffstat` and `PullRequest::commits`,
/// with the three limits written down on `code::PullsState::plane_pull`. This
/// list has not been given them yet; that is a rendering decision and it
/// belongs with the board's.
///
/// Still absent everywhere: a **branch with no pull request** has no numbers
/// at all, and `behind_by` has no source on any route. Both want one
/// container-free `compare/<base>...<branch>` on the manager, which answers
/// `ahead_by`, `behind_by`, `total_commits` and the summed `+/-` in a single
/// request that wakes nothing — `PhillipChaffee/personal-ai-setup#29`. The
/// per-session diffstat is still not the answer: `CodeClient::diff` goes
/// through the container, so a sweep for it would wake every sleeping tree.
/// Until #29 lands the row says the numbers it has and no others, because a
/// plausible one is worse than none.
fn render_code_row(
    ctx: &AppCtx,
    meta: &ChatMeta,
    turn_in_progress: bool,
    ask: Option<(CodePermission, usize)>,
    pull: Option<&PullRequest>,
    mut confirm_delete: Signal<Option<String>>,
) -> Element {
    let ctx = *ctx;
    let meta = meta.clone();
    let id = meta.id.clone();
    let waiting = ask.is_some();
    let (dot, label) = status_label(&meta, turn_in_progress, waiting);
    let build = pull.and_then(row_checks_label);
    let pull_word = pull.map(row_pull_word);

    rsx! {
        li {
            key: "{meta.id}",
            class: "session-item",
            onclick: {
                let meta = meta.clone();
                move |_| open_code_chat(&ctx, meta.clone())
            },
            div { class: "session-swipe",
                div {
                    // Rule 8: state is a dot. On the tile rather than in the
                    // panel below it so a scroll down the list answers "which
                    // one wants me" without reading a word.
                    class: if waiting { "session-tile attention" } else { "session-tile" },
                    Icon { name: "code" }
                }
                div { class: "session-main",
                    div { class: "session-head",
                        div { class: "session-title", "{meta.title}" }
                        span { class: "session-age", {relative_time_secs(meta.last_active)} }
                    }
                    div { class: "session-meta",
                        span { class: "chip",
                            span { class: "{dot}" }
                            "{label}"
                        }
                        // The build, ahead of the repo and the branch on
                        // purpose: a red one is the only thing on this line
                        // that is asking for something, and `.session-meta`
                        // wraps, so a row that has one does not push anything
                        // off the end — it gains a second line.
                        if let Some((build_dot, build_word)) = build {
                            span { class: "chip",
                                span { class: "{build_dot}" }
                                "{build_word}"
                            }
                        }
                        span { "{meta.repo}" }
                        if !meta.branch.is_empty() {
                            span { "{meta.branch}" }
                        }
                        if let Some(word) = pull_word {
                            span { "{word}" }
                        }
                    }
                    if let Some((perm, more)) = ask {
                        {render_ask_panel(&ctx, &id, &perm, more)}
                    }
                }
            }
            SwipeDelete {
                on_delete: move |()| confirm_delete.set(Some(id.clone()))
            }
        }
    }
}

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

/// The ask, inset in the card that is blocked on it.
///
/// Two answers, not three. "Always allow" changes what the agent may do
/// unattended from here on, and that is a decision to take with the
/// conversation in front of you — tapping the panel's text opens the chat,
/// where the modal offers it along with the ask's details. What is here is
/// the pair you can answer from a list without reading anything else.
fn render_ask_panel(ctx: &AppCtx, chat_id: &str, perm: &CodePermission, more: usize) -> Element {
    let label = ask_label(perm);
    let answer = |choice| permission_click(ctx, chat_id, perm, choice);

    rsx! {
        div { class: "session-ask",
            p { class: "session-ask-title", "Approve or deny {label}" }
            div { class: "session-ask-actions",
                button { class: "btn small danger-outline", onclick: answer(CodeDecision::Reject), "Deny" }
                button { class: "btn small primary", onclick: answer(CodeDecision::Once), "Approve" }
            }
            if more > 0 {
                p { class: "session-ask-more", "+{more} more waiting" }
            }
        }
    }
}

const ROW_MODEL: &str = "model";

const ROW_EFFORT: &str = "effort";

/// This half of the pair #257 rewrote, named so the other half can be held
/// against it: `views::session_settings`'s
/// `both_context_length_notes_lead_alike_and_then_say_their_own_why` reads
/// this constant and [`crate::views::chat::GOOSE_CONTEXT_NOTE`] together,
/// which is the only way a rule about TWO files can fail in one place.
///
/// The lead is shared because `docs/design.md` requires the two sheets to
/// speak in one voice; the clause after it is this backend's own fact, and on
/// this side a route DOES exist and is declined — `PATCH /config` rewrites the
/// window and restarts the chat's server, taking the event stream with it. So
/// the sentence names a cost the app is refusing to spend, where goose's names
/// a route that is not there.
///
/// **And it now says WHICH question the number answers (#289).** "Context
/// length" is two questions and this row only ever modelled the first: the
/// model's window, which is catalogue metadata and genuinely fixed, and a
/// ceiling the reader sets under it to bound cost or to compact earlier. The
/// owner asked for the second and was shown the first with no sign that they
/// were different, which reads as the request having been refused rather than
/// as it never having been asked. Naming the distinction is all this app can
/// honestly do here — no id the manager routes carries a ceiling, and building
/// the control is #289's own open half.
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

/// The code tab's rows: two of the three settings `OpenCode` takes on a turn,
/// and the one number it only ever reports.
///
/// Model and thinking effort are both per-turn parameters of
/// `session/:id/prompt_async` (`model` and `variant`), which the server then
/// copies onto the session record — so "applies from your next message" is
/// literally the mechanism, not a hedge. Context length is not a parameter of
/// anything: it is catalogue metadata, and the one route that rewrites it
/// (`PATCH /config`) restarts the chat's server, killing the event stream the
/// app is reading. It is reported, not offered.
///
/// **And the note now says which of those two it is (#257).** Both sheets used
/// to print "Fixed by the model. Nothing a message carries changes it.", which
/// is true on each half and tells the reader only *that* the row is not a
/// control; design rule 11 asks a fact row for the *why*. The whys differ —
/// this half has a route and declines it for the reason in the paragraph
/// above, `views/chat.rs` has none — so the pair leads identically and differs
/// only in the clause that names the reason. `docs/design.md` requires the two
/// sheets' notes to be in one voice: change one and you owe the other.
///
/// The goose sheet opens on a Provider row and this one does not, which is
/// the one place the two orders differ. There is no provider to choose here:
/// a model *is* `opencode/claude-sonnet-4-5`, provider and all, so picking
/// one picks both, and a Provider row would either duplicate the Model row or
/// offer a choice that decides nothing. Mode is missing from both, and for
/// the same reason on each — it is a chip in the composer row now.
fn code_setting_rows(ctx: &AppCtx, models: &[ModelInfo], loading: bool) -> Vec<SettingRow> {
    let (current, effort) = {
        let chat = ctx.code_chat.peek();
        (chat.model.clone(), chat.effort.clone())
    };
    let allow_free = open_chat_allows_free_models(ctx);

    let (offered, withheld) = offered_models(models, allow_free);
    let selected = current
        .as_deref()
        .and_then(|r| models.iter().find(|m| m.reference() == r));
    let unknown = || unknown_model_note(models, loading, current.is_some()).to_owned();

    let model_note = if let Some(note) = withheld_note(withheld) {
        Some(note)
    } else if models.is_empty() {
        Some(unknown())
    } else if current.is_none() {
        // The chip says "Default" and this is where that gets explained. Only
        // reachable once the catalogue is in hand and still nothing names a
        // model: the chat was created without one, has never been prompted,
        // and `GET /config` could not be read either.
        Some(
            "Running on the model this chat's container is configured with. \
             The app has not been told its name; picking one here names it \
             from your next message."
                .to_owned(),
        )
    } else {
        None
    };

    let mut rows = vec![SettingRow::select(
        ROW_MODEL,
        "Model",
        current.as_deref(),
        model_choices(&offered),
        model_note,
    )];

    // "Default" is a real value here, not a placeholder: OpenCode records the
    // literal string `default` on a session whose turn asked for no variant.
    let efforts = selected.map(ModelInfo::efforts).unwrap_or_default();
    let chosen = effort.as_deref().unwrap_or_default();
    let effort_value = if chosen.is_empty() {
        "Default".to_owned()
    } else {
        choice_label(chosen, chosen)
    };
    rows.push(if efforts.is_empty() {
        SettingRow::fact(
            ROW_EFFORT,
            "Thinking effort",
            effort_value,
            selected.map_or_else(unknown, |_| {
                "This model has no thinking-effort tiers.".to_owned()
            }),
        )
    } else {
        let mut choices = vec![SettingChoice::new("", "Default")];
        choices.extend(
            efforts
                .iter()
                .map(|e| SettingChoice::new(*e, choice_label(e, e))),
        );
        SettingRow::select(ROW_EFFORT, "Thinking effort", Some(chosen), choices, None)
    });

    rows.push(match selected.and_then(|m| m.limit.context_tokens()) {
        Some(limit) => SettingRow::fact(
            "context_length",
            "Context length",
            format!("{} tokens", format_tokens(limit)),
            CODE_CONTEXT_NOTE,
        ),
        None => SettingRow::fact("context_length", "Context length", "—", unknown()),
    });
    rows
}

/// The mode chip's face: the agent the next turn will run as.
///
/// Always a name, because a chat is always running as some agent — `OpenCode`
/// has no "no agent" state — so `Mode` was the app declining to answer a
/// question that always has an answer.
///
/// What it says now is the agent that *will* run: the reader's pick, the
/// session record's, or the one [`resolve_agent`] found in this server's own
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

/// Shared by the effort row and the context-length row so the two can never
/// give different reasons for the same missing catalogue.
const fn unknown_model_note(
    models: &[ModelInfo],
    loading: bool,
    model_chosen: bool,
) -> &'static str {
    if models.is_empty() {
        if loading {
            "Available once the model list has loaded."
        } else {
            "The chat server did not offer a model list."
        }
    } else if model_chosen {
        "This model is not in the chat server's catalogue."
    } else {
        "Pick a model above and this follows from it."
    }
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
/// [`repo_choices`] puts a repo's owner and where every settings row puts its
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
    let queue = (ctx.code_permissions)();
    // peek, not read: the modal is remounted when the queue changes, and
    // subscribing to the open chat would rebuild it on every streamed token.
    let open = ctx.code_chat.peek().chat_id.clone();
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
        let chats = ctx.code_chats.read();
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

/// Which pill's sheet is open. One signal rather than four booleans: only one
/// sheet can be up at a time, and four flags is four ways to say that wrongly.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NewPill {
    Repo,
    Branch,
    Model,
    Mode,
}

/// The field's placeholder: the sentence the reference writes there, naming
/// the parameters the pills below are holding.
///
/// It is the screen's title as well as its prompt. The topbar carries a
/// dismiss control and nothing else, because "New code session" said less than
/// this does and said it twice.
fn compose_placeholder(repo: &str, branch: Option<&str>) -> String {
    match (repo, branch) {
        ("", _) => "Start a task…".to_owned(),
        (repo, Some(branch)) => format!("Start a task in {repo} on branch {branch}…"),
        (repo, None) => format!("Start a task in {repo}…"),
    }
}

/// The repo pill's face: the bare name, owner dropped.
///
/// `PhillipChaffee/personal-ai-setup` is 31 characters on a row that also
/// carries a branch, and the owner is the half that is the same for every repo
/// you own. It is not lost: the picker states it under the name, and the
/// placeholder sentence above spells the whole thing out.
pub(crate) fn repo_chip_label(name: &str) -> &str {
    let bare = name.rsplit('/').next().unwrap_or(name);
    if bare.is_empty() {
        name
    } else {
        bare
    }
}

/// The branch pill's face. `Default` — not "Default branch" — when none has
/// been resolved: it is what `create_chat` with no base branch does, so it is
/// a value rather than a placeholder, and it fits a pill.
pub(crate) fn branch_chip_label(branch: Option<&str>) -> &str {
    branch.filter(|b| !b.is_empty()).unwrap_or("Default")
}

/// The model pill's face. `Model` before a choice, because until one is made
/// there is nothing true to say and the pill is the thing being asked for;
/// `Default` for the one case the picker offers the manager's own; the
/// catalogue name otherwise.
pub(crate) fn new_model_label(model: Option<&str>, models: &[ModelInfo]) -> String {
    match model {
        None => "Model".to_owned(),
        Some("") => "Default".to_owned(),
        Some(reference) => code_chip_label(Some(reference), models),
    }
}

/// Whether the session can be started.
///
/// The model is in here and it is the change: the old form called it
/// "Model (optional)", which meant most sessions ran on whatever the manager
/// happened to default to. It is the one parameter that decides what the work
/// costs, how good it is, and — through privacy hard rule 1 — who gets to see
/// the code, so it is chosen, not defaulted into.
///
/// The task is required where the chat composer takes a photo with nothing
/// said about it as a message, and the difference is not an oversight: this
/// text is also the session's name — the manager titles a chat from it, and
/// falls back to the chat id — so a session started on an attachment alone
/// arrives in the list called `personal-ai-setup-9f3403`. The attach button
/// beside the field is for the screenshot the sentence is *about*.
pub(crate) fn can_start(repo: &str, model: Option<&str>, task: &str) -> bool {
    !repo.is_empty() && model.is_some() && !task.trim().is_empty()
}

/// One repo per row: the bare name, the owner under it, and the one flag about
/// a repo this app acts on.
///
/// Owner *under* the name rather than above it, which is where the reference
/// puts it: this app's grammar is name-then-explanation everywhere else (the
/// mode picker, every settings row), and inverting one list would make the
/// same component read two ways.
pub(crate) fn repo_choices(repos: &[RepoEntry]) -> Vec<SettingChoice> {
    repos
        .iter()
        .map(|r| {
            let owner = r.name.rsplit_once('/').map(|(o, _)| o.to_owned());
            let note = match (owner, r.public_throwaway) {
                (Some(o), true) => Some(format!("{o} · public throwaway")),
                (Some(o), false) => Some(o),
                (None, true) => Some("public throwaway".to_owned()),
                (None, false) => None,
            };
            SettingChoice::new(&r.name, repo_chip_label(&r.name)).with_note(note)
        })
        .collect()
}

/// One branch per row, the repo's own marked `Default` and listed first — the
/// reference's grammar, and the only fact about a branch this screen knows
/// that the name does not already carry.
///
/// The manager already sorts and already puts the default first, so this only
/// has to mark it; filtering it out of the tail is what stops it appearing
/// twice.
pub(crate) fn branch_choices(list: &BranchList) -> Vec<SettingChoice> {
    let mut rows: Vec<SettingChoice> = Vec::with_capacity(list.names.len());
    if let Some(default) = list.default.as_deref() {
        rows.push(SettingChoice::new(default, default).with_note(Some("Default".to_owned())));
    }
    rows.extend(
        list.names
            .iter()
            .filter(|n| Some(n.as_str()) != list.default.as_deref())
            .map(|n| SettingChoice::new(n, n)),
    );
    rows
}

/// The rows the model sheet offers, and how many were withheld.
///
/// The empty catalogue is not an error state. `/config/providers` is a route
/// on a chat's own server, and a manager with no chat on it has none to ask —
/// so what is offered then is the one model that is reachable without a
/// catalogue, which is the manager's own default, as a real value rather than
/// as a field left blank. Choosing it is still choosing.
///
/// `loading` is the difference between "there is no catalogue" and "the
/// catalogue has not arrived", and it has to be asked because the fetch starts
/// on the same tap that opens this sheet — so on every first open the list is
/// empty and in flight at once. Offering the escape hatch then would make the
/// manager's default the fastest thing on screen every time, which is the
/// whole of what "a model is chosen, never defaulted into" is against. While
/// it is in flight this offers nothing and the sheet says why.
pub(crate) fn model_sheet_choices(
    models: &[ModelInfo],
    allow_free: bool,
    loading: bool,
) -> (Vec<SettingChoice>, usize) {
    if loading {
        return (Vec::new(), 0);
    }
    if models.is_empty() {
        return (
            vec![
                SettingChoice::new("", "The server's default model").with_note(Some(
                    "The manager picks it. The catalogue lives inside a session's \
                     container, and this one has none to ask yet."
                        .to_owned(),
                )),
            ],
            0,
        );
    }
    let (offered, withheld) = offered_models(models, allow_free);
    (model_choices(&offered), withheld)
}

/// What the mode pill starts on.
///
/// `None`, and the pill then reads `Build` — the agent a turn whose body names
/// none runs as, which is what a new session with nothing picked will do.
/// Resolved rather than hard-coded once the borrowed agent list lands.
const fn initial_mode() -> Option<String> {
    None
}

/// Point the session at `name`.
///
/// Three things belong to a repo rather than to the screen, and all three have
/// to move with it: its branches, the branch chosen out of them, and whether a
/// model that trains on its input may see it. That last one is the reason this
/// is a function rather than a `repo.set(...)` in the handler — a free model
/// picked while a public throwaway was selected must not ride into a repo that
/// is not one. The manager would refuse it at create time, and a refusal after
/// the fact is a worse way to learn hard rule 1 than the pill going blank in
/// front of you.
fn choose_repo(
    ctx: &AppCtx,
    name: &str,
    mut repo: Signal<String>,
    mut branch: Signal<Option<String>>,
    mut model: Signal<Option<String>>,
) {
    if *repo.peek() == name {
        return;
    }
    branch.set(None);
    // Bound to a local before the write: a `peek()` guard used as a match
    // scrutinee stays alive across the arms, and `set` on the same signal
    // inside one is what aborted the app the first time this shape was written
    // (see `send_code_prompt`).
    let picked = model.peek().clone();
    if let Some(reference) = picked {
        if !reference.is_empty() && is_free_model(&reference) && !repo_allows_free_models(ctx, name)
        {
            model.set(None);
            crate::state::show_toast(
                ctx,
                "That model trains on its input — cleared, because this repo is \
                 not a public throwaway.",
            );
        }
    }
    repo.set(name.to_owned());
    ensure_code_branches(ctx, name);
}

/// The new-session screen: a composer, not a form.
///
/// The reference app's flow, and the reason it is the right shape here: what
/// you are doing is writing the first message. The parameters of the session
/// are pills under the field, each opening a sheet, and the field's placeholder
/// is a sentence naming them — so the screen states its own configuration in
/// the one place you are already looking, instead of in three labelled boxes
/// you scroll past to reach the button.
///
/// What is deliberately absent. There is no **environment** pill: the reference
/// has cloud environments and this app has none — nothing in the manager, in
/// `repos.json` or in `ChatMeta` carries one — so a pill there would be chrome
/// that decides nothing (rule 11). There is no **microphone** either; voice is
/// out of scope. And there is no **thinking effort**: a tier belongs to a model
/// and `set_code_model` clears it on every switch, so picking one before the
/// model is settled is picking a value the next tap throws away. The chat's own
/// settings chip takes it from the first turn on.
/// What the window's own bar calls the draft screen.
///
/// The pane's own header has no title at all — it carries a dismiss control
/// and nothing else, because on a phone "New code session" said less than the
/// field's placeholder does and said it twice (see [`compose_placeholder`]).
/// The window's bar is a different surface: it is the only thing on the
/// desktop that says which of the seven destinations the window is in and what
/// it has open, and leaving it blank while a draft is up says neither. The
/// string is the one the screen already gives its own scroller as an
/// `aria-label`, so this is the name it already had rather than a new one.
pub(crate) fn new_crumb() -> Crumb {
    Crumb::plain("New code session")
}

#[component]
pub fn CodeNewView() -> Element {
    use crate::code::Creation;

    let ctx = use_app_ctx();
    let repos = (ctx.code_repos)();
    let models = (ctx.code_models)();
    let models_loading = (ctx.code_models_loading)();
    let agents = (ctx.code_agents)();
    let agents_loading = (ctx.code_agents_loading)();
    let branches = (ctx.code_branches)();

    let repo = use_signal(String::new);
    let mut branch = use_signal(|| None::<String>);
    let model = use_signal(|| None::<String>);
    let agent = use_signal(initial_mode);
    // SEEDED FROM WHATEVER STARTED THIS SCREEN, and since #281 that is
    // nothing: the desktop composer gained the model, the mode and the
    // attach tray and creates the session in place, so this screen is the
    // phone's alone and the seed is always empty here.
    // `crate::state::AppCtx::new_task` says what is left to do about that
    // and why it was not done there.
    //
    // TAKEN RATHER THAN READ, for the reason the dismiss button below clears
    // its tray: leaving the carrier full would resurrect a sentence already
    // sent the next time this screen opened. It empties during the first
    // render and cannot loop — `peek` does not subscribe, so nothing in this
    // component re-runs for the write.
    let mut task = use_signal(move || {
        let mut carried = ctx.new_task;
        let seed = carried.peek().clone();
        carried.set(String::new());
        seed
    });
    let mut sheet = use_signal(|| None::<NewPill>);

    // WHERE THE READER ALREADY SAID, IF THEY SAID IT — else the first
    // allowlisted repo, as the form did.
    //
    // Both arms go through `choose_repo`, so the branch fetch it starts happens
    // here too and the pill can say `main` before anything is tapped. The
    // carried arm then puts the base back, because `choose_repo` clears it by
    // design: it cannot know the branch it is handed belongs to the repo it is
    // being pointed at, and here it does.
    //
    // The carrier is READ, not taken (`crate::code::RepoSelection`): stepping into
    // this screen and back out must leave the home composer's chips saying what
    // they said. `new_task` beside it is taken, because a sentence is spent
    // when it is sent and a repo is a standing preference.
    if (ctx.code_repos_status)() == crate::code::PickerStatus::Loaded
        && !repo.peek().is_empty()
        && !repos.iter().any(|entry| entry.name == *repo.peek())
    {
        choose_repo(&ctx, "", repo, branch, model);
    }
    if repo.peek().is_empty() {
        let carried = ctx.new_where.peek().clone();
        if carried.repo.is_empty() {
            if let Some(first) = repos.first() {
                choose_repo(&ctx, &first.name, repo, branch, model);
            }
        } else {
            choose_repo(&ctx, &carried.repo, repo, branch, model);
            if carried.base_branch.is_some() {
                branch.set(carried.base_branch);
            }
        }
    }
    // Seeded from the answer rather than fetched by the pill: the sentence in
    // the placeholder names the branch, so it has to be resolved before the
    // reader has any reason to open the sheet.
    if branch.peek().is_none() && branches.repo == *repo.peek() {
        if let Some(default) = branches.default.clone() {
            branch.set(Some(default));
        }
    }

    let placeholder = compose_placeholder(&repo(), branch().as_deref());
    let (creation, attempt) = crate::code::creation(&ctx);
    let ready = can_start(&repo(), model().as_deref(), &task()) && creation.can_start();
    // Resolved once and fed to all four places that would otherwise read the
    // raw signal — the chip's label, its icon, the picker's tick and the agent
    // the session is created with — exactly as `CodeChatView` does it. Reading
    // the signal raw in one place and `resolve_agent` in another is how the
    // chip came to say `Build` on a server whose list has no `build` while the
    // sheet it opened ticked `Plan`.
    //
    // `None` (no list yet) is not a gap: the label falls back to
    // `DEFAULT_AGENT` and the spec carries no agent, and those two agree —
    // a prompt body naming none runs as `build`.
    let resolved = resolve_agent(agent().as_deref(), &agents).map(str::to_owned);
    // A copy for the send handler, which is a `move` closure and so must own
    // what it puts in the spec; the chip below still has to read the original.
    let start_agent = resolved.clone();

    rsx! {
        header { class: "topbar",
            // A dismiss, not a back chevron: this screen has no stack of its
            // own and leaving it discards a draft, which is what ✕ means and
            // what ‹ does not. No title beside it — the placeholder below is
            // the sentence that names the screen.
            button {
                class: "icon-btn back",
                title: "Discard this session",
                "aria-label": "Discard this session",
                onclick: move |_| {
                    let mut screen = ctx.code_screen;
                    // Discard means discard: the draft dies with the scope,
                    // and so must the photos picked beside it. They are in a
                    // tray of their own, so this cannot reach into the chat
                    // you were last in.
                    ctx.new_attachments.clone().set(Vec::new());
                    screen.set(CodeScreen::List);
                },
                Icon { name: "close" }
            }
        }

        // The page IS the field. Not a `.scroll`: the textarea is its own
        // scroller, so a long draft scrolls inside it rather than sliding
        // under the pills, and there is nothing here to refresh — no
        // `data-refresh`, so neither the phone's pull nor the desktop's ⌘R
        // finds anything to fetch.
        main { class: "compose", "aria-label": "New code session",
            textarea {
                class: "compose-field",
                placeholder: "{placeholder}",
                value: "{task}",
                oninput: move |e| task.set(e.value()),
            }
        }

        // No card around it (`bare`): the field is not inside it, so a bordered
        // box here would be a rectangle drawn around six capsules that already
        // carry their own edges.
        footer { class: "composer bare",
            if creation == Creation::AwaitingList {
                button {
                    class: "btn secondary",
                    disabled: (ctx.code_chats_loading)(),
                    onclick: move |_| {
                        crate::code::spawn_code(&ctx, async move {
                            refresh_code_chats(&ctx).await;
                        });
                    },
                    "Refresh sessions"
                }
            } else if creation == Creation::Listed {
                section {
                    class: "hint",
                    aria_label: "Refreshed sessions",
                    tabindex: "0",
                    max_height: "20vh",
                    overflow_y: "auto",
                    p { "Creation uncertain. Check these sessions before starting another." }
                    if ctx.code_chats.read().is_empty() {
                        p { "No sessions found." }
                    }
                    for chat in ctx.code_chats.read().iter() {
                        div { key: "{chat.id}",
                            strong { "{chat.title}" }
                            if let Some(location) = chat_where(&chat.repo, &chat.branch) {
                                p { "{location}" }
                            }
                        }
                    }
                }
            }
            AttachTray { target: AttachTarget::Code, conversation: NEW_CONVERSATION.to_owned() }

            // Row one — what the session runs ON, and outlives every turn.
            div { class: "composer-row",
                div { class: "chip-row",
                    button {
                        class: "composer-chip action repo",
                        title: "Repository",
                        onclick: move |_| sheet.set(Some(NewPill::Repo)),
                        Icon { name: "repo" }
                        span { class: "chip-label",
                            span { class: "chip-name", "{repo_chip_label(&repo())}" }
                        }
                    }
                    button {
                        class: "composer-chip action branch",
                        title: "Base branch",
                        onclick: move |_| {
                            ensure_code_branches(&ctx, &repo.peek());
                            sheet.set(Some(NewPill::Branch));
                        },
                        Icon { name: "git-branch" }
                        span { class: "chip-label",
                            span { class: "chip-name", "{branch_chip_label(branch().as_deref())}" }
                        }
                    }
                }
            }

            // Row two — what its first turn runs AS, and the action. Same shape
            // as both chat composers: a one-line chip block, and a send button
            // outside it that stays pinned to the trailing edge.
            div { class: "composer-row",
                div { class: "chip-row",
                    AttachButton {
                        target: AttachTarget::Code,
                        conversation: NEW_CONVERSATION.to_owned(),
                    }
                    button {
                        // `needed` while it is empty: the send button beside it
                        // is disabled, and a disabled button says nothing about
                        // which of three pills is why. Rule 8 — state is a dot
                        // — and the same dot the list puts on a chat that is
                        // waiting on you.
                        class: if model().is_none() {
                            "composer-chip action model needed"
                        } else {
                            "composer-chip action model"
                        },
                        title: "Model — pick one to start",
                        onclick: move |_| {
                            ensure_code_catalogue(&ctx);
                            sheet.set(Some(NewPill::Model));
                        },
                        span { class: "chip-label",
                            span { class: "chip-model",
                                "{new_model_label(model().as_deref(), &models)}"
                            }
                        }
                        Icon { name: "chevron-down" }
                    }
                    button {
                        class: "composer-chip action mode",
                        title: "Mode",
                        onclick: move |_| {
                            ensure_code_agent_list(&ctx, &repo.peek());
                            sheet.set(Some(NewPill::Mode));
                        },
                        Icon { name: mode_icon(resolved.as_deref().unwrap_or(DEFAULT_AGENT)) }
                        span { class: "chip-label", "{code_mode_label(resolved.as_deref())}" }
                    }
                }
                button {
                    class: "send",
                    title: "Start the session",
                    disabled: !ready,
                    onclick: move |_| {
                        if !ready {
                            return;
                        }
                        // Lifted before the create: by the time the first
                        // prompt goes out this screen is gone, replaced by the
                        // chat it made. `new_code_chat` empties the tray once
                        // the create has succeeded.
                        let files = ctx.new_attachments.peek().clone();
                        new_code_chat(
                            &ctx,
                            attempt,
                            NewCodeChatSpec {
                                repo: repo.peek().clone(),
                                task: task.peek().trim().to_owned(),
                                model: model.peek().clone().filter(|m| !m.is_empty()),
                                // The resolved name, not the raw signal: what
                                // the chip claims is what the session is
                                // created with, and the first turn no longer
                                // depends on whether `GET /agent` for the new
                                // chat happened to land inside the second
                                // `new_code_chat` waits before sending.
                                agent: start_agent.clone(),
                                base_branch: branch.peek().clone(),
                            },
                            files,
                        );
                    },
                    Icon { name: "arrow-up" }
                }
            }
        }

        {new_session_sheet(
            &ctx,
            NewSheet { sheet, repo, branch, model, agent },
            &NewLists { repos: &repos, models: &models, agents: &agents, branches: &branches },
            models_loading,
            agents_loading,
        )}
    }
}

pub(crate) const fn empty_repos(status: crate::code::PickerStatus) -> &'static str {
    use crate::code::PickerStatus;
    match status {
        PickerStatus::Idle => "Connect to the Code server to load repositories.",
        PickerStatus::Loading => "Loading repositories…",
        PickerStatus::Failed => "Could not load repositories.",
        PickerStatus::Unsupported => "This manager cannot list repositories.",
        PickerStatus::Loaded => "The manager's allowlist is empty — nothing to start a session on.",
    }
}

pub(crate) const fn empty_branches(status: crate::code::PickerStatus) -> &'static str {
    use crate::code::PickerStatus;
    match status {
        PickerStatus::Loading => "Asking GitHub for this repo's branches…",
        PickerStatus::Failed => "Could not load branches.",
        PickerStatus::Idle => "Choose a repository first.",
        PickerStatus::Unsupported => {
            "This manager cannot list branches — the session starts on the repo's default."
        }
        PickerStatus::Loaded => "This repository has no branches.",
    }
}

/// The five signals the new-session sheets write back into.
///
/// Grouped rather than passed one by one: they are one screen's worth of
/// state, they always travel together, and five bare `Signal`s in an argument
/// list is five chances to swap two of the same type.
#[derive(Clone, Copy)]
struct NewSheet {
    sheet: Signal<Option<NewPill>>,
    repo: Signal<String>,
    branch: Signal<Option<String>>,
    model: Signal<Option<String>>,
    agent: Signal<Option<String>>,
}

/// What the sheets read. Borrowed from the caller rather than re-read here:
/// every one of these is already `read` by the composer above, and reading
/// them again would subscribe the sheet to signals it is already subscribed
/// to.
struct NewLists<'a> {
    repos: &'a [RepoEntry],
    models: &'a [ModelInfo],
    agents: &'a [Agent],
    branches: &'a BranchList,
}

/// Whichever pill's sheet is open.
///
/// Built here rather than inline for the reason `code_setting_rows` is: this
/// screen re-renders on every keystroke in the field, and the model list is
/// n² in the catalogue with a `String` per model.
fn new_session_sheet(
    ctx: &AppCtx,
    mut s: NewSheet,
    lists: &NewLists<'_>,
    models_loading: bool,
    agents_loading: bool,
) -> Element {
    let ctx = *ctx;
    match (s.sheet)() {
        None => rsx! {},
        Some(NewPill::Repo) => {
            let count = lists.repos.len();
            rsx! {
                ChoicePickerSheet {
                    title: "Repositories ({count})",
                    backend: "code agent",
                    subtitle: "from the brain's allowlist",
                    choices: repo_choices(lists.repos),
                    current: Some((s.repo)()),
                    empty: empty_repos((ctx.code_repos_status)()),
                    onretry: ((ctx.code_repos_status)() == crate::code::PickerStatus::Failed)
                        .then(|| EventHandler::new(move |()| crate::code::retry_code_repos(&ctx))),
                    onchoose: move |value: String| {
                        choose_repo(&ctx, &value, s.repo, s.branch, s.model);
                        s.sheet.set(None);
                    },
                    onclose: move |()| s.sheet.set(None),
                }
            }
        }
        Some(NewPill::Branch) => rsx! {
            ChoicePickerSheet {
                title: "Choose base branch",
                backend: "code agent",
                subtitle: "the session's own branch is cut from this one",
                // The manager stops at 500. Said above the rows, because with
                // a filter over a list that has been cut short, "Nothing
                // matches" about a branch that exists is a lie the reader has
                // no way to catch.
                note: lists.branches.truncated.then(|| {
                    format!(
                        "{} branches — this repo has more than the manager will \
                         read, so one that is missing here may still exist.",
                        lists.branches.names.len(),
                    )
                }),
                choices: branch_choices(lists.branches),
                current: (s.branch)(),
                empty: empty_branches(lists.branches.status),
                onretry: (lists.branches.status == crate::code::PickerStatus::Failed)
                    .then(|| EventHandler::new(move |()| crate::code::retry_code_branches(&ctx, &s.repo.peek()))),
                onchoose: move |value: String| {
                    s.branch.set(Some(value));
                    s.sheet.set(None);
                },
                onclose: move |()| s.sheet.set(None),
            }
        },
        Some(NewPill::Model) => new_model_sheet(&ctx, s, lists.models, models_loading),
        Some(NewPill::Mode) => new_mode_sheet(&ctx, s, lists.agents, agents_loading),
    }
}

/// The model pill's sheet.
fn new_model_sheet(ctx: &AppCtx, mut s: NewSheet, models: &[ModelInfo], loading: bool) -> Element {
    let ctx = *ctx;
    let allow_free = repo_allows_free_models(&ctx, &(s.repo)());
    let (choices, withheld) = model_sheet_choices(models, allow_free, loading);
    // No loading line here: `fetch_models` never runs against a catalogue it
    // already has, so a fetch in flight is always an empty list, and the empty
    // state below is already saying it. Two sentences saying one thing is how
    // a sheet ends up with more chrome than choices.
    let note = withheld_note(withheld);
    rsx! {
        ChoicePickerSheet {
            title: "Select model",
            backend: "code agent",
            subtitle: "the session runs on this from its first message",
            note,
            choices,
            current: (s.model)(),
            // Two ways to reach this. In flight, where the note above says the
            // same thing in more words and the escape-hatch row is deliberately
            // not being offered yet. And settled, with a catalogue every model
            // of which this repo may not see — which is a dead end, so it says
            // the way out: the manager's own default is not offered as an
            // escape there, because it would be one of these same models with
            // the rule not applied to it.
            empty: if loading {
                "Asking a session's container for its model catalogue…"
            } else {
                "Every model this server offers trains on its input, and this \
                 repo is not a public throwaway — start this session on a repo \
                 flagged public_throwaway, or give the server a model that does \
                 not train."
            },
            onchoose: move |value: String| {
                s.model.set(Some(value));
                s.sheet.set(None);
            },
            onclose: move |()| s.sheet.set(None),
        }
    }
}

/// The mode pill's sheet.
fn new_mode_sheet(ctx: &AppCtx, mut s: NewSheet, agents: &[Agent], loading: bool) -> Element {
    let ctx = *ctx;
    // Whose list this is, said out loud when it is not this repo's. `GET
    // /agent` is a route on a chat's own server and this repo may have none, so
    // the app borrows one — and a repository can define agents of its own
    // (`.opencode/agent/`), which makes a borrowed list a good guess rather
    // than an answer. `ensure_code_agent_list` asks a container of this repo's
    // whenever one exists, so this line is the case where none did.
    let note = borrowed_agents_from(&ctx, &(s.repo)()).map(|donor| {
        format!(
            "Borrowed from {donor} — nothing on this repo to ask, and a \
             repository can define agents of its own."
        )
    });
    rsx! {
        ChoicePickerSheet {
            title: "Select mode",
            backend: "code agent",
            subtitle: "how the first turn runs",
            note,
            choices: agent_choices(agents),
            // Resolved, not raw — the same expression the chip's label and icon
            // are built from, so the tick and the pill cannot disagree about
            // which agent the first turn runs as.
            current: resolve_agent((s.agent)().as_deref(), agents).map(str::to_owned),
            empty: if loading {
                "Asking a session's container which agents it has…"
            } else {
                "No agent list yet — the session starts on the server's default."
            },
            onchoose: move |value: String| {
                s.agent.set(Some(value));
                s.sheet.set(None);
            },
            onclose: move |()| s.sheet.set(None),
        }
    }
}

/// The transcript's scroller, named so the pin and the scroll-to-bottom
/// button address the same element.
const SCROLL_ID: &str = "code-chat-scroll";

/// Where a code chat is: the repo, and the branch when there is one.
///
/// The same sentence the header below builds out of three rsx nodes, written
/// a second time rather than shared — and that is deliberate. Collapsing those
/// three into one interpolation would put a `<!--placeholder-->` where a
/// branchless repo renders nothing today, which is a change to the phone's DOM
/// for a screen this work is not about. `the_window_bar_says_what_the_pane_
/// says` below is what holds the two in step instead.
fn chat_where(repo: &str, branch: &str) -> Option<String> {
    match (repo, branch) {
        ("", _) => None,
        (repo, "") => Some(repo.to_owned()),
        (repo, branch) => Some(format!("{repo} · {branch}")),
    }
}

/// What the open code chat is called, once.
///
/// Read by two things that are never on screen together: the header below,
/// and — on the desktop — the window's own bar, which takes the heading out of
/// the pane and paints it in `.shell-chrome` instead
/// (`src/shell/desktop/mod.rs`, `assets/desktop/`).
pub(crate) fn chat_crumb(ctx: &AppCtx) -> Crumb {
    let chat = ctx.code_chat.read();
    Crumb::detailed(chat.title.clone(), chat_where(&chat.repo, &chat.branch))
}

/// Which of the action row's two chips there is anything behind — Diff, then
/// Pull requests. `None` on either side means that half has not answered yet.
///
/// **A chip is a claim that there is something to look at**, and #284 is that
/// claim made unconditionally: a session that had changed nothing and opened
/// nothing still offered `Diff` and `Pull requests · 0`, two controls leading
/// to two empty screens. So an answered-and-empty half loses its chip, and a
/// chat where both are empty loses the row.
///
/// **BOTH ANSWERS OR NEITHER, and that is the anti-flicker rule.** Until every
/// half has answered, the row is the row it has always been, so no chip can
/// ever arrive after the screen — not as a matter of timing but by
/// construction, since nothing is ever withheld while its answer is unknown.
///
/// MEASURED RATHER THAN FEARED, and the measurement corrected the fear. The
/// composer does not move: it is the last child of a column whose scroller
/// takes the slack, so `.composer`'s top is 756.44 on `desktop-code-chat` at
/// 1440x860 and 772 on `code-chat` at 402x874 with the row, without it, and
/// with it empty. What the row costs is 46px of TRANSCRIPT — 726 against 772
/// on the phone, 612.44 against 658.44 in the window — under a scroller
/// pinned to its bottom, so a chip landing late takes 46px off the top of
/// what is being read. That is the flicker, and it is worth avoiding without
/// being worth a chip that lies.
///
/// Settling the two halves independently would also cost the commonest empty
/// chat TWO of those instead of one, since the answers land far apart: the
/// pull requests come from the manager's own GitHub credential and need no
/// container, while the diff waits on the wake and the history load behind
/// `attach_chat`.
const fn action_chips(diff: Option<bool>, pulls: Option<bool>) -> (bool, bool) {
    match (diff, pulls) {
        (Some(diff), Some(pulls)) => (diff, pulls),
        _ => (true, true),
    }
}

#[component]
pub fn CodeChatView() -> Element {
    let ctx = use_app_ctx();
    let chat = (ctx.code_chat)();

    use_effect(move || {
        let _ = ctx.code_chat.read().items.len();
        crate::viewport::pin_transcript(SCROLL_ID);
    });

    let running = chat.turn_in_progress;
    // Cached transcript is read-only until the server is authoritative (A5).
    let can_send = !running && !chat.waking && !chat.loading;
    // Which conversation the composer's picks belong to — see the goose
    // composer for why it is passed down rather than read inside the pieces.
    let conversation = chat.chat_id.clone().unwrap_or_default();

    let models = (ctx.code_models)();
    let models_loading = (ctx.code_models_loading)();
    let agents = (ctx.code_agents)();
    let agents_loading = (ctx.code_agents_loading)();
    let mut sheet = use_signal(|| false);
    let mut mode_sheet = use_signal(|| false);
    let epoch = (ctx.code_epoch)();
    let mut chat_confirm_delete = use_signal(|| None::<u64>);
    let mut menu = use_signal(|| None::<u64>);
    let chip_label = code_chip_label(chat.model.as_deref(), &models);
    // Resolves once and feeds the three readers — the label, the chip's icon
    // and the picker's tick — so the chip, its mark and the checked row can
    // never disagree about which agent the next turn runs as.
    let agent = resolve_agent(chat.agent.as_deref(), &agents).map(str::to_owned);
    let mode_label = code_mode_label(agent.as_deref());
    // No catalogue lookup: a model switch clears the tier (`set_code_model`)
    // and the server's own record arrives already filtered, so whatever is
    // here is a tier the next turn will really ask for.
    let effort = chip_effort(chat.effort.as_deref());
    // Three states per half, and both the chip and its count are decided out
    // of them: not asked yet, asked and empty, asked and not empty. `None`
    // here is the first of those — `loaded` is what tells it from the second
    // on each side (`DiffState::last_good`, `PullsState::loaded`).
    //
    // The count keeps the rule it always had: a number is only ever shown once
    // an answer backs it, so a diff nobody has read says "Diff" and not
    // "+0 −0".
    let (diff_answer, diff_totals) = {
        let d = ctx.code_diff.read();
        let has = (!d.files().is_empty()).then(|| d.totals());
        (
            (matches!(d.status, DiffStatus::Ready | DiffStatus::Refreshing))
                .then_some(has.is_some()),
            has,
        )
    };
    let (pulls_answer, pull_count) = {
        let p = ctx.code_pulls.read();
        let count = p.loaded.then(|| p.pulls.len());
        (count.map(|n| n > 0), count)
    };
    let (show_diff, show_pulls) = action_chips(diff_answer, pulls_answer);

    let heading = chat_crumb(&ctx).title;

    rsx! {
        header { class: "topbar",
            button {
                class: "icon-btn back",
                onclick: move |_| {
                    let mut screen = ctx.code_screen;
                    screen.set(CodeScreen::List);
                    crate::code::spawn_code(&ctx, async move {
                        refresh_code_chats(&ctx).await;
                        // The rows and the asks are one statement about the
                        // list. Refreshing half of it is how a chat that had
                        // gone quiet came back showing a fresh timestamp and
                        // no sign that it was blocked.
                        refresh_code_permissions(&ctx).await;
                    });
                },
                Icon { name: "chevron-left" }
            }
            div { class: "titlegroup",
                // The same expression the window's bar reads. The substituted
                // value is byte-identical to the `{chat.title}` it replaces,
                // so the phone's captured markup is unchanged.
                h1 { class: "title ellipsis", "{heading}" }
                if !chat.repo.is_empty() {
                    span { class: "subtitle ellipsis",
                        "{chat.repo}"
                        if !chat.branch.is_empty() {
                            " · {chat.branch}"
                        }
                    }
                }
            }
            div { class: "topbar-actions",
                button {
                    class: "icon-btn",
                    title: "New session",
                    onclick: move |_| {
                        let mut screen = ctx.code_screen;
                        screen.set(CodeScreen::New);
                    },
                    Icon { name: "plus" }
                }
                OverflowButton { onopen: move |()| menu.set(Some(epoch)) }
            }
        }

        main { class: "scroll chat", id: SCROLL_ID,
            if chat.waking {
                div { class: "banner",
                    "Waking the container — showing the cached transcript…"
                }
            }
            if chat.loading && chat.items.is_empty() {
                p { class: "empty", "Loading history…" }
            }
            {render_transcript(&chat.items, &chat.marks)}
            if running {
                div { class: "typing",
                    span { class: "dot-anim" }
                    span { class: "dot-anim" }
                    span { class: "dot-anim" }
                }
            }
        }

        ScrollToBottom { scroller: SCROLL_ID }

        // Above the composer, not inside it. Diff and PR are about the work
        // the session has produced; the composer is about the next thing you
        // say to it. Putting them in the chip row also put them in a fixed
        // budget of horizontal space they had to share with the model name.
        //
        // The row itself goes when both chips do, rather than rendering empty:
        // it carries 2px of its own padding and an 8px bottom margin
        // (`assets/shared.css`, and `assets/desktop/80-measure.css` for the
        // gutter it takes from `--measure`), so an empty one leaves 12px of
        // nothing between the transcript and the composer. Measured on
        // `code-chat` at 402x874: 46px of gap with both chips, 12 with the row
        // kept and emptied, 0 with the row gone.
        if show_diff || show_pulls {
            div { class: "action-row",
                if show_diff {
                    button {
                        class: "action-chip",
                        title: "Review the session's changes",
                        onclick: move |_| open_code_diff(&ctx),
                        Icon { name: "diff" }
                        "Diff"
                        if let Some((added, removed)) = diff_totals {
                            span { class: "stat add", "+{added}" }
                            span { class: "stat del", "−{removed}" }
                        }
                    }
                }
                // Never disabled, unlike the composer beside it: the manager
                // answers this from GitHub, so it works while the container is
                // still waking and while a turn is running.
                if show_pulls {
                    button {
                        class: "action-chip",
                        title: "Pull requests from this branch",
                        onclick: move |_| open_code_pulls(&ctx),
                        Icon { name: "pull-request" }
                        "Pull requests"
                        if let Some(count) = pull_count {
                            span { class: "stat count", "{count}" }
                        }
                    }
                }
            }
        }

        if chat.delivery_uncertain {
            p { class: "error-box", "Delivery uncertain" }
        }
        CodeCompose {
            conversation,
            waking: chat.waking,
            running,
            can_send,
            chip_label,
            effort,
            agent: agent.clone(),
            mode_label,
            onsettings: move |()| {
                ensure_code_models(&ctx);
                sheet.set(true);
            },
            onmode: move |()| {
                ensure_code_agents(&ctx);
                mode_sheet.set(true);
            },
        }

        if sheet() {
            // Built here rather than beside `chip_label`: this component
            // re-renders on every keystroke and every streamed part, and the
            // row list is n^2 in the catalogue with a String per model.
            SessionSettingsSheet {
                backend: "code agent",
                rows: code_setting_rows(&ctx, &models, models_loading),
                onchoose: move |(id, value): (String, String)| match id.as_str() {
                    ROW_MODEL => set_code_model(&ctx, &value),
                    ROW_EFFORT => set_code_effort(
                        &ctx,
                        if value.is_empty() { None } else { Some(value.as_str()) },
                    ),
                    _ => {}
                },
                onclose: move |()| sheet.set(false),
            }
        }

        if mode_sheet() {
            ChoicePickerSheet {
                title: "Select mode",
                backend: "code agent",
                choices: agent_choices(&agents),
                // The resolved agent, not the raw one, so the picker opens
                // with a row already ticked rather than with nothing marked
                // while the chip beside it names something.
                current: agent,
                empty: if agents_loading {
                    "Asking the chat server which agents it has…"
                } else {
                    "This chat server offers no agent you can run a session on."
                },
                onchoose: move |value: String| {
                    set_code_agent(&ctx, &value);
                    mode_sheet.set(false);
                },
                onclose: move |()| mode_sheet.set(false),
            }
        }

        if menu() == Some(epoch) {
            OverflowSheet {
                items: vec![MenuItem { icon: "trash", label: "Delete session", danger: true }],
                onpick: move |_| {
                    menu.set(None);
                    chat_confirm_delete.set(Some(epoch));
                },
                onclose: move |()| menu.set(None),
            }
        }

        if chat_confirm_delete() == Some(epoch) {
            ConfirmDelete {
                title: "Delete this session?",
                body: "The chat and its workspace both go — any work on the \
                       branch that has not been pushed goes with them.",
                on_cancel: move |()| chat_confirm_delete.set(None),
                on_confirm: move |()| {
                    if *ctx.code_epoch.peek() != epoch || *chat_confirm_delete.peek() != Some(epoch) {
                        return;
                    }
                    chat_confirm_delete.set(None);
                    let Some(id) = ctx.code_chat.peek().chat_id.clone() else {
                        return;
                    };
                    ctx.code_screen.clone().set(CodeScreen::List);
                    delete_code_chat_and_workspace(&ctx, id);
                },
            }
        }
    }
}

/// THE THING YOU TYPE INTO on the code half, its own component for the reason
/// the goose composer (`ChatCompose`, `src/views/chat.rs`) is: `value:
/// "{draft}"` is a read of
/// `AppCtx::code_draft`, and whichever scope performs it is the scope one
/// character marks dirty. In [`CodeChatView`] that was the scope that also
/// calls [`render_transcript`] — the same shared renderer, so the same
/// per-keystroke re-parse of every Assistant and Thought item in the session.
///
/// The draft stays on `AppCtx` here too, and `AppCtx::code_draft` names a
/// second reason of its own: the review screen is a screen, so opening it
/// unmounts this component, and the workflow the review screen exists for is
/// "type a correction, go check what the agent changed, come back and send".
///
/// `waking` is a prop rather than a read of `ctx.code_chat`, like everything
/// else here, because the point is to keep a signal that changes on every
/// streamed part out of this scope entirely.
#[component]
fn CodeCompose(
    conversation: String,
    waking: bool,
    running: bool,
    can_send: bool,
    chip_label: String,
    effort: Option<String>,
    agent: Option<String>,
    mode_label: String,
    onsettings: EventHandler<()>,
    onmode: EventHandler<()>,
) -> Element {
    let ctx = use_app_ctx();
    // Not a `use_signal`: the draft outlives this screen (see
    // `AppCtx::code_draft`).
    let mut draft = ctx.code_draft;

    let mut submit = move || {
        let text = draft.peek().trim().to_string();
        let files = ctx.code_attachments.peek().clone();
        if text.is_empty() && files.is_empty() {
            return;
        }
        // Emptied once the message is on its way; a request that then fails
        // is `send_code_prompt`'s to put right, since it is answered long
        // after this returns (see the goose composer for the same shape).
        if send_code_prompt(&ctx, text, &files) {
            draft.set(String::new());
            // Your own message always takes you back to the bottom, whatever
            // you had scrolled up to read.
            crate::viewport::scroll_to_bottom(SCROLL_ID);
            ctx.code_attachments.clone().set(Vec::new());
        }
    };

    rsx! {
        footer { class: "composer",
            AttachTray { target: AttachTarget::Code, conversation: conversation.clone() }
            textarea {
                class: "input",
                placeholder: if waking { "Waking…" } else { "Message the code agent…" },
                value: "{draft}",
                rows: 1,
                disabled: waking,
                oninput: move |e| draft.set(e.value()),
                onkeydown: move |e| {
                    if e.key() == Key::Enter && !e.modifiers().contains(Modifiers::SHIFT) {
                        e.prevent_default();
                        if can_send {
                            submit();
                        }
                    }
                },
            }
            div { class: "composer-row",
                // This box is one line and never more. The send button is
                // outside it, which is what keeps it pinned to the trailing
                // edge whatever the chips inside do.
                div { class: "chip-row",
                    AttachButton { target: AttachTarget::Code, conversation }
                    button {
                        class: "composer-chip action model",
                        title: "Session settings",
                        onclick: move |_| onsettings.call(()),
                        span { class: "chip-label",
                            span { class: "chip-model", "{chip_label}" }
                            if let Some(effort) = effort {
                                span { class: "chip-effort", "{effort}" }
                            }
                        }
                        Icon { name: "chevron-down" }
                    }
                    // Always offered, unlike goose's: whether this server has
                    // any agents is not known until the list is asked for, and
                    // an empty answer is reported inside the picker rather
                    // than by the chip going missing. The tap is a loud retry
                    // — `refresh_code_agents` has already asked quietly on
                    // open, because the chip's own label is resolved out of
                    // that list.
                    button {
                        class: "composer-chip action mode",
                        title: "Mode",
                        onclick: move |_| onmode.call(()),
                        Icon { name: mode_icon(agent.as_deref().unwrap_or(DEFAULT_AGENT)) }
                        span { class: "chip-label", "{mode_label}" }
                    }
                }
                if running {
                    button {
                        class: "send stop",
                        title: "Stop",
                        onclick: move |_| stop_code_turn(&ctx),
                        Icon { name: "stop" }
                    }
                } else {
                    button {
                        class: "send",
                        title: "Send",
                        disabled: !can_send,
                        onclick: move |_| submit(),
                        Icon { name: "arrow-up" }
                    }
                }
            }
        }
    }
}

/// The review screen: the session's cumulative diff, one collapsible band
/// per file.
///
/// **Unified, not split.** At 402px the two columns of a split view get
/// `(402 − 2×18 − 8) ÷ 2 = 179px`, about 24 monospace columns each.
/// `pub(crate) fn open_code_diff(` is 30 characters, so every real line wraps
/// on both sides — and to *different* heights on each side, which stops the
/// rows lining up. Lining the before and after up on one visual row is the
/// entire value of split view, so at this width it is not merely cramped, it
/// is self-defeating.
///
/// **Full width, and the only screen that is.** The scroller gives up the
/// page's gutter so each file's body can run edge to edge — 52 monospace
/// columns at 402pt where a card allowed 47 — while the head keeps that
/// gutter, because the head is chrome and the code is content. The soft-wrap
/// toggle is unaffected: a no-wrap body is still its own horizontal
/// scrollport, now one that starts at the screen's edge.
/// What the review screen counts under its own name.
///
/// One expression for the header's subtitle line and the window bar's.
fn diff_subtitle(ctx: &AppCtx) -> String {
    let diff = ctx.code_diff.read();
    let total = diff.files().len();
    let (added, removed) = diff.totals();
    if total == 0 {
        ctx.code_chat.read().title.clone()
    } else if total == 1 {
        format!("1 file · +{added} −{removed}")
    } else {
        format!("{total} files · +{added} −{removed}")
    }
}

/// What the window's own bar calls the review screen.
///
/// The title is a literal in both places rather than a shared constant,
/// because promoting the header's static text node to an interpolated one
/// would change the phone's captured markup for a screen whose rendering is
/// not what this is about. `the_window_bar_names_a_screen_the_way_the_pane_
/// does` below is what holds the two in step instead.
pub(crate) fn diff_crumb(ctx: &AppCtx) -> Crumb {
    Crumb::detailed("Review", Some(diff_subtitle(ctx)))
}

#[component]
pub fn CodeDiffView() -> Element {
    let ctx = use_app_ctx();
    let diff = (ctx.code_diff)();
    let wrap = (ctx.code_diff_wrap)();

    let total = diff.files().len();
    let reviewed = diff.reviewed_file_count();
    let subtitle = diff_subtitle(&ctx);
    let percent = (reviewed * 100).checked_div(total).unwrap_or(0);
    let loading = matches!(diff.status, DiffStatus::Loading | DiffStatus::Refreshing);
    let show_empty = diff.status == DiffStatus::Ready && diff.files().is_empty();
    let cards = diff
        .files()
        .iter()
        .map(|file| render_diff_file(&ctx, &diff, file, wrap));

    rsx! {
        header { class: "topbar",
            button {
                class: "icon-btn back",
                onclick: move |_| {
                    let mut screen = ctx.code_screen;
                    screen.set(CodeScreen::Chat);
                },
                Icon { name: "chevron-left" }
            }
            div { class: "titlegroup",
                h1 { class: "title ellipsis", "Review" }
                span { class: "subtitle ellipsis", "{subtitle}" }
            }
            div { class: "topbar-actions",
                button {
                    class: "icon-btn",
                    title: if wrap { "Scroll long lines instead of wrapping" } else { "Wrap long lines" },
                    "aria-pressed": "{wrap}",
                    onclick: move |_| {
                        let mut w = ctx.code_diff_wrap;
                        let next = !*w.peek();
                        w.set(next);
                    },
                    Icon { name: "wrap-text" }
                }
            }
        }

        main {
            class: "scroll diff",
            id: "code-diff-scroll",
            "data-refresh": "diff",
            "data-refreshing": "{loading}",
            if let DiffStatus::Failed(error) = &diff.status {
                p { class: "error-box", "{error}" }
                button { class: "btn", onclick: move |_| refresh_code_diff(&ctx), "Retry" }
            }
            if diff.status == DiffStatus::Loading {
                p { class: "empty", "Reading the working tree — waking the container if it was asleep…" }
            }
            if show_empty {
                p { class: "empty", "Nothing has changed on this branch yet." }
            }
            if total > 1 {
                div { class: "diff-progress",
                    span { class: "diff-progress-label", "{reviewed} of {total} files reviewed" }
                    if reviewed < total {
                        button {
                            class: "btn small secondary",
                            onclick: move |_| mark_all_diff_reviewed(&ctx),
                            "Mark all"
                        }
                    }
                }
                div { class: "diff-progress-track",
                    div { class: "diff-progress-fill", style: "width: {percent}%" }
                }
            }
            {cards}
        }
    }
}

/// The tooltip on a file that has already been marked reviewed.
///
/// THE LAST OF #161'S TEN, and the worst of them for a reason that is about the
/// attribute rather than about the sentence: a `title` is a HOVER tooltip, so
/// this string is only ever *read* on the desktop — the phone has no pointer to
/// rest — and until now it said "tap". The one shared string in this app whose
/// reader is known to be at a computer was the one telling them they were
/// holding a phone.
///
/// Both arms are kept rather than the phone's dropped, which is where this
/// differs from [`crate::shell::nav_tooltip`]. That one returns `None` on the
/// phone because the drawer's markup has to stay byte-identical to what the
/// gallery captured; here every `.diff-seen` in the store already carries a
/// `title` whichever shell dumped it, so dropping the attribute would be a
/// markup change made for a copy fix. The shape is
/// `views::chrome::row_action_words`'s instead: one gesture word per shell,
/// chosen at compile time, and the phone's byte-identical.
///
/// THE DEFECT IS IN THE STORE, which is how sure this is: `desktop-code-diff`
/// carries `title="Reviewed — tap to unmark"` on a `.diff-seen` with
/// `aria-pressed="true"`, and `code-diff` — the phone's — has no reviewed file
/// in it and so never rendered the sentence at all. The captured desktop frame
/// keeps the old wording until the next capture; nothing reads a `title` out of
/// that file, so no gate is stale, only the bytes.
///
/// Takes the `Shell` instead of reading [`Shell::CURRENT`] itself, for
/// [`crate::shell::this_device`]'s reason — `cargo test` runs on a host, where
/// `CURRENT` is always [`Shell::Desktop`], so the phone arm would be verified
/// by nothing.
///
/// The unreviewed tooltip stays a plain literal at the call site: "Mark
/// reviewed" names no gesture, so it is the same sentence on both shells and a
/// branch would only give the reader two ways to say one thing.
const fn diff_seen_title(shell: Shell) -> &'static str {
    match shell {
        Shell::Mobile => "Reviewed — tap to unmark",
        Shell::Desktop => "Reviewed — click to unmark",
    }
}

/// One file's band: a head you can scan, and a body that folds away
/// independently of every other file's.
fn render_diff_file(ctx: &AppCtx, state: &DiffState, file: &DiffFile, wrap: bool) -> Element {
    let ctx = *ctx;
    let path = file.info.file.clone();
    let (dir, name) = crate::diff::split_path(&file.info.file);
    let (dir, name) = (dir.to_owned(), name.to_owned());
    let fingerprint = file.fingerprint;
    let seen = state.is_reviewed(file);
    let open = state.is_open(file);
    let binary = file.info.is_binary();
    let deleted = file.info.status == FileStatus::Deleted;

    // Only for a band that is actually showing them. Re-hunking every file on
    // every render meant a session touching twenty files paid for twenty
    // parses to display one — and <details open=false> does not render its
    // children, so the work was thrown away.
    let rows = if open {
        Some(diff_rows(&ctx, state, file))
    } else {
        None
    };

    rsx! {
        details {
            key: "{path}",
            class: "diff-file",
            open,
            summary {
                class: "diff-file-head",
                // The native <summary> toggle is suppressed so `open` stays
                // the app's to decide: marking a file reviewed folds it, and
                // a DOM that had toggled itself would not hear about it.
                onclick: {
                    let path = path.clone();
                    move |e: Event<MouseData>| {
                        e.prevent_default();
                        toggle_diff_file(&ctx, &path);
                    }
                },
                // One line, GitLab's: chevron, path, counts, checkbox. The path
                // is the only thing that gives way — everything else is either
                // a fixed control or a number that cannot be shortened.
                //
                // The status badge rides in .diff-stat rather than in
                // .diff-path for two reasons. For a binary file the badge *is*
                // the stat — there are no counts — so putting it there keeps
                // every head the same three-part shape and the checkbox column
                // never moves down the list. And .diff-path's whole shrink
                // budget is promised to the filename by .diff-name's measured
                // max-width; an unshrinkable badge sharing that line would
                // overflow it.
                div { class: "diff-path",
                    if !dir.is_empty() {
                        span { class: "diff-dir", "{dir}" }
                    }
                    span { class: "diff-name", "{name}" }
                }
                div { class: "diff-stat",
                    if binary {
                        span { class: "diff-badge", "binary" }
                    } else {
                        if deleted {
                            span { class: "diff-badge", "deleted" }
                        }
                        if file.info.status == FileStatus::Added {
                            span { class: "diff-badge", "added" }
                        }
                        span { class: "add", "+{file.info.additions}" }
                        span { class: "del", "−{file.info.deletions}" }
                    }
                }
                // A trailing control inside a row-sized target: it stops the
                // click reaching the summary, the same way the list's trash
                // button does (design rule 9).
                //
                // Labelled, not a bare circle: a checked circle beside a
                // filename is the app's word for "reviewed" and nothing on
                // screen says so, which is a thing to be learned rather than
                // read. This screen borrows its whole grammar from GitLab's
                // review view, and GitLab writes the word beside a plain box —
                // which is exactly what this is.
                //
                // A real checkbox, not a lone tick: unchecked is an empty box,
                // so the unreviewed state carries no checkmark at all. A bare
                // tick that is present either way is what this replaced — it
                // read as decoration rather than as a control with a state.
                //
                // The box is drawn by CSS and only the tick is an icon. Drawing
                // the box as an SVG too put its fill somewhere the contrast
                // audit cannot follow — it walks up for the first opaque
                // background, and an SVG fill is not one, so it compared the
                // white tick against the head behind it and called 3.48:1
                // 1.08:1. A CSS background is a background, and measures.
                //
                // The tick is absent rather than transparent when unchecked:
                // an element held at opacity 0 is still measured, and it has
                // nothing to be measured against.
                //
                // The word is a <span> rather than a bare text node because
                // the button is a flex container: a bare node becomes an
                // anonymous flex item, which the gap does reach but no rule
                // ever can. It needs no class — .diff-seen styles it.
                button {
                    class: "diff-seen",
                    "aria-pressed": "{seen}",
                    title: if seen { diff_seen_title(Shell::CURRENT) } else { "Mark reviewed" },
                    onclick: move |e: Event<MouseData>| {
                        e.stop_propagation();
                        e.prevent_default();
                        toggle_diff_reviewed(&ctx, &path, fingerprint);
                    },
                    span { class: "cbox",
                        if seen {
                            Icon { name: "check" }
                        }
                    }
                    span { "Viewed" }
                }
            }
            // Rendered only when open: a closed band costs nothing, which is
            // what keeps a twenty-file diff cheap.
            if open {
                div { class: if wrap { "diff-body" } else { "diff-body nowrap" },
                    {rows.into_iter().flatten()}
                }
            }
        }
    }
}

/// The contents of one file's body: rows, collapsed bands, and the notes
/// that stand in for a body there is no point rendering.
fn diff_rows(ctx: &AppCtx, state: &DiffState, file: &DiffFile) -> Vec<Element> {
    let ctx = *ctx;
    let path = file.info.file.clone();
    let view = state.view.get(&path);
    let no_expansions = HashMap::new();
    let expanded = view.map_or(&no_expansions, |v| &v.expanded);

    let mut rows: Vec<Element> = Vec::new();
    if file.info.is_binary() {
        rows.push(rsx! {
            p { key: "binary-{path}", class: "diff-note", "Binary file — not shown." }
        });
        return rows;
    }
    // Nobody reviews a deletion line by line, and its patch is one `-` row
    // per line of the file that used to be there.
    if file.info.status == FileStatus::Deleted && !view.is_some_and(|v| v.show_removed) {
        rows.push(rsx! {
            p { key: "deleted-{path}", class: "diff-note",
                "File deleted · {file.info.deletions} lines removed"
            }
        });
        rows.push(rsx! {
            button {
                key: "reveal-{path}",
                class: "diff-skip",
                onclick: {
                    let path = path.clone();
                    move |_| reveal_removed_lines(&ctx, &path)
                },
                span { class: "diff-skip-label", "Show removed lines" }
            }
        });
        return rows;
    }
    if file.lines.is_empty() {
        rows.push(rsx! {
            p { key: "empty-{path}", class: "diff-note", "No line changes — file metadata only." }
        });
        return rows;
    }

    let rendered = crate::diff::blocks(&file.lines, &file.gaps, expanded);
    for block in &rendered.blocks {
        match *block {
            Block::Rows { start, end } => {
                for (offset, line) in file.lines[start..end].iter().enumerate() {
                    let index = start + offset;
                    rows.push(rsx! {
                        div { key: "l{index}", class: "{line.row_class()}",
                            span { class: "diff-sign", "{line.sign()}" }
                            span { class: "diff-code", "{line.text}" }
                        }
                    });
                    if line.no_newline {
                        rows.push(rsx! {
                            p { key: "n{index}", class: "diff-note", "No newline at end of file" }
                        });
                    }
                }
            }
            Block::Gap { key, hidden, at } => rows.push(rsx! {
                button {
                    key: "g{key}",
                    class: "diff-skip",
                    onclick: {
                        let path = path.clone();
                        move |_| expand_diff_gap(&ctx, &path, key, hidden)
                    },
                    span { class: "diff-skip-label", "⋯ {hidden} unchanged lines" }
                    span { class: "diff-skip-at", "{at}" }
                }
            }),
        }
    }
    if rendered.dropped > 0 {
        rows.push(rsx! {
            p { key: "capped-{path}", class: "diff-note",
                if rendered.dropped_changes > 0 {
                    "{rendered.dropped} more lines, {rendered.dropped_changes} of them changes — too long to render in one screen."
                } else {
                    "{rendered.dropped} more unchanged lines — too long to render in one screen."
                }
            }
        });
    }
    rows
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
///
/// One expression for the header's subtitle line and the window bar's.
fn pulls_subtitle(ctx: &AppCtx) -> String {
    let chat = ctx.code_chat.read();
    match (chat.repo.as_str(), chat.branch.as_str()) {
        ("", "") => chat.title.clone(),
        (repo, "") => repo.to_owned(),
        ("", branch) => branch.to_owned(),
        (repo, branch) => format!("{repo} · {branch}"),
    }
}

/// What the window's own bar calls the pull-request screen. See
/// [`diff_crumb`] for why the title is a literal in both places.
pub(crate) fn pulls_crumb(ctx: &AppCtx) -> Crumb {
    Crumb::detailed("Pull requests", Some(pulls_subtitle(ctx)))
}

#[component]
pub fn CodePullsView() -> Element {
    let ctx = use_app_ctx();
    let state = (ctx.code_pulls)();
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
                    let mut screen = ctx.code_screen;
                    screen.set(CodeScreen::Chat);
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
/// `ctx.code_client`. Left `None`, each has a documented refusal — a toast, an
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

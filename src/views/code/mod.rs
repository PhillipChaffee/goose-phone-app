//! Code tab views: the chat list (with lifecycle status), the new-session
//! form, the chat screen (cached-instant open, live streaming), the review
//! screen, the pull-request screen, and the permission modal for code chats.
//! Transcript items render through the same `chat::render_transcript` — and so
//! the same per-item `chat::TranscriptItem` — the Home tab uses.

mod list;
mod new;

pub(crate) use list::CodeChatListView;
pub(crate) use new::NewCodeChatView;

use crate::attach::AttachTarget;
use crate::code::catalogue::{
    ensure_code_agents, ensure_code_models, is_free_model, open_chat_allows_free_models,
    set_code_agent, set_code_effort, set_code_model,
};
use crate::code::chat_lifecycle::delete_code_chat_and_workspace;
use crate::code::review::{
    can_offer_merge, checks_label, expand_diff_gap, mark_all_diff_reviewed, merge_pull,
    mergeability_label, open_code_diff, open_code_pulls, pull_state_label, refresh_code_diff,
    reveal_removed_lines, toggle_diff_file, toggle_diff_reviewed, DiffFile, DiffState, DiffStatus,
};
use crate::code::{
    answer_code_permission, ask_label, permission_target, refresh_code_chats,
    refresh_code_permissions, send_code_prompt, stop_code_turn, CodeDecision, CodeScreen,
};
use crate::diff::Block;
use crate::external::open_external;
use crate::icons::Icon;
use crate::state::{use_app_ctx, AppCtx};
use crate::views::attach::{AttachButton, AttachTray};
use crate::views::chat::{format_tokens, render_transcript};
use crate::views::session_settings::{
    chip_effort, choice_label, mode_icon, ChoicePickerSheet, SessionSettingsSheet, SettingChoice,
    SettingRow,
};
use crate::views::{
    Confirm, ConfirmDelete, MenuItem, OverflowButton, OverflowSheet, ScrollToBottom,
};
use dioxus::prelude::*;
use opencode_client::{
    resolve_agent, Agent, Checks, CodePermission, FileStatus, ModelInfo, PullRequest, DEFAULT_AGENT,
};
use std::collections::HashMap;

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

const ROW_MODEL: &str = "model";

const ROW_EFFORT: &str = "effort";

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
        let chat = ctx.code.chat.peek();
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

/// The transcript's scroller, named so the pin and the scroll-to-bottom
/// button address the same element.
const SCROLL_ID: &str = "code-chat-scroll";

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
/// At 402x874 a chip landing late takes 46px off the top of the
/// bottom-pinned transcript, while the composer stays put.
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
    let chat = (ctx.code.chat)();

    use_effect(move || {
        let _ = ctx.code.chat.read().items.len();
        crate::viewport::pin_transcript(SCROLL_ID);
    });

    let running = chat.turn_in_progress;
    // Cached transcript is read-only until the server is authoritative (A5).
    let can_send = !running && !chat.waking && !chat.loading;
    // Which conversation the composer's picks belong to — see the goose
    // composer for why it is passed down rather than read inside the pieces.
    let conversation = chat.chat_id.clone().unwrap_or_default();

    let models = (ctx.code.models)();
    let models_loading = (ctx.code.models_loading)();
    let agents = (ctx.code.agents)();
    let agents_loading = (ctx.code.agents_loading)();
    let mut sheet = use_signal(|| false);
    let mut mode_sheet = use_signal(|| false);
    let epoch = (ctx.code.code_chat_generation)();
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
        let d = ctx.code.diff.read();
        let has = (!d.files().is_empty()).then(|| d.totals());
        (
            (matches!(d.status, DiffStatus::Ready | DiffStatus::Refreshing))
                .then_some(has.is_some()),
            has,
        )
    };
    let (pulls_answer, pull_count) = {
        let p = ctx.code.pulls.read();
        let count = p.loaded.then(|| p.pulls.len());
        (count.map(|n| n > 0), count)
    };
    let (show_diff, show_pulls) = action_chips(diff_answer, pulls_answer);

    rsx! {
        header { class: "topbar",
            button {
                class: "icon-btn back",
                onclick: move |_| {
                    let mut screen = ctx.code.screen;
                    screen.set(CodeScreen::ChatList);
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
                h1 { class: "title ellipsis", "{chat.title}" }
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
                        let mut screen = ctx.code.screen;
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
            // The row has its own padding and margin even with no chips.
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
                    if *ctx.code.code_chat_generation.peek() != epoch || *chat_confirm_delete.peek() != Some(epoch) {
                        return;
                    }
                    chat_confirm_delete.set(None);
                    let Some(id) = ctx.code.chat.peek().chat_id.clone() else {
                        return;
                    };
                    ctx.code.screen.clone().set(CodeScreen::ChatList);
                    delete_code_chat_and_workspace(&ctx, id);
                },
            }
        }
    }
}

/// THE THING YOU TYPE INTO on the code half, its own component for the reason
/// the goose composer (`ChatCompose`, `src/views/chat.rs`) is: `value:
/// "{draft}"` is a read of
/// `ctx.code.draft`, and whichever scope performs it is the scope one
/// character marks dirty. In [`CodeChatView`] that was the scope that also
/// calls [`render_transcript`] — the same shared renderer, so the same
/// per-keystroke re-parse of every Assistant and Thought item in the session.
///
/// The draft stays on `AppCtx` here too, and `ctx.code.draft` names a
/// second reason of its own: the review screen is a screen, so opening it
/// unmounts this component, and the workflow the review screen exists for is
/// "type a correction, go check what the agent changed, come back and send".
///
/// `waking` is a prop rather than a read of `ctx.code.chat`, like everything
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
    // `ctx.code.draft`).
    let mut draft = ctx.code.draft;

    let mut submit = move || {
        let text = draft.peek().trim().to_string();
        let files = ctx.code.attachments.peek().clone();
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
            ctx.code.attachments.clone().set(Vec::new());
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
fn diff_subtitle(ctx: &AppCtx) -> String {
    let diff = ctx.code.diff.read();
    let total = diff.files().len();
    let (added, removed) = diff.totals();
    if total == 0 {
        ctx.code.chat.read().title.clone()
    } else if total == 1 {
        format!("1 file · +{added} −{removed}")
    } else {
        format!("{total} files · +{added} −{removed}")
    }
}

#[component]
pub fn CodeDiffView() -> Element {
    let ctx = use_app_ctx();
    let diff = (ctx.code.diff)();
    let wrap = (ctx.code.diff_wrap)();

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
                    let mut screen = ctx.code.screen;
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
                        let mut w = ctx.code.diff_wrap;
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

const DIFF_SEEN_TITLE: &str = "Reviewed — tap to unmark";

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
                    title: if seen { DIFF_SEEN_TITLE } else { "Mark reviewed" },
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

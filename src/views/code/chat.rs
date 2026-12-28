use super::{
    agent_choices, code_chip_label, code_mode_label, model_choices, offered_models, withheld_note,
    CODE_CONTEXT_NOTE,
};
use crate::attach::AttachTarget;
use crate::code::catalogue::{
    ensure_code_agents, ensure_code_models, open_chat_allows_free_models, set_code_agent,
    set_code_effort, set_code_model,
};
use crate::code::chat_lifecycle::delete_code_chat_and_workspace;
use crate::code::review::{open_code_diff, open_code_pulls, DiffStatus};
use crate::code::{
    refresh_code_chats, refresh_code_permissions, send_code_prompt, stop_code_turn, CodeScreen,
};
use crate::icons::Icon;
use crate::state::{use_app_ctx, AppCtx};
use crate::views::attach::{AttachButton, AttachTray};
use crate::views::chat::format_tokens;
use crate::views::session_settings::{
    chip_effort, choice_label, mode_icon, ChoicePickerSheet, SessionSettingsSheet, SettingChoice,
    SettingRow,
};
use crate::views::transcript::render_transcript;
use crate::views::{ConfirmDelete, MenuItem, OverflowButton, OverflowSheet, ScrollToBottom};
use dioxus::prelude::*;
use opencode_client::{resolve_agent, ModelInfo, DEFAULT_AGENT};

const ROW_MODEL: &str = "model";

const ROW_EFFORT: &str = "effort";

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
pub(super) fn code_setting_rows(
    ctx: &AppCtx,
    models: &[ModelInfo],
    loading: bool,
) -> Vec<SettingRow> {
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
/// Shared by the effort row and the context-length row so the two can never
/// give different reasons for the same missing catalogue.
pub(super) const fn unknown_model_note(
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
pub(super) const fn action_chips(diff: Option<bool>, pulls: Option<bool>) -> (bool, bool) {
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

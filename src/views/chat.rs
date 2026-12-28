use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;

use goose_acp_client::ConfigOption;

use crate::attach::AttachTarget;
use crate::chats::permissions::{answer_permission, dismiss_lost_ask, LivePermission};
use crate::chats::sessions::{send_prompt, start_chat, Delivery};
use crate::icons::Icon;
use crate::state::{use_app_ctx, AppCtx, ReplayStatus, Screen, Usage};
use crate::views::attach::{AttachButton, AttachTray};
use crate::views::session_settings::{
    chip_effort, choice_label, mode_icon, option_choices, ChoicePickerSheet, SessionSettingsSheet,
    SettingChoice, SettingRow,
};
use crate::views::transcript::transcript_with_delivery;
use crate::views::{
    ConfirmDelete, MenuItem, OverflowButton, OverflowSheet, RenameSheet, ScrollToBottom,
};

/// The transcript's scroller, named so the pin and the scroll-to-bottom
/// button address the same element.
const SCROLL_ID: &str = "chat-scroll";

#[component]
pub fn ChatView() -> Element {
    let ctx = use_app_ctx();
    let chat = (ctx.chats.chat)();
    let usage = (ctx.chats.usage)();

    // Keep the transcript pinned to the bottom as content streams in. The
    // chat signal is read INSIDE the effect so it re-runs on every change.
    use_effect(move || {
        let _ = ctx.chats.chat.read().items.len();
        crate::viewport::pin_transcript(SCROLL_ID);
    });

    let running = chat.running;
    // Which conversation the composer's picks belong to. Passed down rather
    // than read off the context inside the three components below it, so none
    // of them subscribes to a signal that changes on every streamed token.
    let conversation = chat.session_id.clone().unwrap_or_default();
    let delivery = ctx
        .chats
        .goose_turns
        .read()
        .get(&conversation)
        .map(|turn| turn.delivery);
    let can_send = chat.can_send();

    // Whatever the agent says it has, in the order it says it: provider,
    // mode, model and thinking effort today. Reading the list rather than
    // naming ids means a fifth option upstream appears without an app
    // change, and one goose stops sending disappears honestly.
    let config = (ctx.chats.config_options)();
    let chip_label = config
        .iter()
        .find(|o| o.config_id == "model")
        .and_then(ConfigOption::current_label)
        .map_or_else(|| "Session".to_owned(), str::to_owned);
    // The effort rides on the chip after the model, so the setting is visible
    // without opening the sheet. Only when it is a choice: goose ships
    // `thinking_effort` as a lone `off` whenever the session's model cannot
    // reason, and "Claude Sonnet 5 Off" reads as something switched off rather
    // than as something the model never had. `is_adjustable` is already the
    // question "would choosing change anything", and this is the same one.
    let effort = config
        .iter()
        .find(|o| o.config_id == "thinking_effort")
        .filter(|o| o.is_adjustable())
        .and_then(|o| chip_effort(o.current_value.as_deref()));
    // Only a session that exists can be renamed, and a chat that has not been
    // opened yet has no title worth correcting either.
    let named = chat.session_id.is_some().then_some(chat.title.as_str());
    let rows = goose_setting_rows(&config, usage, named);
    // A goose that stops offering a mode simply has no mode chip: this is
    // `None` and everything below skips it, rather than the chip appearing
    // with nothing behind it.
    let mode = config.iter().find(|o| is_mode_chip(o)).cloned();
    let mut sheet = use_signal(|| false);
    let mut mode_sheet = use_signal(|| false);
    let mut confirm_delete = use_signal(|| false);
    let mut rename = use_signal(|| false);
    let mut menu = use_signal(|| false);

    rsx! {
        header { class: "topbar",
            button {
                class: "icon-btn back",
                aria_label: "Back to Chats",
                onclick: move |_| {
                    let mut screen = ctx.screen;
                    screen.set(Screen::Sessions);
                    spawn_forever(async move { crate::chats::sessions::refresh_sessions(&ctx, false).await });
                },
                Icon { name: "chevron-left" }
            }
            h1 { class: "title ellipsis", "{chat.title}" }
            div { class: "topbar-actions",
                button {
                    class: "icon-btn",
                    title: "New chat",
                    onclick: move |_| start_chat(&ctx),
                    Icon { name: "plus" }
                }
                OverflowButton { onopen: move |()| menu.set(true) }
            }
        }

        main { class: "scroll chat", id: SCROLL_ID,
            if chat.loading() {
                p { class: "empty", "Loading history…" }
            } else if chat.replay == Some(ReplayStatus::Incomplete) {
                p { class: "error-box warn", "History incomplete. Reopen this chat to reload." }
            } else if chat.items.is_empty() && !running {
                p { class: "empty", "No messages yet." }
            }
            {transcript_with_delivery(&chat.items, &chat.marks, &chat.deliveries)}
            if delivery == Some(Delivery::Refused) && !chat.deliveries.last().is_some_and(|(_, status)| *status == Delivery::Refused) {
                p { class: "error-box warn", "Message refused." }
            } else if delivery == Some(Delivery::Unknown) {
                if chat.replay == Some(ReplayStatus::Complete) {
                    p { class: "error-box warn", "Turn outcome unknown." }
                } else if !chat.loading() {
                    p { class: "error-box warn", "Turn outcome unknown. Reopen this chat to check history." }
                }
            }
            {render_lost_asks(&ctx, chat.session_id.as_deref())}
            for option in config.iter().filter(|option| ctx.chats.config_requests.read().unconfirmed(option)) {
                p { class: "error-box warn", "{option.name} change unconfirmed" }
            }
            if running {
                div { class: "typing",
                    span { class: "dot-anim" }
                    span { class: "dot-anim" }
                    span { class: "dot-anim" }
                }
            }
        }

        ScrollToBottom { scroller: SCROLL_ID }

        ChatCompose {
            conversation,
            running,
            can_send,
            settings: !rows.is_empty(),
            chip_label,
            effort,
            mode: mode.clone(),
            crowding: crowding(usage),
            onsettings: move |()| sheet.set(true),
            onmode: move |()| mode_sheet.set(true),
        }

        if sheet() {
            SessionSettingsSheet {
                backend: "goose",
                rows,
                onchoose: move |(config_id, value): (String, String)| {
                    crate::state::set_config_option(&ctx, &config_id, &value);
                },
                onaction: move |_| {
                    // The only action row this sheet has. It swaps one sheet
                    // for another rather than nesting them: the rename field
                    // is a screen's worth of keyboard, and the settings sheet
                    // underneath it would be a backdrop nobody can reach.
                    sheet.set(false);
                    rename.set(true);
                },
                onclose: move |()| sheet.set(false),
            }
        }

        if rename() {
            RenameSheet {
                heading: "Rename chat",
                value: chat.title.clone(),
                on_cancel: move |()| rename.set(false),
                on_save: move |title: String| {
                    rename.set(false);
                    let Some(session_id) = ctx.chats.chat.peek().session_id.clone() else {
                        return;
                    };
                    spawn_forever(async move {
                        crate::chats::sessions::rename_session(&ctx, &session_id, &title).await;
                    });
                },
            }
        }

        if let Some(mode) = mode.filter(|_| mode_sheet()) {
            ChoicePickerSheet {
                title: "Select mode",
                backend: "goose",
                choices: mode_choices(&mode),
                current: mode.current_value.clone(),
                // Unreachable while the chip only renders for an adjustable
                // option, and stated anyway: an empty picker with nothing in
                // it and nothing to say is the one outcome a reader cannot
                // act on.
                empty: "This agent offers no other mode.",
                onchoose: {
                    let config_id = mode.config_id.clone();
                    move |value: String| {
                        crate::state::set_config_option(&ctx, &config_id, &value);
                        mode_sheet.set(false);
                    }
                },
                onclose: move |()| mode_sheet.set(false),
            }
        }

        if menu() {
            OverflowSheet {
                items: vec![MenuItem { icon: "trash", label: "Delete chat", danger: true }],
                onpick: move |_| {
                    menu.set(false);
                    confirm_delete.set(true);
                },
                onclose: move |()| menu.set(false),
            }
        }

        if confirm_delete() {
            ConfirmDelete {
                title: "Delete this chat?",
                body: "The whole conversation goes from the goose server. \
                       This cannot be undone.",
                on_cancel: move |()| confirm_delete.set(false),
                on_confirm: move |()| {
                    confirm_delete.set(false);
                    let Some(session_id) = ctx.chats.chat.peek().session_id.clone() else {
                        return;
                    };
                    crate::chats::sessions::delete_session(&ctx, session_id);
                },
            }
        }
    }
}

/// THE THING YOU TYPE INTO, and its own component because of what a keystroke
/// costs when the draft read shares a scope with the transcript.
///
/// `value: "{draft}"` is a read of `ctx.chats.chat_draft`, so whichever scope
/// performs that read is the scope one character marks dirty. [`ChatView`]'s
/// own body must not perform it: that body calls [`transcript_with_delivery`],
/// which hands every item to `TranscriptItem`, which calls
/// `markdown::to_html` on every Assistant and every Thought, so a keystroke
/// read there re-parses the whole conversation to produce ONE DOM edit, the
/// textarea's own value. Measured
/// here, dev profile, best of 32 renders on a mounted `VirtualDom` over a
/// transcript of this repo's own markdown split into paragraph-sized items:
/// 0.98 ms at 50 items, 4.16 ms at 200, 12.79 ms at 600 — and it is felt rather
/// than merely wasted, because the renderer runs on the thread that must also
/// answer the next event, and every listened-to event in this renderer is a
/// SYNCHRONOUS XHR (`src/viewport.rs` records the same hazard for scroll).
///
/// Scoping the read to this component takes the transcript out of the dirty
/// set: a character now re-renders a textarea and three chips, and costs
/// **0.028-0.029 ms at all three of those sizes** — flat in the length of the
/// conversation, which is the actual defect.
///
/// EVERYTHING ELSE ARRIVES AS PROPS rather than being read off the context
/// here, extending the rule `conversation` was already passed down under. A
/// prop that has not changed is a render dioxus skips, so a streamed token —
/// which writes `ctx.chats.chat` and re-renders [`ChatView`] — does not re-render
/// this at all, as long as none of the chips' words changed. `crowding` is
/// passed already bucketed for the same reason: a usage update that does not
/// move the percent must not reach this scope.
///
/// STILL TWO ROUND TRIPS PER CHARACTER, and that is unfinished rather than
/// fixed: `oninput` and `onkeydown` are both on this textarea, so one keypress
/// is two of those synchronous XHRs.
#[component]
fn ChatCompose(
    conversation: String,
    running: bool,
    can_send: bool,
    settings: bool,
    chip_label: String,
    effort: Option<String>,
    mode: Option<ConfigOption>,
    crowding: Option<u128>,
    onsettings: EventHandler<()>,
    onmode: EventHandler<()>,
) -> Element {
    let ctx = use_app_ctx();
    // Not a `use_signal`: the draft outlives this screen (see
    // `ctx.chats.chat_draft`).
    let mut draft = ctx.chats.chat_draft;
    let stop = if running {
        ctx.chats
            .goose_turns
            .read()
            .get(&conversation)
            .map(|turn| (turn.stop_target.clone(), turn.stop_requested))
    } else {
        None
    };
    let stopping = matches!(stop, Some((_, true)));

    let mut submit = move || {
        let text = draft.peek().trim().to_string();
        // A message can be attachments alone — a photo with nothing to say
        // about it is still a message.
        let files = ctx.chats.attachments.peek().clone();
        if text.is_empty() && files.is_empty() {
            return;
        }
        // Cleared only once the message is on its way, so a send that never
        // starts — disconnected, no session — leaves the typed text and the
        // picked files where they were. Delivery and recovery can outlive
        // this composer, so they belong to the originating turn.
        if send_prompt(&ctx, text, &files) {
            draft.set(String::new());
            // Your own message always takes you back to the bottom, whatever
            // you had scrolled up to read. Without this the transcript stays
            // where it was and the message you just sent is off screen.
            crate::viewport::scroll_to_bottom(SCROLL_ID);
            ctx.clear_goose_tray();
        }
    };

    rsx! {
        footer { class: "composer",
            RestoreUnsentMessage { session_id: conversation.clone() }
            AttachTray { target: AttachTarget::Goose, conversation: conversation.clone() }
            textarea {
                class: "input",
                placeholder: "Message goose…",
                value: "{draft}",
                rows: 1,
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
                // This box is one line and never more (`.chip-row` in
                // shared.css). The send button is outside it, which is what
                // keeps it pinned to the trailing edge whatever the chips
                // inside do. One line is the trade-off: a composer that
                // grows a row under your thumb is worse than a model name
                // you can tap to read in full.
                div { class: "chip-row",
                    AttachButton { target: AttachTarget::Goose, conversation }
                    if settings {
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
                    }
                    if let Some(mode) = mode.as_ref() {
                        button {
                            class: "composer-chip action mode",
                            title: "Mode",
                            onclick: move |_| onmode.call(()),
                            Icon {
                                name: mode_icon(mode.current_value.as_deref().unwrap_or_default()),
                            }
                            span { class: "chip-label", {mode_chip_label(mode)} }
                        }
                    }
                    if let Some(percent) = crowding {
                        span { class: "composer-chip warn", title: "Context used",
                            "{percent}%"
                        }
                    }
                }
                if running {
                    button {
                        class: "send stop",
                        title: if stopping { "Stopping…" } else { "Stop" },
                        disabled: stopping,
                        onclick: move |_| {
                            if let Some((target, _)) = &stop {
                                target.stop(&ctx);
                            }
                        },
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

/// Rotate the displaced draft to the end so recovery never overwrites
/// newer typing, even when more than one prompt was refused.
#[component]
fn RestoreUnsentMessage(session_id: String) -> Element {
    let ctx = use_app_ctx();
    let unsent = ctx.chats.unsent_prompts;
    let Some(uncertain) = unsent
        .read()
        .iter()
        .find(|item| item.session_id == session_id)
        .map(crate::chats::sessions::UnsentPrompt::uncertain)
    else {
        return rsx! {};
    };
    rsx! {
        button {
            class: "btn",
            onclick: move |_| {
                ctx.restore_unsent_message(&session_id);
            },
            if uncertain { "Review message" } else { "Restore unsent message" }
        }
    }
}

/// The mode selector, when picking between its values would change anything.
///
/// This is the one place the goose sheet stops being purely data-driven, and
/// it is deliberate: mode is a chip in the composer row with a picker of its
/// own, so it is taken out of the list rather than rendered twice. ACP gives
/// an agent two ways to say which option that is — the `mode` category, which
/// the spec defines for exactly this sort of placement decision, and the
/// `mode` id goose has always used — and either will do, so an agent that
/// sends only one of them is still understood.
///
/// An option with a single value stays in the sheet as a fact. A chip that
/// opens a one-row picker is a control that does nothing (design rule 11),
/// and the setting still exists, so it is reported rather than hidden.
///
/// The names and descriptions on that picker are the AGENT'S, all the way
/// down; what the app supplies is CASE, and only where the agent supplied no
/// name at all. `docs/permission-durability.md` traces this predicate to
/// `session/set_config_option` and back, written down because a user asked
/// whether a safety control was really wired, and it carries the exact
/// boundary: every word on a mode row and on the chip is goose's, spelt as
/// goose spelt it, except that a value goose names after itself — `auto`, or a
/// `smart_approve` its own option list does not enumerate — reaches the screen
/// through [`choice_label`], which uppercases the first letter and turns `_`
/// into a space. "Smart approve" is therefore a string this repo can now
/// produce and still not one it can invent: drop goose's `smart_approve` and
/// nothing here says it.
fn is_mode_chip(option: &ConfigOption) -> bool {
    (option.category.as_deref() == Some("mode") || option.config_id == "mode")
        && option.is_adjustable()
}

/// What the mode chip says, in the same words the picker under it uses.
///
/// ONE RENDERING OF ONE VALUE: this asks [`choice_label`] both times, which
/// is what the picker's rows ask (`mode_choices` → `option_choices`), so the
/// chip cannot disagree with the row it is about to open. Two states reach
/// that label, and both pass through [`choice_label`]. Where the current
/// value is in the options, the label must not be read raw: goose 1.46.0
/// sends its mode options with `name` EQUAL to `value` — measured, and
/// written down at `crates/goose-acp-client/src/types/config/tests.rs:55` — so a
/// chip carrying the found choice's `name` as-is reads `auto` beside a
/// picker row reading "Auto"; only the fake's modes carry names of their
/// own, which is why nothing here could see it. Where the current value is
/// outside the options — a real state, because goose reports a mode set
/// from its own config or by another client whether or not the option list
/// it sends enumerates it — [`ConfigOption::current_label`] hands back the
/// raw wire string, and on a chip that reads as the app leaking rather than
/// as the agent speaking (#210 made the same argument for
/// `tool_kind_phrase`); [`choice_label`] supplies the sheet's answer to the
/// identical situation, already better and already tested:
/// `a_current_value_outside_the_choices_still_shows` renders `retired_model`
/// as "Retired model".
///
/// `None` is the empty label rather than the raw value: the chip can end up
/// naming its own control, and that is a fallback rather than a state the app
/// can produce — goose ships `currentValue` inside the `configOptions` of
/// `session/new`, so this answers on every build that has one. Hiding the chip
/// instead would hide the picker with it, because the mode is filtered out of
/// the settings sheet (`goose_setting_rows`) precisely because this chip is
/// where it lives.
fn mode_chip_label(option: &ConfigOption) -> String {
    let Some(current) = option
        .current_value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return "Mode".to_owned();
    };
    option
        .options
        .iter()
        .find(|choice| choice.value == current)
        .map_or_else(
            || choice_label(current, current),
            |choice| choice_label(&choice.name, &choice.value),
        )
}

/// The mode picker's rows, in the order the agent sent them.
///
/// Each carries the agent's own description — goose writes one per mode, and
/// they are what tells "Auto" from "Manual approval" without having to try
/// both — and an icon derived from the value, because neither ACP nor goose
/// has a field for one.
/// The label and the note come from [`option_choices`], which every screen
/// that renders a goose option shares; the icon is added here, because it is
/// the one thing about a mode that is not true of every option.
fn mode_choices(option: &ConfigOption) -> Vec<SettingChoice> {
    option_choices(option)
        .into_iter()
        .map(|choice| {
            let icon = mode_icon(&choice.value);
            choice.with_icon(icon)
        })
        .collect()
}

/// The goose tab's rows: the session's name, every option the agent offers
/// apart from mode, and the one fact about it that is worth stating and
/// cannot be changed.
///
/// The title leads because it is the only row that is about *this* session
/// rather than about how the agent will answer in it — and because goose named
/// it from the first message, which is a guess made before the conversation
/// happened. The place you notice the guess was wrong is here, reading it.
///
/// Context length is that fact. `session/set_config_option` routes exactly
/// four ids — provider, mode, model, `thinking_effort` — and rejects anything
/// else; a context window reaches the client only as read-only information
/// about a model. The number is already flowing in on every `usage_update`,
/// so the sheet reports it rather than pretending to a control — and reports
/// it as unknown before the first turn has produced one, because a row that
/// appears partway through a conversation reads as the app having found
/// something rather than as the agent having said it.
///
/// **Confirmed rather than assumed, at #205.** The number is the server's own
/// — it is the `limit` off `usage_update` — so the standing rule that nothing
/// may display a number no server sends is met by reporting it, and would be
/// broken by hiding it. Making it a control is not an app change at all: it
/// starts upstream with a fifth id on `session/set_config_option`, and until
/// that exists a chevron here could only open a list whose every entry the
/// agent answers `-32602` to. The row stays a fact.
///
/// **What the note says, and why it is a paired edit (#257).** Both halves used
/// to print "Fixed by the model. Nothing a message carries changes it." — true
/// on each, and design rule 11 asks a fact row to say *why* it is not
/// adjustable HERE rather than only *that* it is not. The two whys are
/// different and that is the whole point: this side has **no route at all**, so
/// the sentence points upstream; `views/code/mod.rs` has one and declines it,
/// because using it would restart the chat's server. `docs/design.md` requires
/// the two sheets' notes to be in one voice, so the pair leads identically and
/// differs only in the clause that names the reason — change one and you owe
/// the other.
///
/// What that decision leaves behind is [`GOOSE_CONTEXT_ID`], which is the
/// price of the sheet being open to an option this app has never heard of.
fn goose_setting_rows(
    config: &[ConfigOption],
    usage: Option<Usage>,
    title: Option<&str>,
) -> Vec<SettingRow> {
    // A session whose config has not arrived, that has not run a turn and
    // that has no name yet has nothing to report. Returning no rows is what
    // keeps the chip off the composer entirely, rather than offering a sheet
    // holding one dash.
    if config.is_empty() && usage.is_none() && title.is_none() {
        return Vec::new();
    }
    let mut rows: Vec<SettingRow> = title
        .map(|title| SettingRow::action("title", "Title", title))
        .into_iter()
        .collect();
    rows.extend(config.iter().filter(|o| !is_mode_chip(o)).map(|option| {
        SettingRow::select(
            &option.config_id,
            &option.name,
            option.current_value.as_deref(),
            option_choices(option),
            option.description.clone(),
        )
    }));
    // THE AGENT'S OWN ROW WINS, and this guard is why the sheet can stay open
    // to an id nobody here has heard of.
    //
    // Every option the agent sends is rendered above, by id, whatever it is —
    // that is the design, and a fifth option upstream reaches the sheet with no
    // app change. `context_length` is the one id where that meets a row this
    // file appends on its own, and appending it anyway would put TWO rows
    // keyed `context_length` in the list: `render_row` builds its Dioxus key
    // from `row.id`, so it would be a duplicate key as well as a duplicate row,
    // and Dioxus reuses nodes by key.
    //
    // Skipping ours is the right way round rather than merely the easy one.
    // goose sending this id at all would mean it had grown the route the
    // paragraph above says does not exist, and the agent's version carries its
    // own choices and its own description — a real control, where ours is a
    // fact whose whole content is "you cannot change this here".
    if !config.iter().any(|o| o.config_id == GOOSE_CONTEXT_ID) {
        rows.push(match usage {
            Some((_, limit)) => SettingRow::fact(
                GOOSE_CONTEXT_ID,
                "Context length",
                format!("{} tokens", format_tokens(limit)),
                GOOSE_CONTEXT_NOTE,
            ),
            None => SettingRow::fact(
                GOOSE_CONTEXT_ID,
                "Context length",
                "—",
                "The agent reports this with the first turn of the session.",
            ),
        });
    }
    rows
}

/// The id of the context-length row, named because two places now have to
/// agree about it: the row this file appends, and the guard that stands down
/// when goose sends an option of its own under the same name.
const GOOSE_CONTEXT_ID: &str = "context_length";

/// This half of the pair #257 rewrote, named so the other half can be held
/// against it: `views::session_settings`'s
/// `both_context_length_notes_lead_alike_and_then_say_their_own_why` reads
/// this constant and [`crate::views::code::CODE_CONTEXT_NOTE`] together, which
/// is the only way a rule about TWO files can fail in one place.
///
/// The lead is shared because `docs/design.md` requires the two sheets to
/// speak in one voice; the clause after it is this backend's own fact, and on
/// this side there is no route to decline — `session/set_config_option` routes
/// four ids and this is not one of them, so the sentence points upstream
/// rather than at a decision the app took.
pub(crate) const GOOSE_CONTEXT_NOTE: &str =
    "Fixed by the model. goose offers no route for changing it — that starts \
     upstream.";

/// Permission interruption notices at the tail of this chat's transcript.
///
/// Rendered FROM THE JOURNAL, not pushed into `chat.items`, and that is not a
/// stylistic choice. `reload_chat` clears `items` and rebuilds them from
/// `session/load`, so a stored transcript item would be wiped by the very
/// reconnect that reveals the loss. Derived and appended after the items loop,
/// it is also immune to `ChatState::marks` and `CodeChatState::part_index`,
/// both of which hold indices into that vector.
fn render_lost_asks(ctx: &AppCtx, session_id: Option<&str>) -> Element {
    let Some(session_id) = session_id else {
        return rsx! {};
    };
    // `losses_in` hands back owned pairs, which is what lets the read guard
    // end on this line: holding it across the rsx! below would put a read
    // borrow of the journal underneath a button whose handler writes it.
    let lost = crate::ask_journal::losses_in(&ctx.journal().read(), session_id)
        .into_iter()
        .map(|(id, sentence)| (ctx.journal_key(session_id, id), sentence));
    let ctx = *ctx;
    rsx! {
        for (key, sentence) in lost {
            div { key: "{key.tool_call_id}", class: "error-box warn",
                div { class: "lost-ask",
                    "{sentence}"
                    button {
                        class: "btn small secondary",
                        onclick: move |_| dismiss_lost_ask(&ctx, &key),
                        "Dismiss"
                    }
                }
            }
        }
    }
}

/// How full the context window is, as the chip states it.
///
/// The chip states a percentage and not the fraction the window is at, and
/// the row's geometry is why: a fraction like `128.0k/200.0k` is 106px of a
/// 306px composer row — and with a mode chip in that row as well, a phone at
/// 360pt is down to 48px for two chip labels, where even `GPT-5.2` and
/// `Auto` ellipsize. The two numbers are not the question anyway: "how much
/// room is left" is, and one percentage answers it in a third of the width.
/// The window itself is stated in full, as the Context length row of the
/// settings sheet.
///
/// A limit of zero is a server that has not said, and there is no fraction of
/// nothing; a count above it is clamped, because a turn that overran its own
/// window should read as full rather than as 103%. Widened to `u128` first,
/// so scaling by 100 cannot wrap and cannot saturate — saturating would turn
/// a nearly-full window into "1%", which is the opposite of the truth.
/// The context readout, but only once it is worth the room it costs.
///
/// It is not there always, and the row's arithmetic is why: four chips do
/// not fit a 360pt composer — a model name, its effort tier, a mode and
/// this readout come to 306px of a 306px row, which leaves the model name
/// under six of them. Something has to leave, and this is the one whose
/// absence costs least: the window is stated in full in the settings sheet,
/// and "12% used" is not a fact anyone acts on.
/// Near the end of the window it becomes the most useful thing in the row, so
/// that is when it appears — which is also what the reference app does, as a
/// notice rather than a permanent readout.
///
/// Returns `None` below the threshold, so the chip does not render at all
/// rather than rendering empty.
pub(crate) fn crowding(usage: Option<Usage>) -> Option<u128> {
    const SPEAK_UP_AT: u128 = 75;
    let (used, limit) = usage?;
    if limit == 0 {
        return None;
    }
    let percent = (u128::from(used) * 100 / u128::from(limit)).min(100);
    (percent >= SPEAK_UP_AT).then_some(percent)
}

/// A token count, as short as it can be said without losing anything.
///
/// The decimal earns its place under ten thousand, where a tenth of a
/// thousand is a tenth of what is on screen. Above that it is noise that
/// costs room: "128.0k/200.0k" measured 106px of the 306px the goose
/// composer's chip row has at 360pt, which is what left the model name with
/// nothing to give when the effort tier arrived beside it. "128k/200k" says
/// the same thing in 86.
pub(crate) fn format_tokens(n: u64) -> String {
    // Scoped to this one cast, not to the whole function: anything else added
    // here should have to justify its own arithmetic.
    #[expect(
        clippy::cast_precision_loss,
        reason = "token counts are orders of magnitude below 2^53, where f64 \
                  stops representing integers exactly"
    )]
    let tokens = n as f64;
    if n >= 1_000_000 {
        format!("{:.1}M", tokens / 1_000_000.0)
    } else if n >= 10_000 {
        format!("{:.0}k", tokens / 1_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", tokens / 1_000.0)
    } else {
        n.to_string()
    }
}

/// Modal shown while the agent waits for a tool permission decision. Renders
/// the FRONT of the permission queue; answering reveals the next request.
#[component]
pub fn PermissionModal() -> Element {
    let ctx = use_app_ctx();
    let queue = (ctx.chats.goose_pending_permissions)();
    let Some(request) = queue.first().cloned() else {
        return rsx! {};
    };

    let title = request
        .tool_call
        .title
        .clone()
        .or_else(|| request.tool_call.tool_name().map(str::to_string))
        .unwrap_or_else(|| "Run a tool".to_string());
    let input = request
        .tool_call
        .raw_input
        .as_ref()
        .map(|v| serde_json::to_string_pretty(v).unwrap_or_default())
        .unwrap_or_default();

    // Show which session is asking when it isn't the one on screen.
    let current = ctx.chats.chat.read().session_id.clone();
    let session_label = if current.as_deref() == Some(request.session_id.as_str()) {
        None
    } else {
        let sessions = ctx.chats.sessions.read();
        let name = sessions
            .iter()
            .find(|s| s.session_id == request.session_id)
            .map_or_else(
                || request.session_id.clone(),
                goose_acp_client::SessionInfo::display_title,
            );
        Some(format!("Session: {name}"))
    };
    let pending_more = queue.len().saturating_sub(1);
    let writing = ctx
        .chats
        .permission_writes
        .read()
        .contains_key(&request.request_id);

    rsx! {
        div { class: "modal-backdrop",
            div { class: "modal",
                h2 { "Permission request" }
                if let Some(label) = session_label {
                    p { class: "modal-session", "{label}" }
                }
                p { class: "modal-tool", "{title}" }
                if !input.is_empty() {
                    details { class: "tool-output",
                        summary { "Details" }
                        pre { "{input}" }
                    }
                }
                div { class: "modal-actions",
                    for option in request.options.iter() {
                        button {
                            key: "{option.option_id}",
                            disabled: writing,
                            class: permission_button_class(
                                option.kind.as_deref(),
                                option.name.as_deref(),
                                &option.option_id,
                            ),
                            onclick: {
                                let target = LivePermission::capture(&ctx, &request.request_id);
                                let option_id = option.option_id.clone();
                                move |_| {
                                    answer_permission(
                                        &ctx,
                                        &target,
                                        Some(option_id.clone()),
                                    );
                                }
                            },
                            {permission_label(option.name.as_deref(), &option.option_id)}
                        }
                    }
                }
                if pending_more > 0 {
                    p { class: "modal-pending", "+{pending_more} more waiting" }
                }
            }
        }
    }
}

/// Which button treatment a permission option gets.
///
/// Keyed off what the option *is*, never off where it appears in the list:
/// the backend decides that order, and on a real ACP server "always allow"
/// arrived first, so an order-dependent rule painted the broadest possible
/// grant as the solid default and the one-shot grant as the quiet secondary.
/// The safest allow is the default; a broader allow is available but never
/// the thing your thumb lands on.
fn permission_button_class(
    kind: Option<&str>,
    name: Option<&str>,
    option_id: &str,
) -> &'static str {
    let raw = name.or(kind).unwrap_or(option_id);
    if !raw.starts_with("allow") {
        return "btn danger-outline";
    }
    if raw.contains("always") {
        "btn secondary"
    } else {
        "btn primary"
    }
}

fn permission_label(name: Option<&str>, option_id: &str) -> String {
    let raw = name.unwrap_or(option_id);
    match raw {
        "allow_once" => "Allow once".to_string(),
        "allow_always" => "Always allow".to_string(),
        "reject_once" => "Reject".to_string(),
        "reject_always" => "Always reject".to_string(),
        other => other.replace('_', " "),
    }
}

#[cfg(test)]
mod tests;

/// Pressing things, because a chat screen is mostly buttons.
///
/// `crate::testkit` mounts a view and reads its markup back, which is enough
/// for everything the state decides and nothing the reader decides. Half of
/// this file is event handlers — the settings sheet, the mode picker, the
/// overflow menu, Send, Enter-to-send, answering a permission ask — and every
/// one of them is a closure that a render never runs. A suite that stopped at
/// markup would report those lines as covered by nothing, which is exactly
/// what they were.
///
/// So: dispatch a real event into the `VirtualDom` and render again. Two
/// things have to be solved to do that without a window, and both are solved
/// by borrowing what the framework already does rather than by inventing
/// something.
///
/// WHICH PAYLOAD. `dioxus-html` routes every listener through a process-global
/// `HtmlEventConverter` that a renderer installs at launch, and without one
/// the `.unwrap()` inside `ListenerCallback` panics.
/// `SerializedHtmlEventConverter` is the converter the mobile renderer
/// installs, so a press here is converted by the code the shipped app uses.
///
#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test scaffolding: a press that cannot find its button has \
              nothing to assert, so failing loudly there IS the check"
)]
pub(crate) mod pressing;

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;

use goose_acp_client::ConfigOption;

use crate::attach::AttachTarget;
use crate::chats::permissions::{answer_permission, dismiss_lost_ask, LivePermission};
use crate::chats::sessions::{send_prompt, start_chat, Delivery};
use crate::icons::Icon;
use crate::state::{use_app_ctx, AppCtx, ReplayStatus, Screen, Usage};
use crate::views::composer::{accepted_send, stop_button, Composer};
use crate::views::session_settings::{
    chip_effort, choice_label, mode_icon, option_choices, ChoicePickerSheet, SessionSettingsSheet,
    SettingChoice, SettingRow,
};
use crate::views::transcript::transcript_with_delivery;
use crate::views::{
    ConfirmDelete, MenuItem, OverflowButton, OverflowSheet, RenameSheet, ScrollToBottom,
};

const SCROLL_ID: &str = "chat-scroll";

#[component]
pub fn ChatView() -> Element {
    let ctx = use_app_ctx();
    let chat = (ctx.chats.chat)();
    let usage = (ctx.chats.usage)();

    use_effect(move || {
        let _ = ctx.chats.chat.read().items.len();
        crate::viewport::pin_transcript(SCROLL_ID);
    });

    let running = chat.running;
    let conversation = chat.session_id.clone().unwrap_or_default();
    let delivery = ctx
        .chats
        .goose_turns
        .read()
        .get(&conversation)
        .map(|turn| turn.delivery);
    let can_send = chat.can_send();

    let config = (ctx.chats.config_options)();
    let chip_label = config
        .iter()
        .find(|o| o.config_id == "model")
        .and_then(ConfigOption::current_label)
        .map_or_else(|| "Session".to_owned(), str::to_owned);
    let effort = config
        .iter()
        .find(|o| o.config_id == "thinking_effort")
        .filter(|o| o.is_adjustable())
        .and_then(|o| chip_effort(o.current_value.as_deref()));
    let named = chat.session_id.is_some().then_some(chat.title.as_str());
    let rows = goose_setting_rows(&config, usage, named);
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
    let draft = ctx.chats.chat_draft;
    let tray = ctx.chats.attachments;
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

    Composer {
        draft,
        tray,
        target: AttachTarget::Goose,
        conversation: conversation.clone(),
        ready: can_send,
        stop: running.then(|| {
            stop_button(stopping, move || {
                if let Some((target, _)) = &stop {
                    target.stop(&ctx);
                }
            })
        }),
        leading: rsx! { RestoreUnsentMessage { session_id: conversation } },
        waking: false,
        chips: rsx! {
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
        },
    }
    .render(move || {
        let text = draft.peek().trim().to_owned();
        let files = tray.peek().clone();
        if send_prompt(&ctx, text, &files) {
            accepted_send(draft, SCROLL_ID);
            ctx.clear_goose_tray();
        }
    })
}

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

fn is_mode_chip(option: &ConfigOption) -> bool {
    (option.category.as_deref() == Some("mode") || option.config_id == "mode")
        && option.is_adjustable()
}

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

fn mode_choices(option: &ConfigOption) -> Vec<SettingChoice> {
    option_choices(option)
        .into_iter()
        .map(|choice| {
            let icon = mode_icon(&choice.value);
            choice.with_icon(icon)
        })
        .collect()
}

fn goose_setting_rows(
    config: &[ConfigOption],
    usage: Option<Usage>,
    title: Option<&str>,
) -> Vec<SettingRow> {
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

const GOOSE_CONTEXT_ID: &str = "context_length";

pub(crate) const GOOSE_CONTEXT_NOTE: &str =
    "Fixed by the model. goose offers no route for changing it — that starts \
     upstream.";

fn render_lost_asks(ctx: &AppCtx, session_id: Option<&str>) -> Element {
    let Some(session_id) = session_id else {
        return rsx! {};
    };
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

pub(crate) fn crowding(usage: Option<Usage>) -> Option<u128> {
    const SPEAK_UP_AT: u128 = 75;
    let (used, limit) = usage?;
    if limit == 0 {
        return None;
    }
    let percent = (u128::from(used) * 100 / u128::from(limit)).min(100);
    (percent >= SPEAK_UP_AT).then_some(percent)
}

pub(crate) fn format_tokens(n: u64) -> String {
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

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test scaffolding: a press that cannot find its button has \
              nothing to assert, so failing loudly there IS the check"
)]
pub(crate) mod pressing;

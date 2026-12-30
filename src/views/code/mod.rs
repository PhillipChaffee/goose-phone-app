mod chat;
mod diff;
mod list;
mod new;
mod pulls;

pub(crate) use chat::CodeChatView;
pub(crate) use diff::CodeDiffView;
pub(crate) use list::CodeChatListView;
pub(crate) use new::NewCodeChatView;
pub(crate) use pulls::CodePullsView;

use crate::code::catalogue::is_free_model;
use crate::code::{answer_code_permission, ask_label, permission_target, CodeDecision};
use crate::state::{use_app_ctx, AppCtx};
use crate::views::session_settings::{choice_label, mode_icon, SettingChoice};
use dioxus::prelude::*;
use opencode_client::{Agent, CodePermission, ModelInfo, DEFAULT_AGENT};

fn permission_click(
    ctx: &AppCtx,
    chat: &str,
    ask: &CodePermission,
    decision: CodeDecision,
) -> impl FnMut(MouseEvent) + 'static {
    let (target, id) = permission_target(ctx, chat, ask);
    let ctx = *ctx;
    move |event| {
        event.stop_propagation();
        answer_code_permission(&ctx, target.clone(), id.clone(), decision);
    }
}

pub(crate) const CODE_CONTEXT_NOTE: &str =
    "Fixed by the model. This is the window it comes with rather than a \
     ceiling set under it, and the one route that would move it restarts this \
     chat's server.";

fn code_chip_label(reference: Option<&str>, models: &[ModelInfo]) -> String {
    let Some(reference) = reference else {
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

pub(crate) fn code_mode_label(agent: Option<&str>) -> String {
    let name = agent.unwrap_or(DEFAULT_AGENT);
    choice_label(name, name)
}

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

fn offered_models(models: &[ModelInfo], allow_free: bool) -> (Vec<&ModelInfo>, usize) {
    let offered: Vec<&ModelInfo> = models
        .iter()
        .filter(|m| allow_free || !is_free_model(&m.reference()))
        .collect();
    let withheld = models.len() - offered.len();
    (offered, withheld)
}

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

fn model_choices(offered: &[&ModelInfo]) -> Vec<SettingChoice> {
    let mut providers: Vec<&str> = offered.iter().map(|m| m.provider_id.as_str()).collect();
    providers.sort_unstable();
    providers.dedup();
    let choosing_provider = providers.len() > 1;
    offered
        .iter()
        .map(|m| {
            let ambiguous = offered
                .iter()
                .any(|o| o.name == m.name && (o.provider_id != m.provider_id || o.id != m.id));
            let label = if ambiguous || m.name.is_empty() {
                m.reference()
            } else {
                m.name.clone()
            };
            let note = (choosing_provider && label == m.name).then(|| m.provider_id.clone());
            SettingChoice::new(m.reference(), label).with_note(note)
        })
        .collect()
}

#[component]
pub fn CodePermissionModal() -> Element {
    let ctx = use_app_ctx();
    let queue = (ctx.code.permissions)();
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

#[cfg(test)]
mod tests;

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test scaffolding: a press that cannot find its button has \
              nothing to assert, so failing loudly there IS the check"
)]
mod pressing;

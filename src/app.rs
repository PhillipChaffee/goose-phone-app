use dioxus::prelude::*;

use crate::shell::AppShell;
use crate::state::{set_toast_focus, use_app_ctx, use_app_ctx_provider};
use crate::views;

#[component]
pub fn App() -> Element {
    let ctx = use_app_ctx_provider();

    crate::viewport::use_visual_viewport();
    crate::viewport::use_transcript_bottom();
    crate::viewport::use_file_picker();
    #[cfg(debug_assertions)]
    {
        let dest = crate::nav::current(&ctx);
        crate::domdump::use_dom_dump((dest.key)(&ctx).unwrap_or(dest.id).to_owned());
    }

    let goose_permission_open = !ctx.chats.goose_pending_permissions.read().is_empty();
    let code_permission_open = crate::code::open_chat_has_ask(&ctx);

    rsx! {
        document::Style { {crate::css::STYLES} }
        document::Style { {crate::css::PLATFORM} }
        document::Meta {
            name: "viewport",
            content: "width=device-width, initial-scale=1, maximum-scale=1, \
                      viewport-fit=cover, interactive-widget=resizes-content",
        }
        div { class: "app",
            AppShell {}
            if goose_permission_open {
                views::chat::PermissionModal {}
            } else if code_permission_open {
                views::code::CodePermissionModal {}
            }
            {toast()}
        }
    }
}

fn toast() -> Element {
    let ctx = use_app_ctx();
    let message = (ctx.toast)();
    rsx! {
        div { id: "toast-status", role: "status",
            if let Some(text) = message.as_deref() {
                "{text}"
            }
        }
        if let Some(text) = message.as_deref() {
            div {
                class: "toast",
                tabindex: "0",
                aria_describedby: "toast-status",
                onfocusin: move |_| set_toast_focus(&ctx, true),
                onfocusout: move |_| set_toast_focus(&ctx, false),
                span { aria_hidden: "true", "{text}" }
            }
        }
    }
}

#[cfg(test)]
mod tests;

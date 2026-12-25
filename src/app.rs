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

    // Two independent, backend-tagged queues; the goose modal wins ties.
    //
    // The code queue now holds asks for chats you are not in — the manager's
    // aggregate puts them there so the list can show them — and those are
    // answered on their card, not by a modal thrown over whatever you were
    // doing. Only the ask belonging to the chat on screen is worth
    // interrupting for, which includes not interrupting the list with the
    // chat you were reading a moment ago (`open_chat_has_ask`).
    let goose_permission_open = !ctx.chats.goose_pending_permissions.read().is_empty();
    let code_permission_open = crate::code::open_chat_has_ask(&ctx);

    rsx! {
        document::Style { {crate::css::STYLES} }
        document::Style { {crate::css::PLATFORM} }
        document::Meta {
            name: "viewport",
            // interactive-widget=resizes-content: when the keyboard opens, shrink
            // the layout viewport instead of scrolling the visual one. Without
            // it iOS slides the whole page up to reveal the focused field,
            // which carries the floating header off the top of the screen.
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
    // The keyboard scroll target becomes inert under an overlay. Keep
    // the live status independent and expose the message there only once.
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

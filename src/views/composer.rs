use dioxus::prelude::*;

use crate::attach::{AttachTarget, PendingAttachment};
use crate::icons::Icon;
use crate::views::attach::{AttachButton, AttachTray};

pub(super) fn accepted_send(mut draft: Signal<String>, scroller: &str) {
    draft.set(String::new());
    crate::viewport::scroll_to_bottom(scroller);
}

pub(super) fn stop_button(stopping: bool, stop: impl Fn() + 'static) -> Element {
    rsx! {
        button {
            class: "send stop",
            title: if stopping { "Stopping…" } else { "Stop" },
            disabled: stopping,
            onclick: move |_| stop(),
            Icon { name: "stop" }
        }
    }
}

pub(super) struct Composer {
    pub draft: Signal<String>,
    pub tray: Signal<Vec<PendingAttachment>>,
    pub target: AttachTarget,
    pub conversation: String,
    pub ready: bool,
    pub stop: Option<Element>,
    pub waking: bool,
    pub leading: Element,
    pub chips: Element,
}

impl Composer {
    pub(super) fn render(self, send: impl Fn() + Copy + 'static) -> Element {
        let Self {
            mut draft,
            tray,
            target,
            conversation,
            ready,
            stop,
            waking,
            leading,
            chips,
        } = self;
        let submit = move || {
            if !draft.peek().trim().is_empty() || !tray.peek().is_empty() {
                send();
            }
        };
        let placeholder = match target {
            AttachTarget::Goose => "Message goose…",
            AttachTarget::Code if waking => "Waking…",
            AttachTarget::Code => "Message the code agent…",
        };
        rsx! {
            footer { class: "composer",
                {leading}
                AttachTray { target, conversation: conversation.clone() }
                textarea {
                    class: "input",
                    placeholder,
                    value: "{draft}",
                    rows: 1,
                    disabled: waking,
                    oninput: move |e| draft.set(e.value()),
                    onkeydown: move |e| {
                        if e.key() == Key::Enter && !e.modifiers().contains(Modifiers::SHIFT) {
                            e.prevent_default();
                            if ready {
                                submit();
                            }
                        }
                    },
                }
                div { class: "composer-row",
                    div { class: "chip-row",
                        AttachButton { target, conversation }
                        {chips}
                    }
                    if let Some(button) = stop {
                        {button}
                    } else {
                        button {
                            class: "send",
                            title: "Send",
                            disabled: !ready,
                            onclick: move |_| submit(),
                            Icon { name: "arrow-up" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

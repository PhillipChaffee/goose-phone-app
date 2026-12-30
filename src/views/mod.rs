pub(crate) mod attach;

pub(crate) mod chat;

pub(crate) mod transcript;

#[cfg(test)]
pub(crate) mod press;

pub(crate) mod chrome;

mod composer;

pub(crate) mod code;

pub(crate) mod recipes;

pub(crate) mod skills;

pub(crate) mod schedule_editor;

pub(crate) mod scheduler;

pub(crate) mod extensions;

pub(crate) mod session_settings;

pub(crate) mod sessions;

pub(crate) mod settings;

use dioxus::prelude::*;

use crate::icons::Icon;
use crate::state::ConnState;

struct Heading {
    title: String,
    subtitle: Option<String>,
}

impl Heading {
    fn plain(title: &str) -> Self {
        Self::detailed(title, None)
    }

    fn detailed(title: impl Into<String>, subtitle: Option<String>) -> Self {
        Self {
            title: title.into(),
            subtitle,
        }
    }
}

#[component]
pub fn ConnBadge(state: ConnState) -> Element {
    let (class, label) = match state {
        ConnState::Disconnected => ("dot off", "offline".to_string()),
        ConnState::Connecting => ("dot busy", "connecting…".to_string()),
        ConnState::Connected { agent } => ("dot on", agent),
        ConnState::Failed(_) => ("dot err", "error".to_string()),
    };
    rsx! {
        span { class: "conn-badge",
            span { class: "{class}" }
            span { class: "conn-label", "{label}" }
        }
    }
}

#[component]
pub fn ScrollToBottom(scroller: &'static str) -> Element {
    rsx! {
        div { class: "scroll-bottom-slot",
            button {
                class: "scroll-bottom",
                title: "Jump to the latest",
                onclick: move |_| crate::viewport::scroll_to_bottom(scroller),
                Icon { name: "arrow-down" }
            }
        }
    }
}

#[component]
pub fn Confirm(
    title: String,
    body: String,
    confirm_label: String,
    danger: bool,
    on_confirm: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "modal-backdrop",
            div { class: "modal",
                h2 { "{title}" }
                p { class: "modal-body", "{body}" }
                div { class: "modal-actions",
                    button {
                        class: "btn secondary",
                        onclick: move |_| on_cancel.call(()),
                        "Cancel"
                    }
                    button {
                        class: if danger { "btn danger" } else { "btn primary" },
                        onclick: move |_| on_confirm.call(()),
                        "{confirm_label}"
                    }
                }
            }
        }
    }
}

#[component]
pub fn ConfirmDelete(
    title: String,
    body: String,
    #[props(default = "Delete".to_owned())] confirm_label: String,
    on_confirm: EventHandler<()>,
    on_cancel: EventHandler<()>,
) -> Element {
    rsx! {
        Confirm {
            title,
            body,
            confirm_label,
            danger: true,
            on_confirm,
            on_cancel,
        }
    }
}

#[component]
pub fn RenameSheet(
    heading: String,
    value: String,
    on_save: EventHandler<String>,
    on_cancel: EventHandler<()>,
) -> Element {
    let mut draft = use_signal(|| value);
    let text = draft();
    let ready = !text.trim().is_empty();
    let save = move |()| {
        if ready {
            on_save.call(draft.peek().trim().to_owned());
        }
    };

    rsx! {
        div { class: "modal-backdrop", onclick: move |_| on_cancel.call(()),
            div {
                class: "modal sheet rename",
                onclick: move |e: Event<MouseData>| e.stop_propagation(),
                h2 { "{heading}" }
                label { class: "field-label", "Title" }
                input {
                    class: "field",
                    r#type: "text",
                    placeholder: "What this chat is about",
                    autocomplete: "off",
                    value: "{text}",
                    oninput: move |e| draft.set(e.value()),
                    onkeydown: move |e: Event<KeyboardData>| {
                        if e.key() == Key::Enter {
                            e.prevent_default();
                            save(());
                        }
                    },
                }
                div { class: "modal-actions",
                    button {
                        class: "btn secondary",
                        onclick: move |_| on_cancel.call(()),
                        "Cancel"
                    }
                    button {
                        class: "btn primary",
                        disabled: !ready,
                        onclick: move |_| save(()),
                        "Save"
                    }
                }
            }
        }
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct MenuItem {
    pub icon: &'static str,
    pub label: &'static str,
    pub danger: bool,
}

#[component]
pub fn OverflowButton(onopen: EventHandler<()>) -> Element {
    rsx! {
        button {
            class: "icon-btn",
            title: "More",
            onclick: move |_| onopen.call(()),
            Icon { name: "more" }
        }
    }
}

#[component]
pub fn OverflowSheet(
    items: Vec<MenuItem>,
    onpick: EventHandler<usize>,
    onclose: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "modal-backdrop", onclick: move |_| onclose.call(()),
            div {
                class: "modal sheet menu",
                onclick: move |e: Event<MouseData>| e.stop_propagation(),
                div { class: "setting-list",
                    for (i, item) in items.iter().enumerate() {
                        button {
                            key: "{item.label}",
                            class: if item.danger { "setting-row danger" } else { "setting-row" },
                            onclick: move |_| onpick.call(i),
                            Icon { name: "{item.icon}" }
                            span { class: "setting-main",
                                span { class: "setting-name", "{item.label}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

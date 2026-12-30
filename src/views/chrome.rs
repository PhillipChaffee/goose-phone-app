use std::time::Duration;

use dioxus::prelude::*;

use crate::icons::Icon;
use crate::state::ConnState;
use crate::views::ConnBadge;

#[component]
pub(crate) fn TopBar(
    title: String,
    #[props(default)] subtitle: Option<String>,
    #[props(default)] on_back: Option<EventHandler<()>>,
    #[props(default)] connection: Option<ConnState>,
    children: Element,
) -> Element {
    let ctx = crate::state::use_app_ctx();

    rsx! {
        header { class: "topbar",
            if let Some(on_back) = on_back {
                button {
                    class: "icon-btn back",
                    onclick: move |_| on_back.call(()),
                    Icon { name: "chevron-left" }
                }
            } else {
                button {
                    class: "icon-btn menu",
                    onclick: move |_| {
                        let mut open = ctx.drawer_open;
                        open.set(true);
                    },
                    Icon { name: "menu" }
                }
            }
            if let Some(subtitle) = subtitle {
                div { class: "titlegroup",
                    h1 { class: "title ellipsis", "{title}" }
                    span { class: "subtitle ellipsis", "{subtitle}" }
                }
            } else {
                h1 { class: "title ellipsis", "{title}" }
            }
            if let Some(state) = connection {
                ConnBadge { state }
            }
            div { class: "topbar-actions", {children} }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RowFace {
    pub label: &'static str,
    pub icon: &'static str,
    pub danger: bool,
}

impl RowFace {
    pub(crate) const DELETE: Self = Self {
        label: "Delete",
        icon: "trash",
        danger: true,
    };

    pub(crate) const fn plain(label: &'static str, icon: &'static str) -> Self {
        Self {
            label,
            icon,
            danger: false,
        }
    }

    pub(crate) const fn class(self) -> &'static str {
        if self.danger {
            "swipe-action danger"
        } else {
            "swipe-action"
        }
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct RowAction {
    pub face: RowFace,
    pub on_pick: EventHandler<()>,
}

impl RowAction {
    pub(crate) const fn new(face: RowFace, on_pick: EventHandler<()>) -> Self {
        Self { face, on_pick }
    }

    pub(crate) const fn delete(on_pick: EventHandler<()>) -> Self {
        Self::new(RowFace::DELETE, on_pick)
    }
}

#[component]
pub(crate) fn ListRow(
    icon: String,
    title: String,
    #[props(default)] trailing: Option<String>,
    #[props(default)] actions: Vec<RowAction>,
    #[props(default)] attention: bool,
    #[props(default)] accessory: Option<Element>,
    on_open: EventHandler<()>,
    children: Element,
) -> Element {
    rsx! {
        li {
            class: "session-item",
            aria_label: "{title}",
            div { class: "session-swipe",
                div {
                    class: "session-open",
                    onclick: move |_| on_open.call(()),
                    button {
                        class: if attention { "session-tile attention" } else { "session-tile" },
                        aria_label: "Open {title}",
                        Icon { name: icon }
                    }
                    div { class: "session-main",
                        div { class: "session-head",
                            div { class: "session-title", "{title}" }
                            if let Some(trailing) = trailing {
                                span { class: "session-age", "{trailing}" }
                            }
                        }
                        {children}
                    }
                }
                if let Some(accessory) = accessory {
                    div { class: "session-accessory", {accessory} }
                }
            }
            if !actions.is_empty() {
                div { class: "session-actions",
                    for action in actions {
                        button {
                            key: "{action.face.label}",
                            class: action.face.class(),
                            onclick: move |e: Event<MouseData>| {
                                e.stop_propagation();
                                action.on_pick.call(());
                            },
                            Icon { name: action.face.icon }
                            "{action.face.label}"
                        }
                    }
                }
            }
        }
    }
}

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);

#[component]
pub(crate) fn SearchField(
    #[props(default = "Search".to_owned())] placeholder: String,
    #[props(default)] value: String,
    on_search: EventHandler<String>,
) -> Element {
    let mut text = use_signal(|| value);
    let mut latest = use_signal(|| 0u64);

    rsx! {
        input {
            class: "field",
            r#type: "search",
            placeholder: "{placeholder}",
            autocapitalize: "off",
            autocomplete: "off",
            spellcheck: "false",
            value: "{text}",
            oninput: move |e| {
                let value = e.value();
                text.set(value.clone());
                let id = latest() + 1;
                latest.set(id);
                spawn(async move {
                    tokio::time::sleep(SEARCH_DEBOUNCE).await;
                    if *latest.peek() == id {
                        on_search.call(value);
                    }
                });
            },
        }
    }
}

#[cfg(test)]
mod row_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod searching;

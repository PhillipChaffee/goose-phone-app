use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use goose_acp_client::{GooseExtension, GooseExtensionEntry, McpServer};

use super::Heading;
use crate::extensions::{
    add_from_catalog, kind_copy, meta_line, refresh, set_enabled, title_for, tool_summary,
    CatalogEntry, RowState, Screen, Sheet, CATALOG,
};
use crate::icons::Icon;
use crate::state::{use_app_ctx, AppCtx};
use crate::views::chrome::{ListRow, RowAction, RowFace, TopBar};

#[component]
pub(crate) fn ExtensionsView() -> Element {
    let ctx = use_app_ctx();
    let remote = (ctx.extensions.list)();
    let warnings = (ctx.extensions.warnings)();
    let toggle = (ctx.extensions.toggle)();
    let sheet = (ctx.extensions.sheet)();
    let connected = (ctx.conn)().is_connected();
    let loading = remote.loading();
    let unsupported = remote.unsupported();

    use_effect(move || {
        if (ctx.conn)().is_connected() {
            spawn_forever(async move { refresh(&ctx).await });
        }
    });

    rsx! {
        TopBar { title: "Extensions", connection: (ctx.conn)() }

        main {
            class: "scroll has-fab",
            "data-refresh": "extensions",
            "data-refreshing": "{loading}",

            if unsupported {
                p { class: "empty",
                    "This goose server does not offer extensions."
                }
            } else {
                if !connected {
                    p { class: "empty",
                        "Not connected. Extensions live on the goose server, so connect in Settings first."
                    }
                }

                if let Some(message) = remote.inline_error.clone() {
                    p { class: "error-box", "{message}" }
                }

                for warning in warnings {
                    div { key: "{warning}", class: "banner", "{warning}" }
                }

                if connected && remote.items.is_empty() && !loading && remote.inline_error.is_none() {
                    p { class: "empty", "No extensions configured yet." }
                }

                ul { class: "session-list",
                    for entry in remote.items {
                        ExtensionRow {
                            key: "{entry.extension.name()}",
                            entry,
                            toggle: toggle.clone(),
                        }
                    }
                }
            }
        }

        if !unsupported {
            button {
                class: "fab",
                disabled: !connected || (ctx.extensions.busy)(),
                onclick: move |_| {
                    if *ctx.extensions.busy.peek() {
                        return;
                    }
                    let mut sheet = ctx.extensions.sheet;
                    ctx.extensions.setup.clone().set(None);
                    sheet.set(Sheet::Picking);
                },
                Icon { name: "plus" }
                "Add extension"
            }
        }

        if sheet != Sheet::Closed {
            AddSheet { sheet }
        }
    }
}

#[component]
fn ExtensionRow(entry: GooseExtensionEntry, toggle: Option<crate::extensions::Toggle>) -> Element {
    let ctx = use_app_ctx();
    let open = entry.extension.name().to_string();
    let config_key = entry.config_key.clone();
    let enabled = entry.enabled;
    let unrestricted = entry.extension.available_tools().is_empty();

    let mine = toggle.filter(|t| Some(t.key.as_str()) == config_key.as_deref());
    let state = RowState::of(
        enabled,
        mine.as_ref().is_some_and(|t| !t.failed),
        mine.as_ref().is_some_and(|t| t.failed),
    );

    let actions = config_key.map_or_else(Vec::new, |key| {
        let face = if enabled {
            RowFace::plain("Disable", "pause")
        } else {
            RowFace::plain("Enable", "play")
        };
        vec![RowAction::new(
            face,
            EventHandler::new(move |()| set_enabled(&ctx, &key, !enabled)),
        )]
    });

    rsx! {
        ListRow {
            icon: "package",
            title: title_for(&entry.extension),
            actions,
            on_open: move |()| {
                let (mut screen, mut showing) = (ctx.extensions.screen, ctx.extensions.open);
                showing.set(Some(open.clone()));
                screen.set(Screen::Detail);
            },
            div { class: "ext-meta",
                span { class: state.dot() }
                span { "{meta_line(state, entry.extension.transport())}" }
                span {
                    class: if unrestricted { "ext-tools unrestricted" } else { "ext-tools" },
                    Icon { name: "wrench" }
                    "{tool_summary(&entry)}"
                }
            }
            if let Some(description) = entry.extension.description() {
                div { class: "session-quote", "{description}" }
            }
        }
    }
}

fn heading(ctx: &AppCtx) -> Heading {
    let Some(entry) = ctx
        .extensions
        .list
        .read()
        .items
        .iter()
        .find(|e| Some(e.extension.name()) == (ctx.extensions.open)().as_deref())
        .cloned()
    else {
        return Heading::plain("Extension");
    };
    let title = title_for(&entry.extension);
    let name = entry.extension.name().to_owned();
    let subtitle = (name != title).then_some(name);
    Heading::detailed(title, subtitle)
}

#[component]
pub(crate) fn ExtensionDetailView() -> Element {
    let ctx = use_app_ctx();
    let showing = (ctx.extensions.open)();
    let entry = ctx
        .extensions
        .list
        .read()
        .items
        .iter()
        .find(|e| Some(e.extension.name()) == showing.as_deref())
        .cloned();

    let back = move |()| {
        let mut screen = ctx.extensions.screen;
        screen.set(Screen::List);
    };

    let bar = heading(&ctx);

    let Some(entry) = entry else {
        return rsx! {
            TopBar { title: bar.title, on_back: back, connection: (ctx.conn)() }
            main { class: "scroll",
                p { class: "empty", "This extension is no longer configured." }
            }
        };
    };

    let state = RowState::of(entry.enabled, false, false);

    rsx! {
        TopBar {
            title: bar.title,
            subtitle: bar.subtitle,
            on_back: back,
            connection: (ctx.conn)(),
        }
        main { class: "scroll settings",
            section { class: "card",
                div { class: "setting-list",
                    Fact {
                        name: "Status",
                        value: state.word(),
                        note: if entry.enabled {
                            "Used by new chats."
                        } else {
                            "Configured, but not started for new chats."
                        },
                    }
                    Fact {
                        name: "Kind",
                        value: kind_copy(entry.extension.transport()),
                        note: "How goose reaches it.",
                    }
                    {render_transport(&entry.extension)}
                    if let Some(timeout) = timeout_of(&entry.extension) {
                        Fact {
                            name: "Timeout",
                            value: "{timeout}s",
                            note: "How long goose waits for it to start.",
                        }
                    }
                }
            }

            section { class: "card",
                h2 { "Credentials" }
                if entry.extension.env_keys().is_empty() {
                    p { class: "hint", "This extension needs no credential." }
                } else {
                    for key in entry.extension.env_keys() {
                        p { key: "{key}", class: "hint",
                            "Reads {key} from the server's keyring."
                        }
                    }
                }
            }

            section { class: "card",
                h2 { "Tools it may call" }
                if entry.extension.available_tools().is_empty() {
                    p { class: "error-box",
                        "All of them. This extension has no tool allowlist, so every tool its "
                        "MCP server publishes is callable."
                    }
                } else {
                    p { class: "modal-tool",
                        "{entry.extension.available_tools().join(\", \")}"
                    }
                }
            }

            p { class: "hint",
                "Changes here apply to new chats. A chat already open keeps the extensions "
                "it started with."
            }
        }
    }
}

fn render_transport(extension: &GooseExtension) -> Element {
    match extension {
        GooseExtension::Mcp { server, .. } => match server.as_ref() {
            McpServer::Stdio(stdio) => {
                let command = if stdio.args.is_empty() {
                    stdio.command.clone()
                } else {
                    format!("{} {}", stdio.command, stdio.args.join(" "))
                };
                rsx! {
                    Fact {
                        name: "Command",
                        value: command,
                        note: "Run on the goose server, not on this phone.",
                        mono: true,
                    }
                }
            }
            McpServer::Http(http) => rsx! {
                Fact {
                    name: "URL",
                    value: http.url.clone(),
                    note: "goose connects to this over streamable HTTP.",
                    mono: true,
                }
            },
        },
        GooseExtension::Builtin { .. } | GooseExtension::Platform { .. } => rsx! {},
    }
}

const fn timeout_of(extension: &GooseExtension) -> Option<u64> {
    match extension {
        GooseExtension::Builtin { timeout, .. } | GooseExtension::Mcp { timeout, .. } => *timeout,
        GooseExtension::Platform { .. } => None,
    }
}

#[component]
fn Fact(name: String, value: String, note: String, #[props(default)] mono: bool) -> Element {
    rsx! {
        div { class: "setting-row fact",
            span { class: "setting-main",
                span { class: "setting-name", "{name}" }
                span {
                    class: if mono { "setting-value ext-mono" } else { "setting-value" },
                    "{value}"
                }
                span { class: "setting-note", "{note}" }
            }
        }
    }
}

#[component]
fn AddSheet(sheet: Sheet) -> Element {
    let ctx = use_app_ctx();
    let mut drafts = use_signal(Vec::<String>::new);
    let busy = (ctx.extensions.busy)();
    let close = move |_| {
        if !*ctx.extensions.busy.peek() {
            ctx.extensions.setup.clone().set(None);
            let mut sheet = ctx.extensions.sheet;
            sheet.set(Sheet::Closed);
        }
    };

    let body = match sheet {
        Sheet::Closed => rsx! {},
        Sheet::Picking => rsx! {
            h2 { "Add an extension" }
            div { class: "setting-list",
                for (index , entry) in CATALOG.iter().enumerate() {
                    button {
                        key: "{entry.id}",
                        class: "setting-row",
                        onclick: move |_| {
                            let mut sheet = ctx.extensions.sheet;
                            drafts.write().clear();
                            sheet.set(Sheet::Picked(index));
                        },
                        span { class: "setting-main",
                            span { class: "setting-name", "{entry.display_name}" }
                            span { class: "setting-value", "privacy tier {entry.tier}" }
                            span { class: "setting-note", "{entry.summary}" }
                        }
                        Icon { name: "chevron-right" }
                    }
                }
            }
            p { class: "hint",
                "Only services that can be finished from this app are listed. A service "
                "that needs an OAuth consent screen cannot be: goose opens the browser "
                "on the server, and the authorization URL never reaches this app."
            }
        },
        Sheet::Picked(index) => rsx! {
            CredentialForm { index, drafts, busy }
        },
    };

    rsx! {
        div { class: "modal-backdrop", onclick: close,
            div {
                class: "modal sheet",
                onclick: move |e: Event<MouseData>| e.stop_propagation(),
                {body}
            }
        }
    }
}

#[component]
fn CredentialForm(index: usize, drafts: Signal<Vec<String>>, busy: bool) -> Element {
    let ctx = use_app_ctx();
    let Some(entry) = CATALOG.get(index) else {
        return rsx! {};
    };

    let inline_error = ctx
        .extensions
        .setup
        .read()
        .as_ref()
        .filter(|_| !busy)
        .map(|setup| setup.error.clone());

    let mut drafts = drafts;
    if drafts.peek().len() != entry.secrets.len() {
        drafts.set(vec![String::new(); entry.secrets.len()]);
    }

    let extension = (entry.build)();
    let tools = extension.available_tools().join(", ");
    let ready = drafts.read().iter().all(|v| !v.trim().is_empty());

    rsx! {
        div { class: "sheet-head",
            button {
                class: "icon-btn back",
                disabled: busy,
                onclick: move |_| {
                    if *ctx.extensions.busy.peek() {
                        return;
                    }
                    ctx.extensions.setup.clone().set(None);
                    let mut sheet = ctx.extensions.sheet;
                    sheet.set(Sheet::Picking);
                },
                Icon { name: "chevron-left" }
            }
            h2 { "{entry.display_name}" }
        }
        p { class: "hint", "{entry.summary}" }

        {credential_fields(&ctx, entry, drafts, busy)}
        if let Some(message) = inline_error {
            p { class: "error-box", "{message}" }
        }

        p { class: "hint",
            "Stored on the goose server, in its secrets file. It is never sent back to "
            "this phone and never saved here — if you need it again, "
            "get it from the service that issued it."
        }

        p { class: "hint", "{entry.scope}" }
        p { class: "modal-tool", "{tools}" }
        p { class: "hint",
            "These are the only tools the agent can call on this service. The list is "
            "checked against the server after it is saved — if it did not stick, the "
            "service is switched back off and you get told."
        }

        div { class: "btn-row",
            button {
                class: "btn primary grow",
                disabled: busy || !ready,
                onclick: move |_| {
                    let values = drafts.read().clone();
                    add_from_catalog(&ctx, index, values);
                },
                if busy { "Connecting…" } else { "Connect" }
            }
        }
        if !ready && !busy {
            p { class: "hint", "Fill in every field to continue." }
        }
    }
}

fn credential_fields(
    ctx: &AppCtx,
    entry: &'static CatalogEntry,
    mut drafts: Signal<Vec<String>>,
    busy: bool,
) -> Element {
    let mut setup = ctx.extensions.setup;
    rsx! {
        for (position , secret) in entry.secrets.iter().enumerate() {
            label { key: "{secret.key}", class: "field-label", "{secret.key}" }
            input {
                class: "field",
                r#type: "password",
                aria_label: "{secret.key}",
                disabled: busy,
                autocapitalize: "off",
                autocomplete: "off",
                spellcheck: "false",
                value: "{drafts.read()[position]}",
                oninput: move |e| {
                    if busy {
                        return;
                    }
                    if let Some(setup) = setup.write().as_mut() {
                        setup.edited(position);
                    }
                    if let Some(slot) = drafts.write().get_mut(position) {
                        *slot = e.value();
                    }
                },
            }
            p { class: "hint", "{secret.prompt}" }
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    reason = "a test that cannot fail on a bad value is worse than one that panics on it"
)]
mod tests;

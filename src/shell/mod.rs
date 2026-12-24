//! The phone shows one screen with the drawer over it. The drawer
//! stays mounted so a press can close it as the destination changes.

use dioxus::prelude::*;

use crate::icons::Icon;
use crate::nav::{self, Destination, Group, DESTINATIONS};
use crate::state::AppCtx;

#[component]
pub(crate) fn AppShell() -> Element {
    let ctx = crate::state::use_app_ctx();

    crate::viewport::use_close_open_row();
    crate::viewport::use_pull_to_refresh();

    let body = (nav::current(&ctx).screen)(&ctx);

    rsx! {
        {body}
        Drawer {}
    }
}

#[component]
fn Drawer() -> Element {
    let ctx = crate::state::use_app_ctx();
    let mut open = ctx.drawer_open;

    rsx! {
        div {
            class: if open() { "drawer-scrim open" } else { "drawer-scrim" },
            onclick: move |_| open.set(false),
        }
        aside { class: if open() { "drawer open" } else { "drawer" },
            h2 { class: "drawer-brand", "goose" }
            nav { class: "drawer-nav",
                for group in Group::ALL {
                    {render_group(&ctx, group)}
                }
            }
        }
    }
}

fn render_group(ctx: &AppCtx, group: Group) -> Element {
    let items: Vec<&'static Destination> = DESTINATIONS
        .iter()
        .filter(|dest| dest.group == group)
        .collect();
    if items.is_empty() {
        return rsx! {};
    }
    let ctx = *ctx;

    rsx! {
        if let Some(header) = group.header() {
            div { class: "drawer-group", "{header}" }
        }
        for dest in items {
            {render_destination(&ctx, dest)}
        }
    }
}

fn render_destination(ctx: &AppCtx, dest: &'static Destination) -> Element {
    let ctx = *ctx;
    rsx! {
        button {
            key: "{dest.id}",
            class: if (dest.at_root)(&ctx) { "drawer-item active" } else { "drawer-item" },
            onclick: move |_| {
                (dest.go)(&ctx);
                let mut open = ctx.drawer_open;
                open.set(false);
            },
            Icon { name: dest.icon }
            "{dest.label}"
        }
    }
}

#[cfg(test)]
mod tests;

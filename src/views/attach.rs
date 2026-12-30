use dioxus::prelude::*;

use crate::attach::{AttachTarget, Attachment};
use crate::icons::Icon;
use crate::state::use_app_ctx;

#[component]
pub fn AttachButton(target: AttachTarget, conversation: String) -> Element {
    let tag = crate::attach::picker_tag(&use_app_ctx(), target, &conversation);
    rsx! {
        button {
            class: "composer-chip action attach",
            "data-attach": "{target.as_str()}",
            "data-conversation": "{conversation}",
            value: "{tag}",
            title: "Attach an image or a file",
            "aria-label": "Attach an image or a file",
            Icon { name: "plus" }
        }
    }
}

#[component]
pub fn AttachTray(target: AttachTarget, conversation: String) -> Element {
    let ctx = use_app_ctx();
    let mut tray = crate::attach::tray_of(&ctx, target, &conversation);
    let held = tray.read();
    let reading = crate::attach::reading_for(&ctx.attach_reading.read(), target, &conversation);
    if held.is_empty() && reading == 0 {
        return rsx! {};
    }

    let chips = held.iter().enumerate().map(|(index, file)| {
        let record = &file.record;
        let name = record.name.clone();
        let size = record.size_label();
        let thumb = record.thumb.clone();
        rsx! {
            div { key: "{index}-{name}", class: "attach-chip", role: "listitem",
                if thumb.is_empty() {
                    span { class: "attach-icon", Icon { name: "file" } }
                } else {
                    img {
                        class: "attach-thumb",
                        src: "data:image/jpeg;base64,{thumb}",
                        alt: "{name}",
                    }
                }
                span { class: "attach-meta",
                    span { class: "attach-name", "{name}" }
                    if !size.is_empty() {
                        span { class: "attach-size", "{size}" }
                    }
                }
                button {
                    class: "attach-remove",
                    title: "Remove {name}",
                    "aria-label": "Remove {name}",
                    onclick: move |_| {
                        let mut held = tray.write();
                        if index < held.len() {
                            held.remove(index);
                            if target == AttachTarget::Goose {
                                ctx.removed_goose_file(index);
                            }
                        }
                    },
                    Icon { name: "close" }
                }
            }
        }
    });

    rsx! {
        div { class: "attach-tray", role: "list", "aria-label": "Attachments",
            {chips}
            if reading > 0 {
                span { class: "attach-chip reading", "aria-live": "polite",
                    span { class: "attach-meta",
                        span { class: "attach-name",
                            if reading == 1 { "Reading a file…" } else { "Reading {reading} files…" }
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn attachment_list(attachments: &[Attachment]) -> Element {
    let items = attachments.iter().enumerate().map(|(index, record)| {
        let name = record.name.clone();
        let size = record.size_label();
        let thumb = record.thumb.clone();
        rsx! {
            if thumb.is_empty() {
                span { key: "{index}-{name}", class: "attach-file",
                    span { class: "attach-icon", Icon { name: "file" } }
                    span { class: "attach-name", "{name}" }
                    if !size.is_empty() {
                        span { class: "attach-size", "{size}" }
                    }
                }
            } else {
                img {
                    key: "{index}-{name}",
                    class: "attach-image",
                    src: "data:image/jpeg;base64,{thumb}",
                    alt: "{name}",
                }
            }
        }
    });
    rsx! {
        div { class: "attach-list", {items} }
    }
}

#[cfg(test)]
mod tests;

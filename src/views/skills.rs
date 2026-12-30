use dioxus::prelude::*;
use goose_acp_client::SourceEntry;

use super::Heading;
use crate::icons::Icon;
use crate::markdown;
use crate::skills;
use crate::state::{use_app_ctx, AppCtx};
use crate::views::chrome::{ListRow, TopBar};
use crate::views::session_settings::SettingRow;

#[component]
pub fn SkillsView() -> Element {
    let ctx = use_app_ctx();
    let remote = (ctx.skills.list)();
    let conn = (ctx.conn)();
    let connected = conn.is_connected();
    use_effect(move || {
        if (ctx.conn)().is_connected() {
            skills::ensure_loaded(&ctx);
        }
    });

    let loading = remote.loading();
    let project_less = skills::project_dir(&ctx.settings.read().working_dir).is_none();

    rsx! {
        TopBar { title: "Skills", connection: (ctx.conn)() }
        main {
            class: "scroll",
            "data-refresh": "skills",
            "data-refreshing": "{loading}",

            if !connected {
                p { class: "error-box",
                    "Not connected. Skills are read from your goose server."
                }
            } else if remote.unsupported() {
                p { class: "empty",
                    "This goose server does not offer skills. It is an older \
                     build, or one started without them."
                }
            } else if let Some(error) = remote.inline_error.as_ref() {
                p { class: "error-box", "{error}" }
            } else {
                if project_less {
                    p { class: "hint",
                        "Showing global and built-in skills — set a working \
                         directory in Settings to see this project's."
                    }
                }
                if remote.items.is_empty() {
                    if loading {
                        p { class: "empty", "Loading skills…" }
                    } else {
                        p { class: "empty",
                            "No skills yet. goose loads them from SKILL.md files \
                             under ~/.agents/skills/ or .agents/skills/ in your \
                             project."
                        }
                    }
                }

                ul { class: "session-list",
                    for entry in remote.items.iter() {
                        {skill_row(&ctx, entry)}
                    }
                }
            }
        }
    }
}

fn skill_row(ctx: &AppCtx, entry: &SourceEntry) -> Element {
    let ctx = *ctx;
    let opened = entry.clone();
    rsx! {
        ListRow {
            key: "{entry.path}",
            icon: "sparkle",
            title: "{entry.name}",
            actions: vec![],
            on_open: move |()| skills::open(&ctx, opened.clone()),
            div { class: "session-meta",
                for part in meta_parts(entry.scope_label(), entry.supporting_file_count()) {
                    span { key: "{part}", "{part}" }
                }
            }
            if !entry.description.is_empty() {
                div { class: "session-quote", "{entry.description}" }
            }
        }
    }
}

fn meta_parts(scope: &str, supporting_files: usize) -> Vec<String> {
    let mut parts = vec![scope.to_owned()];
    if supporting_files > 0 {
        parts.push(file_count(supporting_files));
    }
    parts
}

fn file_count(files: usize) -> String {
    if files == 1 {
        "1 file".to_owned()
    } else {
        format!("{files} files")
    }
}

fn heading(ctx: &AppCtx) -> Heading {
    (ctx.skills.open)().map_or_else(
        || Heading::plain("Skill"),
        |entry| Heading::detailed(entry.name.clone(), Some(entry.scope_label().to_owned())),
    )
}

#[component]
pub fn SkillDetailView() -> Element {
    let ctx = use_app_ctx();
    let bar = heading(&ctx);
    let Some(entry) = (ctx.skills.open)() else {
        return rsx! {
            TopBar { title: bar.title, on_back: move |()| skills::close(&ctx) }
            main { class: "scroll", p { class: "empty", "This skill is no longer open." } }
        };
    };
    let connected = (ctx.conn)().is_connected();
    let html = markdown::to_html(markdown::strip_frontmatter(&entry.content));
    let name = entry.name.clone();

    rsx! {
        TopBar {
            title: bar.title,
            subtitle: bar.subtitle,
            on_back: move |()| skills::close(&ctx),
        }
        main { class: if connected { "scroll has-fab" } else { "scroll" },
            div { class: "setting-list skill-facts",
                for row in detail_facts(&entry) {
                    div { key: "{row.id}", class: "setting-row fact",
                        span { class: "setting-main",
                            span { class: "setting-name", "{row.name}" }
                            span { class: "setting-value", "{row.value}" }
                            if let Some(note) = row.note {
                                span { class: "setting-note", "{note}" }
                            }
                        }
                    }
                }
            }
            div { class: "md skill-body", dangerous_inner_html: "{html}" }
        }

        if connected {
            button {
                class: "fab",
                onclick: move |_| skills::prepare_skill_draft(&ctx, &name),
                Icon { name: "message" }
                "Use this skill"
            }
        }
    }
}

fn detail_facts(entry: &SourceEntry) -> Vec<SettingRow> {
    let mut rows = vec![if entry.is_editable() {
        SettingRow::fact("kind", "Kind", "Yours", entry.path.clone())
    } else if entry.scope_label() == "Built in" {
        SettingRow::fact("kind", "Kind", "Built in", "Ships with goose.")
    } else {
        SettingRow::fact("kind", "Kind", "Read-only", entry.path.clone())
    }];
    let files = entry.supporting_file_count();
    if files > 0 {
        let names: Vec<&str> = entry
            .supporting_files
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|path| basename(path))
            .collect();
        rows.push(SettingRow::fact(
            "files",
            "Files",
            file_count(files),
            names.join(" · "),
        ));
    }
    rows
}

fn basename(path: &str) -> &str {
    path.rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or(path)
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    reason = "a test that cannot fail on a bad value is worse than one that panics on it"
)]
mod tests;

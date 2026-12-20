use super::{
    code_board, code_tiles, compose_chips, compose_placeholder, composer_open, files_word,
    part_of_day, recent_for, sched_line, spark, standing, starter_kinds, BoardFilter, Home,
    RecentState, Starter, Tile, TreeState,
};
use super::{host_of, one_line, starters_for};
use crate::nav::Plane;
use crate::views::press::Pressable;
use dioxus::prelude::*;

mod board;
mod chips;
mod choices;
mod composer;
mod greeting;
mod recent;
mod schedule;
mod source;
mod starters;
mod tiles;

fn meta(id: &str, repo: &str, status: &str, last: f64) -> opencode_client::ChatMeta {
    opencode_client::ChatMeta {
        id: id.to_owned(),
        repo: repo.to_owned(),
        title: id.to_owned(),
        branch: String::new(),
        base: String::new(),
        status: status.to_owned(),
        model: None,
        last_active: last,
        stat: None,
    }
}

/// A pull request with nothing measured about it — the shape a manager
/// that could not read GitHub's detail form sends, which is
/// `mock-opencode-server`'s `#126`. Sizes are added by the caller that
/// wants them, so a test that forgets to is testing the absent case.
fn pull(number: u64, state: opencode_client::PullState) -> opencode_client::PullRequest {
    opencode_client::PullRequest {
        number,
        state,
        ..opencode_client::PullRequest::default()
    }
}

/// One compare's answer, whole — which is how `compare_to_stat` builds it
/// and therefore the only shape a real manager sends. A test that wants a
/// half-answer says so by naming the field, and there is exactly one of
/// those (`files: None` under a cap).
///
/// `commits` is filled from `ahead` because the manager sends `ahead_by`
/// under both names; a fixture that could make them disagree would be
/// teaching a shape no wire produces.
const fn stat(
    ahead: u32,
    behind: u32,
    files: u32,
    additions: u32,
    deletions: u32,
) -> opencode_client::ChatStat {
    opencode_client::ChatStat {
        ahead: Some(ahead),
        behind: Some(behind),
        commits: Some(ahead),
        files: Some(files),
        additions: Some(additions),
        deletions: Some(deletions),
        truncated: false,
    }
}

fn statted(id: &str, stat: opencode_client::ChatStat) -> opencode_client::ChatMeta {
    statted_in(id, "repo", stat)
}

fn statted_in(id: &str, repo: &str, stat: opencode_client::ChatStat) -> opencode_client::ChatMeta {
    opencode_client::ChatMeta {
        stat: Some(stat),
        ..based(id, repo, "main")
    }
}

fn based(id: &str, repo: &str, base: &str) -> opencode_client::ChatMeta {
    opencode_client::ChatMeta {
        base: base.to_owned(),
        ..meta(id, repo, "stopped", 1.0)
    }
}

fn job(id: &str, running: bool) -> goose_acp_client::ScheduledJob {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "source": "/x.yaml",
        "cron": "0 30 9 * * *",
        "currentlyRunning": running,
        "paused": false,
    }))
    .expect("a scheduled job this test wrote")
}

/// Built through serde, following `recipes::tests::entry_id`: these DTOs
/// gain fields as the protocol does, and a struct literal here would be a
/// second place to edit every time one arrives.
fn recipe(title: &str) -> goose_acp_client::RecipeListEntry {
    serde_json::from_value(serde_json::json!({
        "id": title,
        "recipe": { "title": title, "description": "", "instructions": "x" },
        "file_path": "/x.yaml",
        "last_modified": "2026-08-23T18:42:11+00:00",
        "schedule_cron": null,
        "slash_command": null,
    }))
    .expect("a recipe row this test wrote")
}

fn skill(name: &str) -> goose_acp_client::SourceEntry {
    // The same shape `skills::tests` builds, which is the shape the mock
    // server sends.
    serde_json::from_value(serde_json::json!({
        "type": "skill",
        "name": name,
        "description": "",
        "content": "",
        "path": format!("/skills/{name}"),
        "global": true,
    }))
    .expect("a skill row this test wrote")
}

/// Built the way `extensions::tests::entry` builds one — the chips only
/// count the list, so nothing here needs to be more than a real row.
fn extension(name: &str) -> goose_acp_client::GooseExtensionEntry {
    goose_acp_client::GooseExtensionEntry {
        extension: goose_acp_client::GooseExtension::mcp(
            goose_acp_client::McpServer::Stdio(goose_acp_client::StdioMcpServer::new(
                name,
                "uvx",
                Vec::new(),
            )),
            Vec::new(),
            "test",
            Vec::new(),
        ),
        enabled: true,
        config_key: Some(name.to_owned()),
        extra: serde_json::Map::new(),
    }
}

#[component]
fn ChatHome() -> Element {
    rsx! { Home { plane: Plane::Chat } }
}

#[component]
fn CodeHome() -> Element {
    rsx! { Home { plane: Plane::Code } }
}

/// One model in the manager's catalogue. Deliberately not a free one:
/// `allowed` above flags no repo a public throwaway, and a free model
/// would be withheld by the same privacy rule the sheet applies.
fn model_info(provider: &str, id: &str) -> opencode_client::ModelInfo {
    opencode_client::ModelInfo {
        id: id.to_owned(),
        provider_id: provider.to_owned(),
        name: id.to_owned(),
        ..opencode_client::ModelInfo::default()
    }
}

/// One allowlisted repo, as the manager sends it.
fn allowed(name: &str) -> opencode_client::RepoEntry {
    opencode_client::RepoEntry {
        name: name.to_owned(),
        url: String::new(),
        edit_only: false,
        allow_push: false,
        public_throwaway: false,
    }
}

/// One goose config option with `values` to choose between.
fn option(id: &str, current: &str, values: &[(&str, &str)]) -> goose_acp_client::ConfigOption {
    serde_json::from_value(serde_json::json!({
        "configId": id,
        "name": id,
        "type": "select",
        "currentValue": current,
        "options": values
            .iter()
            .map(|(value, name)| serde_json::json!({"value": value, "name": name}))
            .collect::<Vec<_>>(),
    }))
    .expect("a config option this test wrote")
}

/// One region file of `assets/desktop/`, by name.
///
/// Through `SHELL_PARTS` rather than `include_str!` here, so a file this
/// lane edits but `src/css.rs` has stopped concatenating cannot pass: the
/// sheet that ships is the one the assertions above are about.
fn sheet(name: &str) -> &'static str {
    crate::css::SHELL_PARTS
        .iter()
        .find(|&&(file, _)| file == name)
        .map(|&(_, body)| body)
        .expect("no such region file in `SHELL_PARTS`")
}

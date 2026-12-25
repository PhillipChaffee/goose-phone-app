use super::chat::{action_chips, code_setting_rows, unknown_model_note};
use super::diff::DIFF_SEEN_TITLE;
use super::list::chat_ask;
use super::new::{
    branch_chip_label, branch_choices, can_start, chat_where, choose_repo, compose_placeholder,
    initial_mode, model_sheet_choices, new_model_label, new_session_sheet, repo_chip_label,
    repo_choices, NewLists, NewPill, NewSheet,
};
use super::pulls::{merge_confirm_body, pulls_subtitle};
use super::{
    agent_choices, code_chip_label, code_mode_label, model_choices, offered_models, withheld_note,
    CodeChatListView, CodeChatView, CodeDiffView, CodePermissionModal, CodePullsView,
    NewCodeChatView, CODE_CONTEXT_NOTE,
};
use crate::code::catalogue::BranchList;
use crate::views::session_settings::{mode_icon, SessionSettingsSheet};
use opencode_client::{
    resolve_agent, Agent, CodePermission, FileStatus, ModelInfo, PullRequest, RepoEntry,
    DEFAULT_AGENT,
};

use crate::code::review::{DiffFile, DiffState, DiffStatus, FileView, PullsState};
use crate::code::CodeChatState;
use crate::state::{use_app_ctx, AppCtx, ChatItem, ConnState};
use crate::testkit::{render as mount, render_seeded as mount_seeded};
use dioxus::prelude::*;
use opencode_client::{AgentMode, ChatMeta, Checks, FileDiff, ModelLimit, PullState};

mod chat;
mod composer;
mod headings;
mod labels;
mod new_session;
mod permissions;
mod pulls;
mod review;
mod sessions;
mod settings;

/// A failure message in this module shows what came out instead, as
/// `{markup:.400}` — a `Display` precision on a string is the first 400
/// CHARACTERS, so a screen whose markup contains a `·` cannot make the
/// message itself panic on a byte boundary. Written as an inline format
/// argument rather than as a call to a truncating helper, because a helper
/// call in an `assert!`'s arguments only ever runs when the assertion
/// fails: ninety of them would be ninety lines this file could never cover.
///
/// A mount, with the escapes `dioxus_ssr` applies to TEXT undone.
///
/// Every apostrophe in this app's copy comes back as `&#39;`, and a suite
/// that spelled it that way would be asserting on the escaper rather than
/// on the words. It matters most for the NEGATIVE assertions: written
/// against the raw markup, `!html.contains("The server's default model")`
/// passes whatever the screen says, because that string can never appear.
///
/// Only entities that stand for text are undone; the quotes around an
/// attribute value are written literally by the renderer and are still
/// there, so `class="…"` is still assertable.
fn render(view: fn() -> Element) -> String {
    unescape(&mount(view))
}

fn render_seeded(seed: fn(&AppCtx), view: fn() -> Element) -> String {
    unescape(&mount_seeded(seed, view))
}

pub(super) fn unescape(html: &str) -> String {
    html.replace("&#39;", "'").replace("&#34;", "\"")
}

pub(super) fn agent(name: &str, mode: AgentMode, description: Option<&str>) -> Agent {
    Agent {
        name: name.to_owned(),
        description: description.map(str::to_owned),
        mode,
        built_in: true,
    }
}

pub(super) fn model(provider: &str, id: &str, name: &str) -> ModelInfo {
    ModelInfo {
        id: id.to_owned(),
        provider_id: provider.to_owned(),
        name: name.to_owned(),
        ..ModelInfo::default()
    }
}

fn repo(name: &str, public_throwaway: bool) -> RepoEntry {
    RepoEntry {
        name: name.to_owned(),
        url: String::new(),
        edit_only: false,
        allow_push: false,
        public_throwaway,
    }
}

pub(super) fn pull(
    number: u64,
    title: &str,
    state: PullState,
    checks: Checks,
    mergeable: Option<bool>,
) -> PullRequest {
    PullRequest {
        number,
        title: title.to_owned(),
        state,
        checks,
        mergeable,
        base: "main".to_owned(),
        url: "https://github.example/acme/infra/pull/42".to_owned(),
        ..PullRequest::default()
    }
}

pub(super) fn chat_meta(id: &str, title: &str, repo: &str, branch: &str, status: &str) -> ChatMeta {
    ChatMeta {
        id: id.to_owned(),
        repo: repo.to_owned(),
        title: title.to_owned(),
        branch: branch.to_owned(),
        base: String::new(),
        status: status.to_owned(),
        model: None,
        last_active: 0.0,
        stat: None,
    }
}

pub(super) fn permission(id: &str, title: &str) -> CodePermission {
    CodePermission {
        id: id.to_owned(),
        title: title.to_owned(),
        ..CodePermission::default()
    }
}

pub(super) fn connect(ctx: &AppCtx) {
    let mut conn = ctx.code.conn;
    conn.set(ConnState::Connected {
        agent: "opencode".to_owned(),
    });
}

pub(super) fn seed_repos(ctx: &AppCtx) {
    let mut repos = ctx.code.repos;
    repos.set(vec![
        repo("PhillipChaffee/personal-ai-setup", false),
        repo("PhillipChaffee/scratch", true),
    ]);
}

pub(super) fn sonnet() -> ModelInfo {
    let mut variants = std::collections::BTreeMap::new();
    variants.insert("low".to_owned(), serde_json::Value::Null);
    variants.insert("high".to_owned(), serde_json::Value::Null);
    ModelInfo {
        id: "claude-sonnet-4-5".to_owned(),
        provider_id: "anthropic".to_owned(),
        name: "Claude Sonnet 4.5".to_owned(),
        limit: ModelLimit { context: 200_000.0 },
        variants,
    }
}

const MODIFIED_PATCH: &str = "@@ -1,4 +1,4 @@\n fn main() {\n-    old();\n+    new();\n }\n";

pub(super) const DELETED_PATCH: &str = "@@ -1,2 +0,0 @@\n-gone one\n-gone two\n";

pub(super) fn diff_file(
    file: &str,
    status: FileStatus,
    additions: u32,
    deletions: u32,
    patch: &str,
) -> DiffFile {
    DiffFile::from(FileDiff {
        file: file.to_owned(),
        patch: patch.to_owned(),
        additions,
        deletions,
        status,
    })
}

pub(super) fn seed_three_files(ctx: &AppCtx) {
    let files = vec![
        diff_file("src/a.rs", FileStatus::Modified, 1, 1, MODIFIED_PATCH),
        diff_file("src/b.rs", FileStatus::Added, 2, 0, MODIFIED_PATCH),
        diff_file("src/c.rs", FileStatus::Modified, 3, 1, MODIFIED_PATCH),
    ];
    let mut view = std::collections::HashMap::new();
    view.insert(
        "src/a.rs".to_owned(),
        FileView {
            reviewed_fingerprint: Some(files[0].fingerprint),
            ..FileView::default()
        },
    );
    let mut diff = ctx.code.diff;
    diff.set(DiffState {
        status: DiffStatus::Ready,
        last_good: Some(files),
        view,
    });
}

pub(super) fn gapped_patch() -> String {
    let mut patch = String::from("@@ -1,22 +1,22 @@\n+added at the top\n");
    for i in 0..20 {
        patch.push_str(" context line ");
        patch.push_str(&i.to_string());
        patch.push('\n');
    }
    patch.push_str("+added at the bottom\n");
    patch
}

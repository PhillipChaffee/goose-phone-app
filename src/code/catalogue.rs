use dioxus::prelude::{ReadableExt as _, WritableExt as _};

use super::{spawn_code, spawn_read, Read};
use crate::state::ownership::is_current;
use crate::state::{show_toast, AppCtx};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum PickerStatus {
    #[default]
    Idle,
    Loading,
    Loaded,
    Unsupported,
    Failed,
}

impl PickerStatus {
    const fn failure(error: &opencode_client::CodeError) -> Self {
        match error {
            opencode_client::CodeError::Status {
                status: 404 | 405, ..
            } => Self::Unsupported,
            _ => Self::Failed,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Default)]
pub(crate) struct BranchList {
    pub repo: String,
    pub default: Option<String>,
    pub names: Vec<String>,
    pub truncated: bool,
    pub status: PickerStatus,
}

pub(super) async fn refresh_repos(ctx: &AppCtx) {
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let owner = ctx.code.owner.peek().clone();
    let result = client.repos().await;
    if !is_current(&ctx.code.owner.peek(), &owner) {
        return;
    }
    let status = match result {
        Ok(list) => {
            if !list
                .iter()
                .any(|entry| entry.name == ctx.code.branches.peek().repo)
            {
                ctx.code.branches.clone().set(BranchList::default());
            }
            ctx.code.repos.clone().set(list);
            PickerStatus::Loaded
        }
        Err(error) => PickerStatus::failure(&error),
    };
    ctx.code.repos_status.clone().set(status);
}

pub(crate) fn retry_code_repos(ctx: &AppCtx) {
    if *ctx.code.repos_status.peek() == PickerStatus::Failed && ctx.code.client.peek().is_some() {
        ctx.code.repos_status.clone().set(PickerStatus::Loading);
        let ctx = *ctx;
        spawn_code(&ctx, async move { refresh_repos(&ctx).await });
    }
}

pub(crate) fn is_free_model(reference: &str) -> bool {
    let bare = reference
        .rsplit('/')
        .next()
        .unwrap_or(reference)
        .to_ascii_lowercase();
    matches!(bare.as_str(), "big-pickle" | "muse-spark-contributor") || bare.contains("free")
}

pub(crate) fn repo_allows_free_models(ctx: &AppCtx, repo: &str) -> bool {
    ctx.code
        .repos
        .peek()
        .iter()
        .any(|r| r.name == repo && r.public_throwaway)
}

pub(crate) fn open_chat_allows_free_models(ctx: &AppCtx) -> bool {
    let repo = ctx.code.chat.peek().repo.clone();
    repo_allows_free_models(ctx, &repo)
}

fn catalogue_donor(ctx: &AppCtx) -> Option<String> {
    let chats = ctx.code.chats.peek();
    if let Some(running) = chats.iter().find(|c| c.is_container_running()) {
        return Some(running.id.clone());
    }
    ctx.code
        .chat
        .peek()
        .chat_id
        .clone()
        .or_else(|| chats.first().map(|c| c.id.clone()))
}

pub(crate) fn ensure_code_models(ctx: &AppCtx) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    fetch_models(ctx, chat_id);
}

pub(crate) fn ensure_code_catalogue(ctx: &AppCtx) {
    let Some(chat_id) = catalogue_donor(ctx) else {
        return;
    };
    fetch_models(ctx, chat_id);
}

fn fetch_models(ctx: &AppCtx, chat_id: String) {
    if !ctx.code.models.peek().is_empty() || *ctx.code.models_loading.peek() {
        return;
    }
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let mut loading = ctx.code.models_loading;
    loading.set(true);
    let ctx = *ctx;
    spawn_read(&ctx, Read::Models, async move {
        match client.models(&chat_id).await {
            Ok(models) => ctx.code.models.clone().set(models),
            Err(e) => show_toast(&ctx, format!("Model list unavailable: {e}")),
        }
        ctx.code.models_loading.clone().set(false);
    });
}

pub(crate) fn ensure_code_agents(ctx: &AppCtx) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    fetch_agents(ctx, chat_id, true);
}

pub(crate) fn refresh_code_agents(ctx: &AppCtx) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    fetch_agents(ctx, chat_id, false);
}

pub(crate) fn ensure_code_agent_list(ctx: &AppCtx, repo: &str) {
    let Some(chat_id) = agent_donor(ctx, repo) else {
        return;
    };
    fetch_agents(ctx, chat_id, true);
}

fn agent_donor(ctx: &AppCtx, repo: &str) -> Option<String> {
    let own = {
        let chats = ctx.code.chats.peek();
        chats
            .iter()
            .find(|c| c.repo == repo && c.is_container_running())
            .or_else(|| chats.iter().find(|c| c.repo == repo))
            .map(|c| c.id.clone())
    };
    own.or_else(|| catalogue_donor(ctx))
}

pub(crate) fn borrowed_agents_from(ctx: &AppCtx, repo: &str) -> Option<String> {
    let from = ctx.code.agents_from.peek().clone();
    if from.is_empty() {
        return None;
    }
    ctx.code
        .chats
        .peek()
        .iter()
        .find(|c| c.id == from)
        .map(|c| c.repo.clone())
        .filter(|donor| donor != repo && !donor.is_empty())
}

fn fetch_agents(ctx: &AppCtx, chat_id: String, loud: bool) {
    let held_from = ctx.code.agents_from.peek().clone();
    if held_from == chat_id
        && (!ctx.code.agents.peek().is_empty() || *ctx.code.agents_loading.peek())
    {
        return;
    }
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    ctx.code.agents_from.clone().set(chat_id.clone());
    ctx.code.agents.clone().set(Vec::new());
    let mut loading = ctx.code.agents_loading;
    loading.set(true);
    let ctx = *ctx;
    spawn_read(&ctx, Read::Agents, async move {
        let answer = client.agents(&chat_id).await;
        if *ctx.code.agents_from.peek() != chat_id {
            return;
        }
        match answer {
            Ok(agents) => ctx.code.agents.clone().set(agents),
            Err(e) => {
                if loud {
                    show_toast(&ctx, format!("Mode list unavailable: {e}"));
                }
            }
        }
        ctx.code.agents_loading.clone().set(false);
    });
}

pub(crate) fn ensure_code_branches(ctx: &AppCtx, repo: &str) {
    if repo.is_empty() {
        return;
    }
    {
        let held = ctx.code.branches.peek();
        if held.repo == repo && held.status != PickerStatus::Idle {
            return;
        }
    }
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    ctx.code.branches.clone().set(BranchList {
        repo: repo.to_owned(),
        status: PickerStatus::Loading,
        ..BranchList::default()
    });
    let (ctx, repo) = (*ctx, repo.to_owned());
    spawn_read(&ctx, Read::Branches, async move {
        let answer = client.branches(&repo).await;
        let mut slot = ctx.code.branches;
        if slot.peek().repo != repo {
            return;
        }
        slot.set(match answer {
            Ok(list) => BranchList {
                default: list.default_name().map(str::to_owned),
                names: list.names(),
                truncated: list.truncated,
                repo,
                status: PickerStatus::Loaded,
            },
            Err(error) => BranchList {
                repo,
                status: PickerStatus::failure(&error),
                ..BranchList::default()
            },
        });
    });
}

pub(crate) fn retry_code_branches(ctx: &AppCtx, repo: &str) {
    let mut branches = ctx.code.branches;
    if branches.peek().repo == repo && branches.peek().status == PickerStatus::Failed {
        branches.write().status = PickerStatus::Idle;
        ensure_code_branches(ctx, repo);
    }
}

pub(crate) fn set_code_agent(ctx: &AppCtx, agent: &str) {
    let mut chat = ctx.code.chat;
    let mut c = chat.write();
    c.agent_selected_by_user = true;
    c.agent = Some(agent.to_owned());
}

pub(crate) fn set_code_model(ctx: &AppCtx, reference: &str) {
    let mut chat = ctx.code.chat;
    let mut c = chat.write();
    if c.model.as_deref() == Some(reference) {
        c.model_or_effort_selected_by_user = true;
        return;
    }
    c.model_or_effort_selected_by_user = true;
    c.model = Some(reference.to_owned());
    c.effort = None;
}

pub(crate) fn set_code_effort(ctx: &AppCtx, effort: Option<&str>) {
    let mut chat = ctx.code.chat;
    let mut c = chat.write();
    c.model_or_effort_selected_by_user = true;
    c.effort = effort.map(str::to_owned);
}

pub(crate) fn resolve_default_model(ctx: &AppCtx) {
    let (chat_id, known) = {
        let c = ctx.code.chat.peek();
        (c.chat_id.clone(), c.model.is_some())
    };
    if known {
        return;
    }
    let Some(chat_id) = chat_id else {
        return;
    };
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let ctx = *ctx;
    spawn_read(&ctx, Read::DefaultModel, async move {
        let Ok(Some(model)) = client.default_model(&chat_id).await else {
            return;
        };
        let mut chat = ctx.code.chat;
        let mut c = chat.write();
        if c.chat_id.as_deref() == Some(chat_id.as_str())
            && c.model.is_none()
            && !c.model_or_effort_selected_by_user
        {
            c.model = Some(model);
        }
    });
}

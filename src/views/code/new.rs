use super::{
    agent_choices, code_chip_label, code_mode_label, model_choices, offered_models, withheld_note,
};
use crate::attach::AttachTarget;
use crate::code::catalogue::{
    borrowed_agents_from, ensure_code_agent_list, ensure_code_branches, ensure_code_catalogue,
    is_free_model, repo_allows_free_models, BranchList,
};
use crate::code::chat_lifecycle::{new_code_chat, NewCodeChatSpec};
use crate::code::{refresh_code_chats, CodeScreen, NEW_CONVERSATION};
use crate::icons::Icon;
use crate::state::{use_app_ctx, AppCtx};
use crate::views::attach::{AttachButton, AttachTray};
use crate::views::session_settings::{mode_icon, ChoicePickerSheet, SettingChoice};
use dioxus::prelude::*;
use opencode_client::{resolve_agent, Agent, ModelInfo, RepoEntry, DEFAULT_AGENT};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NewPill {
    Repo,
    Branch,
    Model,
    Mode,
}

pub(super) fn compose_placeholder(repo: &str, branch: Option<&str>) -> String {
    match (repo, branch) {
        ("", _) => "Start a task…".to_owned(),
        (repo, Some(branch)) => format!("Start a task in {repo} on branch {branch}…"),
        (repo, None) => format!("Start a task in {repo}…"),
    }
}

pub(crate) fn repo_chip_label(name: &str) -> &str {
    let bare = name.rsplit('/').next().unwrap_or(name);
    if bare.is_empty() {
        name
    } else {
        bare
    }
}

pub(crate) fn branch_chip_label(branch: Option<&str>) -> &str {
    branch.filter(|b| !b.is_empty()).unwrap_or("Default")
}

pub(crate) fn new_model_label(model: Option<&str>, models: &[ModelInfo]) -> String {
    match model {
        None => "Model".to_owned(),
        Some("") => "Default".to_owned(),
        Some(reference) => code_chip_label(Some(reference), models),
    }
}

pub(crate) fn can_start(repo: &str, model: Option<&str>, task: &str) -> bool {
    !repo.is_empty() && model.is_some() && !task.trim().is_empty()
}

pub(crate) fn repo_choices(repos: &[RepoEntry]) -> Vec<SettingChoice> {
    repos
        .iter()
        .map(|r| {
            let owner = r.name.rsplit_once('/').map(|(o, _)| o.to_owned());
            let note = match (owner, r.public_throwaway) {
                (Some(o), true) => Some(format!("{o} · public throwaway")),
                (Some(o), false) => Some(o),
                (None, true) => Some("public throwaway".to_owned()),
                (None, false) => None,
            };
            SettingChoice::new(&r.name, repo_chip_label(&r.name)).with_note(note)
        })
        .collect()
}

pub(crate) fn branch_choices(list: &BranchList) -> Vec<SettingChoice> {
    let mut rows: Vec<SettingChoice> = Vec::with_capacity(list.names.len());
    if let Some(default) = list.default.as_deref() {
        rows.push(SettingChoice::new(default, default).with_note(Some("Default".to_owned())));
    }
    rows.extend(
        list.names
            .iter()
            .filter(|n| Some(n.as_str()) != list.default.as_deref())
            .map(|n| SettingChoice::new(n, n)),
    );
    rows
}

pub(crate) fn model_sheet_choices(
    models: &[ModelInfo],
    allow_free: bool,
    loading: bool,
) -> (Vec<SettingChoice>, usize) {
    if loading {
        return (Vec::new(), 0);
    }
    if models.is_empty() {
        return (
            vec![
                SettingChoice::new("", "The server's default model").with_note(Some(
                    "The manager picks it. The catalogue lives inside a session's \
                     container, and this one has none to ask yet."
                        .to_owned(),
                )),
            ],
            0,
        );
    }
    let (offered, withheld) = offered_models(models, allow_free);
    (model_choices(&offered), withheld)
}

pub(super) const fn initial_mode() -> Option<String> {
    None
}

pub(super) fn choose_repo(
    ctx: &AppCtx,
    name: &str,
    mut repo: Signal<String>,
    mut branch: Signal<Option<String>>,
    mut model: Signal<Option<String>>,
) {
    if *repo.peek() == name {
        return;
    }
    branch.set(None);
    let picked = model.peek().clone();
    if let Some(reference) = picked {
        if !reference.is_empty() && is_free_model(&reference) && !repo_allows_free_models(ctx, name)
        {
            model.set(None);
            crate::state::show_toast(
                ctx,
                "That model trains on its input — cleared, because this repo is \
                 not a public throwaway.",
            );
        }
    }
    repo.set(name.to_owned());
    ensure_code_branches(ctx, name);
}

#[component]
pub fn NewCodeChatView() -> Element {
    use crate::code::Creation;

    let ctx = use_app_ctx();
    let repos = (ctx.code.repos)();
    let models = (ctx.code.models)();
    let models_loading = (ctx.code.models_loading)();
    let agents = (ctx.code.agents)();
    let agents_loading = (ctx.code.agents_loading)();
    let branches = (ctx.code.branches)();

    let repo = use_signal(String::new);
    let mut branch = use_signal(|| None::<String>);
    let model = use_signal(|| None::<String>);
    let agent = use_signal(initial_mode);
    let mut task = use_signal(String::new);
    let mut sheet = use_signal(|| None::<NewPill>);

    if (ctx.code.repos_status)() == crate::code::catalogue::PickerStatus::Loaded
        && !repo.peek().is_empty()
        && !repos.iter().any(|entry| entry.name == *repo.peek())
    {
        choose_repo(&ctx, "", repo, branch, model);
    }
    if repo.peek().is_empty() {
        if let Some(first) = repos.first() {
            choose_repo(&ctx, &first.name, repo, branch, model);
        }
    }
    if branch.peek().is_none() && branches.repo == *repo.peek() {
        if let Some(default) = branches.default.clone() {
            branch.set(Some(default));
        }
    }

    let placeholder = compose_placeholder(&repo(), branch().as_deref());
    let (creation, attempt) = crate::code::creation(&ctx);
    let ready = can_start(&repo(), model().as_deref(), &task()) && creation.can_start();
    let resolved = resolve_agent(agent().as_deref(), &agents).map(str::to_owned);
    let start_agent = resolved.clone();

    rsx! {
        header { class: "topbar",
            button {
                class: "icon-btn back",
                title: "Discard this session",
                "aria-label": "Discard this session",
                onclick: move |_| {
                    let mut screen = ctx.code.screen;
                    ctx.code.new_attachments.clone().set(Vec::new());
                    screen.set(CodeScreen::ChatList);
                },
                Icon { name: "close" }
            }
        }

        main { class: "new-code-chat", "aria-label": "New code session",
            textarea {
                class: "new-code-chat-field",
                placeholder: "{placeholder}",
                value: "{task}",
                oninput: move |e| task.set(e.value()),
            }
        }

        footer { class: "composer bare",
            if creation == Creation::AwaitingList {
                button {
                    class: "btn secondary",
                    disabled: (ctx.code.chats_loading)(),
                    onclick: move |_| {
                        crate::code::spawn_code(&ctx, async move {
                            refresh_code_chats(&ctx).await;
                        });
                    },
                    "Refresh sessions"
                }
            } else if creation == Creation::Listed {
                section {
                    class: "hint",
                    aria_label: "Refreshed sessions",
                    tabindex: "0",
                    max_height: "20vh",
                    overflow_y: "auto",
                    p { "Creation uncertain. Check these sessions before starting another." }
                    if ctx.code.chats.read().is_empty() {
                        p { "No sessions found." }
                    }
                    for chat in ctx.code.chats.read().iter() {
                        div { key: "{chat.id}",
                            strong { "{chat.title}" }
                            if let Some(location) = chat_where(&chat.repo, &chat.branch) {
                                p { "{location}" }
                            }
                        }
                    }
                }
            }
            AttachTray { target: AttachTarget::Code, conversation: NEW_CONVERSATION.to_owned() }

            div { class: "composer-row",
                div { class: "chip-row",
                    button {
                        class: "composer-chip action repo",
                        title: "Repository",
                        onclick: move |_| sheet.set(Some(NewPill::Repo)),
                        Icon { name: "repo" }
                        span { class: "chip-label",
                            span { class: "chip-name", "{repo_chip_label(&repo())}" }
                        }
                    }
                    button {
                        class: "composer-chip action branch",
                        title: "Base branch",
                        onclick: move |_| {
                            ensure_code_branches(&ctx, &repo.peek());
                            sheet.set(Some(NewPill::Branch));
                        },
                        Icon { name: "git-branch" }
                        span { class: "chip-label",
                            span { class: "chip-name", "{branch_chip_label(branch().as_deref())}" }
                        }
                    }
                }
            }

            div { class: "composer-row",
                div { class: "chip-row",
                    AttachButton {
                        target: AttachTarget::Code,
                        conversation: NEW_CONVERSATION.to_owned(),
                    }
                    button {
                        class: if model().is_none() {
                            "composer-chip action model needed"
                        } else {
                            "composer-chip action model"
                        },
                        title: "Model — pick one to start",
                        onclick: move |_| {
                            ensure_code_catalogue(&ctx);
                            sheet.set(Some(NewPill::Model));
                        },
                        span { class: "chip-label",
                            span { class: "chip-model",
                                "{new_model_label(model().as_deref(), &models)}"
                            }
                        }
                        Icon { name: "chevron-down" }
                    }
                    button {
                        class: "composer-chip action mode",
                        title: "Mode",
                        onclick: move |_| {
                            ensure_code_agent_list(&ctx, &repo.peek());
                            sheet.set(Some(NewPill::Mode));
                        },
                        Icon { name: mode_icon(resolved.as_deref().unwrap_or(DEFAULT_AGENT)) }
                        span { class: "chip-label", "{code_mode_label(resolved.as_deref())}" }
                    }
                }
                button {
                    class: "send",
                    title: "Start the session",
                    disabled: !ready,
                    onclick: move |_| {
                        if !ready {
                            return;
                        }
                        let files = ctx.code.new_attachments.peek().clone();
                        new_code_chat(
                            &ctx,
                            attempt,
                            NewCodeChatSpec {
                                repo: repo.peek().clone(),
                                task: task.peek().trim().to_owned(),
                                model: model.peek().clone().filter(|m| !m.is_empty()),
                                agent: start_agent.clone(),
                                base_branch: branch.peek().clone(),
                            },
                            files,
                        );
                    },
                    Icon { name: "arrow-up" }
                }
            }
        }

        {new_session_sheet(
            &ctx,
            NewSheet { sheet, repo, branch, model, agent },
            &NewLists { repos: &repos, models: &models, agents: &agents, branches: &branches },
            models_loading,
            agents_loading,
        )}
    }
}

pub(crate) const fn empty_repos(status: crate::code::catalogue::PickerStatus) -> &'static str {
    use crate::code::catalogue::PickerStatus;
    match status {
        PickerStatus::Idle => "Connect to the Code server to load repositories.",
        PickerStatus::Loading => "Loading repositories…",
        PickerStatus::Failed => "Could not load repositories.",
        PickerStatus::Unsupported => "This manager cannot list repositories.",
        PickerStatus::Loaded => "The manager's allowlist is empty — nothing to start a session on.",
    }
}

pub(crate) const fn empty_branches(status: crate::code::catalogue::PickerStatus) -> &'static str {
    use crate::code::catalogue::PickerStatus;
    match status {
        PickerStatus::Loading => "Asking GitHub for this repo's branches…",
        PickerStatus::Failed => "Could not load branches.",
        PickerStatus::Idle => "Choose a repository first.",
        PickerStatus::Unsupported => {
            "This manager cannot list branches — the session starts on the repo's default."
        }
        PickerStatus::Loaded => "This repository has no branches.",
    }
}

#[derive(Clone, Copy)]
pub(super) struct NewSheet {
    pub(super) sheet: Signal<Option<NewPill>>,
    pub(super) repo: Signal<String>,
    pub(super) branch: Signal<Option<String>>,
    pub(super) model: Signal<Option<String>>,
    pub(super) agent: Signal<Option<String>>,
}

pub(super) struct NewLists<'a> {
    pub(super) repos: &'a [RepoEntry],
    pub(super) models: &'a [ModelInfo],
    pub(super) agents: &'a [Agent],
    pub(super) branches: &'a BranchList,
}

pub(super) fn new_session_sheet(
    ctx: &AppCtx,
    mut s: NewSheet,
    lists: &NewLists<'_>,
    models_loading: bool,
    agents_loading: bool,
) -> Element {
    let ctx = *ctx;
    match (s.sheet)() {
        None => rsx! {},
        Some(NewPill::Repo) => {
            let count = lists.repos.len();
            rsx! {
                ChoicePickerSheet {
                    title: "Repositories ({count})",
                    backend: "code agent",
                    subtitle: "from the brain's allowlist",
                    choices: repo_choices(lists.repos),
                    current: Some((s.repo)()),
                    empty: empty_repos((ctx.code.repos_status)()),
                    onretry: ((ctx.code.repos_status)() == crate::code::catalogue::PickerStatus::Failed)
                        .then(|| EventHandler::new(move |()| crate::code::catalogue::retry_code_repos(&ctx))),
                    onchoose: move |value: String| {
                        choose_repo(&ctx, &value, s.repo, s.branch, s.model);
                        s.sheet.set(None);
                    },
                    onclose: move |()| s.sheet.set(None),
                }
            }
        }
        Some(NewPill::Branch) => rsx! {
            ChoicePickerSheet {
                title: "Choose base branch",
                backend: "code agent",
                subtitle: "the session's own branch is cut from this one",
                note: lists.branches.truncated.then(|| {
                    format!(
                        "{} branches — this repo has more than the manager will \
                         read, so one that is missing here may still exist.",
                        lists.branches.names.len(),
                    )
                }),
                choices: branch_choices(lists.branches),
                current: (s.branch)(),
                empty: empty_branches(lists.branches.status),
                onretry: (lists.branches.status == crate::code::catalogue::PickerStatus::Failed)
                    .then(|| EventHandler::new(move |()| crate::code::catalogue::retry_code_branches(&ctx, &s.repo.peek()))),
                onchoose: move |value: String| {
                    s.branch.set(Some(value));
                    s.sheet.set(None);
                },
                onclose: move |()| s.sheet.set(None),
            }
        },
        Some(NewPill::Model) => new_model_sheet(&ctx, s, lists.models, models_loading),
        Some(NewPill::Mode) => new_mode_sheet(&ctx, s, lists.agents, agents_loading),
    }
}

fn new_model_sheet(ctx: &AppCtx, mut s: NewSheet, models: &[ModelInfo], loading: bool) -> Element {
    let ctx = *ctx;
    let allow_free = repo_allows_free_models(&ctx, &(s.repo)());
    let (choices, withheld) = model_sheet_choices(models, allow_free, loading);
    let note = withheld_note(withheld);
    rsx! {
        ChoicePickerSheet {
            title: "Select model",
            backend: "code agent",
            subtitle: "the session runs on this from its first message",
            note,
            choices,
            current: (s.model)(),
            empty: if loading {
                "Asking a session's container for its model catalogue…"
            } else {
                "Every model this server offers trains on its input, and this \
                 repo is not a public throwaway — start this session on a repo \
                 flagged public_throwaway, or give the server a model that does \
                 not train."
            },
            onchoose: move |value: String| {
                s.model.set(Some(value));
                s.sheet.set(None);
            },
            onclose: move |()| s.sheet.set(None),
        }
    }
}

fn new_mode_sheet(ctx: &AppCtx, mut s: NewSheet, agents: &[Agent], loading: bool) -> Element {
    let ctx = *ctx;
    let note = borrowed_agents_from(&ctx, &(s.repo)()).map(|donor| {
        format!(
            "Borrowed from {donor} — nothing on this repo to ask, and a \
             repository can define agents of its own."
        )
    });
    rsx! {
        ChoicePickerSheet {
            title: "Select mode",
            backend: "code agent",
            subtitle: "how the first turn runs",
            note,
            choices: agent_choices(agents),
            current: resolve_agent((s.agent)().as_deref(), agents).map(str::to_owned),
            empty: if loading {
                "Asking a session's container which agents it has…"
            } else {
                "No agent list yet — the session starts on the server's default."
            },
            onchoose: move |value: String| {
                s.agent.set(Some(value));
                s.sheet.set(None);
            },
            onclose: move |()| s.sheet.set(None),
        }
    }
}

pub(super) fn chat_where(repo: &str, branch: &str) -> Option<String> {
    match (repo, branch) {
        ("", _) => None,
        (repo, "") => Some(repo.to_owned()),
        (repo, branch) => Some(format!("{repo} · {branch}")),
    }
}

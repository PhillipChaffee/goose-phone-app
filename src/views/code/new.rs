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

/// Which pill's sheet is open. One signal rather than four booleans: only one
/// sheet can be up at a time, and four flags is four ways to say that wrongly.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NewPill {
    Repo,
    Branch,
    Model,
    Mode,
}

/// The field's placeholder: the sentence the reference writes there, naming
/// the parameters the pills below are holding.
///
/// It is the screen's title as well as its prompt. The topbar carries a
/// dismiss control and nothing else, because "New code session" said less than
/// this does and said it twice.
pub(super) fn compose_placeholder(repo: &str, branch: Option<&str>) -> String {
    match (repo, branch) {
        ("", _) => "Start a task…".to_owned(),
        (repo, Some(branch)) => format!("Start a task in {repo} on branch {branch}…"),
        (repo, None) => format!("Start a task in {repo}…"),
    }
}

/// The repo pill's face: the bare name, owner dropped.
///
/// `PhillipChaffee/personal-ai-setup` is 31 characters on a row that also
/// carries a branch, and the owner is the half that is the same for every repo
/// you own. It is not lost: the picker states it under the name, and the
/// placeholder sentence above spells the whole thing out.
pub(crate) fn repo_chip_label(name: &str) -> &str {
    let bare = name.rsplit('/').next().unwrap_or(name);
    if bare.is_empty() {
        name
    } else {
        bare
    }
}

/// The branch pill's face. `Default` — not "Default branch" — when none has
/// been resolved: it is what `create_chat` with no base branch does, so it is
/// a value rather than a placeholder, and it fits a pill.
pub(crate) fn branch_chip_label(branch: Option<&str>) -> &str {
    branch.filter(|b| !b.is_empty()).unwrap_or("Default")
}

/// The model pill's face. `Model` before a choice, because until one is made
/// there is nothing true to say and the pill is the thing being asked for;
/// `Default` for the one case the picker offers the manager's own; the
/// catalogue name otherwise.
pub(crate) fn new_model_label(model: Option<&str>, models: &[ModelInfo]) -> String {
    match model {
        None => "Model".to_owned(),
        Some("") => "Default".to_owned(),
        Some(reference) => code_chip_label(Some(reference), models),
    }
}

/// Whether the session can be started.
///
/// The model is in here and it is the change: the old form called it
/// "Model (optional)", which meant most sessions ran on whatever the manager
/// happened to default to. It is the one parameter that decides what the work
/// costs, how good it is, and — through privacy hard rule 1 — who gets to see
/// the code, so it is chosen, not defaulted into.
///
/// The task is required where the chat composer takes a photo with nothing
/// said about it as a message, and the difference is not an oversight: this
/// text is also the session's name — the manager titles a chat from it, and
/// falls back to the chat id — so a session started on an attachment alone
/// arrives in the list called `personal-ai-setup-9f3403`. The attach button
/// beside the field is for the screenshot the sentence is *about*.
pub(crate) fn can_start(repo: &str, model: Option<&str>, task: &str) -> bool {
    !repo.is_empty() && model.is_some() && !task.trim().is_empty()
}

/// One repo per row: the bare name, the owner under it, and the one flag about
/// a repo this app acts on.
///
/// Owner *under* the name rather than above it, which is where the reference
/// puts it: this app's grammar is name-then-explanation everywhere else (the
/// mode picker, every settings row), and inverting one list would make the
/// same component read two ways.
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

/// One branch per row, the repo's own marked `Default` and listed first — the
/// reference's grammar, and the only fact about a branch this screen knows
/// that the name does not already carry.
///
/// The manager already sorts and already puts the default first, so this only
/// has to mark it; filtering it out of the tail is what stops it appearing
/// twice.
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

/// The rows the model sheet offers, and how many were withheld.
///
/// The empty catalogue is not an error state. `/config/providers` is a route
/// on a chat's own server, and a manager with no chat on it has none to ask —
/// so what is offered then is the one model that is reachable without a
/// catalogue, which is the manager's own default, as a real value rather than
/// as a field left blank. Choosing it is still choosing.
///
/// `loading` is the difference between "there is no catalogue" and "the
/// catalogue has not arrived", and it has to be asked because the fetch starts
/// on the same tap that opens this sheet — so on every first open the list is
/// empty and in flight at once. Offering the escape hatch then would make the
/// manager's default the fastest thing on screen every time, which is the
/// whole of what "a model is chosen, never defaulted into" is against. While
/// it is in flight this offers nothing and the sheet says why.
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

/// What the mode pill starts on.
///
/// `None`, and the pill then reads `Build` — the agent a turn whose body names
/// none runs as, which is what a new session with nothing picked will do.
/// Resolved rather than hard-coded once the borrowed agent list lands.
pub(super) const fn initial_mode() -> Option<String> {
    None
}

/// Point the session at `name`.
///
/// Three things belong to a repo rather than to the screen, and all three have
/// to move with it: its branches, the branch chosen out of them, and whether a
/// model that trains on its input may see it. That last one is the reason this
/// is a function rather than a `repo.set(...)` in the handler — a free model
/// picked while a public throwaway was selected must not ride into a repo that
/// is not one. The manager would refuse it at create time, and a refusal after
/// the fact is a worse way to learn hard rule 1 than the pill going blank in
/// front of you.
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
    // Bound to a local before the write: a `peek()` guard used as a match
    // scrutinee stays alive across the arms, and `set` on the same signal
    // inside one is what aborted the app the first time this shape was written
    // (see `send_code_prompt`).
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

/// The new-session screen: a composer, not a form.
///
/// The reference app's flow, and the reason it is the right shape here: what
/// you are doing is writing the first message. The parameters of the session
/// are pills under the field, each opening a sheet, and the field's placeholder
/// is a sentence naming them — so the screen states its own configuration in
/// the one place you are already looking, instead of in three labelled boxes
/// you scroll past to reach the button.
///
/// What is deliberately absent. There is no **environment** pill: the reference
/// has cloud environments and this app has none — nothing in the manager, in
/// `repos.json` or in `ChatMeta` carries one — so a pill there would be chrome
/// that decides nothing (rule 11). There is no **microphone** either; voice is
/// out of scope. And there is no **thinking effort**: a tier belongs to a model
/// and `set_code_model` clears it on every switch, so picking one before the
/// model is settled is picking a value the next tap throws away. The chat's own
/// settings chip takes it from the first turn on.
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
    // Seeded from the answer rather than fetched by the pill: the sentence in
    // the placeholder names the branch, so it has to be resolved before the
    // reader has any reason to open the sheet.
    if branch.peek().is_none() && branches.repo == *repo.peek() {
        if let Some(default) = branches.default.clone() {
            branch.set(Some(default));
        }
    }

    let placeholder = compose_placeholder(&repo(), branch().as_deref());
    let (creation, attempt) = crate::code::creation(&ctx);
    let ready = can_start(&repo(), model().as_deref(), &task()) && creation.can_start();
    // Resolved once and fed to all four places that would otherwise read the
    // raw signal — the chip's label, its icon, the picker's tick and the agent
    // the session is created with — exactly as `CodeChatView` does it. Reading
    // the signal raw in one place and `resolve_agent` in another is how the
    // chip came to say `Build` on a server whose list has no `build` while the
    // sheet it opened ticked `Plan`.
    //
    // `None` (no list yet) is not a gap: the label falls back to
    // `DEFAULT_AGENT` and the spec carries no agent, and those two agree —
    // a prompt body naming none runs as `build`.
    let resolved = resolve_agent(agent().as_deref(), &agents).map(str::to_owned);
    // A copy for the send handler, which is a `move` closure and so must own
    // what it puts in the spec; the chip below still has to read the original.
    let start_agent = resolved.clone();

    rsx! {
        header { class: "topbar",
            // A dismiss, not a back chevron: this screen has no stack of its
            // own and leaving it discards a draft, which is what ✕ means and
            // what ‹ does not. No title beside it — the placeholder below is
            // the sentence that names the screen.
            button {
                class: "icon-btn back",
                title: "Discard this session",
                "aria-label": "Discard this session",
                onclick: move |_| {
                    let mut screen = ctx.code.screen;
                    // Discard means discard: the draft dies with the scope,
                    // and so must the photos picked beside it. They are in a
                    // tray of their own, so this cannot reach into the chat
                    // you were last in.
                    ctx.code.new_attachments.clone().set(Vec::new());
                    screen.set(CodeScreen::ChatList);
                },
                Icon { name: "close" }
            }
        }

            // The textarea owns its scroll position. Pulling a draft must not trigger a refresh.
        main { class: "new-code-chat", "aria-label": "New code session",
            textarea {
                class: "new-code-chat-field",
                placeholder: "{placeholder}",
                value: "{task}",
                oninput: move |e| task.set(e.value()),
            }
        }

        // No card around it (`bare`): the field is not inside it, so a bordered
        // box here would be a rectangle drawn around six capsules that already
        // carry their own edges.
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

            // Row one — what the session runs ON, and outlives every turn.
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

            // Row two — what its first turn runs AS, and the action. Same shape
            // as both chat composers: a one-line chip block, and a send button
            // outside it that stays pinned to the trailing edge.
            div { class: "composer-row",
                div { class: "chip-row",
                    AttachButton {
                        target: AttachTarget::Code,
                        conversation: NEW_CONVERSATION.to_owned(),
                    }
                    button {
                        // `needed` while it is empty: the send button beside it
                        // is disabled, and a disabled button says nothing about
                        // which of three pills is why. Rule 8 — state is a dot
                        // — and the same dot the list puts on a chat that is
                        // waiting on you.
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
                        // Lifted before the create: by the time the first
                        // prompt goes out this screen is gone, replaced by the
                        // chat it made. `new_code_chat` empties the tray once
                        // the create has succeeded.
                        let files = ctx.code.new_attachments.peek().clone();
                        new_code_chat(
                            &ctx,
                            attempt,
                            NewCodeChatSpec {
                                repo: repo.peek().clone(),
                                task: task.peek().trim().to_owned(),
                                model: model.peek().clone().filter(|m| !m.is_empty()),
                                // The resolved name, not the raw signal: what
                                // the chip claims is what the session is
                                // created with, and the first turn no longer
                                // depends on whether `GET /agent` for the new
                                // chat happened to land inside the second
                                // `new_code_chat` waits before sending.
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

/// The five signals the new-session sheets write back into.
///
/// Grouped rather than passed one by one: they are one screen's worth of
/// state, they always travel together, and five bare `Signal`s in an argument
/// list is five chances to swap two of the same type.
#[derive(Clone, Copy)]
pub(super) struct NewSheet {
    pub(super) sheet: Signal<Option<NewPill>>,
    pub(super) repo: Signal<String>,
    pub(super) branch: Signal<Option<String>>,
    pub(super) model: Signal<Option<String>>,
    pub(super) agent: Signal<Option<String>>,
}

/// What the sheets read. Borrowed from the caller rather than re-read here:
/// every one of these is already `read` by the composer above, and reading
/// them again would subscribe the sheet to signals it is already subscribed
/// to.
pub(super) struct NewLists<'a> {
    pub(super) repos: &'a [RepoEntry],
    pub(super) models: &'a [ModelInfo],
    pub(super) agents: &'a [Agent],
    pub(super) branches: &'a BranchList,
}

/// Whichever pill's sheet is open.
///
/// Built here rather than inline for the reason `code_setting_rows` is: this
/// screen re-renders on every keystroke in the field, and the model list is
/// n² in the catalogue with a `String` per model.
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
                // The manager stops at 500. Said above the rows, because with
                // a filter over a list that has been cut short, "Nothing
                // matches" about a branch that exists is a lie the reader has
                // no way to catch.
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

/// The model pill's sheet.
fn new_model_sheet(ctx: &AppCtx, mut s: NewSheet, models: &[ModelInfo], loading: bool) -> Element {
    let ctx = *ctx;
    let allow_free = repo_allows_free_models(&ctx, &(s.repo)());
    let (choices, withheld) = model_sheet_choices(models, allow_free, loading);
    // No loading line here: `fetch_models` never runs against a catalogue it
    // already has, so a fetch in flight is always an empty list, and the empty
    // state below is already saying it. Two sentences saying one thing is how
    // a sheet ends up with more chrome than choices.
    let note = withheld_note(withheld);
    rsx! {
        ChoicePickerSheet {
            title: "Select model",
            backend: "code agent",
            subtitle: "the session runs on this from its first message",
            note,
            choices,
            current: (s.model)(),
            // Two ways to reach this. In flight, where the note above says the
            // same thing in more words and the escape-hatch row is deliberately
            // not being offered yet. And settled, with a catalogue every model
            // of which this repo may not see — which is a dead end, so it says
            // the way out: the manager's own default is not offered as an
            // escape there, because it would be one of these same models with
            // the rule not applied to it.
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

/// The mode pill's sheet.
fn new_mode_sheet(ctx: &AppCtx, mut s: NewSheet, agents: &[Agent], loading: bool) -> Element {
    let ctx = *ctx;
    // Whose list this is, said out loud when it is not this repo's. `GET
    // /agent` is a route on a chat's own server and this repo may have none, so
    // the app borrows one — and a repository can define agents of its own
    // (`.opencode/agent/`), which makes a borrowed list a good guess rather
    // than an answer. `ensure_code_agent_list` asks a container of this repo's
    // whenever one exists, so this line is the case where none did.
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
            // Resolved, not raw — the same expression the chip's label and icon
            // are built from, so the tick and the pill cannot disagree about
            // which agent the first turn runs as.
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

/// Where a code chat is: the repo, and the branch when there is one.
pub(super) fn chat_where(repo: &str, branch: &str) -> Option<String> {
    match (repo, branch) {
        ("", _) => None,
        (repo, "") => Some(repo.to_owned()),
        (repo, branch) => Some(format!("{repo} · {branch}")),
    }
}

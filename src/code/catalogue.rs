//! Repository, branch, agent and model choices for Code chats.

use dioxus::prelude::{ReadableExt as _, WritableExt as _};

use super::{spawn_code, spawn_read, Read};
use crate::state::ownership::is_current;
use crate::state::{show_toast, AppCtx};

/// A successful empty answer is distinct from a manager missing the route.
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

/// A repo's branches, for the new-session screen's base-branch pill.
///
/// It carries the repo it was fetched for. A read takes a round trip and the
/// repo pill is one tap away, so an answer that arrives after the reader has
/// moved on is for a different repo — and showing it would offer branches
/// that do not exist on the one now selected.
#[derive(Clone, PartialEq, Eq, Default)]
pub(crate) struct BranchList {
    pub repo: String,
    /// The repo's own default, marked `Default` in the picker and what the
    /// pill seeds itself from. `None` when GitHub would not say, which the
    /// manager reports rather than failing the whole list over.
    pub default: Option<String>,
    pub names: Vec<String>,
    /// The manager stopped paging before the end (500 branches). Carried so
    /// the picker can say the list is short rather than let it look complete —
    /// with a filter over it, "Nothing matches" about a branch that exists is
    /// the wrong answer to give silently.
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

/// Zen's free models train on their input (personal-ai-setup
/// `docs/privacy.md`, hard rule 1). The manager refuses them when a chat is
/// *created* against a repo that is not `public_throwaway` — but a per-turn
/// model rides through its transparent `/chat/<id>/…` proxy with no such
/// check, so the picker must not offer them either. Same rule the manager
/// applies, "free" substring net included.
pub(crate) fn is_free_model(reference: &str) -> bool {
    let bare = reference
        .rsplit('/')
        .next()
        .unwrap_or(reference)
        .to_ascii_lowercase();
    matches!(bare.as_str(), "big-pickle" | "muse-spark-contributor") || bare.contains("free")
}

/// Whether `repo` is flagged a public throwaway — the one case where a model
/// that trains on its input is allowed to see the code.
///
/// Asked about a repo name rather than about the open chat, because the
/// new-session screen has no chat: it applies this rule to whichever repo is
/// selected on it, which is the same rule the settings sheet applies to the
/// one a chat is on.
pub(crate) fn repo_allows_free_models(ctx: &AppCtx, repo: &str) -> bool {
    ctx.code
        .repos
        .peek()
        .iter()
        .any(|r| r.name == repo && r.public_throwaway)
}

/// The same question about the chat that is open.
pub(crate) fn open_chat_allows_free_models(ctx: &AppCtx) -> bool {
    let repo = ctx.code.chat.peek().repo.clone();
    repo_allows_free_models(ctx, &repo)
}

/// The chat whose container is asked for a catalogue the app has no chat of
/// its own to ask for.
///
/// A *running* one first, whichever it is: `/config/providers` and `/agent`
/// reach `OpenCode` through the manager's transparent proxy and any request to
/// a stopped chat wakes it, so borrowing one that is already awake costs
/// nothing the idle spin-down cares about. Only when none is running does this
/// fall back to the chat you last opened, and then to the first the manager
/// listed — and that one does wake, which is the price of the catalogue living
/// where it lives.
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

/// Fetch the chat server's model catalogue, once, on first need.
///
/// Deliberately not part of opening a chat: it is every model of every
/// provider and nothing outside the pickers reads it, so it is paid for when
/// one of them is opened and not before. The answer is app-wide and kept for
/// the session, so the cost is paid once per app run.
pub(crate) fn ensure_code_models(ctx: &AppCtx) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    fetch_models(ctx, chat_id);
}

/// The same catalogue, from whichever chat can answer — the new-session
/// screen's path, where there is no chat of its own yet.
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

/// Fetch the open chat's agents — the composer's modes — loudly, on the tap
/// that opens the picker.
///
/// After [`refresh_code_agents`] has run on chat open this is a free no-op;
/// after a *failed* open it retries and says why, which is what the loud half
/// is for.
pub(crate) fn ensure_code_agents(ctx: &AppCtx) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    fetch_agents(ctx, chat_id, true);
}

/// The same list, quietly, as part of opening a chat.
///
/// This used to be paid for on the chip tap alone, to save a request per open.
/// What that bought was a chip naming itself — `Mode` — instead of the mode
/// the next turn actually runs in, which is the whole reason the chip exists.
/// The request is not the cost it was: `attach_chat` reaches this point with
/// the container already awake and five requests already spent on it, so
/// `GET /agent` adds one round trip and no wake. That is the identical trade
/// `fetch_diff` makes for review counts.
///
/// Quiet is load-bearing: an `OpenCode` build predating the route answers 404,
/// and a loud fetch here would toast on every single chat open.
pub(crate) fn refresh_code_agents(ctx: &AppCtx) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    fetch_agents(ctx, chat_id, false);
}

/// The agents of a borrowed chat — the new-session screen's path.
///
/// The donor is chosen for `repo` rather than taken from
/// [`catalogue_donor`], because agents are not the catalogue: models come from
/// the server's own config and are the same in every container, while agents
/// can be defined by the repository (`.opencode/agent/`). A chat on this repo
/// is therefore the only donor whose answer is certainly right for it, and one
/// that is already awake is preferred over one that has to be woken.
pub(crate) fn ensure_code_agent_list(ctx: &AppCtx, repo: &str) {
    let Some(chat_id) = agent_donor(ctx, repo) else {
        return;
    };
    fetch_agents(ctx, chat_id, true);
}

/// Whichever chat is asked what agents `repo` has: one of its own first,
/// running before stopped, and only then anybody's.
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

/// The repo whose container answered the agent list the app is holding, when
/// that is not `repo`.
///
/// The new-session screen states this in the picker rather than passing a
/// borrowed list off as the selected repo's. `None` covers both "it is this
/// repo's" and "the donor is no longer in the list", which want the same
/// silence.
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

/// Unlike the model catalogue this list is dropped when the chat that answered
/// it is no longer the one being asked about — on opening a chat, and on the
/// new-session screen when its repo has a container of its own to ask —
/// because agents can be defined by the repository (`.opencode/agent/`), so
/// one chat's are not necessarily another's.
///
/// `code.agents_from` is what makes that checkable. Without it the guard below
/// reads "some list is already here", which on the new-session screen made the
/// mode pill a no-op that showed the last chat you opened whatever repo you
/// had since chosen.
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
        // The reader may have opened a chat, or pointed the new-session screen
        // at another repo, while the container answered — either makes this
        // the wrong list to write. Same guard `ensure_code_branches` uses.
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

/// Fetch `repo`'s branches, unless they are already in hand.
///
/// Fired by choosing a repo rather than by tapping the branch pill: the pill
/// has to be able to say `main` before it is touched, because the field's
/// placeholder names the branch in a sentence. It costs nothing a container
/// pays for — the manager answers this from GitHub with its own credential,
/// exactly as it answers `pulls`.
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

/// Run the open chat's next turn as `agent` (an [`Agent::name`]).
///
/// Mirrors [`set_code_model`]: re-picking the name that is already there is
/// still a pick, because it means the reader looked and kept it — and the
/// server must not overrule it on the next reconnect.
///
/// [`Agent::name`]: opencode_client::Agent::name
pub(crate) fn set_code_agent(ctx: &AppCtx, agent: &str) {
    let mut chat = ctx.code.chat;
    let mut c = chat.write();
    c.agent_selected_by_user = true;
    c.agent = Some(agent.to_owned());
}

/// Point the open chat's next turn at `reference` (`provider/model`).
pub(crate) fn set_code_model(ctx: &AppCtx, reference: &str) {
    let mut chat = ctx.code.chat;
    let mut c = chat.write();
    if c.model.as_deref() == Some(reference) {
        // Still a choice, even when it names what was already there: it means
        // the reader looked and kept it, so the server must not overrule it.
        c.model_or_effort_selected_by_user = true;
        return;
    }
    c.model_or_effort_selected_by_user = true;
    c.model = Some(reference.to_owned());
    // Effort tiers belong to a model, not to a session: one model's `xhigh`
    // is a 400 on the next. Carrying the old tier across a switch would send
    // a value the new model never offered.
    c.effort = None;
}

/// Set the open chat's thinking-effort tier; `None` is the model's default.
pub(crate) fn set_code_effort(ctx: &AppCtx, effort: Option<&str>) {
    let mut chat = ctx.code.chat;
    let mut c = chat.write();
    c.model_or_effort_selected_by_user = true;
    c.effort = effort.map(str::to_owned);
}

/// Ask the chat's own container which model it is configured to run, when
/// nothing else in the app knows.
///
/// A chat's record carries a model only when one was named at creation, and
/// its session record only after a turn has been sent — so a chat created
/// without a model and not yet prompted has none anywhere the app can see,
/// while its container has had one all along: the one `render_chat_config`
/// wrote into the chat volume. `GET /chat/<id>/config` is that file, resolved.
///
/// Silent on every failure path. Not knowing which model runs is exactly where
/// the app already was, so there is no news in saying so.
pub(crate) fn resolve_default_model(ctx: &AppCtx) {
    // Both facts off one guard, and the guard dropped before anything else
    // touches the signal — the same shape `send_code_prompt` had to be taught.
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
        // The reader may have opened another chat, or picked a model, while
        // the container answered. Either makes this answer the wrong one to
        // write — same guard `fetch_diff` uses, for the same reason.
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

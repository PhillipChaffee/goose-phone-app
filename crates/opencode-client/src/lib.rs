//! Client for the brain's code-agent plane (personal-ai-setup issue #17,
//! this repo issue #2): the session manager's API plus the per-chat `OpenCode`
//! servers it fronts, all behind one TLS + Basic-auth gateway on the tailnet.
//!
//! Two layers, one base URL:
//! - manager: `/api/...` — chat lifecycle + the metadata index
//! - per chat: `/chat/<id>/...` — that chat's own `opencode serve` HTTP
//!   API (sessions, messages, prompts,
//!   permissions, diff) + SSE at `/event`
//!
//! The gateway wakes a stopped chat on any request to it, so this client
//! never needs explicit wake logic beyond tolerating slow first responses.
//!
//! UI-framework agnostic: reqwest (rustls) + tokio, same stack as
//! `goose-acp-client`. The gateway's certificate is a real Let's Encrypt
//! cert on the tailnet name, so standard verification applies — no pinning.

use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::mpsc;

/// Why a code-plane call failed: the transport said no, the gateway refused
/// with a status, or this client refused the answer itself.
#[derive(Debug, thiserror::Error)]
pub enum CodeError {
    /// The transport's own verdict, carried as-is: an unreachable gateway, a
    /// request that outran the 150s cap, or a stream chunk that never arrived.
    #[error("{0}")]
    Http(#[from] reqwest::Error),
    /// The gateway answered — with a real status and a refusal.
    #[error("server said {status}: {body}")]
    Status {
        /// The HTTP status of the refusal — `401` for a wrong password,
        /// `502` while the manager restarts.
        status: u16,
        /// Up to the first 300 characters of the refused body — the slice
        /// [`Self::message`] looks for the manager's `{"error": …}` sentence
        /// in.
        body: String,
    },
    /// A failure this client names itself: an empty configured URL, a body
    /// that is not the contracted shape, a stream gone silent.
    #[error("{0}")]
    Other(String),
}

impl CodeError {
    /// The sentence to put in front of a reader.
    ///
    /// The manager answers a refused request with `{"error": "..."}` and that
    /// sentence is the only part worth showing — `Display` wraps it in the
    /// status code and the braces it arrived in, which is a stack trace in a
    /// toast. Falls back to the status when the body is not one of those.
    #[must_use]
    pub fn message(&self) -> String {
        let Self::Status { status, body } = self else {
            return self.to_string();
        };
        serde_json::from_str::<Value>(body)
            .ok()
            .as_ref()
            .and_then(|v| v.get("error"))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map_or_else(|| format!("server said {status}"), str::to_owned)
    }
}

/// Connection settings for the code plane: one gateway base and the Basic-auth
/// secret every request to it carries.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CodeConfig {
    /// Gateway base, e.g. `https://brain.tailnet.ts.net:4300`.
    pub base_url: String,
    /// `OPENCODE_SERVER_PASSWORD` (username is free-form; we send `opencode`).
    pub password: String,
}

/// One repo from the manager's allowlist.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RepoEntry {
    /// The repo's name in the owner's allowlist — the string that goes back
    /// into `GET /api/repos/<name>/branches` and the new-chat picker, and the
    /// one key the wire requires; the rest arrive only when set.
    pub name: String,
    /// The clone URL the manager's GitHub asks are made against, e.g.
    /// `git@github.com:me/notes.git`. A repo the manager named with no URL
    /// reads empty — still listable, but nothing to consult GitHub about.
    #[serde(default)]
    pub url: String,
    /// An edit-restricted repo: chats may read it, but no push is offered on
    /// it. Absent decodes `false`, so a flag lost between manager and screen
    /// widens rather than narrows what the agent is allowed to do.
    #[serde(default)]
    pub edit_only: bool,
    /// Whether the chat's container may `git push` without being asked. It
    /// defaults `false` on the manager, so on most repos a push surfaces as a
    /// permission ask — and "never pushed" is the ordinary state a branch
    /// stat can be missing for.
    #[serde(default)]
    pub allow_push: bool,
    /// This repo may be pointed at a free model that trains on its input —
    /// the one flag under which the model picker offers those models.
    /// Absent decodes `false`, and nothing else grants it.
    #[serde(default)]
    pub public_throwaway: bool,
}

/// A repo's branches, as the manager reads them from GitHub
/// (`GET /api/repos/<name>/branches`).
#[derive(Clone, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct RepoBranches {
    /// The repo's own default branch. Empty when GitHub would not say — the
    /// manager degrades rather than losing the whole list over a label, so
    /// "no default" is a real answer and not a failure.
    #[serde(rename = "default")]
    pub default_branch: String,
    /// The branch rows in the manager's own order — default first, which
    /// [`Self::names`] preserves.
    pub branches: Vec<BranchRef>,
    /// The manager stopped paging (500 branches), so a list that is short can
    /// say why rather than look complete. The app carries it onto its own
    /// `BranchList` and the base-branch picker states it above the rows.
    pub truncated: bool,
}

impl RepoBranches {
    /// Just the names, in the manager's order — default first.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.branches.iter().map(|b| b.name.clone()).collect()
    }

    /// The default branch, or `None` when GitHub would not name one.
    #[must_use]
    pub fn default_name(&self) -> Option<&str> {
        Some(self.default_branch.as_str()).filter(|s| !s.is_empty())
    }
}

/// One branch in [`RepoBranches`].
#[derive(Clone, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct BranchRef {
    /// The branch name as git spells it — the same string a base picker rows
    /// under and a new chat names its `base` by.
    pub name: String,
    /// The wire spells it `default`, which is a Rust keyword.
    ///
    /// Nothing reads it: the picker marks the default from
    /// [`RepoBranches::default_branch`], the one field that has an answer even
    /// when the list is truncated past the row carrying this flag. It is
    /// decoded so the two halves of the manager's answer stay in step, and so
    /// a reader of this type is not left wondering whether the wire has it.
    #[serde(rename = "default")]
    pub is_default: bool,
}

/// One chat from the manager's metadata index.
///
/// Everything but [`Self::stat`] is `Chat.to_wire` in
/// `scripts/vps/code-agent-manager.py` minus the manager's own bookkeeping.
/// `stat` is not a `Chat` field at all — `route_list_chats` splices it on from
/// the sweep thread's cache, deliberately, because `to_wire` is `asdict()` and
/// `Index.save` persists every field, so a field there would rot into
/// `index.json` and evaporate on the next save.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ChatMeta {
    /// The chat's id — the token every per-chat path spells, and the suffix
    /// its own branch carries: `agent/<id>` is how the tree names itself on
    /// GitHub.
    pub id: String,
    /// Which allowlisted repo the chat's workspace is a clone of.
    #[serde(default)]
    pub repo: String,
    /// The chat's display name, as the manager's index holds it.
    #[serde(default)]
    pub title: String,
    /// The git branch the chat's tree is cut to — `agent/<chat id>` for a
    /// chat the manager started.
    #[serde(default)]
    pub branch: String,
    /// The ref this chat's branch was cut from. Empty means the clone's
    /// default HEAD, which is what every chat made before the base picker
    /// existed says — a default rather than a migration.
    #[serde(default)]
    pub base: String,
    /// `running` | `stopped` | `absent` (absent = recreated on next wake).
    #[serde(default)]
    pub status: String,
    /// `provider/model` the chat was created with, if one was named. The
    /// manager has always sent this; it is what the settings sheet can show
    /// before the chat's container is awake enough to have a session.
    #[serde(default)]
    pub model: Option<String>,
    /// When the chat last moved, as Unix SECONDS in an `f64`. `0.0` says the
    /// chat has never been active — not that it is 1970.
    #[serde(default)]
    pub last_active: f64,
    /// How far this tree has moved from its base, or [`None`] when the manager
    /// has nothing to say about it. See [`ChatStat`]: absent is a fourth
    /// answer, not a small one.
    #[serde(default)]
    pub stat: Option<ChatStat>,
}

impl ChatMeta {
    /// Whether the chat's container is up — the wire's `running`, which is a
    /// container's life, not a turn's: a container with nothing in flight
    /// still answers true.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.is_container_running()
    }

    /// An awake container can serve requests even between turns.
    #[must_use]
    pub fn is_container_running(&self) -> bool {
        self.status == "running"
    }
}

/// How far one chat's branch has moved from the ref it was cut from — the
/// `stat` block on each `GET /api/chats` entry.
///
/// The manager measures it with **one container-free**
/// `GET /repos/<slug>/compare/<base>...<branch>` per tree on its own sweep
/// thread (`compare_to_stat`, `PhillipChaffee/personal-ai-setup#29`), so a
/// board can carry a size for a tree whose container is asleep. That is the
/// property [`CodeClient::diff`] cannot have: the diff is proxied to the
/// container and therefore wakes it, so a list could never have been filled
/// from it without starting every container on the board.
///
/// **The whole block is absent when the compare returned nothing usable**, and
/// that is a fourth answer rather than a small one. `allow_push` defaults to
/// false on the manager, so pushing is a permission ask and "never pushed" is
/// the DOMINANT steady state for a sleeping tree — its compare 404s and it has
/// no stat. GitHub also answers a renamed repo with a 301 whose body is a JSON
/// object, and read leniently that body would arrive on a screen as "this
/// branch changed nothing". Only `status: identical` produces a real all-zero
/// stat, and that one IS a measurement.
///
/// Every count is therefore [`Option`] rather than `#[serde(default)]` `u32`,
/// which is [`PullRequest`]'s rule for [`PullRequest`]'s reason: a `0` this
/// client invented is a claim about the branch, "nobody measured" is a
/// different thing entirely, and a client has no way to disbelieve a number it
/// was sent. **"Not fetched" is not "no changes".** A stat that arrives at all
/// carries all seven keys — `compare_to_stat` builds the dict whole or returns
/// nothing — so the per-field `Option` is for a manager this app has not met
/// rather than for the one it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct ChatStat {
    /// Commits on this branch that its base does not have.
    pub ahead: Option<u32>,
    /// Commits on the base that this branch does not have — how far it has
    /// fallen behind while it slept.
    pub behind: Option<u32>,
    /// The same number as [`Self::ahead`], by construction: the manager sends
    /// GitHub's `ahead_by` here and not `total_commits`, because the two agree
    /// below GitHub's 10,000-commit cap and only `ahead_by` stays exact above
    /// it — `total_commits` would be a row contradicting its own ahead count.
    /// Decoded rather than derived from `ahead` so that the day the manager
    /// stops making them equal, a reader of this type can see it.
    pub commits: Option<u32>,
    /// Files the compare listed. A LOWER BOUND when [`Self::truncated`].
    pub files: Option<u32>,
    /// Lines added across the whole branch, against its base. A lower bound
    /// when [`Self::truncated`], because the manager sums it over the file
    /// list — compare carries no top-level total.
    pub additions: Option<u32>,
    /// Lines removed. A real `0` is a measurement and arrives as `Some(0)`;
    /// absent is [`None`] and means nobody measured.
    pub deletions: Option<u32>,
    /// GitHub stops listing files at 300, so past the cap [`Self::files`],
    /// [`Self::additions`] and [`Self::deletions`] are lower bounds while
    /// [`Self::ahead`], [`Self::behind`] and [`Self::commits`] stay exact.
    ///
    /// A plain `bool` and not an [`Option`]: it is a flag ON a measurement that
    /// arrived, written into the same dict as the counts, so there is no wire
    /// on which a count is present and this is missing.
    pub truncated: bool,
}

impl ChatStat {
    /// `(additions, deletions)`, and only when **both** arrived — the pair one
    /// tree's own row draws.
    ///
    /// [`PullRequest::diffstat`]'s rule for its reason: a `+65` with nothing
    /// beside it reads as `−0`, which is a claim about the other half that
    /// nothing made.
    #[must_use]
    pub const fn diffstat(&self) -> Option<(u32, u32)> {
        match (self.additions, self.deletions) {
            (Some(plus), Some(minus)) => Some((plus, minus)),
            _ => None,
        }
    }

    /// The same pair, and only when it is a WHOLE measurement — the pair a
    /// **total** over several trees may add.
    ///
    /// [`Self::truncated`] makes both sums lower bounds. One tree's own row may
    /// still draw them, because the reader can see which tree they belong to
    /// and the row can say it stopped counting; a total may not, because a sum
    /// of four trees where one is a lower bound is a number with no name, and
    /// it is *plausible*, which is worse than absent.
    #[must_use]
    pub const fn total_diffstat(&self) -> Option<(u32, u32)> {
        if self.truncated {
            None
        } else {
            self.diffstat()
        }
    }
}

/// What happened to a file in a session's diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FileStatus {
    /// The wire's `added`: the file came into being over the session.
    Added,
    /// The wire's `deleted`: the file went away whole.
    Deleted,
    /// The wire's `modified` — and what an absent or unrecognised status
    /// decodes to rather than failing the file it describes.
    #[default]
    Modified,
}

/// One file's entry in `GET /session/:id/diff` — `OpenCode`'s
/// `SnapshotFileDiff` (`packages/schema/src/file-diff.ts`).
#[derive(Clone, Debug, PartialEq, Eq, Default, Deserialize)]
pub struct FileDiff {
    /// Repo-relative path. Upstream names the field `file`; the mock
    /// `OpenCode` server in personal-ai-setup names it `path`, hence the
    /// alias.
    #[serde(default, alias = "path")]
    pub file: String,
    /// Unified patch, as `jsdiff`'s `formatPatch` writes it: a four-line
    /// `Index:` preamble and then **one** `@@` hunk carrying the *whole*
    /// file, because `Snapshot.diffFull` asks for
    /// `context: Number.MAX_SAFE_INTEGER`. So a three-line change in a
    /// 1200-line file arrives as 1204 lines, and anything rendering this has
    /// to re-hunk it (`src/diff.rs` in the app). Empty for a binary file.
    #[serde(default)]
    pub patch: String,
    /// Lines the file gained. A real count on a text file; a binary file
    /// carries neither patch nor counts, so its zeros are the
    /// `#[serde(default)]` — absence decoded, not a measurement.
    #[serde(default)]
    pub additions: u32,
    /// Lines the file lost, by the same rule as [`Self::additions`]: text
    /// carries a real number, binary defaults to `0`.
    #[serde(default)]
    pub deletions: u32,
    /// Absent or unrecognised reads as [`FileStatus::Modified`] rather than
    /// failing the whole entry — a status this client has not heard of is
    /// still a file worth showing.
    #[serde(default, deserialize_with = "de_file_status")]
    pub status: FileStatus,
}

fn de_file_status<'de, D: serde::Deserializer<'de>>(d: D) -> Result<FileStatus, D::Error> {
    let raw = Option::<String>::deserialize(d)?;
    Ok(match raw.as_deref() {
        Some("added") => FileStatus::Added,
        Some("deleted") => FileStatus::Deleted,
        _ => FileStatus::Modified,
    })
}

impl FileDiff {
    /// A binary file: the server sends no patch and no counts for one.
    #[must_use]
    pub fn is_binary(&self) -> bool {
        self.patch.trim().is_empty()
    }
}

/// Where a pull request stands. `draft` is a flag on an open pull request
/// rather than a fourth state, because a draft that gets closed is both.
///
/// [`PullState::Unknown`] is this client's, not the wire's: a state string it
/// has not heard of must not read as open, because "open" is half of what
/// decides whether the app offers to merge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PullState {
    /// The wire's `open`; draft-ness rides beside it as
    /// [`PullRequest::draft`], so one variant covers both.
    Open,
    /// The wire's `merged`: the pull request landed.
    Merged,
    /// The wire's `closed`: shut without ever being merged.
    Closed,
    /// Every state word this client has not met — and what a pull request
    /// carrying no state decodes to.
    #[default]
    Unknown,
}

/// What the head commit's checks add up to.
///
/// [`Checks::Unknown`] is a real answer, not a parse failure. The manager's
/// GitHub credential is a fine-grained PAT with Contents and Pull requests
/// only (personal-ai-setup `docs/setup/70-code-agents.md`), and check runs
/// need `Checks: read` while commit statuses need `Commit statuses: read` —
/// so on a private repo the manager is told 403 and says so rather than
/// guessing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Checks {
    /// The wire's `passing`: the head commit's checks all came back clean.
    Passing,
    /// The wire's `failing`: at least one check refused — the one answer
    /// [`PullRequest::is_mergeable`] treats as a no.
    Failing,
    /// The wire's `pending`: checks exist but have not answered yet. A wait,
    /// not a refusal.
    Pending,
    /// Nothing runs checks on this repo.
    None,
    /// Nothing was actually observed: the manager's credential cannot read
    /// checks on the repo, or the wire used a state word this client has not
    /// met.
    #[default]
    Unknown,
}

/// One pull request from `GET /api/chats/<id>/pulls`.
///
/// The manager answers with the pull requests whose head branch is **this
/// chat's** branch (`agent/<chat-id>`) and no others, which is what makes a
/// count on a chip meaningful — a repo's other pull requests have nothing to
/// do with this conversation.
///
/// **How big it is rides the same response** (this repo's #81, #82 and #83).
/// GitHub's pull request DETAIL form carries `commits`, `additions`,
/// `deletions` and `changed_files`; the LIST form carries none of them, which
/// is why the manager's `chat_pulls` fetches the detail form per pull already
/// — for `mergeable`. `pull_to_wire` used to parse all four and throw them
/// away; since `PhillipChaffee/personal-ai-setup#47` it forwards them, at zero
/// extra GitHub cost, and they are decoded below.
///
/// They are `Option<u32>` rather than `#[serde(default)]` `u32` for
/// `mergeable`'s reason. The manager copies each key only when GitHub really
/// answered with it, so the one path with no detail form — the fallback in
/// `chat_pulls` when that call raised — leaves all four out. A `0` there would
/// be a claim that the branch changed nothing, "GitHub was not asked" is a
/// different thing entirely, and a client has no way to disbelieve a number it
/// was sent. **"Not fetched" is not "no changes".**
///
/// Which is also what makes this safe to decode before the brain has the
/// manager that sends it: an older manager omits all four on every pull, and
/// that is the same `None` a failed detail call produces. The app draws
/// nothing either way, so the wire and the deploy can land in either order.
#[derive(Clone, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct PullRequest {
    /// GitHub's pull-request number — the integer the merge route spells in
    /// its path.
    pub number: u64,
    /// The pull request's title as GitHub carries it.
    pub title: String,
    /// State from the wire, decoded leniently: a word this client does not
    /// know reads [`PullState::Unknown`] rather than as open.
    #[serde(deserialize_with = "de_pull_state")]
    pub state: PullState,
    /// GitHub's draft mark; absent decoding `false` is the same reading as a
    /// pull request that was never marked one.
    pub draft: bool,
    /// GitHub computes mergeability asynchronously and answers `null` until it
    /// has. That is not the same as "cannot be merged", and the two must not
    /// collapse into one bool: one is a wait, the other is a refusal.
    pub mergeable: Option<bool>,
    /// The head commit's checks, decoded leniently; an unreadable word lands
    /// as [`Checks::Unknown`], which is an observation about visibility and
    /// not a guess at health.
    #[serde(deserialize_with = "de_checks")]
    pub checks: Checks,
    /// The `html_url` — where the system browser is sent.
    pub url: String,
    /// Head branch, always this chat's `agent/<chat-id>`.
    pub head: String,
    /// Base branch the merge would land on.
    pub base: String,
    /// When the pull request was opened, ISO-8601 straight through from
    /// GitHub.
    pub created_at: String,
    /// When the pull request was last touched, ISO-8601 straight through
    /// from GitHub. The manager's list arrives newest-first (the fixture
    /// pins the order); which field its sort runs off is the manager's own
    /// business.
    pub updated_at: String,
    /// Commits in the pull request — which is also how far the branch is
    /// **ahead** of its base, since that is what a pull request is a request
    /// to land. A branch with no pull request has no number here, and that is
    /// what [`ChatStat`] now answers instead: it measures the branch itself,
    /// so every tree has a size whether or not anybody opened a pull request
    /// for it.
    pub commits: Option<u32>,
    /// Lines added across the whole pull request, against its base.
    pub additions: Option<u32>,
    /// Lines removed. A real `0` is a measurement and arrives as `Some(0)`;
    /// absent is [`None`] and means nobody measured.
    pub deletions: Option<u32>,
    /// Files the pull request touches.
    pub changed_files: Option<u32>,
}

fn de_pull_state<'de, D: serde::Deserializer<'de>>(d: D) -> Result<PullState, D::Error> {
    let raw = Option::<String>::deserialize(d)?;
    Ok(match raw.as_deref() {
        Some("open") => PullState::Open,
        Some("merged") => PullState::Merged,
        Some("closed") => PullState::Closed,
        _ => PullState::Unknown,
    })
}

fn de_checks<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Checks, D::Error> {
    let raw = Option::<String>::deserialize(d)?;
    Ok(match raw.as_deref() {
        Some("passing") => Checks::Passing,
        Some("failing") => Checks::Failing,
        Some("pending") => Checks::Pending,
        Some("none") => Checks::None,
        _ => Checks::Unknown,
    })
}

impl PullRequest {
    /// Whether merging should be offered: GitHub says it can be merged, it is
    /// open, it is not a draft, and its checks are not failing.
    ///
    /// Pending checks are not a refusal — they are checks that have not
    /// answered — so this says yes and the confirm says they are still
    /// running. Unknown ones are the credential case above; GitHub's own
    /// branch protection is the backstop, and it refuses the merge itself.
    #[must_use]
    pub const fn is_mergeable(&self) -> bool {
        matches!(self.state, PullState::Open)
            && !self.draft
            && matches!(self.mergeable, Some(true))
            && !matches!(self.checks, Checks::Failing)
    }

    /// `(additions, deletions)`, and only when **both** arrived.
    ///
    /// A `+N −M` pair is one measurement written two ways round, so half of it
    /// is not half an answer: `+65` with nothing beside it reads as `−0`,
    /// which is a claim about the other half that nothing made. The manager
    /// sends the four counts together or not at all — they come off one
    /// response — so a half-filled pair is a malformed answer, and this is
    /// where it stops.
    #[must_use]
    pub const fn diffstat(&self) -> Option<(u32, u32)> {
        match (self.additions, self.deletions) {
            (Some(plus), Some(minus)) => Some((plus, minus)),
            _ => None,
        }
    }
}

/// What `POST /api/chats/<id>/pulls/<n>/merge` answers on success.
#[derive(Clone, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct MergeOutcome {
    /// A positive answer needs corroboration from a nonempty [`Self::sha`]
    /// or a separate GET showing the same pull merged. Missing defaults to false.
    pub merged: bool,
    /// The merge commit GitHub made.
    pub sha: String,
    /// The pull request re-read after the merge. Present in the contract, and
    /// optional here so that a manager which omits it cannot turn a merge that
    /// happened into an error — the caller refetches instead.
    pub pull: Option<PullRequest>,
}

/// Decode one array of pull requests, entry by entry.
///
/// An entry this client cannot make sense of is dropped on its own rather
/// than collapsing the answer to "no pull requests" — and it would be
/// unrenderable anyway, having neither a number nor a URL.
fn parse_pull_list(items: &Value) -> Vec<PullRequest> {
    items
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|item| item.is_object())
                .filter_map(|item| serde_json::from_value(item.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Decode `{"pulls": [...]}` — one chat's own list.
fn parse_pulls(body: &Value) -> Vec<PullRequest> {
    body.get("pulls").map(parse_pull_list).unwrap_or_default()
}

/// Decode `{"pulls": {chat id: [...]}}` — the whole plane's, chat by chat.
///
/// The same leniency [`parse_pulls`] takes, and here it is safe for a second
/// reason: the caller MERGES this map into what it already holds rather than
/// replacing it, so a body this client cannot read costs the board nothing it
/// already had. That is the difference from
/// [`CodeClient::decode_permission_report`], which is read as authority over
/// what is *not* pending and so must refuse a shape it does not recognise.
fn parse_pulls_by_chat(body: &Value) -> std::collections::HashMap<String, Vec<PullRequest>> {
    body.get("pulls")
        .and_then(Value::as_object)
        .map(|chats| {
            chats
                .iter()
                .filter(|(_, list)| list.is_array())
                .map(|(id, list)| (id.clone(), parse_pull_list(list)))
                .collect()
        })
        .unwrap_or_default()
}

/// A pending permission ask from a chat's `OpenCode` server. Answer with
/// [`CodeClient::reply_permission`] using `once` / `always` / `reject`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CodePermission {
    /// The ask's id — what an answer is addressed by. It is also the ask's
    /// existence test: an event payload without one is kept only as
    /// [`CodeEvent::Unknown`], never surfaced as an ask.
    pub id: String,
    /// The wire's `sessionID`: the session whose turn is parked on this ask.
    #[serde(rename = "sessionID")]
    pub session_id: String,
    /// What the tool wants to run, in the server's own words.
    pub title: String,
    /// The wire's `type`: the tool class the ask is about, e.g. `bash`.
    #[serde(rename = "type")]
    pub kind: String,
    /// The tool's own detail, raw — the exact command line for a `bash` ask,
    /// other keys for other kinds.
    pub metadata: Value,
}

impl CodePermission {
    fn validate_target(&self) -> Result<(), CodeError> {
        require_id(&self.id, "permission")?;
        require_id(&self.session_id, "session")
    }
}

impl Default for CodePermission {
    fn default() -> Self {
        Self {
            id: String::new(),
            session_id: String::new(),
            title: String::new(),
            kind: String::new(),
            metadata: Value::Null,
        }
    }
}

/// One entry of the manager's pending-ask aggregate: a [`CodePermission`]
/// with the chat it belongs to spliced in beside it.
///
/// Flattened rather than nested because that is what the manager produces —
/// a chat's own `/permission` payload with one field added — and because an
/// entry is useless without the chat: answering needs `/chat/<id>/…`.
#[derive(Clone, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct PendingAsk {
    /// The wire's `chatId`: the chat the answer has to be routed back into,
    /// since a permission id means nothing outside its own server.
    #[serde(rename = "chatId")]
    pub chat_id: String,
    /// The ask itself, flattened — [`CodePermission`]'s keys sit inline beside
    /// `chatId` rather than nested under one.
    #[serde(flatten)]
    pub permission: CodePermission,
}

/// The manager's answer to "which chats are blocked waiting on me".
///
/// Only chats whose container is **already running** are in it — a stopped
/// container has no live turn, so it cannot be waiting on anything, and
/// asking it would wake it (see [`CodeClient::pending_permissions`]).
#[derive(Clone, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct PermissionReport {
    /// Every ask the running chats that answered in time are holding. For a
    /// chat in [`Self::unreachable`], the absence of its asks here means
    /// "unknown", not "nothing pending".
    pub permissions: Vec<PendingAsk>,
    /// Running chats that did not answer in time. The aggregate still
    /// succeeds without them, and a caller must read their absence from
    /// `permissions` as "unknown" rather than as "nothing pending" — which is
    /// the whole reason this list is on the wire instead of being swallowed.
    pub unreachable: Vec<String>,
}

/// One message part as `OpenCode`'s API ships it. Kept lenient: only the
/// fields the transcript fold needs are typed, everything else stays raw.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Part {
    /// The part's own id — how a `message.part.updated` event addresses which
    /// stored part it overwrites (or appends a `delta` to).
    pub id: String,
    /// The wire's `messageID`: the message this part folds under.
    #[serde(rename = "messageID")]
    pub message_id: String,
    /// The wire's `sessionID`.
    #[serde(rename = "sessionID")]
    pub session_id: String,
    /// The wire's `type` — `text`, a `file` attachment, or a tool-call kind.
    #[serde(rename = "type")]
    pub kind: String,
    /// The contents of a `text` part; [`None`] on parts of any other kind.
    pub text: Option<String>,
    /// The server wrote this part on the reader's behalf: the scaffolding it
    /// wraps a `text/plain` attachment in, the note it leaves when it
    /// compacts a session, the line it records when the user ran a tool.
    /// They are the model's context rather than anything anybody said, and
    /// `OpenCode`'s own UI does not draw them either.
    pub synthetic: bool,
    /// The tool a tool-call part invoked, by the name the model sent;
    /// [`None`] on parts that are not tool calls.
    pub tool: Option<String>,
    /// The wire's `callID`: the id joining this part to its tool call's
    /// state.
    #[serde(rename = "callID")]
    pub call_id: Option<String>,
    /// The part's state block, raw — its keys depend on `kind`, and only the
    /// fold's needs are typed anywhere in this struct.
    pub state: Option<Value>,
    // `FilePart`: what an attachment looks like coming back out of history.
    // `url` is whatever the client sent — for this app, a `data:` URI, which
    // is how a re-opened chat gets its thumbnails back without a second
    // fetch.
    /// MIME of a `file` part — the label an attachment is decoded under.
    pub mime: Option<String>,
    /// An attachment's original file name, if the uploading side gave one.
    pub filename: Option<String>,
    /// Where an attachment's bytes live, as saved. A phone's own upload is a
    /// `data:` URI, which is what [`Self::data_url_base64`] reads the inline
    /// payload from.
    pub url: Option<String>,
}

impl Part {
    /// The base64 payload of a `data:` URL, if that is what `url` is.
    ///
    /// Deliberately narrow: a `file:` URL names a path inside the chat's
    /// container, which this device cannot read, and an `http:` one would be
    /// a fetch the transcript has no business making.
    #[must_use]
    pub fn data_url_base64(&self) -> Option<&str> {
        let url = self.url.as_deref()?;
        let rest = url.strip_prefix("data:")?;
        let (meta, payload) = rest.split_once(',')?;
        meta.ends_with(";base64").then_some(payload)
    }
}

/// One entry of the `parts` array a prompt body carries — `OpenCode`'s
/// `TextPartInput | FilePartInput` (`packages/sdk/js/src/gen/types.gen.ts`).
///
/// `FilePartInput` is `{id?, type: "file", mime, filename?, url, source?}`,
/// and `url` really is a URL rather than a payload field: the server switches
/// on its protocol. A `data:` URI is the form a phone can use, because
/// `file:` would name a path on the container rather than on this device.
/// `source` is for a citation into a file the agent already has and has no
/// meaning for something uploaded, so it is not modelled here.
///
/// One consequence worth knowing about the server side: a `data:` part whose
/// mime is exactly `text/plain` is decoded and inlined into the conversation
/// as text, while any other mime is passed through to the model as an
/// attachment. That is why [`Self::text_file`] exists — a `.md` sent as
/// `text/markdown` reaches a model that cannot read it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum PromptPart {
    /// The wire's `"text"` case: words, no attachment.
    Text {
        /// The message text, sent verbatim.
        text: String,
    },
    /// The wire's `"file"` case: an attachment carried by reference. The
    /// server switches on `url`'s protocol rather than receiving the bytes in
    /// a field of their own.
    File {
        /// The declared MIME. Exactly `text/plain` is inlined into the
        /// conversation by the server; any other label rides through as an
        /// attachment.
        mime: String,
        /// Original file name, omitted on the wire when there is none.
        #[serde(skip_serializing_if = "Option::is_none")]
        filename: Option<String>,
        /// Named `url` on the wire. A `data:` URI is what works from a
        /// phone — `file:` names paths inside the chat's container, which
        /// this device cannot read.
        url: String,
    },
}

impl PromptPart {
    /// The plain-text case — the part an ordinary message is made of.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text { text: text.into() }
    }

    /// A file part carrying its bytes inline. `data` is base64.
    #[must_use]
    pub fn file(mime: &str, filename: &str, data: &str) -> Self {
        Self::File {
            mime: mime.to_owned(),
            filename: Some(filename.to_owned()),
            url: format!("data:{mime};base64,{data}"),
        }
    }

    /// A text file, declared as `text/plain` whatever it is really called, so
    /// the server inlines its contents instead of handing the model a blob it
    /// has no decoder for. `data` is base64.
    ///
    /// The inlining is not free and not invisible: the server rewrites this
    /// one part into three persisted parts — a `Called the Read tool…` line,
    /// the whole decoded file, and the file part itself — with the first two
    /// flagged [`Part::synthetic`]. A client that renders every part it is
    /// given will therefore print the attachment's entire contents back at
    /// the reader as if they had typed it.
    #[must_use]
    pub fn text_file(filename: &str, data: &str) -> Self {
        Self::file("text/plain", filename, data)
    }
}

/// `{info, parts}` from `GET /session/:id/message`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MessageWithParts {
    /// The message record itself.
    pub info: MessageInfo,
    /// The message's parts, in the order the server stored them.
    pub parts: Vec<Part>,
}

/// The message record an entry opens with, and the one a `message.updated`
/// event carries: which message it is, who produced it, and the session it
/// folds into.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MessageInfo {
    /// The message's id, the name its parts carry back via
    /// [`Part::message_id`].
    pub id: String,
    /// Who produced the message — the wire's `user` or `assistant`.
    pub role: String,
    /// The wire's `sessionID`.
    #[serde(rename = "sessionID")]
    pub session_id: String,
}

/// A session on a chat's server (`GET /session`).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SessionMeta {
    /// The session's id — the token every per-session path spells.
    pub id: String,
    /// The session's display title, as the server records it.
    pub title: String,
    /// The directory the session runs in; `/chat/workspace` for a session
    /// this app creates.
    pub directory: String,
    /// What the session is currently set to. `OpenCode` writes this on every
    /// turn whose model or variant differs from the record, so it is the
    /// server's own answer to "what will the next message use".
    pub model: Option<SessionModel>,
    /// The agent the session last ran as — what the app calls the mode.
    ///
    /// `OpenCode` writes this onto the session record when a TURN IS SENT,
    /// beside the model, so it is the server's own answer to what the next
    /// turn runs as. Absent on a build that does not record it, which reads
    /// as `None` rather than as a claim.
    pub agent: Option<String>,
}

impl SessionMeta {
    /// The recorded agent that is an actual answer.
    ///
    /// The empty string is not one: a server that sends `"agent": ""` has
    /// said nothing, and adopting it would overwrite a resolved value with a
    /// blank. Same shape [`SessionModel::effort`] uses for the same reason.
    #[must_use]
    pub fn agent(&self) -> Option<&str> {
        self.agent.as_deref().filter(|a| !a.is_empty())
    }
}

/// A validated turn override. Only the first slash separates the provider
/// from the model, so a model ID can include a family path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ModelRef {
    #[serde(rename = "providerID")]
    provider_id: String,
    #[serde(rename = "modelID")]
    model_id: String,
}

impl ModelRef {
    /// Leave the session's model unchanged only when no override was supplied.
    ///
    /// # Errors
    ///
    /// Returns [`CodeError::Other`] for a missing separator or a blank ID.
    pub fn parse(input: Option<&str>) -> Result<Option<Self>, CodeError> {
        let Some(input) = input else {
            return Ok(None);
        };
        let (provider_id, model_id) = input
            .split_once('/')
            .filter(|(provider, model)| Self::valid_ids(provider, model))
            .ok_or_else(|| CodeError::Other("Choose a model in provider/model form.".into()))?;
        Ok(Some(Self {
            provider_id: provider_id.into(),
            model_id: model_id.into(),
        }))
    }

    // A slash in a session's provider would move part of it into the model
    // when the composer sends the combined reference back.
    fn valid_ids(provider_id: &str, model_id: &str) -> bool {
        !provider_id.trim().is_empty() && !provider_id.contains('/') && !model_id.trim().is_empty()
    }
}

/// The model a session is set to, as `Session.model` ships it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SessionModel {
    /// Model id within its provider, e.g. `deepseek-v4-flash`.
    pub id: String,
    /// The wire's `providerID` — the prefix half of [`Self::reference`].
    #[serde(rename = "providerID")]
    pub provider_id: String,
    /// Thinking-effort tier, `OpenCode`'s "variant". Recorded as the literal
    /// string `default` when the turn asked for none.
    pub variant: Option<String>,
}

impl SessionModel {
    /// `provider/model` — the one form the manager, the composer and the
    /// prompt body all speak.
    #[must_use]
    pub fn reference(&self) -> Option<String> {
        ModelRef::valid_ids(&self.provider_id, &self.id)
            .then(|| format!("{}/{}", self.provider_id, self.id))
    }

    /// The variant that is an actual choice. `default` is not one: it is how
    /// `OpenCode` records "no variant was asked for".
    #[must_use]
    pub fn effort(&self) -> Option<&str> {
        self.variant
            .as_deref()
            .filter(|v| !v.is_empty() && *v != "default")
    }
}

/// One model in a chat server's catalogue (`Provider.models[id]`).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ModelInfo {
    /// The model's id within its provider; the server may leave it blank, in
    /// which case the catalogue map's key is copied in over it.
    pub id: String,
    /// The wire's `providerID`, likewise blank when the server omits it — the
    /// owning provider's id fills the gap.
    #[serde(rename = "providerID")]
    pub provider_id: String,
    /// The display name, which may also arrive blank and is then the id — a
    /// picker row must read as something.
    pub name: String,
    /// Declared limits, read-only catalogue data: the prompt API never
    /// adjusts them.
    pub limit: ModelLimit,
    /// Thinking-effort tiers this model accepts, keyed by variant name. It is
    /// legitimately empty — `OpenCode` returns no variants at all for the
    /// minimax / qwen / glm / kimi / deepseek-v3 families, which includes the
    /// template's default small model.
    pub variants: std::collections::BTreeMap<String, Value>,
}

impl ModelInfo {
    /// `provider/model`, matching what `create_chat` and `prompt_async` take.
    #[must_use]
    pub fn reference(&self) -> String {
        format!("{}/{}", self.provider_id, self.id)
    }

    /// Effort tiers, weakest first.
    ///
    /// The wire shape is a JSON object and `serde_json`'s map is sorted, so
    /// the server's own ordering is gone by the time this decodes — and
    /// alphabetical would put `high` before `low`. Ordering by the tier
    /// ladder `OpenCode` builds them from restores an order a reader can use;
    /// a name outside the ladder keeps its place at the end rather than
    /// disappearing.
    #[must_use]
    pub fn efforts(&self) -> Vec<&str> {
        const LADDER: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];
        let mut names: Vec<&str> = self.variants.keys().map(String::as_str).collect();
        names.sort_by_key(|n| {
            (
                LADDER.iter().position(|l| l == n).unwrap_or(LADDER.len()),
                *n,
            )
        });
        names
    }
}

/// What an agent may be used for — `Agent.mode` in `OpenCode`'s SDK types.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentMode {
    /// A main assistant you talk to directly.
    Primary,
    /// Invoked by another agent for a sub-task, never by a person.
    Subagent,
    /// Either way round. `OpenCode`'s default for a definition that does not
    /// say which it is.
    #[default]
    All,
}

/// `mode` is required by the wire schema, so a missing or unrecognised value
/// means a server this client does not fully understand. It reads as `all`
/// rather than as a subagent: only the explicit word `subagent` is a reason
/// to withhold an agent, and guessing the other way would make a new mode
/// name silently empty the picker.
fn de_agent_mode<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AgentMode, D::Error> {
    let raw = Option::<String>::deserialize(d)?;
    Ok(match raw.as_deref() {
        Some("primary") => AgentMode::Primary,
        Some("subagent") => AgentMode::Subagent,
        _ => AgentMode::All,
    })
}

/// One agent a chat's server offers (`GET /agent`).
///
/// `OpenCode` calls this an agent; the app calls it a mode, because that is
/// what it is from the composer — Build and Plan are the two it ships, and
/// they differ in what the turn is allowed to do. It rides a turn exactly the
/// way the model does (`agent` in the prompt body), so switching costs no
/// config rewrite and no server restart.
///
/// Only what the picker renders is typed. Permissions, tools and options stay
/// where they are enforced, which is the server.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Agent {
    /// The id the prompt body's `agent` field takes, e.g. `build`.
    pub name: String,
    /// The agent's own one-line account of when to use it.
    pub description: Option<String>,
    /// How the agent may hold a session; a missing or unrecognised wire
    /// value reads [`AgentMode::All`], so one unfamiliar word cannot empty
    /// the picker.
    #[serde(deserialize_with = "de_agent_mode")]
    pub mode: AgentMode,
    /// Shipped with `OpenCode` rather than defined by the repo.
    #[serde(rename = "builtIn")]
    pub built_in: bool,
}

impl Agent {
    /// Whether a session may run on this agent.
    ///
    /// A subagent may not: it exists to be called by another agent for a
    /// sub-task, and pointing a chat at one would be asking for a turn the
    /// server has no primary agent to run.
    #[must_use]
    pub const fn is_primary(&self) -> bool {
        matches!(self.mode, AgentMode::Primary | AgentMode::All)
    }
}

/// The `model` of a chat's resolved `opencode.json`, if it names one.
///
/// Pure, so the decoding is testable without a server. Anything that is not a
/// non-empty string is `None`: a config that names no model, or names one as a
/// number, has not told us which model runs.
fn config_model(v: &Value) -> Option<String> {
    v.get("model")
        .and_then(Value::as_str)
        .filter(|m| !m.trim().is_empty())
        .map(str::to_owned)
}

/// Percent-encode one URL path segment.
///
/// A repo name comes out of the manager's own allowlist — a file the owner
/// writes by hand — so it is trusted, but it is not guaranteed to be URL-safe,
/// and a space in one would build a request line the gateway rejects. Encoded
/// here rather than by taking a dependency: this is the only place in this
/// client that puts anything but a generated id in a path.
fn urlencode(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(char::from(byte));
            }
            _ => {
                let hex = |nibble: u8| {
                    char::from_digit(u32::from(nibble), 16)
                        .unwrap_or('0')
                        .to_ascii_uppercase()
                };
                out.push('%');
                out.push(hex(byte >> 4));
                out.push(hex(byte & 0x0f));
            }
        }
    }
    out
}

/// `OpenCode`'s own default agent: the one a turn whose body names none runs
/// as.
pub const DEFAULT_AGENT: &str = "build";

/// Which agent the next turn will run as.
///
/// `GET /agent` marks no entry as the default — there is no such field, the
/// whole payload is `{name, description, mode, builtIn}` — so this **resolves**
/// rather than reads. `chosen` is whatever the app already holds: the reader's
/// pick, or the agent the session record reports. Failing that, the name
/// always comes out of the list THIS server sent — [`DEFAULT_AGENT`] when it
/// has one, otherwise the first agent that may hold a session at all.
///
/// `None` when the server offers nothing selectable, because a chip must not
/// name an agent the server would refuse. The caller then puts the resolved
/// name in the prompt body, which is what turns a prediction into a fact.
#[must_use]
pub fn resolve_agent<'a>(chosen: Option<&'a str>, agents: &'a [Agent]) -> Option<&'a str> {
    if let Some(name) = chosen.filter(|c| !c.is_empty()) {
        return Some(name);
    }
    // One pass with a remembered fallback rather than two closures, so the
    // list is walked once and the nursery lints stay quiet.
    let mut fallback: Option<&'a str> = None;
    for agent in agents.iter().filter(|a| a.is_primary()) {
        if agent.name == DEFAULT_AGENT {
            return Some(agent.name.as_str());
        }
        if fallback.is_none() {
            fallback = Some(agent.name.as_str());
        }
    }
    fallback
}

/// A model's declared limits. Read-only catalogue data: nothing in the
/// prompt API takes a context window, and the one route that rewrites it
/// (`PATCH /config`) restarts the chat's server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ModelLimit {
    /// Context window in tokens. Typed `f64` because the server's schema
    /// types it as a finite number: a `200000.0` must not make the whole
    /// catalogue fail to decode.
    pub context: f64,
}

impl ModelLimit {
    /// The context window in whole tokens, or `None` if none was declared.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "guarded positive above, and a context window is many orders \
                  of magnitude inside u64"
    )]
    pub fn context_tokens(&self) -> Option<u64> {
        (self.context >= 1.0).then_some(self.context as u64)
    }
}

/// `GET /config/providers` and `GET /provider` differ only in the key their
/// provider array hangs off; both carry the same `Provider` objects.
#[derive(Debug, Deserialize)]
struct ProviderCatalog {
    #[serde(default)]
    providers: Vec<ProviderEntry>,
    #[serde(default)]
    all: Vec<ProviderEntry>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ProviderEntry {
    id: String,
    models: std::collections::BTreeMap<String, ModelInfo>,
}

impl ProviderCatalog {
    /// Every model, flattened, with each entry's `providerID` filled in from
    /// its provider when the server left it off.
    fn models(self) -> Vec<ModelInfo> {
        let mut out: Vec<ModelInfo> = self
            .providers
            .into_iter()
            .chain(self.all)
            .flat_map(|p| {
                let provider_id = p.id;
                p.models.into_iter().map(move |(key, mut m)| {
                    if m.id.is_empty() {
                        m.id = key;
                    }
                    if m.provider_id.is_empty() {
                        m.provider_id.clone_from(&provider_id);
                    }
                    if m.name.is_empty() {
                        m.name.clone_from(&m.id);
                    }
                    m
                })
            })
            .collect();
        // Both keys are read because a build answers on one route or the
        // other, but a build that fills in both would otherwise hand back
        // every model twice — and two entries with the same reference are
        // indistinguishable in a picker, so there is nothing downstream can
        // do about it.
        out.sort_by(|a, b| {
            a.provider_id
                .cmp(&b.provider_id)
                .then_with(|| a.id.cmp(&b.id))
                .then_with(|| a.name.cmp(&b.name))
        });
        out.dedup_by(|a, b| a.provider_id == b.provider_id && a.id == b.id);
        out.sort_by(|a, b| {
            a.provider_id
                .cmp(&b.provider_id)
                .then_with(|| a.name.cmp(&b.name))
        });
        out
    }
}

/// Events off a chat's SSE stream, pre-dispatched on the `type` tag.
/// Unknown kinds are preserved so new server events degrade gracefully.
#[derive(Clone, Debug)]
pub enum CodeEvent {
    /// The wire's `message.updated`: a message record was written or changed.
    /// Its parts hang off this record, so this event is what gives them
    /// somewhere to attach to.
    MessageUpdated {
        /// The record as the server now holds it. One that cannot be decoded
        /// stays inside this event as an empty record — the write itself is
        /// the news, so the event must survive an unreadable body.
        info: MessageInfo,
    },
    /// The wire's `message.part.updated`: one part now stands as `part` says.
    PartUpdated {
        /// The part as the server now holds it; one that cannot be decoded
        /// degrades to an empty part rather than a different kind of event.
        part: Part,
        /// Just the text appended by this update, when the server names an
        /// increment at all; absent means `part` is the whole content.
        delta: Option<String>,
    },
    /// An ask the chat's server has parked — the wire's `permission.asked` or
    /// `permission.updated`, and only those payloads that name an id.
    PermissionAsked(CodePermission),
    /// The wire's `permission.replied`: an ask was answered from somewhere
    /// this device is not, so it must not stay open.
    PermissionReplied {
        /// The answered ask's id, read from the wire's `permissionID` with
        /// `id` as the other spelling in the wild; an empty name closes
        /// nothing.
        id: String,
    },
    /// The wire's `session.idle`: the session has no turn in flight.
    SessionIdle {
        /// The wire's `sessionID`.
        session_id: String,
    },
    /// The wire's `session.status` payload, kept whole — its shape follows
    /// the status it carries.
    SessionStatus(Value),
    /// The wire's `server.connected`: the hello a fresh stream opens with.
    Connected,
    /// Any event this client has no case for, named and kept intact so the
    /// wire can grow without the fold losing its balance.
    Unknown {
        /// The wire's `type`, verbatim — an event carrying none reads as "".
        tag: String,
        /// The payload, kept whole for diagnosis rather than discarded.
        raw: Value,
    },
    /// The stream ended (network drop, chat spin-down, gateway restart).
    Disconnected {
        /// What ended it — the transport error's message, or a plain phrase
        /// when the server closed the stream cleanly.
        reason: String,
    },
}

fn dispatch_event(raw: Value) -> CodeEvent {
    // Gateway `/global/event` wraps payloads as {directory, payload}; the
    // per-chat `/event` sends them bare. Accept both.
    let evt = raw.get("payload").cloned().unwrap_or(raw);
    let tag = evt
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let props = evt.get("properties").cloned().unwrap_or(Value::Null);
    match tag.as_str() {
        "server.connected" => CodeEvent::Connected,
        "server.heartbeat" => CodeEvent::Unknown {
            tag,
            raw: Value::Null,
        },
        "message.updated" => {
            let info = props
                .get("info")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            CodeEvent::MessageUpdated { info }
        }
        "message.part.updated" => {
            let part = props
                .get("part")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let delta = props
                .get("delta")
                .and_then(Value::as_str)
                .map(str::to_string);
            CodeEvent::PartUpdated { part, delta }
        }
        "permission.updated" | "permission.asked" => {
            match serde_json::from_value::<CodePermission>(props.clone()) {
                Ok(p) if !p.id.is_empty() => CodeEvent::PermissionAsked(p),
                _ => CodeEvent::Unknown { tag, raw: props },
            }
        }
        "permission.replied" => CodeEvent::PermissionReplied {
            id: props
                .get("permissionID")
                .or_else(|| props.get("id"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        },
        "session.idle" => CodeEvent::SessionIdle {
            session_id: props
                .get("sessionID")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        },
        "session.status" => CodeEvent::SessionStatus(props),
        _ => CodeEvent::Unknown { tag, raw: evt },
    }
}

fn require_id(id: &str, kind: &str) -> Result<(), CodeError> {
    if id.trim().is_empty() {
        return Err(CodeError::Other(format!("missing {kind} ID")));
    }
    Ok(())
}

fn decode<T: serde::de::DeserializeOwned>(value: Value, kind: &str) -> Result<T, CodeError> {
    serde_json::from_value(value).map_err(|e| CodeError::Other(format!("bad {kind} payload: {e}")))
}

// Serde also accepts positional arrays for structs, which the gateway never sends.
fn decode_target<T: serde::de::DeserializeOwned>(value: Value, kind: &str) -> Result<T, CodeError> {
    if value["id"].as_str().is_none_or(|id| id.trim().is_empty()) {
        return Err(CodeError::Other(format!("bad {kind} payload: missing ID")));
    }
    decode(value, kind)
}

fn list(value: Value, kind: &str) -> Result<Vec<Value>, CodeError> {
    match value {
        Value::Array(rows) => Ok(rows),
        _ => Err(CodeError::Other(format!("expected a {kind} list"))),
    }
}

/// Every request the code plane makes, over one shared reqwest client and
/// one Basic-auth gateway: the manager's `/api/...` surface and each chat's
/// own `/chat/<id>/...` server behind it.
///
/// A missing or whitespace-only chat, session or permission ID fails locally.
/// Data routes require JSON even on a 2xx status. Malformed JSON or a
/// missing required list returns [`CodeError::Other`]. Actions returning unit
/// accept a successful status without a response body.
///
/// `Clone` shares the pooled connections rather than duplicating a state
/// machine, so clones are free and stay equivalent. The `Debug` form is
/// hand-written and never prints the password.
#[derive(Clone)]
pub struct CodeClient {
    http: reqwest::Client,
    base: String,
    password: String,
}

/// Hand-written so the gateway password never reaches a log line; the
/// derived form would print it verbatim.
impl std::fmt::Debug for CodeClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CodeClient")
            .field("base", &self.base)
            .field("password", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl CodeClient {
    /// Build a client for the gateway described by `cfg`.
    ///
    /// # Errors
    ///
    /// [`CodeError::Other`] if `cfg.base_url` is blank once trimmed, and
    /// [`CodeError::Http`] if reqwest cannot build its TLS-backed client
    /// (a broken rustls or root-certificate setup on the device).
    pub fn new(cfg: &CodeConfig) -> Result<Self, CodeError> {
        let base = cfg.base_url.trim().trim_end_matches('/').to_string();
        if base.is_empty() {
            return Err(CodeError::Other("code server URL is empty".into()));
        }
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            // Generous default: any request may transparently wake a stopped
            // chat (container start + server boot ≈ up to 90s gateway-side).
            .timeout(Duration::from_secs(150))
            .build()?;
        Ok(Self {
            http,
            base,
            password: cfg.password.clone(),
        })
    }

    fn req(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        self.http
            .request(method, format!("{}{}", self.base, path))
            .basic_auth("opencode", Some(&self.password))
    }

    async fn checked_response(resp: reqwest::Response) -> Result<reqwest::Response, CodeError> {
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            let body = body.chars().take(300).collect::<String>();
            return Err(CodeError::Status {
                status: status.as_u16(),
                body,
            });
        }
        Ok(resp)
    }

    async fn required_json(resp: reqwest::Response) -> Result<Value, CodeError> {
        let body = Self::checked_response(resp).await?.bytes().await?;
        serde_json::from_slice(&body).map_err(|_| CodeError::Other("invalid JSON response".into()))
    }

    async fn action_result(resp: reqwest::Response) -> Result<(), CodeError> {
        Self::checked_response(resp).await.map(drop)
    }

    // ------------------------------------------------------------ manager

    /// The manager's liveness probe (`GET /api/health`).
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer — 401 when `password` is wrong, 502 while the manager behind
    /// the gateway is restarting. A successful probe requires `{"ok": true}`.
    pub async fn health(&self) -> Result<Value, CodeError> {
        let body = Self::required_json(self.req(reqwest::Method::GET, "/api/health").send().await?)
            .await?;
        if body["ok"] != true {
            return Err(CodeError::Other("manager did not report healthy".into()));
        }
        Ok(body)
    }

    /// The manager's repo allowlist (`GET /api/repos`).
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer (401 for a wrong `password`). A 2xx body that does not decode
    /// as `{"repos": [...]}` returns an error.
    pub async fn repos(&self) -> Result<Vec<RepoEntry>, CodeError> {
        let mut v =
            Self::required_json(self.req(reqwest::Method::GET, "/api/repos").send().await?).await?;
        decode(
            v.get_mut("repos").map_or_else(Value::default, Value::take),
            "repos",
        )
    }

    /// The branches of an allowlisted repo
    /// (`GET /api/repos/<name>/branches`), default first and marked.
    ///
    /// A manager route, not a proxied one: the manager reads these from GitHub
    /// with its own credential, exactly as it does [`Self::pulls`]. No
    /// container is touched and none is woken — which is what lets the
    /// new-session screen, which has no chat of its own, offer a base branch
    /// at all.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer — 403 for a repo outside the allowlist, 502 when GitHub refused
    /// the credential or is unreachable, and 404 from a manager predating the
    /// route. The caller treats every one of those as "cannot list branches"
    /// rather than as an error worth a toast: the pill still says what it will
    /// do without one.
    pub async fn branches(&self, repo: &str) -> Result<RepoBranches, CodeError> {
        let path = format!("/api/repos/{}/branches", urlencode(repo));
        let v = Self::required_json(self.req(reqwest::Method::GET, &path).send().await?).await?;
        if !v["branches"].is_array() {
            return Err(CodeError::Other("expected a branch list".into()));
        }
        decode(v, "branches")
    }

    /// The metadata index of every chat the manager knows (`GET /api/chats`).
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer (401 for a wrong `password`). A 2xx body that does not decode
    /// as `{"chats": [...]}` returns an error.
    pub async fn chats(&self) -> Result<Vec<ChatMeta>, CodeError> {
        let mut v =
            Self::required_json(self.req(reqwest::Method::GET, "/api/chats").send().await?).await?;
        list(
            v.get_mut("chats").map_or_else(Value::default, Value::take),
            "chat",
        )?
        .into_iter()
        .map(|row| decode_target(row, "chat"))
        .collect()
    }

    /// Every pending permission ask across the chats that are **already
    /// running** (`GET /api/permissions`).
    ///
    /// This is a manager-side aggregate, and it has to be: the alternative is
    /// [`Self::permissions`] once per chat, and every `/chat/<id>/…` request
    /// goes through the transparent proxy, which wakes a stopped container.
    /// Polling the list that way would hold every container open and undo the
    /// idle spin-down the whole code plane is built on. Restricting the
    /// aggregate to running containers costs nothing real — a container that
    /// is down has no live turn, so it has nothing parked on an ask.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, [`CodeError::Status`] on a non-2xx
    /// answer — 401 for a wrong `password`, 404 from a manager too old to
    /// have this route — and [`CodeError::Other`] for a 2xx body that is not
    /// the contracted shape. The permissions array is required, with nonblank
    /// chat, permission and session IDs on each ask. The unreachable list is
    /// optional. A single container that fails to answer does
    /// **not** fail the aggregate: the manager names it in
    /// [`PermissionReport::unreachable`] and still returns 200.
    pub async fn pending_permissions(&self) -> Result<PermissionReport, CodeError> {
        Self::decode_permission_report(
            Self::required_json(
                self.req(reqwest::Method::GET, "/api/permissions")
                    .send()
                    .await?,
            )
            .await?,
        )
    }

    /// The caller clears cards absent from the report. Only an explicit
    /// permission list with addressable asks can establish that absence.
    fn decode_permission_report(body: Value) -> Result<PermissionReport, CodeError> {
        if !body["permissions"].is_array() {
            return Err(CodeError::Other(
                "bad permission aggregate: expected a permissions array".into(),
            ));
        }
        let report: PermissionReport = serde_json::from_value(body)
            .map_err(|e| CodeError::Other(format!("bad permission aggregate: {e}")))?;
        for ask in &report.permissions {
            require_id(&ask.chat_id, "chat")?;
            ask.permission.validate_target()?;
        }
        Ok(report)
    }

    /// Create a chat on `repo` with `task` as its opening instruction.
    /// `model` is `provider/model`; `None` leaves the manager's default.
    /// `base_branch` is the ref the chat's own branch is cut from; `None` is
    /// the repo's default HEAD.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout,
    /// [`CodeError::Status`] on a non-2xx answer — 403 for a repo outside the
    /// allowlist, 400 for a base branch that is malformed or does not exist,
    /// 401 for a wrong `password` — and [`CodeError::Other`] if the created
    /// chat's payload does not decode as a [`ChatMeta`] with a nonblank ID.
    /// The manager checks the base *before* it builds anything, so a refusal
    /// leaves no half-built chat behind.
    pub async fn create_chat(
        &self,
        repo: &str,
        task: &str,
        model: Option<&str>,
        base_branch: Option<&str>,
    ) -> Result<ChatMeta, CodeError> {
        let mut body = json!({"repo": repo, "task": task});
        if let Some(m) = model {
            body["model"] = json!(m);
        }
        // Omitted rather than sent empty: a manager that does not understand
        // the field must cut from the repo's default, and `""` is a branch
        // name it would go looking for.
        if let Some(b) = base_branch.filter(|b| !b.is_empty()) {
            body["base"] = json!(b);
        }
        let v = Self::required_json(
            self.req(reqwest::Method::POST, "/api/chats")
                .json(&body)
                .send()
                .await?,
        )
        .await?;
        decode_target(v, "chat")
    }

    /// Start a stopped chat's container. Any request to the chat wakes it
    /// anyway; this is the explicit form, useful to pay the start cost early.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure, or if the container start
    /// outruns the client's 150s request timeout; [`CodeError::Status`] on a
    /// non-2xx answer (404 for a `chat_id` the manager does not know).
    pub async fn wake_chat(&self, chat_id: &str) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        Self::action_result(
            self.req(reqwest::Method::POST, &format!("/api/chats/{chat_id}/wake"))
                .send()
                .await?,
        )
        .await
    }

    /// Stop a running chat's container; its workspace and branch survive.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for a `chat_id` the
    /// manager does not know).
    pub async fn stop_chat(&self, chat_id: &str) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        Self::action_result(
            self.req(reqwest::Method::POST, &format!("/api/chats/{chat_id}/stop"))
                .send()
                .await?,
        )
        .await
    }

    /// Delete a chat. With `purge`, its workspace is discarded too.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for a `chat_id` the
    /// manager does not know).
    pub async fn delete_chat(&self, chat_id: &str, purge: bool) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        let q = if purge { "?purge=1" } else { "" };
        Self::action_result(
            self.req(reqwest::Method::DELETE, &format!("/api/chats/{chat_id}{q}"))
                .send()
                .await?,
        )
        .await
    }

    /// The pull requests **this chat's branch** has produced
    /// (`GET /api/chats/<id>/pulls`), newest first.
    ///
    /// A manager route, not a proxied one: the manager makes these calls to
    /// GitHub itself with its own credential, so asking costs nothing on the
    /// container and — the property the whole feature hangs on — does not wake
    /// a sleeping chat. That is why a chat can carry a pull-request count the
    /// moment it is opened, while the diff has to wait for a container.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer — 404 for a `chat_id` the manager does not know, 409 when the
    /// chat's repo has left the allowlist (there is no clone URL left to ask
    /// GitHub about), 502 when GitHub is unreachable or refuses the
    /// credential. An entry that does not decode is dropped on its own rather
    /// than collapsing the list, the same way [`CodeClient::diff`] does it.
    pub async fn pulls(&self, chat_id: &str) -> Result<Vec<PullRequest>, CodeError> {
        require_id(chat_id, "chat")?;
        let body = Self::required_json(
            self.req(reqwest::Method::GET, &format!("/api/chats/{chat_id}/pulls"))
                .send()
                .await?,
        )
        .await?;
        if !body["pulls"].is_array() {
            return Err(CodeError::Other("expected a pull request list".into()));
        }
        Ok(parse_pulls(&body))
    }

    /// **Every** chat's pull requests in one request (`GET /api/pulls`), keyed
    /// by chat id.
    ///
    /// The manager answers this one out of the cache its own sweep thread
    /// fills, so it costs a dict read and spends **no GitHub call at any
    /// rate** — which is what makes it the route a whole board may poll, and
    /// what retires the app's per-chat fan-out over the route above.
    /// [`Self::pulls`] itself stays and is unchanged: that is the interactive
    /// request, made because a reader just opened one chat, and it may spend
    /// GitHub calls for exactly that reason.
    ///
    /// An explicit empty array clears that chat's pulls. A malformed list
    /// is omitted so the caller keeps the last answer for that chat.
    ///
    /// **A chat with no entry in the map was not answered for.** The manager
    /// names it in `unreachable` (asked, would not say — retryable) or in
    /// `no_remote` (nothing to ask: a `_probe` chat, or a repo that left the
    /// allowlist — settled, and not the same fact), and it is never given an
    /// empty list, because an empty list means "nothing is open" and a failure
    /// is not that. Neither list is decoded here, and that is a decision rather
    /// than an omission: the caller merges this map into what it already has,
    /// so a chat missing from it keeps its last answer — which is what
    /// `unreachable` asks for — and one that never had an answer stays at "not
    /// asked", which is what `no_remote` asks for.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer — 401 for a wrong `password`, 404 from a manager predating the
    /// route. A GitHub outage is **not** an error here: this serves a cache and
    /// the failure is per chat, already on the wire, and already handled by the
    /// paragraph above. A valid JSON body outside the contracted shape yields an
    /// empty map rather than an error, for `parse_pulls_by_chat`'s reason.
    pub async fn all_pulls(
        &self,
    ) -> Result<std::collections::HashMap<String, Vec<PullRequest>>, CodeError> {
        let body =
            Self::required_json(self.req(reqwest::Method::GET, "/api/pulls").send().await?).await?;
        Ok(parse_pulls_by_chat(&body))
    }

    /// Merge one of this chat's pull requests
    /// (`POST /api/chats/<id>/pulls/<n>/merge`).
    ///
    /// The empty body takes the manager's merge method. The manager checks
    /// that `number` is really on this chat's branch before it does anything,
    /// so this cannot be used to merge a pull request that has nothing to do
    /// with the chat whose id is in the path.
    ///
    /// A scalar gateway response retains the unconfirmed default outcome.
    /// A caller must corroborate a positive result before reporting success.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout, and
    /// [`CodeError::Status`] on a non-2xx answer — 404 for an unknown chat or
    /// a pull request that is not on its branch, 409 when the pull request is
    /// not in a state that can be merged, 422 when GitHub itself refused
    /// (branch protection, a required review, a head that moved), 502 when
    /// GitHub is unreachable. Use [`CodeError::message`] for what to show.
    /// [`CodeError::Other`] for malformed JSON or incompatible field types.
    pub async fn merge_pull(&self, chat_id: &str, number: u64) -> Result<MergeOutcome, CodeError> {
        require_id(chat_id, "chat")?;
        let body = Self::required_json(
            self.req(
                reqwest::Method::POST,
                &format!("/api/chats/{chat_id}/pulls/{number}/merge"),
            )
            .json(&json!({}))
            .send()
            .await?,
        )
        .await?;
        if !body.is_object() && !body.is_array() {
            return Ok(MergeOutcome::default());
        }
        // Struct deserialization also accepts positional arrays. Only named
        // fields on manager objects carry evidence of a completed merge.
        if !body.is_object() || (!body["pull"].is_null() && !body["pull"].is_object()) {
            return Err(CodeError::Other(
                "expected a merge object and optional pull object".into(),
            ));
        }
        decode(body, "merge")
    }

    // ----------------------------------------------------------- per chat

    fn chat_path(chat_id: &str, sub: &str) -> String {
        format!("/chat/{chat_id}{sub}")
    }

    /// The model this chat's container is configured to run
    /// (`GET /chat/<id>/config`).
    ///
    /// This is the rendered `<chat>/home/.config/opencode/opencode.json` the
    /// container actually reads, served back resolved. It is the only place
    /// the fact exists for a chat created without an explicit model: its own
    /// record says `null`, and its session record says nothing at all until a
    /// turn has been sent.
    ///
    /// `Ok(None)` when the config names no model.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer — including the 404 an
    /// `OpenCode` build predating the route answers with. The caller degrades
    /// silently on all of them: not knowing which model runs is where the app
    /// already was.
    pub async fn default_model(&self, chat_id: &str) -> Result<Option<String>, CodeError> {
        require_id(chat_id, "chat")?;
        let v = Self::required_json(
            self.req(reqwest::Method::GET, &Self::chat_path(chat_id, "/config"))
                .send()
                .await?,
        )
        .await?;
        Ok(config_model(&v))
    }

    /// The sessions on a chat's own `OpenCode` server (`GET /session`).
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id`). A 2xx body that does not decode as a session list with
    /// nonblank IDs returns an error.
    pub async fn sessions(&self, chat_id: &str) -> Result<Vec<SessionMeta>, CodeError> {
        require_id(chat_id, "chat")?;
        let v = Self::required_json(
            self.req(reqwest::Method::GET, &Self::chat_path(chat_id, "/session"))
                .send()
                .await?,
        )
        .await?;
        list(v, "session")?
            .into_iter()
            .map(|row| decode_target(row, "session"))
            .collect()
    }

    /// Every model a chat's `OpenCode` server can route to, with its context
    /// window and its thinking-effort tiers.
    ///
    /// Two routes carry the same catalogue. `/config/providers` is the older
    /// and more widely deployed of the two, `/provider` the newer; the
    /// container tracks a rolling `:latest` tag, so this asks for the first
    /// and falls back to the second instead of betting on which build is
    /// installed.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] from the *fallback* route when neither answers —
    /// a build that has only one of the two still succeeds.
    pub async fn models(&self, chat_id: &str) -> Result<Vec<ModelInfo>, CodeError> {
        require_id(chat_id, "chat")?;
        let mut last: Option<CodeError> = None;
        for path in ["/config/providers", "/provider"] {
            let attempt = self
                .req(reqwest::Method::GET, &Self::chat_path(chat_id, path))
                .send()
                .await;
            match attempt {
                Ok(resp) => match Self::required_json(resp).await {
                    Ok(v) => {
                        if let Ok(catalog) = serde_json::from_value::<ProviderCatalog>(v) {
                            let models = catalog.models();
                            if !models.is_empty() {
                                return Ok(models);
                            }
                        }
                    }
                    Err(e) => last = Some(e),
                },
                Err(e) => last = Some(e.into()),
            }
        }
        // Both routes answered but neither held a catalogue: an empty list is
        // the honest report, and the sheet renders it as "none offered".
        last.map_or_else(|| Ok(Vec::new()), Err)
    }

    /// The agents a chat's server offers (`GET /agent`) — what the composer
    /// calls modes.
    ///
    /// Every agent is returned, subagents included; which of them may hold a
    /// session is [`Agent::is_primary`], and that is the caller's filter to
    /// apply. Decoded entry by entry so one definition this client cannot
    /// read drops on its own rather than emptying the picker, and an agent
    /// with no name is discarded because the name *is* what the prompt body
    /// sends.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id`, or for an `OpenCode` build predating the route).
    pub async fn agents(&self, chat_id: &str) -> Result<Vec<Agent>, CodeError> {
        require_id(chat_id, "chat")?;
        let v = Self::required_json(
            self.req(reqwest::Method::GET, &Self::chat_path(chat_id, "/agent"))
                .send()
                .await?,
        )
        .await?;
        let items = list(v, "agent")?;
        Ok(items
            .into_iter()
            .filter_map(|item| serde_json::from_value::<Agent>(item).ok())
            .filter(|agent| !agent.name.is_empty())
            .collect())
    }

    /// Create the chat's `OpenCode` session in its workspace.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout,
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id`), and [`CodeError::Other`] if the new session's payload does
    /// not decode as a [`SessionMeta`] with a nonblank ID.
    pub async fn create_session(&self, chat_id: &str) -> Result<SessionMeta, CodeError> {
        require_id(chat_id, "chat")?;
        let v = Self::required_json(
            self.req(
                reqwest::Method::POST,
                &Self::chat_path(chat_id, "/session?directory=/chat/workspace"),
            )
            .json(&json!({}))
            .send()
            .await?,
        )
        .await?;
        decode_target(v, "session")
    }

    /// Every message of a session with its parts (`GET .../message`), the
    /// transcript the UI folds.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id` or `session_id`). A 2xx body that does not decode as a
    /// list of `{info, parts}` messages returns an error.
    pub async fn messages(
        &self,
        chat_id: &str,
        session_id: &str,
    ) -> Result<Vec<MessageWithParts>, CodeError> {
        require_id(chat_id, "chat")?;
        require_id(session_id, "session")?;
        let v = Self::required_json(
            self.req(
                reqwest::Method::GET,
                &Self::chat_path(chat_id, &format!("/session/{session_id}/message")),
            )
            .send()
            .await?,
        )
        .await?;
        list(v, "message")?
            .into_iter()
            .map(|row| {
                if !row["info"].is_object() || !row["parts"].is_array() {
                    return Err(CodeError::Other(
                        "bad message payload: expected info and parts".into(),
                    ));
                }
                decode(row, "message")
            })
            .collect()
    }

    /// Fire-and-forget prompt: the turn runs server-side; progress arrives
    /// over the SSE stream. Omit `model` to keep the session's model or
    /// supply a [`ModelRef`] in `provider/model` form. `variant` is the
    /// thinking-effort tier and `agent` is the [`Agent::name`] to run as.
    /// All three are properties of the turn in the same way — the server
    /// applies whatever the body asked for and leaves the rest alone.
    ///
    /// `parts` is the whole message: text and any attachments, in the order
    /// the model should see them. See [`PromptPart`].
    ///
    /// # Errors
    ///
    /// [`CodeError::Other`] for a blank chat or session ID, empty `parts`,
    /// or a malformed model override. These errors prevent submission.
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer — 404 for an unknown
    /// `chat_id` or `session_id`, 400 for a model or agent the server
    /// rejects. A turn that fails *after* this returns surfaces on the event
    /// stream, not here.
    pub async fn prompt_async(
        &self,
        chat_id: &str,
        session_id: &str,
        parts: &[PromptPart],
        model: Option<&str>,
        variant: Option<&str>,
        agent: Option<&str>,
    ) -> Result<(), CodeError> {
        let model = ModelRef::parse(model)?;
        self.prompt_with_model(chat_id, session_id, parts, model.as_ref(), variant, agent)
            .await
    }

    /// Send a turn whose model was validated before waiting for a session.
    /// `None` leaves the session's model unchanged.
    ///
    /// # Errors
    ///
    /// The ID, content, transport and status errors of [`Self::prompt_async`]
    /// apply here too.
    pub async fn prompt_with_model(
        &self,
        chat_id: &str,
        session_id: &str,
        parts: &[PromptPart],
        model: Option<&ModelRef>,
        variant: Option<&str>,
        agent: Option<&str>,
    ) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        require_id(session_id, "session")?;
        if parts.is_empty() {
            return Err(CodeError::Other("prompt has no content".into()));
        }
        let body = prompt_body(parts, model, variant, agent);
        Self::action_result(
            self.req(
                reqwest::Method::POST,
                &Self::chat_path(chat_id, &format!("/session/{session_id}/prompt_async")),
            )
            .json(&body)
            .send()
            .await?,
        )
        .await
    }

    /// Cancel the session's in-flight turn.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id` or `session_id`).
    pub async fn abort(&self, chat_id: &str, session_id: &str) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        require_id(session_id, "session")?;
        Self::action_result(
            self.req(
                reqwest::Method::POST,
                &Self::chat_path(chat_id, &format!("/session/{session_id}/abort")),
            )
            .send()
            .await?,
        )
        .await
    }

    /// The session's cumulative diff, one [`FileDiff`] per changed file.
    ///
    /// Decoded element by element: an entry this client cannot make sense of
    /// is dropped on its own rather than collapsing the whole answer to "no
    /// changes", which is what a whole-array `unwrap_or_default` would do the
    /// day upstream adds a field shape we do not expect.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id` or `session_id`).
    pub async fn diff(&self, chat_id: &str, session_id: &str) -> Result<Vec<FileDiff>, CodeError> {
        require_id(chat_id, "chat")?;
        require_id(session_id, "session")?;
        let body = Self::required_json(
            self.req(
                reqwest::Method::GET,
                &Self::chat_path(chat_id, &format!("/session/{session_id}/diff")),
            )
            .send()
            .await?,
        )
        .await?;
        let items = list(body, "diff")?;
        Ok(items
            .into_iter()
            .filter_map(|item| serde_json::from_value(item).ok())
            .collect())
    }

    /// Pending permission asks (reconnect catch-up).
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id`). A 2xx body must be a list of asks with nonblank permission
    /// and session IDs. The route supplies the chat ID.
    pub async fn permissions(&self, chat_id: &str) -> Result<Vec<CodePermission>, CodeError> {
        require_id(chat_id, "chat")?;
        let v = Self::required_json(
            self.req(
                reqwest::Method::GET,
                &Self::chat_path(chat_id, "/permission"),
            )
            .send()
            .await?,
        )
        .await?;
        list(v, "permission")?
            .into_iter()
            .map(|row| {
                let ask: CodePermission = decode_target(row, "permission")?;
                require_id(&ask.session_id, "session")?;
                Ok(ask)
            })
            .collect()
    }

    /// Answer a pending permission ask. `response`: `once` | `always` |
    /// `reject`.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout, and
    /// [`CodeError::Status`] on a non-2xx answer — 404 for an ask that has
    /// already been answered or expired, 400 for a `response` outside the
    /// three accepted words.
    pub async fn reply_permission(
        &self,
        chat_id: &str,
        session_id: &str,
        permission_id: &str,
        response: &str,
    ) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        require_id(session_id, "session")?;
        require_id(permission_id, "permission")?;
        Self::action_result(
            self.req(
                reqwest::Method::POST,
                &Self::chat_path(
                    chat_id,
                    &format!("/session/{session_id}/permissions/{permission_id}"),
                ),
            )
            .json(&json!({"response": response}))
            .send()
            .await?,
        )
        .await
    }

    /// Attach to a chat's SSE stream. Events (including a final
    /// [`CodeEvent::Disconnected`]) arrive on the returned receiver; drop it
    /// to detach. Reconnection policy belongs to the caller.
    #[must_use]
    pub fn events(&self, chat_id: &str) -> mpsc::Receiver<CodeEvent> {
        let (tx, rx) = mpsc::channel(256);
        let this = self.clone();
        let chat_id = chat_id.to_string();
        tokio::spawn(async move {
            let reason = match this.stream_events(&chat_id, &tx).await {
                Ok(()) => "stream ended".to_string(),
                Err(e) => e.to_string(),
            };
            let _ = tx.send(CodeEvent::Disconnected { reason }).await;
        });
        rx
    }

    async fn stream_events(
        &self,
        chat_id: &str,
        tx: &mpsc::Sender<CodeEvent>,
    ) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        // No overall timeout on the SSE request: heartbeats every ~10s keep
        // it alive; a silent dead stream is caught by the read inactivity
        // window below.
        let resp = self
            .http
            .get(format!(
                "{}{}",
                self.base,
                Self::chat_path(chat_id, "/event")
            ))
            .basic_auth("opencode", Some(&self.password))
            .timeout(Duration::from_hours(24))
            .send()
            .await?;
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(CodeError::Status { status, body });
        }
        let mut stream = resp.bytes_stream();
        let mut buf: Vec<u8> = Vec::new();
        loop {
            let chunk = tokio::time::timeout(Duration::from_secs(60), stream.next()).await;
            let eof = match chunk {
                Err(_) => return Err(CodeError::Other("stream silent for 60s".into())),
                Ok(None) => true,
                Ok(Some(c)) => {
                    buf.extend_from_slice(&c?);
                    false
                }
            };
            while let Some(frame) = take_event_frame(&mut buf, eof) {
                if let Some(evt) = parse_sse_frame(&frame) {
                    if tx.send(evt).await.is_err() {
                        return Ok(()); // receiver dropped — detach
                    }
                }
            }
            if eof {
                return Ok(());
            }
        }
    }
}

/// The body both prompt routes take: the message, plus the three things that
/// ride a turn rather than being set on the session beforehand.
///
/// A field is sent only when there is something to say. `OpenCode` keeps
/// whatever the session already has for anything the body omits, so an empty
/// string here would not mean "leave it" — it would mean "use the model, tier
/// or agent called nothing", which is a 400.
fn prompt_body(
    parts: &[PromptPart],
    model: Option<&ModelRef>,
    variant: Option<&str>,
    agent: Option<&str>,
) -> Value {
    let mut body = json!({ "parts": parts });
    if let Some(model) = model {
        body["model"] = json!(model);
    }
    if let Some(v) = variant.filter(|v| !v.is_empty()) {
        body["variant"] = json!(v);
    }
    if let Some(a) = agent.filter(|a| !a.is_empty()) {
        body["agent"] = json!(a);
    }
    body
}

#[cfg(test)]
mod frame_tests;

/// A blank line ends a frame. A trailing CR may be half of CRLF until EOF,
/// where it counts as a line ending but a missing blank line stays missing.
fn take_event_frame(buffer: &mut Vec<u8>, eof: bool) -> Option<Vec<u8>> {
    let mut start = 0;
    while start < buffer.len() {
        let line = &buffer[start..];
        let end = line
            .iter()
            .position(|&byte| matches!(byte, b'\r' | b'\n'))?;
        let width = match &line[end..] {
            [b'\r', b'\n', ..] => 2,
            [b'\r'] if !eof => return None,
            _ => 1,
        };
        start += end + width;
        if end == 0 {
            return Some(buffer.drain(..start).collect());
        }
    }
    None
}

/// Parse one SSE frame: concatenated `data:` lines → JSON → [`CodeEvent`].
fn parse_sse_frame(frame: &[u8]) -> Option<CodeEvent> {
    let text = String::from_utf8_lossy(frame);
    let mut data = String::new();
    for line in text.split(['\r', '\n']) {
        if let Some(rest) = line.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(rest.trim_start());
        }
    }
    if data.is_empty() {
        return None;
    }
    let raw: Value = serde_json::from_str(&data).ok()?;
    let evt = dispatch_event(raw);
    // Heartbeats parse as Unknown with a null payload — drop them here.
    if matches!(&evt, CodeEvent::Unknown { tag, raw } if tag == "server.heartbeat" && raw.is_null())
    {
        return None;
    }
    Some(evt)
}

#[cfg(test)]
#[expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "test assertions: an unexpected event kind or a fixture that does not decode is a test failure, and the panic carries the offending value into the report"
)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Both routes carry the same providers under different keys, so a build
    /// that fills in both must not hand back every model twice: two entries
    /// with the same reference are indistinguishable in a picker.
    #[test]
    fn a_model_on_both_keys_is_returned_once() {
        let raw = json!({
            "providers": [{"id": "anthropic", "models": {
                "claude-sonnet-4-5": {"name": "Claude Sonnet 4.5"}
            }}],
            "all": [{"id": "anthropic", "models": {
                "claude-sonnet-4-5": {"name": "Claude Sonnet 4.5"}
            }}]
        });
        let models = serde_json::from_value::<ProviderCatalog>(raw)
            .unwrap()
            .models();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].reference(), "anthropic/claude-sonnet-4-5");
    }

    /// The same model id offered by two providers is two different models —
    /// one direct, one proxied — and both have to survive the flattening.
    #[test]
    fn the_same_id_from_two_providers_is_two_models() {
        let raw = json!({
            "providers": [
                {"id": "anthropic", "models": {
                    "claude-sonnet-4-5": {"name": "Claude Sonnet 4.5"}
                }},
                {"id": "opencode", "models": {
                    "claude-sonnet-4-5": {"name": "Claude Sonnet 4.5"}
                }}
            ]
        });
        let models = serde_json::from_value::<ProviderCatalog>(raw)
            .unwrap()
            .models();
        let refs: Vec<String> = models.iter().map(ModelInfo::reference).collect();
        assert_eq!(
            refs,
            ["anthropic/claude-sonnet-4-5", "opencode/claude-sonnet-4-5"]
        );
    }

    #[test]
    fn dispatches_part_updated_with_delta() {
        let raw = json!({
            "type": "message.part.updated",
            "properties": {
                "part": {
                    "id": "prt_1", "messageID": "msg_1", "sessionID": "ses_1",
                    "type": "text", "text": "Hello wor"
                },
                "delta": "ld"
            }
        });
        match dispatch_event(raw) {
            CodeEvent::PartUpdated { part, delta } => {
                assert_eq!(part.id, "prt_1");
                assert_eq!(part.kind, "text");
                assert_eq!(delta.as_deref(), Some("ld"));
            }
            other => panic!("wrong event: {other:?}"),
        }
    }

    /// The server expands a `text/plain` attachment into two text parts of
    /// its own — one of them the whole file — and flags them. A part that
    /// arrives without the flag is something somebody actually said.
    #[test]
    fn a_parts_synthetic_flag_survives_the_wire() {
        let part = |raw: Value| match dispatch_event(json!({
            "type": "message.part.updated",
            "properties": {"part": raw}
        })) {
            CodeEvent::PartUpdated { part, .. } => part,
            other => panic!("wrong event: {other:?}"),
        };
        assert!(
            part(json!({
                "id": "prt_2", "messageID": "msg_1", "sessionID": "ses_1",
                "type": "text", "text": "# notes", "synthetic": true
            }))
            .synthetic
        );
        assert!(
            !part(json!({
                "id": "prt_1", "messageID": "msg_1", "sessionID": "ses_1",
                "type": "text", "text": "look at this"
            }))
            .synthetic,
            "an ordinary part carries no flag at all"
        );
    }

    /// The message record is what tells the transcript a new turn has started
    /// and which session it belongs to. The parts that follow hang off it, so
    /// losing this event leaves them with nothing to attach to.
    #[test]
    fn dispatches_the_message_record_and_degrades_without_one() {
        match dispatch_event(json!({
            "type": "message.updated",
            "properties": {"info": {"id": "msg_1", "role": "assistant", "sessionID": "ses_1"}}
        })) {
            CodeEvent::MessageUpdated { info } => {
                assert_eq!(info.id, "msg_1");
                assert_eq!(info.role, "assistant");
                assert_eq!(info.session_id, "ses_1");
            }
            other => panic!("wrong event: {other:?}"),
        }
        // A record in a shape this client cannot read still announced that
        // something changed, so the event survives with an empty record rather
        // than turning into a different kind of event entirely.
        match dispatch_event(json!({"type": "message.updated", "properties": {"info": 7}})) {
            CodeEvent::MessageUpdated { info } => assert_eq!(info.id, ""),
            other => panic!("wrong event: {other:?}"),
        }
    }

    /// The id is the only way to answer an ask. One without it must not open a
    /// card the reader cannot dismiss and the server will never hear back on.
    #[test]
    fn a_permission_event_with_no_id_is_not_an_ask() {
        match dispatch_event(json!({
            "type": "permission.updated",
            "properties": {"sessionID": "ses_1", "title": "Run git push"}
        })) {
            CodeEvent::Unknown { tag, raw } => {
                assert_eq!(tag, "permission.updated");
                assert_eq!(
                    raw["title"],
                    json!("Run git push"),
                    "the payload is kept so the event can be diagnosed rather than vanishing"
                );
            }
            other => panic!("wrong event: {other:?}"),
        }
    }

    /// The reply event is what closes a card answered somewhere else — the
    /// desktop, a second phone, or the server timing the ask out. Two spellings
    /// of the same id are in the wild, and a card matched on neither is a card
    /// that never goes away.
    #[test]
    fn a_replied_permission_is_identified_by_either_spelling_of_its_id() {
        let id = |props: Value| match dispatch_event(
            json!({"type": "permission.replied", "properties": props}),
        ) {
            CodeEvent::PermissionReplied { id } => id,
            other => panic!("wrong event: {other:?}"),
        };
        assert_eq!(id(json!({"permissionID": "per_1"})), "per_1");
        assert_eq!(id(json!({"id": "per_2"})), "per_2");
        assert_eq!(
            id(json!({"sessionID": "ses_1"})),
            "",
            "a reply naming no ask closes no card, and must not close an arbitrary one"
        );
    }

    /// Frames end at a blank line and nowhere else. A buffer holding half a
    /// frame that gets drained anyway is a JSON document parsed without its
    /// beginning: the event is dropped and the token that arrived with it is
    /// never drawn.
    #[test]
    fn a_frame_boundary_is_only_a_blank_line() {
        assert_eq!(
            take_event_frame(&mut b"data: {}\n\ndata: {".to_vec(), false),
            Some(b"data: {}\n\n".to_vec())
        );
        assert_eq!(take_event_frame(&mut b"data: {}\n".to_vec(), false), None);
        assert_eq!(take_event_frame(&mut Vec::new(), false), None);
    }

    /// The stream carries frames that are not events: comments and bare
    /// `event:` lines keep the connection warm, and the heartbeat is a real
    /// event this client swallows rather than repainting the UI ten times a
    /// minute for.
    #[test]
    fn a_frame_carrying_nothing_to_act_on_is_not_an_event() {
        assert!(parse_sse_frame(b": keep-alive\n\n").is_none());
        assert!(parse_sse_frame(b"event: ping\n\n").is_none());
        assert!(
            parse_sse_frame(b"data: not json at all\n\n").is_none(),
            "a frame this client cannot parse is skipped, not guessed at"
        );
        assert!(
            parse_sse_frame(b"data: {\"type\":\"server.heartbeat\"}\n\n").is_none(),
            "a heartbeat delivered as an Unknown event would wake the caller every 10s"
        );
    }

    #[test]
    fn dispatches_global_envelope() {
        let raw = json!({
            "directory": "/chat/workspace",
            "payload": {"type": "session.idle", "properties": {"sessionID": "ses_9"}}
        });
        match dispatch_event(raw) {
            CodeEvent::SessionIdle { session_id } => assert_eq!(session_id, "ses_9"),
            other => panic!("wrong event: {other:?}"),
        }
    }

    #[test]
    fn dispatches_permission() {
        let raw = json!({
            "type": "permission.updated",
            "properties": {
                "id": "perm_1", "sessionID": "ses_1", "type": "bash",
                "title": "Run git push", "metadata": {"command": "git push"}
            }
        });
        match dispatch_event(raw) {
            CodeEvent::PermissionAsked(p) => {
                assert_eq!(p.id, "perm_1");
                assert_eq!(p.title, "Run git push");
            }
            other => panic!("wrong event: {other:?}"),
        }
    }

    #[test]
    fn sse_frame_parsing_joins_data_lines() {
        let frame =
            b"event: message\ndata: {\"type\":\"server.connected\",\ndata: \"properties\":{}}\n\n";
        match parse_sse_frame(frame) {
            Some(CodeEvent::Connected) => {}
            other => panic!("wrong parse: {other:?}"),
        }
    }

    #[test]
    fn unknown_events_are_preserved() {
        let raw = json!({"type": "todo.updated", "properties": {"x": 1}});
        match dispatch_event(raw) {
            CodeEvent::Unknown { tag, .. } => assert_eq!(tag, "todo.updated"),
            other => panic!("wrong event: {other:?}"),
        }
    }

    #[test]
    fn session_carries_its_model_and_effort() {
        let raw = json!({
            "id": "ses_1", "title": "t", "directory": "/chat/workspace",
            "version": "1.0.0", "projectID": "p", "slug": "s",
            "time": {"created": 1, "updated": 2},
            "model": {"id": "deepseek-v4", "providerID": "opencode", "variant": "high"}
        });
        let s: SessionMeta = serde_json::from_value(raw).unwrap();
        let model = s.model.unwrap_or_default();
        assert_eq!(model.reference().as_deref(), Some("opencode/deepseek-v4"));
        assert_eq!(model.effort(), Some("high"));
    }

    /// `default` is how `OpenCode` records "the turn asked for no variant", so
    /// it must not show up as a chosen effort tier.
    #[test]
    fn default_variant_is_not_an_effort() {
        let model = SessionModel {
            id: "minimax-m2.7".into(),
            provider_id: "opencode".into(),
            variant: Some("default".into()),
        };
        assert_eq!(model.effort(), None);
    }

    #[test]
    fn catalog_decodes_from_either_route() {
        let models = json!({
            "gpt-5.2": {
                "id": "gpt-5.2", "providerID": "openai", "name": "GPT-5.2",
                "limit": {"context": 400_000.0, "output": 128_000.0},
                "variants": {"high": {}, "low": {}, "none": {}, "xhigh": {}}
            },
            "minimax-m2.7": {
                "id": "minimax-m2.7", "providerID": "opencode", "name": "MiniMax M2.7",
                "limit": {"context": 204_800}
            }
        });
        for body in [
            json!({"providers": [{"id": "x", "models": models}], "default": {}}),
            json!({"all": [{"id": "x", "models": models}], "default": {}, "connected": []}),
        ] {
            let catalog: ProviderCatalog = serde_json::from_value(body).unwrap();
            let all = catalog.models();
            assert_eq!(all.len(), 2);
            let gpt = all.iter().find(|m| m.id == "gpt-5.2").unwrap();
            assert_eq!(gpt.reference(), "openai/gpt-5.2");
            assert_eq!(gpt.limit.context_tokens(), Some(400_000));
            // Weakest first, not the alphabetical order the map decoded into.
            assert_eq!(gpt.efforts(), ["none", "low", "high", "xhigh"]);

            let mini = all.iter().find(|m| m.id == "minimax-m2.7").unwrap();
            assert!(mini.efforts().is_empty());
            assert_eq!(mini.limit.context_tokens(), Some(204_800));
        }
    }

    #[test]
    fn a_model_with_no_declared_window_reports_none() {
        assert_eq!(ModelLimit::default().context_tokens(), None);
    }

    /// `GET /agent` as the SDK types describe it, decoded down to the four
    /// fields the picker needs.
    #[test]
    fn an_agent_decodes_with_its_description_and_mode() {
        let raw = json!({
            "name": "plan",
            "description": "Read-only analysis. Cannot edit files.",
            "mode": "primary",
            "builtIn": true,
            "permission": {"edit": "deny", "bash": {"*": "ask"}},
            "tools": {"write": false},
            "options": {},
            "temperature": 0.2
        });
        let agent: Agent = serde_json::from_value(raw).unwrap();
        assert_eq!(agent.name, "plan");
        assert_eq!(
            agent.description.as_deref(),
            Some("Read-only analysis. Cannot edit files.")
        );
        assert_eq!(agent.mode, AgentMode::Primary);
        assert!(agent.built_in);
        assert!(agent.is_primary());
    }

    /// A subagent is invoked by another agent, never chosen by a person, so
    /// it must not be offered as something a chat can run on.
    #[test]
    fn a_subagent_is_not_selectable_but_all_is() {
        let subagent: Agent = serde_json::from_value(json!({
            "name": "reviewer", "mode": "subagent", "builtIn": false
        }))
        .unwrap();
        assert!(!subagent.is_primary());

        let both: Agent =
            serde_json::from_value(json!({"name": "general", "mode": "all"})).unwrap();
        assert!(both.is_primary());
    }

    /// A mode this client has not heard of, or none at all, still names an
    /// agent a person can pick — guessing "subagent" would make one word of
    /// server vocabulary empty the whole picker.
    #[test]
    fn an_unknown_mode_is_still_selectable() {
        for raw in [
            json!({"name": "build"}),
            json!({"name": "build", "mode": null}),
            json!({"name": "build", "mode": "supervisor"}),
        ] {
            let agent: Agent = serde_json::from_value(raw).unwrap();
            assert_eq!(agent.mode, AgentMode::All);
            assert!(agent.is_primary());
        }
    }

    fn agents(rows: &[(&str, &str)]) -> Vec<Agent> {
        rows.iter()
            .map(|(name, mode)| {
                serde_json::from_value(json!({"name": name, "mode": mode})).unwrap()
            })
            .collect()
    }

    /// A pick outranks the server's own default, and an empty string is not a
    /// pick — a server that sends `"agent": ""` has said nothing.
    #[test]
    fn a_pick_outranks_the_servers_own_default() {
        let list = agents(&[("build", "primary"), ("plan", "primary")]);
        assert_eq!(resolve_agent(Some("plan"), &list), Some("plan"));
        assert_eq!(resolve_agent(Some(""), &list), Some("build"));
        assert_eq!(resolve_agent(None, &list), Some("build"));
    }

    /// `build` wins wherever it sits, not just at the front: `GET /agent`
    /// marks nothing as the default, so position must not stand in for one.
    #[test]
    fn the_default_agent_is_found_wherever_it_sits() {
        let list = agents(&[
            ("plan", "primary"),
            ("accept-edits", "all"),
            ("build", "primary"),
        ]);
        assert_eq!(resolve_agent(None, &list), Some(DEFAULT_AGENT));
    }

    /// With no `build`, the first agent that may hold a session wins — and a
    /// subagent never does, whatever order it arrives in.
    #[test]
    fn a_server_without_build_falls_to_its_first_primary() {
        let list = agents(&[
            ("general", "subagent"),
            ("plan", "primary"),
            ("review", "primary"),
        ]);
        assert_eq!(resolve_agent(None, &list), Some("plan"));
    }

    /// Nothing selectable resolves to nothing: a chip must not name an agent
    /// the server would refuse the turn for.
    #[test]
    fn nothing_selectable_resolves_to_nothing() {
        assert_eq!(resolve_agent(None, &[]), None);
        assert_eq!(
            resolve_agent(None, &agents(&[("general", "subagent")])),
            None
        );
    }

    /// The session record reports the agent its last turn ran as, beside the
    /// model. An empty or absent one is not an answer.
    #[test]
    fn a_session_record_reports_the_agent_it_last_ran() {
        let with: SessionMeta =
            serde_json::from_value(json!({"id": "ses_1", "agent": "plan"})).unwrap();
        assert_eq!(with.agent(), Some("plan"));
        let blank: SessionMeta =
            serde_json::from_value(json!({"id": "ses_1", "agent": ""})).unwrap();
        assert_eq!(blank.agent(), None);
        let absent: SessionMeta = serde_json::from_value(json!({"id": "ses_1"})).unwrap();
        assert_eq!(absent.agent(), None);
    }

    /// The chat's resolved config names the model it really runs — and only a
    /// non-empty string is a name.
    #[test]
    fn a_resolved_config_names_the_model_or_nothing() {
        assert_eq!(
            config_model(&json!({"model": "opencode/deepseek-v4-flash"})),
            Some("opencode/deepseek-v4-flash".to_owned())
        );
        assert_eq!(config_model(&json!({})), None);
        assert_eq!(config_model(&json!({"model": ""})), None);
        assert_eq!(config_model(&json!({"model": "  "})), None);
        assert_eq!(config_model(&json!({"model": 42})), None);
    }

    /// The manager's answer, default first and marked, decoded as the picker
    /// needs it. `default` is a Rust keyword on both levels of this payload.
    #[test]
    fn a_branch_list_decodes_with_its_default_marked() {
        let raw = json!({
            "repo": "personal-ai-setup",
            "slug": "PhillipChaffee/personal-ai-setup",
            "default": "main",
            "truncated": false,
            "branches": [
                {"name": "main", "default": true},
                {"name": "claude/budget-note-fix", "default": false}
            ]
        });
        let list: RepoBranches = serde_json::from_value(raw).unwrap();
        assert_eq!(list.default_name(), Some("main"));
        assert_eq!(list.names(), ["main", "claude/budget-note-fix"]);
        assert!(!list.truncated);
    }

    /// A manager that could not read the default still answers with a usable
    /// list — losing the label must not read as losing the branches.
    #[test]
    fn a_branch_list_without_a_default_is_still_a_list() {
        let list: RepoBranches = serde_json::from_value(json!({
            "default": "",
            "branches": [{"name": "main", "default": false}]
        }))
        .unwrap();
        assert_eq!(list.default_name(), None);
        assert_eq!(list.names(), ["main"]);
    }

    /// A repo name goes in a URL path. It comes from the owner's own
    /// allowlist, so it is trusted — but not necessarily URL-safe.
    #[test]
    fn a_repo_name_is_encoded_into_its_path() {
        assert_eq!(urlencode("personal-ai-setup"), "personal-ai-setup");
        assert_eq!(
            urlencode("base-image-with-debugger"),
            "base-image-with-debugger"
        );
        assert_eq!(urlencode("a b"), "a%20b");
        assert_eq!(urlencode("a/b"), "a%2Fb");
    }

    /// The turn carries the agent beside the model and the tier, as a bare
    /// name at the top level of the body.
    #[test]
    fn the_prompt_body_carries_model_tier_and_agent() {
        let body = prompt_body(
            &[PromptPart::text("ship it")],
            ModelRef::parse(Some("opencode/claude-sonnet-4-5"))
                .unwrap()
                .as_ref(),
            Some("high"),
            Some("plan"),
        );
        assert_eq!(
            body["model"],
            json!({"providerID": "opencode", "modelID": "claude-sonnet-4-5"})
        );
        assert_eq!(body["variant"], json!("high"));
        assert_eq!(body["agent"], json!("plan"));
        assert_eq!(body["parts"][0]["text"], json!("ship it"));
    }

    /// Nothing chosen means nothing sent: the session keeps what it has.
    #[test]
    fn an_unchosen_field_is_left_out_of_the_body() {
        let body = prompt_body(&[PromptPart::text("hello")], None, None, None);
        assert!(body.get("model").is_none());
        assert!(body.get("variant").is_none());
        assert!(body.get("agent").is_none());

        // Empty is not a choice either — it would name an agent called "".
        assert!(ModelRef::parse(Some("no-slash")).is_err());
        let blank = prompt_body(&[PromptPart::text("hello")], None, Some(""), Some(""));
        assert!(blank.get("model").is_none());
        assert!(blank.get("variant").is_none());
        assert!(blank.get("agent").is_none());
    }

    // ---------------------------------------------------------- pull requests

    fn pull(extra: &Value) -> PullRequest {
        let mut raw = json!({
            "number": 12,
            "title": "Tighten the README quickstart",
            "state": "open",
            "draft": false,
            "mergeable": true,
            "checks": "passing",
            "url": "https://github.com/me/notes/pull/12",
            "head": "agent/notes-9f2c1a",
            "base": "main",
            "created_at": "2026-08-24T09:12:31Z",
            "updated_at": "2026-08-24T10:02:04Z"
        });
        if let (Some(base), Some(extra)) = (raw.as_object_mut(), extra.as_object()) {
            for (k, v) in extra {
                base.insert(k.clone(), v.clone());
            }
        }
        serde_json::from_value(raw).unwrap()
    }

    #[test]
    fn a_pull_decodes_every_field_of_the_contract() {
        let list = parse_pulls(&json!({"pulls": [{
            "number": 12,
            "title": "Tighten the README quickstart",
            "state": "merged",
            "draft": false,
            "mergeable": null,
            "checks": "none",
            "url": "https://github.com/me/notes/pull/12",
            "head": "agent/notes-9f2c1a",
            "base": "main",
            "created_at": "2026-08-24T09:12:31Z",
            "updated_at": "2026-08-24T10:02:04Z"
        }]}));
        let [only] = list.as_slice() else {
            panic!("expected one pull, got {list:?}")
        };
        assert_eq!(only.number, 12);
        assert_eq!(only.state, PullState::Merged);
        assert_eq!(only.checks, Checks::None);
        assert_eq!(only.mergeable, None);
        assert_eq!(only.head, "agent/notes-9f2c1a");
        assert_eq!(only.base, "main");
        // The four size counts are the detail form's, and this fixture is the
        // shape a manager whose detail call raised sends: absent.
        assert_eq!(only.commits, None);
        assert_eq!(only.additions, None);
        assert_eq!(only.deletions, None);
        assert_eq!(only.changed_files, None);
        assert_eq!(only.diffstat(), None);
    }

    /// The four numbers off GitHub's detail form, and the distinction the
    /// whole decode exists for: **a measured zero is not an absent field.**
    ///
    /// `deletions: 0` says the branch removed nothing and is a fact; a missing
    /// `deletions` says nobody looked. A `#[serde(default)] u32` would collapse
    /// those two into the same `0`, and a screen reading it could not tell a
    /// pure-addition pull request from an unmeasured one.
    #[test]
    fn the_size_counts_tell_a_measured_zero_apart_from_an_absent_field() {
        let sized = pull(&json!({
            "commits": 4, "additions": 77, "deletions": 0, "changed_files": 3
        }));
        assert_eq!(sized.commits, Some(4));
        assert_eq!(sized.additions, Some(77));
        assert_eq!(sized.deletions, Some(0));
        assert_eq!(sized.changed_files, Some(3));
        assert_eq!(sized.diffstat(), Some((77, 0)));

        let unmeasured = pull(&json!({}));
        assert_eq!(unmeasured.deletions, None);
        assert_ne!(
            unmeasured.deletions, sized.deletions,
            "\"nobody measured\" and \"measured zero\" must not be one value"
        );
    }

    /// Half a diffstat is not half an answer. `+77` printed with nothing
    /// beside it reads as `−0`, which is a claim about deletions that no
    /// server made — so the pair arrives whole or not at all.
    #[test]
    fn half_a_diffstat_is_no_diffstat() {
        assert_eq!(pull(&json!({"additions": 77})).diffstat(), None);
        assert_eq!(pull(&json!({"deletions": 33})).diffstat(), None);
        assert_eq!(
            pull(&json!({"additions": 77, "deletions": 33})).diffstat(),
            Some((77, 33))
        );
    }

    /// A state or a check summary this client has not heard of must not read
    /// as "open" or "passing": between them those two decide whether the app
    /// offers to merge.
    #[test]
    fn words_this_client_does_not_know_read_as_unknown() {
        let odd = pull(&json!({"state": "locked", "checks": "flaky"}));
        assert_eq!(odd.state, PullState::Unknown);
        assert_eq!(odd.checks, Checks::Unknown);
        assert!(!odd.is_mergeable());
    }

    /// A garbled entry loses itself, not the rest of the list.
    #[test]
    fn one_bad_entry_does_not_take_the_list_with_it() {
        let list = parse_pulls(&json!({"pulls": [
            {"number": "twelve"},
            {"number": 13, "state": "open", "url": "https://example.invalid/13"}
        ]}));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].number, 13);
    }

    #[test]
    fn a_body_without_a_pulls_array_is_no_pulls() {
        assert!(parse_pulls(&json!({"error": "unknown chat"})).is_empty());
        assert!(parse_pulls(&Value::Null).is_empty());
    }

    /// The plane's aggregate is a MAP, and its three answers are three
    /// different claims: a list, an empty list, and no key at all.
    ///
    /// An empty list is the manager saying "nothing is open" and is a
    /// measurement. A missing key is a chat it could not answer for — named in
    /// `unreachable` or `no_remote` — and it must not become an empty list on
    /// the way in, because the caller merges and an empty list would overwrite
    /// a good answer with "no pull requests".
    #[test]
    fn the_plane_aggregate_keeps_an_empty_list_apart_from_an_absent_chat() {
        let by_chat = parse_pulls_by_chat(&json!({
            "pulls": {
                "notes-1": [{"number": 13, "state": "open"}],
                "notes-2": [],
            },
            "as_of": 1_756_000_000.0,
            "unreachable": ["notes-3"],
            "no_remote": ["_probe-1"],
        }));
        assert_eq!(by_chat.len(), 2);
        assert_eq!(by_chat["notes-1"].len(), 1);
        assert_eq!(by_chat["notes-1"][0].number, 13);
        assert!(by_chat["notes-2"].is_empty(), "asked, and none are open");
        assert!(
            !by_chat.contains_key("notes-3"),
            "a chat GitHub would not answer for must not arrive as an empty \
             list, which reads as \"this branch has no pull request\""
        );
        assert!(!by_chat.contains_key("_probe-1"));
    }

    /// One chat's bad entry loses that entry; one chat's bad list loses that
    /// chat; a body with no map at all loses everything and costs the caller
    /// nothing, because it merges.
    #[test]
    fn a_garbled_aggregate_degrades_one_key_at_a_time() {
        let by_chat = parse_pulls_by_chat(&json!({"pulls": {
            "notes-1": [{"number": "twelve"}, {"number": 13}],
            "notes-2": "not a list",
        }}));
        assert_eq!(by_chat["notes-1"].len(), 1);
        assert!(!by_chat.contains_key("notes-2"));

        assert!(parse_pulls_by_chat(&json!({"pulls": []})).is_empty());
        assert!(parse_pulls_by_chat(&json!({"error": "no such route"})).is_empty());
        assert!(parse_pulls_by_chat(&Value::Null).is_empty());
    }

    fn meta(stat: &Value) -> ChatMeta {
        let mut raw = json!({"id": "notes-9f2c1a", "repo": "notes", "status": "stopped"});
        if !stat.is_null() {
            raw["stat"] = stat.clone();
        }
        serde_json::from_value(raw).unwrap()
    }

    /// The tree's own size, and the one distinction the decode exists for:
    /// **an absent stat is not a measured zero.**
    ///
    /// A branch that was never pushed 404s the compare and arrives with no
    /// `stat` at all, which is the dominant steady state for a sleeping fleet;
    /// a branch identical to its base arrives with every count at `0`, which is
    /// a measurement. A `#[serde(default)] u32` would make those one answer.
    #[test]
    fn a_tree_that_was_never_measured_is_not_a_tree_that_changed_nothing() {
        let never_pushed = meta(&Value::Null);
        assert_eq!(never_pushed.stat, None);

        let identical = meta(&json!({
            "ahead": 0, "behind": 0, "commits": 0, "files": 0,
            "additions": 0, "deletions": 0, "truncated": false
        }));
        let identical = identical.stat.unwrap();
        assert_eq!(identical.ahead, Some(0));
        assert_eq!(identical.diffstat(), Some((0, 0)));
        assert_eq!(
            identical.total_diffstat(),
            Some((0, 0)),
            "`status: identical` is the one real all-zero compare, and it is a \
             number a total may add"
        );
    }

    /// Every field of the block the manager splices onto a chat.
    #[test]
    fn a_tree_stat_decodes_every_field_of_the_contract() {
        let stat = meta(&json!({
            "ahead": 3, "behind": 7, "commits": 3, "files": 2,
            "additions": 23, "deletions": 2, "truncated": false
        }))
        .stat
        .unwrap();
        assert_eq!(stat.ahead, Some(3));
        assert_eq!(stat.behind, Some(7));
        assert_eq!(
            stat.commits, stat.ahead,
            "the manager sends `ahead_by` for both"
        );
        assert_eq!(stat.files, Some(2));
        assert_eq!(stat.diffstat(), Some((23, 2)));
        assert!(!stat.truncated);
    }

    /// Half a diffstat is no diffstat here either, and a manager that sent one
    /// count without the other is the only wire that can produce it — which is
    /// why the per-field `Option` exists rather than a whole-block one.
    #[test]
    fn half_a_tree_diffstat_is_no_diffstat() {
        assert_eq!(
            meta(&json!({"additions": 77})).stat.unwrap().diffstat(),
            None
        );
        assert_eq!(
            meta(&json!({"deletions": 33})).stat.unwrap().diffstat(),
            None
        );
    }

    /// **A truncated stat may be drawn and may not be totalled.**
    ///
    /// GitHub stops listing files at 300, so past the cap the three sums are
    /// lower bounds while the three commit counts stay exact. One tree's row
    /// can say so; a sum across trees cannot, because the reader would have no
    /// way to tell a total of four trees from a lower bound on one of them.
    #[test]
    fn a_truncated_measurement_is_a_size_but_never_a_total() {
        let cut = meta(&json!({
            "ahead": 9, "behind": 1, "commits": 9, "files": 300,
            "additions": 12_040, "deletions": 8_113, "truncated": true
        }))
        .stat
        .unwrap();
        assert!(cut.truncated);
        assert_eq!(
            cut.ahead,
            Some(9),
            "the commit counts stay exact past the cap"
        );
        assert_eq!(cut.diffstat(), Some((12_040, 8_113)));
        assert_eq!(
            cut.total_diffstat(),
            None,
            "a lower bound inside a sum is a number with no name"
        );
    }

    /// The merge gate, case by case. Everything here is a state GitHub really
    /// reports, and each one of them is a reason not to offer the button.
    #[test]
    fn merging_is_offered_only_when_github_says_it_can_merge() {
        assert!(pull(&json!({})).is_mergeable());
        // Checks that have not answered yet are not a refusal.
        assert!(pull(&json!({"checks": "pending"})).is_mergeable());
        assert!(pull(&json!({"checks": "none"})).is_mergeable());

        assert!(!pull(&json!({"checks": "failing"})).is_mergeable());
        assert!(!pull(&json!({"draft": true})).is_mergeable());
        assert!(!pull(&json!({"mergeable": false})).is_mergeable());
        // Still being computed: a wait, not a yes.
        assert!(!pull(&json!({"mergeable": null})).is_mergeable());
        assert!(!pull(&json!({"state": "merged"})).is_mergeable());
        assert!(!pull(&json!({"state": "closed"})).is_mergeable());
    }

    #[test]
    fn a_merge_answer_carries_the_refreshed_row() {
        let outcome: MergeOutcome = serde_json::from_value(json!({
            "merged": true,
            "sha": "9f2c1ad",
            "pull": {"number": 12, "state": "merged", "mergeable": false}
        }))
        .unwrap();
        assert!(outcome.merged);
        assert_eq!(outcome.sha, "9f2c1ad");
        assert_eq!(outcome.pull.unwrap().state, PullState::Merged);
    }

    /// A manager that answers the merge without echoing the row must not make
    /// a merge that happened look like a failure.
    #[test]
    fn a_merge_answer_without_a_row_still_decodes() {
        let outcome: MergeOutcome =
            serde_json::from_value(json!({"merged": true, "sha": "9f2c1ad"})).unwrap();
        assert!(outcome.merged);
        assert_eq!(outcome.pull, None);
    }

    /// What the user is shown when the manager refuses. The status code and
    /// the JSON it arrived in are not part of the sentence.
    #[test]
    fn a_refusal_is_shown_as_the_servers_own_sentence() {
        let refused = CodeError::Status {
            status: 409,
            body: r##"{"error": "#12 conflicts with main — it needs a rebase."}"##.to_owned(),
        };
        assert_eq!(
            refused.message(),
            "#12 conflicts with main — it needs a rebase."
        );

        let github = CodeError::Status {
            status: 422,
            body: r#"{"error": "At least 1 approving review is required."}"#.to_owned(),
        };
        assert_eq!(github.message(), "At least 1 approving review is required.");
    }

    /// A body that is not the manager's error shape — an HTML 502 from the
    /// gateway, or nothing at all — still has to say something.
    #[test]
    fn an_answer_with_no_sentence_falls_back_to_the_status() {
        for body in ["", "<html>502 Bad Gateway</html>", r#"{"error": "  "}"#] {
            let e = CodeError::Status {
                status: 502,
                body: body.to_owned(),
            };
            assert_eq!(e.message(), "server said 502");
        }
        assert_eq!(CodeError::Other("no route".into()).message(), "no route");
    }

    /// The prompt body is the one place this client writes `OpenCode`'s own
    /// schema rather than reading it, so the shape is pinned against
    /// `TextPartInput | FilePartInput` verbatim.
    #[test]
    fn prompt_parts_serialize_to_the_sdk_shapes() {
        let parts = vec![
            PromptPart::text("what changed here"),
            PromptPart::file("image/jpeg", "IMG_0042.jpg", "QUJD"),
            PromptPart::text_file("notes.md", "QUJD"),
        ];
        assert_eq!(
            serde_json::to_value(&parts).unwrap(),
            json!([
                {"type": "text", "text": "what changed here"},
                {"type": "file", "mime": "image/jpeg", "filename": "IMG_0042.jpg",
                 "url": "data:image/jpeg;base64,QUJD"},
                // Declared text/plain whatever the file is called: that is the
                // one mime the server decodes and inlines.
                {"type": "file", "mime": "text/plain", "filename": "notes.md",
                 "url": "data:text/plain;base64,QUJD"},
            ])
        );
    }

    /// History gives an attachment back as a file part, and the transcript
    /// wants its bytes — but only from a `data:` URL. A `file:` URL names a
    /// path inside the container, which this device cannot read.
    #[test]
    fn only_a_data_url_yields_bytes_to_the_transcript() {
        let part = |url: &str| Part {
            url: Some(url.to_owned()),
            ..Part::default()
        };
        assert_eq!(
            part("data:image/png;base64,QUJD").data_url_base64(),
            Some("QUJD")
        );
        assert_eq!(part("file:///chat/workspace/a.png").data_url_base64(), None);
        assert_eq!(part("data:text/plain,hello").data_url_base64(), None);
        assert_eq!(Part::default().data_url_base64(), None);
    }

    /// A file part decodes out of the same `message.part.updated` envelope
    /// every other part arrives in, so the fold has something to work with.
    #[test]
    fn dispatches_a_file_part() {
        let raw = json!({
            "type": "message.part.updated",
            "properties": {"part": {
                "id": "prt_2", "messageID": "msg_1", "sessionID": "ses_1",
                "type": "file", "mime": "image/jpeg", "filename": "IMG_0042.jpg",
                "url": "data:image/jpeg;base64,QUJD"
            }}
        });
        match dispatch_event(raw) {
            CodeEvent::PartUpdated { part, .. } => {
                assert_eq!(part.kind, "file");
                assert_eq!(part.mime.as_deref(), Some("image/jpeg"));
                assert_eq!(part.filename.as_deref(), Some("IMG_0042.jpg"));
                assert_eq!(part.data_url_base64(), Some("QUJD"));
            }
            other => panic!("wrong event: {other:?}"),
        }
    }

    /// The aggregate's contract, verbatim: a chat's own permission payload
    /// with `chatId` spliced in beside it. Both halves have to survive the
    /// flatten, because an ask without its chat cannot be answered and a
    /// chat without its ask is nothing to show.
    #[test]
    fn an_aggregate_entry_carries_both_its_chat_and_its_ask() {
        let raw = json!({
            "permissions": [{
                "chatId": "chat_a1",
                "id": "per_1",
                "sessionID": "ses_1",
                "type": "bash",
                "title": "Run git push",
                "metadata": {"command": "git push"}
            }],
            "unreachable": ["chat_b2"]
        });
        let report: PermissionReport = serde_json::from_value(raw).unwrap();
        assert_eq!(report.permissions.len(), 1);
        let ask = &report.permissions[0];
        assert_eq!(ask.chat_id, "chat_a1");
        assert_eq!(ask.permission.id, "per_1");
        assert_eq!(ask.permission.session_id, "ses_1");
        assert_eq!(ask.permission.kind, "bash");
        assert_eq!(ask.permission.title, "Run git push");
        assert_eq!(
            ask.permission
                .metadata
                .get("command")
                .and_then(Value::as_str),
            Some("git push")
        );
        assert_eq!(report.unreachable, ["chat_b2"]);
    }

    /// "Nothing is waiting on you" is the common answer and must not need the
    /// optional half of the contract to be spelled out.
    #[test]
    fn an_empty_aggregate_needs_no_optional_keys() {
        let report: PermissionReport = serde_json::from_value(json!({"permissions": []})).unwrap();
        assert!(report.permissions.is_empty());
        assert!(report.unreachable.is_empty());
    }

    /// The contracted shape survives the strict decode, both halves of it.
    #[test]
    fn the_contracted_aggregate_decodes() {
        let report = CodeClient::decode_permission_report(json!({
            "permissions": [{
                "chatId": "chat_a1", "id": "per_1", "sessionID": "ses_1",
                "type": "bash", "title": "Run git push", "metadata": {}
            }],
            "unreachable": ["chat_b2"]
        }))
        .unwrap();
        assert_eq!(report.permissions.len(), 1);
        assert_eq!(report.unreachable, ["chat_b2"]);
    }

    /// A 2xx whose shape this client cannot read is not an answer, and above
    /// all it is not "nothing is waiting on you anywhere" — that reading is
    /// what clears every card on the list, which is the failure the aggregate
    /// was built to remove rather than to cause.
    #[test]
    fn a_body_the_client_cannot_read_is_an_error_rather_than_an_empty_report() {
        for body in [
            // A manager that serialised Python's None for "none pending".
            json!({"permissions": null}),
            json!(null),
            // A map keyed by chat where the flat list was contracted.
            json!({"permissions": {"chat_a": []}}),
            // The bare-array shapes: serde would read the empty one as a
            // struct with every field defaulted.
            json!([]),
            json!([{"chatId": "chat_a", "id": "per_1"}]),
            // An auth or captive-portal page served with a 200 through the
            // tailnet front door.
            json!("<html>sign in</html>"),
        ] {
            assert!(
                CodeClient::decode_permission_report(body.clone()).is_err(),
                "{body} must not read as an empty report"
            );
        }
    }

    /// A manager that grows a field must not take the aggregate down with it:
    /// unknown keys are ignored, at both levels.
    #[test]
    fn an_aggregate_tolerates_fields_it_has_not_heard_of() {
        let raw = json!({
            "permissions": [{
                "chatId": "chat_a1", "id": "per_1", "sessionID": "ses_1",
                "type": "bash", "title": "Run git push", "metadata": {},
                "askedAt": 1_756_000_000.0
            }],
            "unreachable": [],
            "scannedAt": 1_756_000_001.0
        });
        let report: PermissionReport = serde_json::from_value(raw).unwrap();
        assert_eq!(report.permissions.len(), 1);
        assert_eq!(report.permissions[0].chat_id, "chat_a1");
    }
}

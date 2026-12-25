//! Protocol records and their wire representations.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{require_id, CodeError};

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
/// property [`crate::CodeClient::diff`] cannot have: the diff is proxied to the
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

const fn diffstat(added: Option<u32>, removed: Option<u32>) -> Option<(u32, u32)> {
    match (added, removed) {
        (Some(plus), Some(minus)) => Some((plus, minus)),
        _ => None,
    }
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
        diffstat(self.additions, self.deletions)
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
        diffstat(self.additions, self.deletions)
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

/// A pending permission ask from a chat's `OpenCode` server. Answer with
/// [`crate::CodeClient::reply_permission`] using `once` / `always` / `reject`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CodePermission {
    /// The ask's id — what an answer is addressed by. It is also the ask's
    /// existence test: an event payload without one is kept only as
    /// [`crate::CodeEvent::Unknown`], never surfaced as an ask.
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
    pub(super) fn validate_target(&self) -> Result<(), CodeError> {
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
/// asking it would wake it (see [`crate::CodeClient::pending_permissions`]).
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

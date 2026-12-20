//! Skills: `_goose/unstable/sources/list`, read-only.
//!
//! goose has no `skills/*` namespace. Skills are one kind of *source* —
//! `crates/goose/src/skills/mod.rs` says so in its module doc, and points at
//! `crate::sources` for the user-facing CRUD because that generalises across
//! recipes, subrecipes, agents and projects too. So the method this file
//! wraps is the generic one, narrowed by a `type` in the request.
//!
//! # Why only `list`
//!
//! `sources/create`, `/update`, `/delete`, `/export` and `/import` all exist
//! on the wire and none of them is wrapped here. That is settled by the
//! reference client, not by taste: goose Desktop's own "Add Skill" button
//! ships `hidden` with `title="Coming soon"`
//! (`ui/desktop/src/components/skills/SkillsView.tsx`), and a phone that
//! authored skills would put a secondary client ahead of the primary one.
//! Delete is cut for a second reason — [`SourceEntry::is_editable`] is false
//! for every built-in and for anything the server marked read-only, which is
//! a large share of a real list, so the control would be dead half the time
//! it was on screen.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::LIST_TIMEOUT;
use crate::client::AcpClient;
use crate::error::AcpError;

/// The one method this feature uses. Both skill kinds come through it.
const SOURCES_LIST: &str = "_goose/unstable/sources/list";

/// The kinds of source goose discovers.
///
/// The wire spellings are *not* uniform: `builtinSkill` is camelCase and the
/// other five are single lowercase words. goose gets that from a blanket
/// `rename_all = "camelCase"` on an enum whose other variants happen to be
/// one word each — which is exactly the kind of accident this module's
/// no-`rename_all` rule exists to make visible, so every variant names its
/// own wire string here.
///
/// Closed on purpose. goose's schema declares a closed enum, and this crate
/// only ever *asks* for `skill` and `builtinSkill`, so a variant a future
/// goose adds cannot appear in a response to a request made here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SourceType {
    /// A skill a user keeps on disk: a directory holding a `SKILL.md`, in
    /// the user's global or a project's sources directory.
    #[serde(rename = "skill")]
    Skill,
    /// A skill goose ships as data rather than reads from disk, served at
    /// a synthetic `builtin://skills/<name>` path.
    #[serde(rename = "builtinSkill")]
    BuiltinSkill,
    /// A recipe — the saved, parameterised YAML prompt goose keeps in its
    /// recipe directories.
    #[serde(rename = "recipe")]
    Recipe,
    /// A sub-recipe, the nested kind a recipe body lists under
    /// `sub_recipes`.
    #[serde(rename = "subrecipe")]
    Subrecipe,
    /// An agent the server keeps as a source.
    #[serde(rename = "agent")]
    Agent,
    /// A project the server keeps as a source.
    #[serde(rename = "project")]
    Project,
}

impl SourceType {
    /// The wire string for this variant.
    ///
    /// Exists so a request can be built with `json!` instead of a fallible
    /// `serde_json::to_value`, and so the spellings sit in one place a
    /// reviewer can diff against `crates/goose/acp-schema.json`. A test holds
    /// it to what serde does.
    #[must_use]
    pub const fn wire(self) -> &'static str {
        match self {
            Self::Skill => "skill",
            Self::BuiltinSkill => "builtinSkill",
            Self::Recipe => "recipe",
            Self::Subrecipe => "subrecipe",
            Self::Agent => "agent",
            Self::Project => "project",
        }
    }
}

/// One source goose found on disk, or one it ships.
///
/// Mixed casing, so per the module rule: `supportingFiles` carries its own
/// rename and its neighbours — all single lowercase words — carry none.
/// `type` is renamed only because it is a Rust keyword.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceEntry {
    /// The kind of source this is. The wire key is `type`, a Rust keyword.
    #[serde(rename = "type")]
    pub source_type: SourceType,
    /// The source's name. Not unique across scopes: a project skill and a
    /// global one are different entries, and the sort breaks the tie on
    /// [`SourceEntry::path`].
    pub name: String,
    /// What the source says it does, in its author's prose; free text on
    /// the wire.
    pub description: String,
    /// The body of `SKILL.md`, frontmatter included.
    pub content: String,
    /// Stable identity: the directory holding `SKILL.md` for a filesystem
    /// skill, and a synthetic `builtin://skills/<name>` for a built-in.
    pub path: String,
    /// True in the user's global sources directory, false inside a project.
    pub global: bool,
    /// The server's own read-only marking. Do not read it alone — see
    /// [`SourceEntry::is_editable`], which built-ins lie about.
    pub writable: Option<bool>,
    /// Absolute paths of files living beside the skill. Only skills populate
    /// it, and it is the one camelCase field on this type.
    #[serde(rename = "supportingFiles")]
    pub supporting_files: Option<Vec<String>>,
    /// Type-specific frontmatter metadata. Free-form by declaration — the
    /// schema is an open object with no named members — so modelling it would
    /// be inventing a shape goose does not promise.
    pub properties: Option<Value>,
    /// Serde catch-all: keys the server sent on the entry that this struct
    /// does not model land here and survive a round trip.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl SourceEntry {
    /// Where this skill comes from, in the words the screen uses.
    ///
    /// The backend spells this as an enum variant plus a bare bool, neither
    /// of which is English: `builtinSkill` is a wire token and `global: false`
    /// is a double negative about a project. Mapping happens here, in the
    /// crate that knows the protocol, so no screen ever has to.
    #[must_use]
    pub const fn scope_label(&self) -> &'static str {
        match self.source_type {
            SourceType::BuiltinSkill => "Built in",
            _ if self.global => "Global",
            _ => "This project",
        }
    }

    /// Whether goose would accept an edit to this source.
    ///
    /// Checks the type *before* the flag, because the flag is wrong for
    /// built-ins: `builtin_skill_entry` in `crates/goose/src/sources.rs`
    /// rewrites the type and the path but leaves `writable` at the `true` its
    /// parser set, so a built-in arrives claiming to be editable while every
    /// mutating method rejects it.
    #[must_use]
    pub const fn is_editable(&self) -> bool {
        match self.source_type {
            SourceType::BuiltinSkill => false,
            // `writable` is absent on a server old enough to predate it, and
            // the schema's default there is false — the cautious reading, and
            // the one that matches "only offer controls that do something".
            _ => matches!(self.writable, Some(true)),
        }
    }

    /// How many files ship alongside the skill.
    #[must_use]
    pub fn supporting_file_count(&self) -> usize {
        self.supporting_files.as_ref().map_or(0, Vec::len)
    }
}

/// The `sources/list` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListSourcesResponse {
    /// The entries the server returned for the requested kind, in the
    /// order it sent them. [`AcpClient::skills_list`] does the merging and
    /// sorting; this reply is one raw request's answer.
    pub sources: Vec<SourceEntry>,
    /// Serde catch-all: reply keys this struct does not model land here and
    /// survive a round trip; a round-trip test plants a `nextCursor` among
    /// them to prove it.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Build the request body for one `sources/list` call.
///
/// Split out from the call so the casing — `projectDir`,
/// `includeProjectSources` — is checkable without a socket.
fn list_params(
    source_type: SourceType,
    project_dir: Option<&str>,
    include_project_sources: bool,
) -> Value {
    json!({
        "type": source_type.wire(),
        "projectDir": project_dir,
        "includeProjectSources": include_project_sources,
    })
}

/// Order a merged list the way goose Desktop orders it: by name, ignoring
/// case, and by path where two skills share a name — which they can, since a
/// project skill and a global one are different entries.
fn sort_entries(entries: &mut [SourceEntry]) {
    entries.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.path.clone()));
}

impl AcpClient {
    /// List sources of a single type.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] if the server has no `sources/list`;
    /// otherwise as [`AcpClient::request_with_timeout`].
    pub async fn sources_list(
        &self,
        source_type: SourceType,
        project_dir: Option<&str>,
        include_project_sources: bool,
    ) -> Result<Vec<SourceEntry>, AcpError> {
        let params = list_params(source_type, project_dir, include_project_sources);
        let raw = self
            .goose_request(SOURCES_LIST, params, LIST_TIMEOUT)
            .await?;
        // A response this crate cannot parse is the server breaking the
        // contract, not a feature being off — `Transport` says that without
        // inventing an error variant for a case the round-trip tests exist to
        // keep from happening.
        let parsed: ListSourcesResponse = serde_json::from_value(raw)
            .map_err(|e| AcpError::Transport(format!("{SOURCES_LIST} returned {e}")))?;
        Ok(parsed.sources)
    }

    /// Every skill the server knows: filesystem skills and built-ins, merged
    /// and sorted.
    ///
    /// # Why the return type has two error channels
    ///
    /// This is two calls — `type: "skill"` and `type: "builtinSkill"` — and
    /// they are independent: different code paths on the server, different
    /// failure modes (a directory walk that fails to stat versus a decode of
    /// shipped content). goose Desktop `Promise.all`s them
    /// (`ui/desktop/src/acp/sources.ts`), so either one failing throws away
    /// the other's results and the user gets an empty screen when half the
    /// data was in hand. This does not.
    ///
    /// `Ok` therefore means *at least one half arrived*, and the
    /// `Option<AcpError>` beside the entries is the other half's failure —
    /// enough to show the list with a toast saying part of it is missing.
    /// `Err` is reserved for both halves failing, because the caller — the
    /// app's `load_remote`, where an error is what sets the "unsupported" or
    /// "retry" state — must be able to tell "nothing loaded" from "most of it
    /// did". A bare `(Vec, Option<AcpError>)` would have flattened those two
    /// into an empty list beside a warning, which reads as "you have no
    /// skills": a wrong statement rather than a missing one.
    ///
    /// The unsupported case stays clean despite the doubling: both calls use
    /// the same method, so `AcpClient::goose_request` caches the first
    /// `-32601` and the second returns [`AcpError::Unsupported`] without
    /// touching the socket. A server without the feature costs one round
    /// trip, not two, and both halves fail — so this returns `Err`, which is
    /// the state the screen wants.
    ///
    /// # Errors
    ///
    /// The `skill` call's error, if *both* calls failed. Typically
    /// [`AcpError::Unsupported`] on a server without the feature.
    pub async fn skills_list(
        &self,
        project_dir: Option<&str>,
        include_project_sources: bool,
    ) -> Result<(Vec<SourceEntry>, Option<AcpError>), AcpError> {
        // Sequential, not joined: the second call is what teaches
        // `goose_request` the method is missing, and a server that is going
        // to refuse both should be asked once.
        let filesystem = self
            .sources_list(SourceType::Skill, project_dir, include_project_sources)
            .await;
        let builtin = self
            .sources_list(
                SourceType::BuiltinSkill,
                project_dir,
                include_project_sources,
            )
            .await;
        merge_skills(filesystem, builtin)
    }
}

/// Fold the two list results into one, keeping whichever arrived.
///
/// A free function over plain data so the partial-failure rules are testable
/// without a server: both ok, either one failing, and both failing.
fn merge_skills(
    filesystem: Result<Vec<SourceEntry>, AcpError>,
    builtin: Result<Vec<SourceEntry>, AcpError>,
) -> Result<(Vec<SourceEntry>, Option<AcpError>), AcpError> {
    let (mut entries, partial) = match (filesystem, builtin) {
        (Ok(mut a), Ok(b)) => {
            a.extend(b);
            (a, None)
        }
        (Ok(a), Err(e)) => (a, Some(e)),
        (Err(e), Ok(b)) => (b, Some(e)),
        // Both gone. The filesystem call's error is the one to report: it is
        // the one the user's skills are actually in.
        (Err(e), Err(_)) => return Err(e),
    };
    sort_entries(&mut entries);
    Ok((entries, partial))
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test assertions: a failing unwrap or a wrong-variant panic is the check"
)]
mod tests;

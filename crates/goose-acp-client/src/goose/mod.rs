//! goose's own `_goose/unstable/*` namespace: the methods that are not part of
//! the Agent Client Protocol at all.
//!
//! One file per feature area lives here (recipes, skills, scheduler,
//! extensions, session history), and every one of them goes out through
//! [`AcpClient::goose_request`] so that a server which does not offer the
//! feature produces [`AcpError::Unsupported`] rather than a raw `-32601`.
//!
//! # Casing
//!
//! **`#[serde(rename_all = ...)]` is banned on every type in this module.**
//! goose's custom namespace has no single casing convention — it is
//! inconsistent *per type*: `RecipeListEntryDto` is `snake_case`
//! (`file_path`, `last_modified`), `ScheduledJobDto` is `camelCase` (`lastRun`,
//! `currentlyRunning`), and `SourceEntry` mixes the two (`supportingFiles`
//! next to `global`). A blanket `rename_all` on a type whose wire shape is
//! mixed silently renames the fields it should not have touched.
//!
//! So: a `snake_case` field carries no attribute at all — the Rust name *is*
//! the wire name — and a `camelCase` field carries its own
//! `#[serde(rename = "lastRun")]`, on the line a reviewer diffs against
//! `crates/goose/acp-schema.json`. Every renamed field is visible; nothing is
//! renamed by a rule stated once at the top of the type.
//!
//! [`crate::types`] keeps its blanket `rename_all = "camelCase"` and is out of
//! scope for this rule: base ACP is uniformly `camelCase` *by specification*, so
//! one attribute per type there is a statement of the spec, not a guess. The
//! difference between the two modules is a decision, not rot.
//!
//! # Unknown fields
//!
//! Every DTO here carries exactly one `#[serde(flatten)] extra: Map<String,
//! Value>`. It does two jobs. It round-trips fields the phone does not model,
//! so a value the app reads and writes back does not lose whatever goose put
//! there. And it makes [`crate::assert_round_trip`] able to name a field this
//! crate spells wrong: goose sets no `deny_unknown_fields`, so a mis-spelled
//! field is silently dropped to `None` and the correctly-spelled wire key
//! lands in `extra` — the two together are what the round-trip check sees.
//!
//! For that to work an `Option` field on a DTO here must *not* be
//! `skip_serializing_if`-ed away: the `null` it serializes beside the key in
//! `extra` is the evidence. Test fixtures are therefore complete server
//! responses, not minimal ones.
//!
//! The single exception is an `Option` here whose goose-side field is *not* an
//! `Option` — [`Recipe::version`] today. goose's `#[serde(default)]` fires on a
//! missing key and never on an explicit `null`, so sending the `null` would
//! turn a body this crate is handing back into a `-32602`. Such a field carries
//! `skip_serializing_if` and says on its own line why, and its spelling is
//! pinned by a test that reads the value out of a fixture instead.

mod recipes;

// One `mod` + `pub use` pair per feature area, each on its own hunk so the
// branches that add the other four never touch this one's lines. Everything
// here is re-exported flat by `crate::lib`, so the public path is
// `goose_acp_client::Thing` whichever file the thing lives in.

// recipes — PR 3 replaces this line

// skills — PR 4 replaces this line

mod scheduler;
pub use scheduler::*;

mod extensions;
pub use extensions::*;

mod providers;
pub use providers::*;

// session history — PR 7 replaces this line

use std::collections::HashMap;
use std::sync::{MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::Value;

pub use recipes::{
    Recipe, RecipeInputType, RecipeListEntry, RecipeListResponse, RecipeParameter,
    RecipeRequirement, RecipeSettings,
};

use crate::client::{AcpClient, MethodState};
use crate::error::{string_data, AcpError, Feature};

// One module per feature area, alphabetical, each re-exported flat so the
// public path is `goose_acp_client::Thing` wherever the thing lives.
mod skills;

pub use skills::*;

/// The prefix on every method goose adds to ACP.
///
/// `unstable` is goose's word, not ours: the shapes behind it change between
/// releases with no deprecation window, which is why a `-32601` here means a
/// feature is missing rather than a server is broken.
pub const GOOSE_NAMESPACE: &str = "_goose/unstable/";

/// Timeout for a read of a list the server holds on disk (recipes, skills,
/// schedules). Generous: goose walks directories to build these.
pub(crate) const LIST_TIMEOUT: Duration = Duration::from_secs(30);

/// Timeout for a write. Same 30 s: these are local file or database writes,
/// and anything slower than a list is already wrong.
pub(crate) const MUTATE_TIMEOUT: Duration = Duration::from_secs(30);

impl MethodState {
    const fn begin(&mut self) -> Option<u64> {
        let Self::Requested(latest) = self else {
            return None;
        };
        *latest = latest.wrapping_add(1);
        Some(*latest)
    }

    fn mark_unsupported(&mut self, request_generation: u64) {
        if *self == Self::Requested(request_generation) {
            *self = Self::Unsupported;
        }
    }
}

impl AcpClient {
    /// The funnel every `_goose/unstable/*` wrapper goes through.
    ///
    /// Sends `method` and, on a `-32601`, converts goose's "no such method"
    /// into [`AcpError::Unsupported`]. Only the latest request can cache a
    /// refusal for this method. `-32601` is goose's
    /// own signal for "this feature is absent", not merely "this server is
    /// old": `require_scheduler` answers every schedule method with
    /// `method_not_found().data("Scheduled recipe execution is not enabled")`
    /// when the server was started without `--enable-scheduler`. Whatever
    /// sentence goose put in `data` becomes the error's `reason`.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] if the server does not offer the method —
    /// without touching the socket once that is known. Otherwise as
    /// [`AcpClient::request_with_timeout`]: [`AcpError::Timeout`],
    /// [`AcpError::Closed`], or [`AcpError::Rpc`].
    pub(crate) async fn goose_request(
        &self,
        method: &'static str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, AcpError> {
        // Order requests at dispatch, since a slow refusal can arrive after
        // a newer success. Never hold the shared lock across the await.
        let Some(request_generation) = self
            .method_states()
            .entry(method)
            .or_insert(MethodState::Requested(0))
            .begin()
        else {
            return Err(AcpError::Unsupported {
                feature: Feature::of_method(method),
                method: method.to_string(),
                reason: None,
            });
        };

        match self.request_with_timeout(method, params, timeout).await {
            Err(AcpError::Rpc {
                code: -32601, data, ..
            }) => {
                if let Some(state) = self.method_states().get_mut(method) {
                    state.mark_unsupported(request_generation);
                }
                Err(AcpError::Unsupported {
                    feature: Feature::of_method(method),
                    method: method.to_string(),
                    reason: string_data(data.as_ref()).map(str::to_string),
                })
            }
            other => other,
        }
    }

    fn method_states(&self) -> MutexGuard<'_, HashMap<&'static str, MethodState>> {
        self.methods.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

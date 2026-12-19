//! Recipes: the saved, parameterised prompts goose keeps as YAML files.
//!
//! The phone is a *consumer* of recipes, not an author of them. It lists them,
//! reads what a run would ask for, deletes one, puts one on a cron, and hands
//! one to another device as a deeplink. It does not wrap `recipes/save`,
//! `recipes/parse` or `recipes/to-yaml` — authoring a recipe is a text-editor
//! job and a phone is the wrong editor — nor `recipes/slash-command`, because
//! this app's composer has no `/` autocomplete, so setting one would configure
//! a feature that cannot be reached from the device that set it.
//!
//! [`AcpClient::recipes_schedule`] is the only way this program creates a
//! schedule at all. goose also offers `schedules/create`, but that takes a
//! whole [`Recipe`] body and re-writes it to disk; `recipes/schedule` takes an
//! id and a cron string, which is what a row in a list actually has. Both go
//! through `require_scheduler`, so both answer `-32601` — mapped here to
//! [`AcpError::Unsupported`] — on a server started without
//! `--enable-scheduler`.
//!
//! Everything in this file is `snake_case` on the wire, so per the module
//! rules in [`super`] not one field carries a rename.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::{LIST_TIMEOUT, MUTATE_TIMEOUT};
use crate::client::AcpClient;
use crate::error::AcpError;

const LIST: &str = "_goose/unstable/recipes/list";
const DELETE: &str = "_goose/unstable/recipes/delete";
const SCAN: &str = "_goose/unstable/recipes/scan";
const SCHEDULE: &str = "_goose/unstable/recipes/schedule";
const ENCODE: &str = "_goose/unstable/recipes/encode";

// ---------------------------------------------------------------- wire types

/// The `recipes/list` reply.
///
/// Its own type, with its own `extra`, rather than a `result["recipes"]` dig:
/// the dig would turn a wrong key into an empty list and an empty screen,
/// while a missed key here lands in `extra` where the round-trip check names
/// it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeListResponse {
    /// The recipes goose found on disk, already sorted newest file first;
    /// the `default` reads an absent key as an empty list instead of
    /// failing the parse.
    #[serde(default)]
    pub recipes: Vec<RecipeListEntry>,
    /// Serde catch-all: keys goose sent with the reply that this struct
    /// does not model land here instead of being dropped.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One row of `recipes/list`: a recipe plus the facts about the *file* it
/// lives in and the things goose has attached to that file.
///
/// Fully modelled — all six fields — because every one of them is something a
/// list row shows or acts on. `id` is a hash of the path, not a name, and it
/// is what `delete` and `schedule` take.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeListEntry {
    /// A hash of the file's path — the only identifier a recipe has, and
    /// the one [`AcpClient::recipes_delete`] and
    /// [`AcpClient::recipes_schedule`] take.
    pub id: String,
    /// The recipe itself, not a summary of one: the same body
    /// [`AcpClient::recipes_scan`] and [`AcpClient::recipes_encode`] take.
    pub recipe: Recipe,
    /// Where the recipe's YAML lives on the server — the file
    /// [`AcpClient::recipes_delete`] unlinks.
    pub file_path: String,
    /// RFC 3339, from the file's mtime. goose returns the list already sorted
    /// by this, newest first.
    pub last_modified: String,
    /// The cron the scheduler runs this file on, when it is on one at all.
    /// The key may be absent, and goose can send an empty one — a job with
    /// nothing behind it — both shapes being what
    /// [`RecipeListEntry::is_scheduled`] sorts out.
    #[serde(default)]
    pub schedule_cron: Option<String>,
    /// The `/name` this recipe answers to in goose's own CLI and desktop
    /// composer. Reported, never set from here: see the module docs.
    #[serde(default)]
    pub slash_command: Option<String>,
    /// Serde catch-all: keys goose sent with the entry that this struct
    /// does not model land here instead of being dropped.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A recipe, half-modelled on purpose.
///
/// Modelled: what the phone renders or edits. Left to `extra`: `extensions`,
/// `sub_recipes`, `retry`, `response`, `activities`, `author`. That is not
/// laziness, it is the whole reason `extra` exists — a save that round-trips
/// through this struct must not drop the retry policy or the sub-recipe list
/// the user never saw on a 402px screen. `extensions` in particular is a
/// four-variant internally-tagged union whose stdio arm alone has ten fields;
/// modelling it would be ten more chances to mis-spell a key in service of
/// something no screen draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    /// goose defaults this to `"1.0.0"` when a file omits it, so in practice
    /// it is always on the wire — but it is optional here rather than
    /// defaulted, so a server that stops sending it does not have a version
    /// invented on its behalf.
    ///
    /// The one `skip_serializing_if` in this module, against the rule in
    /// `super`, because this is the one field whose goose-side type is not an
    /// `Option`: `RecipeDto::version` is a `String` with `#[serde(default)]`,
    /// and a serde `default` fires on a *missing* key and never on an explicit
    /// `null`. `scan` and `encode` send this body back, so serializing `None`
    /// as `null` would hand goose a `-32602` on a recipe it had just sent. The
    /// evidence the rule exists for is not lost with it: the fixture carries a
    /// version and `models_every_field_of_a_list_entry` reads it, so a
    /// mis-spelling here still fails a test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The recipe's name, required in this type where most of [`Recipe`]
    /// is optional.
    pub title: String,
    /// What the recipe says it does, in its author's prose; free text on
    /// the wire.
    pub description: String,
    /// What goose folds into the run's system prompt — guidance to the
    /// agent, not the opening message, which is [`Recipe::prompt`].
    #[serde(default)]
    pub instructions: Option<String>,
    /// The opening message of a run, with any `{{ placeholder }}` still in
    /// it: goose does not send it itself, so the client does.
    #[serde(default)]
    pub prompt: Option<String>,
    /// Absent and empty are different states on the wire and stay different
    /// here: goose omits the key for a recipe that takes no parameters and
    /// writes `[]` for one whose list was emptied.
    #[serde(default)]
    pub parameters: Option<Vec<RecipeParameter>>,
    /// Provider, model and run limits the recipe pins for its own runs —
    /// a [`RecipeSettings`], or none at all.
    #[serde(default)]
    pub settings: Option<RecipeSettings>,
    /// Serde catch-all: keys goose sent on the recipe that this struct
    /// does not model land here and survive a write-back.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One input a recipe asks for before it runs.
///
/// Fully modelled: this drives the "asks for 3 inputs" fact on a row, and the
/// form that collects them. `options` is only meaningful for
/// [`RecipeInputType::Select`], and `default` is a string whatever the input
/// type says — goose stores the literal from the YAML and coerces at run time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeParameter {
    /// The name the recipe reaches this value by — the word inside a
    /// `{{ placeholder }}` in its own prose.
    pub key: String,
    /// What shape the value is collected as; only
    /// [`RecipeInputType::Select`] makes [`RecipeParameter::options`]
    /// mean anything.
    pub input_type: RecipeInputType,
    /// Whether a run stops to collect a value first — see
    /// [`RecipeRequirement::blocks_a_run`] for which of the words do
    /// that and which do not.
    pub requirement: RecipeRequirement,
    /// The parameter's own prose about what belongs here. The key may be
    /// absent, and the `default` reads that as an empty text instead of
    /// failing the parse.
    #[serde(default)]
    pub description: String,
    /// The value a run starts with when none is offered: always a string
    /// on the wire, whatever [`RecipeParameter::input_type`] names, or
    /// absent when the recipe leaves it out.
    #[serde(default)]
    pub default: Option<String>,
    /// The choices a [`RecipeInputType::Select`] draws from — absent when
    /// the input is not one and when the recipe names no choices.
    #[serde(default)]
    pub options: Option<Vec<String>>,
    /// Serde catch-all: keys goose sent on the parameter that this struct
    /// does not model land here and survive a write-back.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The provider/model overrides a recipe pins for its own runs.
///
/// Fully modelled, and still carrying an `extra`: `scan` and `encode` send
/// this object straight back to the server, so a settings key goose adds after
/// this build would otherwise be dropped from the scan payload or the
/// deeplink — the exact loss `extra` exists to prevent, one level down from
/// [`Recipe`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeSettings {
    /// Which provider the recipe's runs use; `None` leaves goose's own
    /// choice standing.
    #[serde(default)]
    pub goose_provider: Option<String>,
    /// Which model the recipe's runs use; `None` leaves goose's own
    /// choice standing.
    #[serde(default)]
    pub goose_model: Option<String>,
    /// `f64`, though goose types it `f32`. JSON has one number type and the
    /// narrowing is not free: `0.2` read as `f32` and written back as `f64`
    /// becomes `0.20000000298023224`, a value the server never sent and the
    /// round-trip check would rightly reject.
    #[serde(default)]
    pub temperature: Option<f64>,
    /// The most agent turns one run may take; `None` leaves goose's own
    /// ceiling standing.
    #[serde(default)]
    pub max_turns: Option<u32>,
    /// Serde catch-all: keys goose sent on the settings that this struct
    /// does not model land here and survive a write-back.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// What kind of value a parameter takes.
///
/// `Other` is the version skew hatch. goose's namespace is called `unstable`
/// for a reason, and a single input type this build has not heard of must not
/// blank the whole Recipes screen — so an unrecognised string is carried
/// verbatim and written back exactly as it arrived.
///
/// The wire strings live in [`RecipeInputType::as_wire`] rather than in a
/// `rename_all` (banned in this module) or in six `rename` attributes: one
/// `match` is the whole mapping, on the lines a reviewer diffs against
/// `RecipeParameterInputTypeDto` in `acp-schema.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum RecipeInputType {
    /// goose's `"string"`.
    String,
    /// goose's `"number"`.
    Number,
    /// goose's `"boolean"`.
    Boolean,
    /// goose's `"date"`.
    Date,
    /// goose's `"file"`.
    File,
    /// goose's `"select"` — the one kind [`RecipeParameter::options`]
    /// accompanies.
    Select,
    /// Any input type goose spells that this build has not heard of.
    Other(String),
}

impl RecipeInputType {
    /// The string goose spells this with.
    #[must_use]
    pub fn as_wire(&self) -> &str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Date => "date",
            Self::File => "file",
            Self::Select => "select",
            Self::Other(raw) => raw,
        }
    }
}

impl From<String> for RecipeInputType {
    fn from(wire: String) -> Self {
        match wire.as_str() {
            "string" => Self::String,
            "number" => Self::Number,
            "boolean" => Self::Boolean,
            "date" => Self::Date,
            "file" => Self::File,
            "select" => Self::Select,
            _ => Self::Other(wire),
        }
    }
}

impl From<RecipeInputType> for String {
    fn from(value: RecipeInputType) -> Self {
        match value {
            RecipeInputType::Other(raw) => raw,
            other => other.as_wire().to_owned(),
        }
    }
}

/// Whether a run has to stop and ask for this parameter.
///
/// `UserPrompt` is goose's `user_prompt`: a value it will ask for
/// interactively even though the recipe could technically proceed without it.
/// It blocks a run the same way `Required` does, which is the distinction
/// [`RecipeListEntry::needs_input`] turns into a yes or no.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum RecipeRequirement {
    /// goose's `"required"`, and a run will not start without it — one of
    /// the two words [`RecipeRequirement::blocks_a_run`] counts.
    Required,
    /// goose's `"optional"`: collected when offered, never a reason to
    /// stop a run.
    Optional,
    /// goose's `"user_prompt"`, the ask that stops a run even when the
    /// recipe could technically go without.
    UserPrompt,
    /// See [`RecipeInputType::Other`].
    Other(String),
}

impl RecipeRequirement {
    /// The string goose spells this with.
    #[must_use]
    pub fn as_wire(&self) -> &str {
        match self {
            Self::Required => "required",
            Self::Optional => "optional",
            Self::UserPrompt => "user_prompt",
            Self::Other(raw) => raw,
        }
    }

    /// Whether a run stops on this parameter.
    ///
    /// `Other` counts as not blocking: an unrecognised requirement is a word
    /// this build cannot explain, and guessing "blocking" would put a warning
    /// on a row for a reason the screen could not name.
    #[must_use]
    pub const fn blocks_a_run(&self) -> bool {
        matches!(self, Self::Required | Self::UserPrompt)
    }
}

impl From<String> for RecipeRequirement {
    fn from(wire: String) -> Self {
        match wire.as_str() {
            "required" => Self::Required,
            "optional" => Self::Optional,
            "user_prompt" => Self::UserPrompt,
            _ => Self::Other(wire),
        }
    }
}

impl From<RecipeRequirement> for String {
    fn from(value: RecipeRequirement) -> Self {
        match value {
            RecipeRequirement::Other(raw) => raw,
            other => other.as_wire().to_owned(),
        }
    }
}

/// The `recipes/scan` reply.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct ScanResponse {
    #[serde(default)]
    has_security_warnings: bool,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

/// The `recipes/encode` reply.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct EncodeResponse {
    #[serde(default)]
    deeplink: String,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

// ------------------------------------------------------------ domain methods

impl RecipeListEntry {
    /// How many values running this recipe involves, blocking or not.
    ///
    /// The count a row states as a fact ("3 inputs"). It is deliberately not
    /// the same question as [`RecipeListEntry::needs_input`]: a recipe whose
    /// every parameter has a default still *has* parameters, it just will not
    /// stop to ask for them.
    #[must_use]
    pub fn input_count(&self) -> usize {
        self.recipe.parameters.as_ref().map_or(0, Vec::len)
    }

    /// Whether launching this will stop and ask for something first.
    ///
    /// This is what decides between a one-tap run and a form, so it counts
    /// only the requirements goose itself blocks on — `required` and
    /// `user_prompt`.
    #[must_use]
    pub fn needs_input(&self) -> bool {
        self.recipe.parameters.as_ref().is_some_and(|parameters| {
            parameters
                .iter()
                .any(|parameter| parameter.requirement.blocks_a_run())
        })
    }

    /// Whether the scheduler is running this on a cron.
    ///
    /// Blank is not scheduled. goose builds `schedule_cron` by joining the
    /// scheduler's jobs to recipe paths, and a job carrying an empty cron
    /// would otherwise light a "scheduled" dot on a row with nothing behind
    /// it.
    #[must_use]
    pub fn is_scheduled(&self) -> bool {
        self.schedule_cron
            .as_ref()
            .is_some_and(|cron| !cron.trim().is_empty())
    }
}

// ------------------------------------------------------------ request frames
//
// One builder per method, free functions over plain data so the exact keys
// each call puts on the wire are pinned by a unit test instead of by a live
// server. goose sets `deny_unknown_fields` on nothing, so a request key
// spelled wrong is accepted and ignored — `cronSchedule` would return success
// having scheduled nothing.

fn list_params() -> Value {
    json!({})
}

fn delete_params(id: &str) -> Value {
    json!({ "id": id })
}

fn schedule_params(id: &str, cron: Option<&str>) -> Value {
    // `null` is sent rather than the key omitted: both mean "unschedule" to
    // goose, but only the explicit null says on the wire what the user asked
    // for, which is the difference between reading a capture and guessing at
    // one.
    json!({ "id": id, "cron_schedule": cron })
}

/// The body `scan` and `encode` share.
fn recipe_params(recipe: &Recipe) -> Result<Value, AcpError> {
    let recipe = serde_json::to_value(recipe).map_err(|e| AcpError::Transport(e.to_string()))?;
    Ok(json!({ "recipe": recipe }))
}

// ----------------------------------------------------------------- the calls

impl AcpClient {
    /// Every recipe goose can see on disk, newest file first.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] if this server has no recipe support,
    /// [`AcpError::Timeout`] after 30 s — goose walks the recipe directories
    /// to build this — [`AcpError::Closed`] if the connection drops, or
    /// [`AcpError::Transport`] if the reply is not a [`RecipeListResponse`].
    pub async fn recipes_list(&self) -> Result<Vec<RecipeListEntry>, AcpError> {
        let result = self
            .goose_request(LIST, list_params(), LIST_TIMEOUT)
            .await?;
        let parsed: RecipeListResponse =
            serde_json::from_value(result).map_err(|e| AcpError::Transport(e.to_string()))?;
        Ok(parsed.recipes)
    }

    /// Delete a recipe by id. This unlinks the YAML file; there is no trash.
    ///
    /// `id` is the one from [`RecipeListEntry`] — goose resolves it against
    /// the directory listing, so it stays valid without a `list` immediately
    /// beforehand.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] if this server has no recipe support,
    /// [`AcpError::Rpc`] if `id` names no recipe or the file cannot be
    /// removed, [`AcpError::Timeout`] after 30 s, or [`AcpError::Closed`].
    pub async fn recipes_delete(&self, id: &str) -> Result<(), AcpError> {
        self.goose_request(DELETE, delete_params(id), MUTATE_TIMEOUT)
            .await?;
        Ok(())
    }

    /// Whether goose's own security scan objects to this recipe.
    ///
    /// The check to run before handing a recipe that arrived from elsewhere to
    /// an agent with tools. It is a single yes/no by design: goose returns the
    /// verdict and keeps the findings.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] if this server has no recipe support,
    /// [`AcpError::Rpc`] if goose rejects the recipe body,
    /// [`AcpError::Timeout`] after 30 s, [`AcpError::Closed`], or
    /// [`AcpError::Transport`] if the recipe will not serialize or the reply
    /// has no verdict in it.
    pub async fn recipes_scan(&self, recipe: &Recipe) -> Result<bool, AcpError> {
        let result = self
            .goose_request(SCAN, recipe_params(recipe)?, MUTATE_TIMEOUT)
            .await?;
        let parsed: ScanResponse =
            serde_json::from_value(result).map_err(|e| AcpError::Transport(e.to_string()))?;
        Ok(parsed.has_security_warnings)
    }

    /// Put a recipe on a cron, or take it off one.
    ///
    /// `cron` is a five-field expression (`30 8 * * 1-5`); goose prepends the
    /// seconds field itself. `None` removes the schedule.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] — carrying goose's own "Scheduled recipe
    /// execution is not enabled" — if the server was started without
    /// `--enable-scheduler`, [`AcpError::Rpc`] if `id` names no recipe or the
    /// cron expression will not parse, [`AcpError::Timeout`] after 30 s, or
    /// [`AcpError::Closed`].
    pub async fn recipes_schedule(&self, id: &str, cron: Option<&str>) -> Result<(), AcpError> {
        self.goose_request(SCHEDULE, schedule_params(id, cron), MUTATE_TIMEOUT)
            .await?;
        Ok(())
    }

    /// Pack a recipe into a `goose://` deeplink — the shareable form.
    ///
    /// The whole recipe travels inside the link, which is why this takes the
    /// body rather than an id: the receiving machine does not need the file.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] if this server has no recipe support,
    /// [`AcpError::Rpc`] if goose rejects the recipe body,
    /// [`AcpError::Timeout`] after 30 s, [`AcpError::Closed`], or
    /// [`AcpError::Transport`] if the recipe will not serialize or the reply
    /// has no link in it.
    pub async fn recipes_encode(&self, recipe: &Recipe) -> Result<String, AcpError> {
        let result = self
            .goose_request(ENCODE, recipe_params(recipe)?, MUTATE_TIMEOUT)
            .await?;
        let parsed: EncodeResponse =
            serde_json::from_value(result).map_err(|e| AcpError::Transport(e.to_string()))?;
        Ok(parsed.deeplink)
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    reason = "test assertions: a failing unwrap is the failing check"
)]
mod tests;

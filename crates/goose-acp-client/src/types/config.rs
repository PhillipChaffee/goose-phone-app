//! Per-session configuration options (`configOptions`).

use serde::Deserialize;
use serde_json::Value;

/// One configurable knob on a session.
///
/// Wire shape per ACP schema 1.5 (`SessionConfigOption`): `configId`, `name`,
/// an optional `description`, and a flattened kind payload tagged by `type`.
/// For `type: "select"` the payload is `currentValue` plus `options`, each of
/// which keys on `value` (not `id`).
///
/// EXCEPT that goose renamed it. Measured against a real `goose serve` 1.46.0:
/// every entry arrives keyed `id`, not `configId`, and because this field is
/// the one non-`default` member of the struct, the whole of `session/new`
/// failed to deserialize, reporting a missing `configId` field. Not a
/// degraded session: no session at all, so the app could not open a chat
/// against that server. The rest of the shape is unchanged, including
/// `ConfigChoice` keying on `value`, which was checked at the same time.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigOption {
    /// `alias`, not `rename`, so BOTH spellings parse. Which server a user
    /// points at is not ours to choose — the phone reaches whatever is on
    /// their tailnet — so a client that understands only the newer name would
    /// simply break in the other direction on the next person's older server.
    #[serde(alias = "id")]
    pub config_id: String,
    /// The option's label in goose's own words; absent on the wire becomes
    /// an empty string.
    #[serde(default)]
    pub name: String,
    /// The agent's own words about what this option does. goose sends one
    /// for `thinking_effort`, which is exactly the option a user is most
    /// likely to find stuck on a single value.
    #[serde(default)]
    pub description: Option<String>,
    /// The bucket goose files the option under — `mode`, `model`,
    /// `thought_level` on its own settings sheet — or none when the server
    /// sends no category.
    #[serde(default)]
    pub category: Option<String>,
    /// The wire's `type` tag naming the payload shape; `select` is the only
    /// one goose sends today, and a server that omits it leaves this
    /// `None`.
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    /// The value currently in effect, as the raw id matching one entry of
    /// [`ConfigOption::options`].
    #[serde(default)]
    pub current_value: Option<String>,
    /// The selectable values for a `select`; nothing comes back for any
    /// other kind, and the sheet then has to render a fact, not a control.
    #[serde(default)]
    pub options: Vec<ConfigChoice>,
}

impl ConfigOption {
    /// The label for the current value, falling back to the raw id.
    #[must_use]
    pub fn current_label(&self) -> Option<&str> {
        let current = self.current_value.as_deref()?;
        Some(
            self.options
                .iter()
                .find(|o| o.value == current)
                .map_or(current, |o| o.name.as_str()),
        )
    }

    /// Whether choosing between the values would change anything.
    ///
    /// An option with one value is a fact, not a control: goose ships
    /// `thinking_effort` as a select whose only value is `off` whenever the
    /// session's model is not a reasoning model. Offering that as a menu
    /// would be a control that does nothing (design rule 11); reporting it
    /// tells the user *why* effort is not adjustable here.
    #[must_use]
    pub const fn is_adjustable(&self) -> bool {
        self.options.len() > 1
    }
}

/// One selectable value of a `select` config option.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigChoice {
    /// The id this choice goes by on the wire — the string sent back as
    /// `value` to `session/set_config_option` to switch the session onto it.
    pub value: String,
    /// The choice's display label, defaulting to an empty string when the
    /// server omits it.
    #[serde(default)]
    pub name: String,
    /// What choosing this one does, per `SessionConfigSelectOption`. goose
    /// sends one for each of its modes, which is the option whose values a
    /// reader is least able to guess at from the name alone.
    #[serde(default)]
    pub description: Option<String>,
}

/// Pull a `configOptions` array out of any response that carries one.
///
/// `session/new` types it; `session/load` and `session/set_config_option`
/// come back as raw JSON, and all three carry the same array.
#[must_use]
pub fn config_options_from(raw: &Value) -> Vec<ConfigOption> {
    raw.get("configOptions")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    reason = "test assertions: a failing unwrap is the failing check"
)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::LIST_TIMEOUT;
use crate::client::AcpClient;
use crate::error::AcpError;
use crate::types::{ConfigChoice, ConfigOption};

const PROVIDERS_LIST: &str = "_goose/unstable/providers/list";

const CONFIG_READ: &str = "_goose/unstable/config/read";

const MODEL_ID: &str = "model";

/// The two global config keys this crate will read, and the whole set of them.
///
/// A closed enum rather than a `&str` parameter on purpose: see the module
/// doc. Neither of these is a secret, and no third key can be asked for
/// without editing this type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalKey {
    /// Which provider a session created right now would run on.
    Provider,
    /// Which of that provider's models it would run on.
    Model,
}

impl GlobalKey {
    /// The key's spelling on the wire.
    #[must_use]
    pub const fn wire(self) -> &'static str {
        match self {
            Self::Provider => "GOOSE_PROVIDER",
            Self::Model => "GOOSE_MODEL",
        }
    }
}

/// The reply to `providers/list`.
///
/// Per this module's casing rule the field carries no attribute: `entries` is
/// one lowercase word and the Rust name IS the wire name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderListResponse {
    /// One [`ProviderEntry`] per provider the server knows, configured or
    /// not, in the order it lists them.
    pub entries: Vec<ProviderEntry>,
    /// Serde catch-all: reply keys this struct does not model land here and
    /// survive a round trip.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One provider, with the models it offers.
///
/// Mixed casing, so per the module rule each camelCase field carries its own
/// rename and `configured` and `models` carry none. `configKeys`,
/// `description`, `setupSteps`, `providerType`, `stale`, `refreshing` and
/// `supportsRefresh` are all real fields on the wire and none of them is
/// modelled: this crate asks this question to fill one chip, and a field
/// nothing reads is a field that goes stale without anyone noticing. They ride
/// in `extra`, where the round-trip check can still see them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderEntry {
    /// The provider's id, the value a `GOOSE_PROVIDER` config value names.
    /// The wire spells it `providerId`.
    #[serde(rename = "providerId")]
    pub provider_id: String,
    /// The provider's human-readable name, distinct from
    /// [`ProviderEntry::provider_id`]. The wire spells it `providerName`.
    #[serde(rename = "providerName")]
    pub provider_name: String,
    /// Whether this provider has the credentials it needs. Fourteen of the
    /// seventy-six on the server this was measured against answered true, so
    /// it is a real filter and not a formality — but it is NOT how the current
    /// provider is found. Nothing in this reply says which one is in use;
    /// [`GlobalKey::Provider`] does.
    pub configured: bool,
    /// The provider's own pick, which is not the user's. On the measured
    /// server `together`'s default was `Hcompany/Holo3-35B-A3B` while
    /// `GOOSE_MODEL` was `deepseek-ai/DeepSeek-V4-Pro-0813`, so reading this
    /// instead of the config key would have put a model on screen that no
    /// session was ever going to run on.
    #[serde(rename = "defaultModel")]
    pub default_model: Option<String>,
    /// The provider's model catalogue, in the order the server lists it —
    /// what [`AcpClient::default_model_option`] turns into the `model`
    /// option's choices.
    pub models: Vec<ProviderModel>,
    /// Serde catch-all: keys the server sent on the provider that this
    /// struct does not model land here and survive a round trip.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One model in a provider's catalogue.
///
/// `contextLimit`, `family`, `reasoning` and `recommended` are on the wire and
/// deliberately unmodelled, for [`ProviderEntry`]'s reason. `contextLimit` is
/// the tempting one — the composer's context chip waits for a `usage_update`
/// and this reply knows the window before the first turn — and it stays out of
/// this change because a chip that says a number is a decision about what the
/// screen claims, not a decode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderModel {
    /// The model's id — the value a `GOOSE_MODEL` config value names, and
    /// what a choice with no usable `name` shows instead.
    pub id: String,
    /// The catalogue's own label. Often the id verbatim — every one of
    /// `together`'s 168 is — which is why the empty case falls back to the id
    /// rather than to a blank.
    pub name: Option<String>,
    /// Serde catch-all: catalogue keys the server sent that this struct
    /// does not model land here and survive a round trip.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl ProviderModel {
    fn label(&self) -> &str {
        self.name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.id)
    }
}

fn model_option(current: String, catalogue: &[ProviderModel]) -> ConfigOption {
    ConfigOption {
        config_id: MODEL_ID.to_owned(),
        name: "Model".to_owned(),
        description: None,
        category: Some(MODEL_ID.to_owned()),
        kind: Some("select".to_owned()),
        current_value: Some(current),
        options: catalogue
            .iter()
            .map(|model| ConfigChoice {
                value: model.id.clone(),
                name: model.label().to_owned(),
                description: None,
            })
            .collect(),
    }
}

impl AcpClient {
    /// Read one of the two global config values.
    ///
    /// `Ok(None)` covers both "goose has no value for this" and "goose has an
    /// empty string", which mean the same thing to every caller here and are
    /// two different shapes on the wire.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] if the server has no `config/read` — every
    /// caller in this crate treats that as "not told" rather than as a
    /// failure. Otherwise [`AcpError::Rpc`], [`AcpError::Timeout`] after 30 s,
    /// or [`AcpError::Closed`].
    pub async fn read_global(&self, key: GlobalKey) -> Result<Option<String>, AcpError> {
        let raw = self
            .goose_request(CONFIG_READ, json!({"key": key.wire()}), LIST_TIMEOUT)
            .await?;
        Ok(raw
            .get("value")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned))
    }

    /// Every provider goose knows about, in the order it lists them.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] if the server has no `providers/list`,
    /// [`AcpError::Transport`] if the reply is not a
    /// [`ProviderListResponse`], or otherwise as [`Self::read_global`].
    pub async fn providers(&self) -> Result<Vec<ProviderEntry>, AcpError> {
        let raw = self
            .goose_request(PROVIDERS_LIST, json!({}), LIST_TIMEOUT)
            .await?;
        let parsed: ProviderListResponse =
            serde_json::from_value(raw).map_err(|e| AcpError::Transport(e.to_string()))?;
        Ok(parsed.entries)
    }

    /// The `model` config option a session created right now would carry.
    ///
    /// `Ok(None)` means the server has no model configured at all, which is a
    /// goose nobody has run `goose configure` against. That is the one state
    /// in which there is genuinely nothing to say, and it is the only one this
    /// returns nothing for: a server that answers the model but not the
    /// catalogue still yields an option, with no choices in it, because
    /// [`ConfigOption::is_adjustable`] already knows that a set the reader
    /// cannot choose within is a fact rather than a control.
    ///
    /// # Errors
    ///
    /// As [`Self::read_global`] — the catalogue's own failure is absorbed, see
    /// the body.
    pub async fn default_model_option(&self) -> Result<Option<ConfigOption>, AcpError> {
        let Some(current) = self.read_global(GlobalKey::Model).await? else {
            return Ok(None);
        };
        let provider = self.read_global(GlobalKey::Provider).await?;
        let catalogue = match provider {
            Some(provider) => self.provider_models(&provider).await.unwrap_or_default(),
            None => Vec::new(),
        };
        Ok(Some(model_option(current, &catalogue)))
    }

    async fn provider_models(&self, provider_id: &str) -> Result<Vec<ProviderModel>, AcpError> {
        Ok(self
            .providers()
            .await?
            .into_iter()
            .find(|entry| entry.provider_id == provider_id)
            .map(|entry| entry.models)
            .unwrap_or_default())
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    reason = "test assertions: a failing unwrap is the failing check"
)]
mod tests;

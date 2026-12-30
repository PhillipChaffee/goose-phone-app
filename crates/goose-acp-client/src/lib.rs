//! Client library for the goose AI agent server's ACP interface.
//!
//! goose ≥ 1.42 exposes a single API: the Agent Client Protocol (JSON-RPC
//! 2.0) at `/acp`, served by `goose serve`. This crate speaks it over a
//! WebSocket — the same transport the official goose Desktop app uses — and
//! is UI-framework agnostic: pure tokio + tungstenite + rustls, so it builds
//! unchanged for iOS, Android, and desktop targets.
//!
#![doc = include_str!("../tests/fixtures/client_example.md")]

mod client;
mod error;
mod goose;
mod probe;
mod tls;
mod types;

use std::any::type_name;

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

pub use client::{
    normalize_base_url, ws_url, AcpClient, ConnectConfig, PermissionToken, CLIENT_NAME,
};
pub use error::{AcpError, Feature};
pub use goose::*;
pub use probe::{probe, probe_with_fingerprint, ProbeOutcome};
pub use tls::{ensure_crypto_provider, format_fingerprint, parse_fingerprint};
pub use types::*;

/// Round-trip a JSON fixture through `T` and return the decoded value.
///
/// Use complete server responses to catch misspelled wire keys. A flattened
/// extra field can preserve the original key while the typed field emits a
/// second key with a null value.
///
/// # Panics
///
/// Panics if decoding or encoding fails or the JSON changes.
#[expect(
    clippy::panic,
    reason = "test helper: the panic IS the assertion, and it names the field"
)]
#[must_use]
pub fn assert_round_trip<T: DeserializeOwned + Serialize>(value: &Value) -> T {
    let parsed: T = match serde_json::from_value(value.clone()) {
        Ok(parsed) => parsed,
        Err(e) => panic!("{} does not parse from {value}: {e}", type_name::<T>()),
    };
    let back = match serde_json::to_value(&parsed) {
        Ok(back) => back,
        Err(e) => panic!("{} does not serialize: {e}", type_name::<T>()),
    };
    assert!(
        back == *value,
        "{} did not round-trip: {}\n  sent: {value}\n  back: {back}",
        type_name::<T>(),
        key_diff(value, &back)
    );
    parsed
}

fn key_diff(sent: &Value, back: &Value) -> String {
    let (Some(sent), Some(back)) = (sent.as_object(), back.as_object()) else {
        return "not both objects".to_string();
    };
    let mut notes = Vec::new();
    for (key, value) in sent {
        match back.get(key) {
            None => notes.push(format!("dropped `{key}`")),
            Some(other) if other != value => {
                notes.push(format!("changed `{key}`: {value} -> {other}"));
            }
            Some(_) => {}
        }
    }
    for key in back.keys() {
        if !sent.contains_key(key) {
            notes.push(format!("invented `{key}`"));
        }
    }
    notes.join(", ")
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    reason = "test assertions: a failing unwrap is the failing check"
)]
mod tests;

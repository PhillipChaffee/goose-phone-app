pub(crate) mod core;
pub(crate) mod extensions;
pub(crate) mod recipes;
pub(crate) mod scheduler;
pub(crate) mod skills;

use serde_json::Value;

use crate::rpc::Out;
use crate::state::Shared;

pub(crate) type Handled = Option<Result<Value, (i64, String)>>;
pub(crate) type Handler = fn(&str, &Value, &Shared, &Out) -> Handled;

const HANDLERS: [Handler; 5] = [
    core::handle,
    extensions::handle,
    recipes::handle,
    scheduler::handle,
    skills::handle,
];

pub(crate) fn scheduler_disabled() -> (i64, String) {
    (
        -32601,
        "Scheduled recipe execution is not enabled".to_string(),
    )
}

pub(super) fn required_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, (i64, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, format!("`{key}` is required and must be a string")))
}

pub(crate) fn dispatch(
    method: &str,
    params: &Value,
    state: &Shared,
    out: &Out,
) -> Result<Value, (i64, String)> {
    for handler in HANDLERS {
        if let Some(result) = handler(method, params, state, out) {
            return result;
        }
    }
    Err((-32601, format!("method not found: {method}")))
}

#[cfg(test)]
mod tests;

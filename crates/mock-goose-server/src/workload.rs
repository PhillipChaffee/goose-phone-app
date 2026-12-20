//! Each mock process owns one immutable v1 measurement scenario.
use std::path::Path;

use serde_json::{json, Value};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Scenario {
    #[default]
    Seeded,
    History(usize),
    Even,
    Burst,
    Slow,
    AnswerDelay,
    LoadDelay,
}

impl Scenario {
    pub(crate) fn parse(config: &Value) -> Result<Self, String> {
        match config["scenario"].as_str() {
            Some("seeded" | "recovery" | "code-diff") => Ok(Self::Seeded),
            Some("history-50") => Ok(Self::History(50)),
            Some("history-200") => Ok(Self::History(200)),
            Some("history-600") => Ok(Self::History(600)),
            Some("even") => Ok(Self::Even),
            Some("burst") => Ok(Self::Burst),
            Some("slow") => Ok(Self::Slow),
            Some("answer-delay") => Ok(Self::AnswerDelay),
            Some("load-delay") => Ok(Self::LoadDelay),
            _ => Err("unknown MOCK_WORKLOAD scenario".into()),
        }
    }
}

pub(crate) fn read(path: &Path) -> Result<Value, String> {
    let data = std::fs::read(path).map_err(|err| format!("MOCK_WORKLOAD: {err}"))?;
    let config: Value =
        serde_json::from_slice(&data).map_err(|err| format!("MOCK_WORKLOAD: {err}"))?;
    if config["version"] != 1
        || config["invocation"]
            .as_str()
            .is_none_or(|s| s.trim().is_empty())
        || config.as_object().is_none_or(|obj| obj.len() != 3)
    {
        return Err("expected MOCK_WORKLOAD version 1, scenario and nonempty invocation".into());
    }
    Scenario::parse(&config)?;
    Ok(config)
}

// A pending call and its completion fold into a single visible card.
pub(crate) fn history(items: usize) -> Vec<Value> {
    let mut updates = Vec::new();
    for i in 1..=items {
        match i % 3 {
            1 => updates.push(json!({
                "sessionUpdate": "user_message_chunk",
                "content": {"type": "text", "text": format!("**Question {i}**")}
            })),
            2 => {
                let id = format!("call_{i}");
                updates.push(json!({
                    "sessionUpdate": "tool_call", "toolCallId": id,
                    "title": format!("Tool {i}"), "kind": "execute", "status": "pending"
                }));
                updates.push(json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"
                }));
            }
            _ => updates.push(json!({
                "sessionUpdate": "agent_message_chunk", "messageId": format!("answer_{i}"),
                "content": {"type": "text", "text": format!("```text\nAnswer {i}\n```")}
            })),
        }
    }
    updates
}

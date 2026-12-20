//! The controller starts both mocks for each invocation. Only the Code
//! scenario changes the review chat.

use std::fmt::Write;
use std::path::Path;

use serde_json::Value;

use crate::state::{now_ms, text_part, Chat, FileDiff, Message, Session, Step};

pub(crate) fn read(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("MOCK_WORKLOAD: {error}"))?;
    let run: Value =
        serde_json::from_slice(&bytes).map_err(|error| format!("MOCK_WORKLOAD: {error}"))?;
    if run["version"] != 1 {
        return Err("unsupported workload version".to_owned());
    }
    if !matches!(
        run["scenario"].as_str(),
        Some(
            "seeded"
                | "history-50"
                | "history-200"
                | "history-600"
                | "even"
                | "burst"
                | "slow"
                | "answer-delay"
                | "load-delay"
                | "recovery"
                | "code-diff"
        )
    ) {
        return Err("unknown workload scenario".to_owned());
    }
    if run["invocation"]
        .as_str()
        .is_none_or(|id| id.trim().is_empty())
    {
        return Err("missing workload invocation".to_owned());
    }
    Ok(run)
}

pub(crate) fn seed_diff(reviewed: &mut Chat) {
    const FILES: u32 = 100;
    const LINES: u32 = 20;

    reviewed.session.diff_history_reads = Some(0);
    reviewed.diff = (1..=FILES).map(|number| {
        let file = format!("fixture-{number:03}.txt");
        let mut patch = format!(
            "Index: {file}\n===================================================================\n--- {file}\n+++ {file}\n@@ -0,0 +1,{LINES} @@\n"
        );
        for line in 1..=LINES {
            writeln!(patch, "+File {number} line {line}").expect("writing to a string");
        }
        FileDiff { file, patch, additions: LINES, deletions: 0, status: "added".to_owned() }
    }).collect();

    // The manager, pull and session routes describe the same working tree.
    let stat = reviewed.stat.as_mut().expect("review chat compare");
    stat.files = FILES;
    stat.additions = FILES * LINES;
    stat.deletions = 0;
    let pull = reviewed
        .pulls
        .first_mut()
        .and_then(|pull| pull.counts.as_mut())
        .expect("review chat pull counts");
    pull.changed_files = stat.files;
    pull.additions = stat.additions;
    pull.deletions = stat.deletions;
}

/// The second open must replace cached history with a visibly different transcript.
pub(crate) fn refresh_history(session: &mut Session) -> bool {
    let Some(reads) = &mut session.diff_history_reads else {
        return false;
    };
    *reads = reads.saturating_add(1);
    if *reads != 2 {
        return false;
    }
    session.messages.push(Message {
        id: "msg_refresh".to_owned(),
        role: "assistant".to_owned(),
        created_ms: now_ms(),
        parts: vec![text_part("prt_refresh", "History refreshed.")],
    });
    true
}

/// Preserve the reply across reopen. Each SSE update carries the entire part.
pub(crate) fn record_step(session: &mut Session, step: &Step) {
    if session.diff_history_reads.is_none() {
        return;
    }
    match step {
        Step::Message { id, role } => session.messages.push(Message {
            id: id.clone(),
            role: role.clone(),
            created_ms: now_ms(),
            parts: Vec::new(),
        }),
        Step::Part { message, part } => {
            let Some(reply) = session.messages.iter_mut().rev().find(|m| m.id == *message) else {
                return;
            };
            if let Some(previous) = reply.parts.iter_mut().find(|p| p.id == part.id) {
                previous.clone_from(part);
            } else {
                reply.parts.push(part.clone());
            }
        }
        Step::Ask(_) | Step::Idle | Step::Beat(_) => {}
    }
}

//! What the mock does when a prompt arrives.
//!
//! `mock-goose-server/src/turn.rs`'s job on the other wire, and its reason: a
//! fake that only LISTS is worth much less than one that can stream a reply,
//! because half the app's behaviour — the growing transcript, the tool that
//! finishes, the permission that blocks, the Stop button — only exists while a
//! turn is in flight.
//!
//! Prompt keywords, the same idea as the goose mock's:
//!
//!   "slow"   — a long stream, so there is time to press Stop
//!   "ask"    — park a permission and wait for the answer
//!   "fail"   — a tool that ends in error
//!   "notool" — text only

use serde_json::Value;

use crate::state::{now, now_ms, Ask, Message, Part, State, Step};

/// One beat, in milliseconds. Slow enough to watch, fast enough that a test
/// driving this does not spend its budget waiting.
const BEAT: u64 = 260;

pub(crate) fn script(prompt: &str) -> Vec<Step> {
    let p = prompt.to_lowercase();
    let msg = "msg_turn".to_owned();
    let mut steps = vec![Step::Message {
        id: msg.clone(),
        role: "assistant".to_owned(),
    }];

    // A reasoning part first, because the transcript folds those into a
    // collapsed "Thought for …" and nothing else in the fixtures exercises it.
    steps.push(Step::Beat(BEAT));
    steps.push(Step::Part {
        message: msg.clone(),
        part: text(
            "prt_think",
            "reasoning",
            "Reading the tree before I touch anything.",
        ),
    });

    if !p.contains("notool") {
        steps.push(Step::Beat(BEAT));
        steps.push(Step::Part {
            message: msg.clone(),
            part: crate::routes::tool_part(
                "prt_tool",
                "read",
                "src/shell/desktop/home.rs",
                "running",
                "",
            ),
        });
        steps.push(Step::Beat(BEAT * 2));
        steps.push(Step::Part {
            message: msg.clone(),
            part: crate::routes::tool_part(
                "prt_tool",
                "read",
                "src/shell/desktop/home.rs",
                if p.contains("fail") {
                    "error"
                } else {
                    "completed"
                },
                if p.contains("fail") {
                    "No such file or directory"
                } else {
                    "1793 lines"
                },
            ),
        });
    }

    // The reply, a sentence at a time, so the transcript visibly grows.
    let sentences: &[&str] = if p.contains("slow") {
        &[
            "Working through it.",
            " The board groups working trees by repo, so the change belongs in `code_board`.",
            " Each group needs its own base branch only when every tree in it shares one.",
            " Two bases in one repo is a fact about the trees rather than the repo.",
            " I have made that the rule and left the heading empty otherwise.",
            " Running the suite now to see what else reads that function.",
        ]
    } else {
        &[
            "Done.",
            " The rows group by repo and the heading names a base only when every tree in the group was cut from the same one.",
        ]
    };
    let mut said = String::new();
    for s in sentences {
        said.push_str(s);
        steps.push(Step::Beat(BEAT));
        steps.push(Step::Part {
            message: msg.clone(),
            part: text("prt_say", "text", &said),
        });
    }

    if p.contains("ask") {
        steps.push(Step::Beat(BEAT));
        steps.push(Step::Ask(Ask {
            id: "per_live".to_owned(),
            kind: "bash".to_owned(),
            title: "Run the test suite".to_owned(),
            command: "cargo test --workspace".to_owned(),
        }));
        // Nothing after the ask: answering it is what pushes the rest, in
        // `routes::chat_server`. A turn parked on a question waits, which is
        // what the real one does.
        return steps;
    }

    steps.push(Step::Idle);
    steps
}

fn text(id: &str, kind: &str, body: &str) -> Part {
    Part {
        id: id.to_owned(),
        kind: kind.to_owned(),
        text: body.to_owned(),
        tool: None,
    }
}

pub(crate) fn start(state: &mut State, chat_id: &str, body: &Value) {
    let text = prompt_text(body);
    let asked = prompt_model(body);
    let variant = body
        .get("variant")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let steps = script(&text);
    state.pending.insert(chat_id.to_owned(), steps);
    if let Some(c) = state.chat_mut(chat_id) {
        // THE TURN IS THE WRITE. `OpenCode` has no "set this session's
        // model" call: whatever `prompt_async` names is copied onto the
        // session record, which is why both sheets say the pick applies
        // from the next message and mean it literally. Ignoring these
        // two left `GET /session` reporting the fixture's model for
        // ever, so a pick the app had already sent came back as a
        // disagreement the next time it reconciled.
        //
        // A turn that names neither leaves both alone rather than
        // clearing them — an unnamed model means "keep using this
        // chat's", not "forget it".
        if let Some(m) = asked {
            c.model = Some(m);
        }
        if let Some(v) = variant {
            c.effort = Some(v).filter(|v| !v.is_empty() && v != "default");
        }
        c.status = "running".to_owned();
        c.last_active = now();
        let n = c.session.messages.len() + 1;
        c.session.messages.push(Message {
            id: format!("msg_{n}"),
            role: "user".to_owned(),
            created_ms: now_ms(),
            parts: vec![Part {
                id: format!("prt_{n}u"),
                kind: "text".to_owned(),
                text,
                tool: None,
            }],
        });
    }
}

pub(crate) fn answer(state: &mut State, chat_id: String, answered: &str, body: &Value) {
    let once = body
        .get("response")
        .and_then(Value::as_str)
        .unwrap_or("once")
        .to_owned();
    if let Some(c) = state.chat_mut(&chat_id) {
        c.asks.retain(|a| a.id != answered);
        c.last_active = now();
        // An approved ask lets the parked turn finish; a rejection
        // ends it. Both are what the real thing does, and the app has
        // different transcripts for them.
        let n = c.session.messages.len() + 1;
        let said = if once == "reject" {
            "Stopped — I will leave the branch unpushed."
        } else {
            "Pushed. The branch is up and CI has started."
        };
        c.session.messages.push(Message {
            id: format!("msg_{n}"),
            role: "assistant".to_owned(),
            created_ms: now_ms(),
            parts: vec![Part {
                id: format!("prt_{n}a"),
                kind: "text".to_owned(),
                text: said.to_owned(),
                tool: None,
            }],
        });
    }
    state.pending.entry(chat_id).or_default().push(Step::Idle);
}

/// The text of a prompt, out of whichever shape the client sent.
fn prompt_text(body: &Value) -> String {
    body.get("parts")
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("")
        })
        .filter(|s| !s.is_empty())
        .or_else(|| {
            body.get("text")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        })
        .unwrap_or_default()
}

/// The model a prompt asked for, as `provider/id`.
///
/// The body carries it as `{"providerID": ..., "modelID": ...}` — note
/// `modelID` on the way in against `id` on the way back out in
/// `wire::session`, which is `OpenCode`'s own asymmetry and not a typo here.
fn prompt_model(body: &Value) -> Option<String> {
    let m = body.get("model")?;
    let provider = m.get("providerID").and_then(Value::as_str)?;
    let id = m.get("modelID").and_then(Value::as_str)?;
    (!provider.is_empty() && !id.is_empty()).then(|| format!("{provider}/{id}"))
}

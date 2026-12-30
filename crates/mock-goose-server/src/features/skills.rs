use serde_json::{json, Value};

use crate::rpc::Out;
use crate::state::{Fixtures, Shared};

use super::Handled;

const LIST: &str = "_goose/unstable/sources/list";

const OTHER_PROJECT: &str = "/Users/me/work/legacy";

pub(crate) fn handle(method: &str, params: &Value, state: &Shared, _out: &Out) -> Handled {
    if method != LIST {
        return None;
    }
    let (source_type, project_dir, include_project_sources) = read_request(params);
    let answer = answer_for(state, source_type);
    Some(list(
        source_type,
        project_dir,
        include_project_sources,
        answer,
    ))
}

fn read_request(params: &Value) -> (&str, Option<&str>, bool) {
    (
        params.get("type").and_then(Value::as_str).unwrap_or(""),
        params.get("projectDir").and_then(Value::as_str),
        params
            .get("includeProjectSources")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    )
}

#[derive(Clone, Copy, Debug)]
enum Answer {
    Populated,
    Empty,
    Failed,
}

fn answer_for(state: &Shared, source_type: &str) -> Answer {
    let mut state = state.lock().unwrap();
    match state.fixtures {
        Fixtures::Empty => Answer::Empty,
        Fixtures::Broken if source_type == "skill" => {
            if std::mem::replace(&mut state.skills_broken_spent, true) {
                Answer::Populated
            } else {
                Answer::Failed
            }
        }
        Fixtures::Broken | Fixtures::Full => Answer::Populated,
    }
}

fn list(
    source_type: &str,
    project_dir: Option<&str>,
    include_project_sources: bool,
    answer: Answer,
) -> Result<Value, (i64, String)> {
    if !matches!(
        source_type,
        "skill" | "builtinSkill" | "recipe" | "subrecipe" | "agent" | "project"
    ) {
        return Err((-32602, format!("unknown source type: {source_type}")));
    }
    let sources = match answer {
        Answer::Failed => {
            return Err((
                -32603,
                "failed to read /Users/me/.agents/skills: Permission denied (os error 13)"
                    .to_string(),
            ))
        }
        Answer::Empty => Vec::new(),
        Answer::Populated => populated(source_type, project_dir, include_project_sources),
    };
    Ok(json!({ "sources": sources }))
}

fn populated(
    source_type: &str,
    project_dir: Option<&str>,
    include_project_sources: bool,
) -> Vec<Value> {
    match source_type {
        "builtinSkill" => vec![subagents(), doc_guide()],
        "skill" => {
            let mut sources = vec![incident_postmortem(), code_review(), pdf_form_filling()];
            let working_dir = project_dir.map(str::trim).filter(|dir| !dir.is_empty());
            if let Some(dir) = working_dir {
                sources.push(deploy(dir));
            }
            if include_project_sources && working_dir != Some(OTHER_PROJECT) {
                sources.push(release_notes());
            }
            sources
        }
        _ => Vec::new(),
    }
}

fn code_review() -> Value {
    json!({
        "type": "skill",
        "name": "code-review",
        "description": "Review a diff the way this team reviews diffs.",
        "content": "---\nname: code-review\n\
                    description: Review a diff the way this team reviews diffs.\n---\n\n\
                    # Code review\n\nStart with the tests. If a change has no \
                    test, ask what would have caught it.\n",
        "path": "/Users/me/.agents/skills/code-review",
        "global": true,
        "writable": true
    })
}

fn pdf_form_filling() -> Value {
    json!({
        "type": "skill",
        "name": "pdf-form-filling",
        "description": "Fill a PDF form from a table of answers, then flatten it so nothing can be typed over.",
        "content": "---\nname: pdf-form-filling\n\
                    description: Fill a PDF form from a table of answers, then flatten it so \
                    nothing can be typed over.\n---\n\n\
                    # Filling a PDF form\n\nMatch the columns to field names with `field-map.json` \
                    before writing anything; a form filled against the wrong map looks right and \
                    says something else.\n",
        "path": "/Applications/Goose.app/Contents/Resources/skills/pdf-form-filling",
        "global": true,
        "writable": false,
        "supportingFiles": [
            "/Applications/Goose.app/Contents/Resources/skills/pdf-form-filling/field-map.json"
        ]
    })
}

fn incident_postmortem() -> Value {
    json!({
        "type": "skill",
        "name": "incident-postmortem-timeline-reconstruction-and-follow-up-assignment",
        "description": "Reconstruct the timeline of an incident from the alert history, the \
                        deploy log and the chat transcript, name the moment each signal was \
                        first visible to a human, and draft the follow-up actions with an owner \
                        against every one of them. Ask before writing anything back to the \
                        incident record itself.",
        "content": "---\nname: incident-postmortem-timeline-reconstruction-and-follow-up-assignment\n\
                    description: Reconstruct the timeline of an incident from the alert history, \
                    the deploy log and the chat transcript, name the moment each signal was first \
                    visible to a human, and draft the follow-up actions with an owner against \
                    every one of them. Ask before writing anything back to the incident record \
                    itself.\n---\n\n\
                    # Postmortem\n\nBuild the timeline before you build the story. Every line \
                    gets a source and a timestamp, and anything you cannot source stays out of \
                    it.\n",
        "path": "/Users/me/.agents/skills/incident-postmortem-timeline-reconstruction-and-follow-up-assignment",
        "global": true,
        "writable": true
    })
}

fn deploy(dir: &str) -> Value {
    json!({
        "type": "skill",
        "name": "deploy",
        "description": "Ship the pilot service, including the rollback.",
        "content": format!(
            "---\nname: deploy\ndescription: Ship the pilot service, including the rollback.\n\
             workingDir: {dir}\n---\n\n\
             # Deploy\n\n1. Run the migration.\n2. Watch the error rate for ten minutes.\n"
        ),
        "path": format!("{dir}/.agents/skills/deploy"),
        "global": false,
        "writable": true,
        "supportingFiles": [
            format!("{dir}/.agents/skills/deploy/runbook.md"),
            format!("{dir}/.agents/skills/deploy/rollback.sh"),
        ],
        "properties": {"workingDir": dir}
    })
}

fn release_notes() -> Value {
    json!({
        "type": "skill",
        "name": "release-notes",
        "description": "Turn a range of merged pull requests into notes a customer would read.",
        "content": "---\nname: release-notes\n\
                    description: Turn a range of merged pull requests into notes a customer \
                    would read.\n---\n\n\
                    # Release notes\n\nGroup by what changed for the user, not by which service \
                    changed. A line nobody outside the team can parse is a line to cut.\n",
        "path": format!("{OTHER_PROJECT}/.agents/skills/release-notes"),
        "global": false,
        "writable": true,
        "properties": {"projectName": "Legacy billing", "projectDir": OTHER_PROJECT}
    })
}

fn doc_guide() -> Value {
    json!({
        "type": "builtinSkill",
        "name": "goose-doc-guide",
        "description": "Write documentation the way the goose docs are written.",
        "content": "---\nname: goose-doc-guide\n\
                    description: Write documentation the way the goose docs are written.\n---\n\n\
                    # Writing docs\n\nSay what it does before you say how.\n",
        "path": "builtin://skills/goose-doc-guide",
        "global": true,
        "writable": true
    })
}

fn subagents() -> Value {
    json!({
        "type": "builtinSkill",
        "name": "subagents",
        "description": "Hand a piece of work to a subagent, and know when not to.",
        "content": "---\nname: subagents\n\
                    description: Hand a piece of work to a subagent, and know when not to.\n---\n\n\
                    # Subagents\n\nDelegate a search, not a decision. A subagent returns what it \
                    found; what to do about it is still yours.\n",
        "path": "builtin://skills/subagents",
        "global": true,
        "writable": true
    })
}

#[cfg(test)]
#[expect(
    clippy::panic,
    reason = "test assertions: a panic naming the offending fixture is the check"
)]
mod tests;

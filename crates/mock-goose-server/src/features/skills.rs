//! Skills, which goose serves as *sources*: one method, `sources/list`,
//! narrowed by the `type` in the request.
//!
//! The two types the app asks for are answered from separate arms on purpose.
//! The client makes two calls and merges them, and the whole reason it does
//! that instead of a `Promise.all` is that one of them can fail while the
//! other succeeds — so [`Fixtures::Broken`] here fails exactly one of them,
//! and the partial path is something a test can actually walk. It fails that
//! half *once*: a mock that stayed broken would leave the screen's recovery —
//! the pull gesture — with nothing to prove.
//!
//! # What the fixtures are for
//!
//! Each one is a state the app draws and nothing else here would reach:
//!
//!   - a filesystem skill marked read-only, which is the only shape that makes
//!     `SourceEntry::is_editable` false without the entry being built in, and
//!     therefore the only way to see the detail screen's "Read-only" fact;
//!   - one supporting file on that skill and two on `deploy`, because "1 file"
//!     and "2 files" are different sentences;
//!   - a name and a description at the length a real skill reaches, which is
//!     what `docs/audit.js` stress-substitutes into a row before it measures;
//!   - two built-ins, so the built-in half is a list rather than a row;
//!   - and all of them in *discovery* order rather than name order, so the
//!     ordering the app shows is the client's `sort_entries` doing its job and
//!     not the fixtures happening to be alphabetical.
//!
//! # Two things the schema decides for us
//!
//! `writable` carries `#[serde(default)]` and no `skip_serializing_if`
//! (`goose-sdk-types` `custom_requests.rs`), so goose sends it on every entry
//! including the false ones. `supportingFiles` and `properties` do carry
//! `skip_serializing_if`, so an entry with neither arrives with those keys
//! *absent* rather than as `[]` and `{}` — which is the common case, and one
//! the client only exercises if the mock leaves them out too.

use serde_json::{json, Value};

use crate::rpc::Out;
use crate::state::{Fixtures, Shared};

use super::Handled;

const LIST: &str = "_goose/unstable/sources/list";

/// The one other project in the mock's registry: somewhere `includeProjectSources`
/// can reach that the client's own `projectDir` never points at.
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

/// Read the three fields of a `sources/list` request, in the only spellings
/// goose reads them in.
///
/// goose's request type is `rename_all = "camelCase"` and sets no
/// `deny_unknown_fields`, so `project_dir` is not a synonym for `projectDir` —
/// it is a key the real server reads straight past, leaving the field's
/// default behind. A mock generous enough to accept both would sign off a
/// client that then comes back empty against goose, which is the one failure
/// this crate exists to make loud.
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

/// What one call answers with, once the fixture switch has had its say.
#[derive(Clone, Copy, Debug)]
enum Answer {
    /// Everything the mock has of that type.
    Populated,
    /// `[]` — the zero state each screen draws.
    Empty,
    /// The filesystem half is down. Only ever handed to `skill`: the built-in
    /// half is served from memory on a real server, so a directory read is not
    /// a way for it to fail.
    Failed,
}

/// Decide what this call answers with, spending [`Fixtures::Broken`]'s one
/// failure if this is the call it belongs to.
///
/// The failure is a directory read, so it belongs to the half that reads
/// directories, and it is spent rather than permanent so the screen's
/// error-then-retry path is walkable: the first list is missing its filesystem
/// skills, the pull gesture brings them back.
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
    // goose rejects a type it cannot list rather than answering an empty
    // array, and the client's `SourceType` is closed — so a request for
    // something else is a bug worth surfacing, not a quiet `[]`. The reason
    // rides in `data`, where goose puts its reasons and the client looks.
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

/// Everything the mock has of one type, in the order a walk would have found
/// it.
fn populated(
    source_type: &str,
    project_dir: Option<&str>,
    include_project_sources: bool,
) -> Vec<Value> {
    match source_type {
        // Unsorted, and the flag below is ignored here on purpose: goose only
        // honours `includeProjectSources` on the filesystem arm, because
        // built-ins do not live in a project.
        "builtinSkill" => vec![subagents(), doc_guide()],
        "skill" => {
            // Discovery order: a directory walk returns what it finds, not an
            // alphabetised list. Fixtures that happened to be sorted would let
            // the client's `sort_entries` be deleted with every test still
            // green.
            let mut sources = vec![incident_postmortem(), code_review(), pdf_form_filling()];
            // goose's `discover_skills` walks the global directories whatever
            // it is given and only adds the project's when it has a path —
            // which is what the app's degraded state depends on.
            let working_dir = project_dir.map(str::trim).filter(|dir| !dir.is_empty());
            if let Some(dir) = working_dir {
                sources.push(deploy(dir));
            }
            // `includeProjectSources` sends goose round the *other* projects in
            // its registry, skipping the one it has already walked and tagging
            // what it finds with where it came from
            // (`list_sources_with_roots`, `crates/goose/src/sources.rs`).
            if include_project_sources && working_dir != Some(OTHER_PROJECT) {
                sources.push(release_notes());
            }
            sources
        }
        // The other four types exist on the wire and this feature never asks
        // for them. Empty is honest: the mock has no recipes.
        _ => Vec::new(),
    }
}

/// A writable skill in the user's global directory.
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

/// A filesystem skill the server marked read-only.
///
/// Bundled with the client rather than written by the user, which is the case
/// the schema names in as many words: "Client-provided bundled sources are
/// returned as read-only". It is the only entry here that is neither editable
/// nor built in, so without it that branch of `SourceEntry::is_editable` — and
/// the "Read-only" fact the detail screen draws from it — cannot be seen in
/// the running app at all. Its single supporting file is the other reason it
/// exists: `deploy` only ever exercises the plural.
///
/// `global: true` because the flag's only other meaning is "inside a project",
/// and a skill shipped in the desktop bundle is not in one.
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

/// The stress entry: a name and a description at the length a real one
/// reaches.
///
/// `docs/audit.js` substitutes the longest text the server could plausibly
/// send into a list row and re-measures it. With only short fixtures it
/// reports clean over markup nothing has ever pushed on — so 68 characters of
/// name and ~300 of description are not a joke value but what a team that
/// names a skill after the document it produces actually writes. A test below
/// holds the lengths against a well-meaning tidy.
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

/// A project skill with files beside it — the entry that exercises the row's
/// file count and the detail screen's second fact.
///
/// `workingDir` sits in the frontmatter as well as in `properties` because
/// that is where goose gets `properties` from: every frontmatter key beyond
/// `name` and `description` lands there verbatim.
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

/// A skill from *another* project in goose's registry, tagged with where it
/// came from — what `includeProjectSources` is asking for.
///
/// `projectName` and `projectDir` are the one pair in `properties` that is not
/// frontmatter: goose inserts them as it walks each registered project, and
/// they are how a client tells a skill belonging to the project it is pointed
/// at from one it merely knows about.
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

/// A built-in, `writable: true` and all — which is what goose really sends
/// (`builtin_skill_entry` rewrites the type and the path and leaves the flag
/// alone), and the reason `SourceEntry::is_editable` reads the type first.
///
/// No `supportingFiles`, and not because it happens to have none:
/// `builtin_skill_entry` clears them on its way out.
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

/// The second built-in, so "built-ins" is a list rather than a row. A screen
/// that has only ever rendered one of something hides whatever it does with
/// two, and the merge that interleaves them with filesystem skills has nothing
/// to interleave.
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

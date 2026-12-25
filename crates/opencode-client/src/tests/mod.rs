mod diffstat;

use super::*;
use crate::chat::{config_model, prompt_body, ProviderCatalog};
use crate::events::{dispatch_event, parse_sse_frame, take_event_frame};
use crate::manager::{parse_pulls, parse_pulls_by_chat, urlencode};
use serde_json::json;

/// Both routes carry the same providers under different keys, so a build
/// that fills in both must not hand back every model twice: two entries
/// with the same reference are indistinguishable in a picker.
#[test]
fn a_model_on_both_keys_is_returned_once() {
    let raw = json!({
        "providers": [{"id": "anthropic", "models": {
            "claude-sonnet-4-5": {"name": "Claude Sonnet 4.5"}
        }}],
        "all": [{"id": "anthropic", "models": {
            "claude-sonnet-4-5": {"name": "Claude Sonnet 4.5"}
        }}]
    });
    let models = serde_json::from_value::<ProviderCatalog>(raw)
        .unwrap()
        .models();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].reference(), "anthropic/claude-sonnet-4-5");
}

/// The same model id offered by two providers is two different models —
/// one direct, one proxied — and both have to survive the flattening.
#[test]
fn the_same_id_from_two_providers_is_two_models() {
    let raw = json!({
        "providers": [
            {"id": "anthropic", "models": {
                "claude-sonnet-4-5": {"name": "Claude Sonnet 4.5"}
            }},
            {"id": "opencode", "models": {
                "claude-sonnet-4-5": {"name": "Claude Sonnet 4.5"}
            }}
        ]
    });
    let models = serde_json::from_value::<ProviderCatalog>(raw)
        .unwrap()
        .models();
    let refs: Vec<String> = models.iter().map(ModelInfo::reference).collect();
    assert_eq!(
        refs,
        ["anthropic/claude-sonnet-4-5", "opencode/claude-sonnet-4-5"]
    );
}

#[test]
fn dispatches_part_updated_with_delta() {
    let raw = json!({
        "type": "message.part.updated",
        "properties": {
            "part": {
                "id": "prt_1", "messageID": "msg_1", "sessionID": "ses_1",
                "type": "text", "text": "Hello wor"
            },
            "delta": "ld"
        }
    });
    match dispatch_event(raw) {
        CodeEvent::PartUpdated { part, delta } => {
            assert_eq!(part.id, "prt_1");
            assert_eq!(part.kind, "text");
            assert_eq!(delta.as_deref(), Some("ld"));
        }
        other => panic!("wrong event: {other:?}"),
    }
}

/// The server expands a `text/plain` attachment into two text parts of
/// its own — one of them the whole file — and flags them. A part that
/// arrives without the flag is something somebody actually said.
#[test]
fn a_parts_synthetic_flag_survives_the_wire() {
    let part = |raw: Value| match dispatch_event(json!({
        "type": "message.part.updated",
        "properties": {"part": raw}
    })) {
        CodeEvent::PartUpdated { part, .. } => part,
        other => panic!("wrong event: {other:?}"),
    };
    assert!(
        part(json!({
            "id": "prt_2", "messageID": "msg_1", "sessionID": "ses_1",
            "type": "text", "text": "# notes", "synthetic": true
        }))
        .synthetic
    );
    assert!(
        !part(json!({
            "id": "prt_1", "messageID": "msg_1", "sessionID": "ses_1",
            "type": "text", "text": "look at this"
        }))
        .synthetic,
        "an ordinary part carries no flag at all"
    );
}

/// The message record is what tells the transcript a new turn has started
/// and which session it belongs to. The parts that follow hang off it, so
/// losing this event leaves them with nothing to attach to.
#[test]
fn dispatches_the_message_record_and_degrades_without_one() {
    match dispatch_event(json!({
        "type": "message.updated",
        "properties": {"info": {"id": "msg_1", "role": "assistant", "sessionID": "ses_1"}}
    })) {
        CodeEvent::MessageUpdated { info } => {
            assert_eq!(info.id, "msg_1");
            assert_eq!(info.role, "assistant");
            assert_eq!(info.session_id, "ses_1");
        }
        other => panic!("wrong event: {other:?}"),
    }
    // A record in a shape this client cannot read still announced that
    // something changed, so the event survives with an empty record rather
    // than turning into a different kind of event entirely.
    match dispatch_event(json!({"type": "message.updated", "properties": {"info": 7}})) {
        CodeEvent::MessageUpdated { info } => assert_eq!(info.id, ""),
        other => panic!("wrong event: {other:?}"),
    }
}

/// The id is the only way to answer an ask. One without it must not open a
/// card the reader cannot dismiss and the server will never hear back on.
#[test]
fn a_permission_event_with_no_id_is_not_an_ask() {
    match dispatch_event(json!({
        "type": "permission.updated",
        "properties": {"sessionID": "ses_1", "title": "Run git push"}
    })) {
        CodeEvent::Unknown { tag, raw } => {
            assert_eq!(tag, "permission.updated");
            assert_eq!(
                raw["title"],
                json!("Run git push"),
                "the payload is kept so the event can be diagnosed rather than vanishing"
            );
        }
        other => panic!("wrong event: {other:?}"),
    }
}

/// The reply event is what closes a card answered somewhere else — the
/// desktop, a second phone, or the server timing the ask out. Two spellings
/// of the same id are in the wild, and a card matched on neither is a card
/// that never goes away.
#[test]
fn a_replied_permission_is_identified_by_either_spelling_of_its_id() {
    let id = |props: Value| match dispatch_event(
        json!({"type": "permission.replied", "properties": props}),
    ) {
        CodeEvent::PermissionReplied { id } => id,
        other => panic!("wrong event: {other:?}"),
    };
    assert_eq!(id(json!({"permissionID": "per_1"})), "per_1");
    assert_eq!(id(json!({"id": "per_2"})), "per_2");
    assert_eq!(
        id(json!({"sessionID": "ses_1"})),
        "",
        "a reply naming no ask closes no card, and must not close an arbitrary one"
    );
}

/// Frames end at a blank line and nowhere else. A buffer holding half a
/// frame that gets drained anyway is a JSON document parsed without its
/// beginning: the event is dropped and the token that arrived with it is
/// never drawn.
#[test]
fn a_frame_boundary_is_only_a_blank_line() {
    assert_eq!(
        take_event_frame(&mut b"data: {}\n\ndata: {".to_vec(), false),
        Some(b"data: {}\n\n".to_vec())
    );
    assert_eq!(take_event_frame(&mut b"data: {}\n".to_vec(), false), None);
    assert_eq!(take_event_frame(&mut Vec::new(), false), None);
}

/// The stream carries frames that are not events: comments and bare
/// `event:` lines keep the connection warm, and the heartbeat is a real
/// event this client swallows rather than repainting the UI ten times a
/// minute for.
#[test]
fn a_frame_carrying_nothing_to_act_on_is_not_an_event() {
    assert!(parse_sse_frame(b": keep-alive\n\n").is_none());
    assert!(parse_sse_frame(b"event: ping\n\n").is_none());
    assert!(
        parse_sse_frame(b"data: not json at all\n\n").is_none(),
        "a frame this client cannot parse is skipped, not guessed at"
    );
    assert!(
        parse_sse_frame(b"data: {\"type\":\"server.heartbeat\"}\n\n").is_none(),
        "a heartbeat delivered as an Unknown event would wake the caller every 10s"
    );
}

#[test]
fn dispatches_global_envelope() {
    let raw = json!({
        "directory": "/chat/workspace",
        "payload": {"type": "session.idle", "properties": {"sessionID": "ses_9"}}
    });
    match dispatch_event(raw) {
        CodeEvent::SessionIdle { session_id } => assert_eq!(session_id, "ses_9"),
        other => panic!("wrong event: {other:?}"),
    }
}

#[test]
fn dispatches_permission() {
    let raw = json!({
        "type": "permission.updated",
        "properties": {
            "id": "perm_1", "sessionID": "ses_1", "type": "bash",
            "title": "Run git push", "metadata": {"command": "git push"}
        }
    });
    match dispatch_event(raw) {
        CodeEvent::PermissionAsked(p) => {
            assert_eq!(p.id, "perm_1");
            assert_eq!(p.title, "Run git push");
        }
        other => panic!("wrong event: {other:?}"),
    }
}

#[test]
fn sse_frame_parsing_joins_data_lines() {
    let frame =
        b"event: message\ndata: {\"type\":\"server.connected\",\ndata: \"properties\":{}}\n\n";
    match parse_sse_frame(frame) {
        Some(CodeEvent::Connected) => {}
        other => panic!("wrong parse: {other:?}"),
    }
}

#[test]
fn unknown_events_are_preserved() {
    let raw = json!({"type": "todo.updated", "properties": {"x": 1}});
    match dispatch_event(raw) {
        CodeEvent::Unknown { tag, .. } => assert_eq!(tag, "todo.updated"),
        other => panic!("wrong event: {other:?}"),
    }
}

#[test]
fn session_carries_its_model_and_effort() {
    let raw = json!({
        "id": "ses_1", "title": "t", "directory": "/chat/workspace",
        "version": "1.0.0", "projectID": "p", "slug": "s",
        "time": {"created": 1, "updated": 2},
        "model": {"id": "deepseek-v4", "providerID": "opencode", "variant": "high"}
    });
    let s: SessionMeta = serde_json::from_value(raw).unwrap();
    let model = s.model.unwrap_or_default();
    assert_eq!(model.reference().as_deref(), Some("opencode/deepseek-v4"));
    assert_eq!(model.effort(), Some("high"));
}

/// `default` is how `OpenCode` records "the turn asked for no variant", so
/// it must not show up as a chosen effort tier.
#[test]
fn default_variant_is_not_an_effort() {
    let model = SessionModel {
        id: "minimax-m2.7".into(),
        provider_id: "opencode".into(),
        variant: Some("default".into()),
    };
    assert_eq!(model.effort(), None);
}

#[test]
fn catalog_decodes_from_either_route() {
    let models = json!({
        "gpt-5.2": {
            "id": "gpt-5.2", "providerID": "openai", "name": "GPT-5.2",
            "limit": {"context": 400_000.0, "output": 128_000.0},
            "variants": {"high": {}, "low": {}, "none": {}, "xhigh": {}}
        },
        "minimax-m2.7": {
            "id": "minimax-m2.7", "providerID": "opencode", "name": "MiniMax M2.7",
            "limit": {"context": 204_800}
        }
    });
    for body in [
        json!({"providers": [{"id": "x", "models": models}], "default": {}}),
        json!({"all": [{"id": "x", "models": models}], "default": {}, "connected": []}),
    ] {
        let catalog: ProviderCatalog = serde_json::from_value(body).unwrap();
        let all = catalog.models();
        assert_eq!(all.len(), 2);
        let gpt = all.iter().find(|m| m.id == "gpt-5.2").unwrap();
        assert_eq!(gpt.reference(), "openai/gpt-5.2");
        assert_eq!(gpt.limit.context_tokens(), Some(400_000));
        // Weakest first, not the alphabetical order the map decoded into.
        assert_eq!(gpt.efforts(), ["none", "low", "high", "xhigh"]);

        let mini = all.iter().find(|m| m.id == "minimax-m2.7").unwrap();
        assert!(mini.efforts().is_empty());
        assert_eq!(mini.limit.context_tokens(), Some(204_800));
    }
}

#[test]
fn a_model_with_no_declared_window_reports_none() {
    assert_eq!(ModelLimit::default().context_tokens(), None);
}

/// `GET /agent` as the SDK types describe it, decoded down to the four
/// fields the picker needs.
#[test]
fn an_agent_decodes_with_its_description_and_mode() {
    let raw = json!({
        "name": "plan",
        "description": "Read-only analysis. Cannot edit files.",
        "mode": "primary",
        "builtIn": true,
        "permission": {"edit": "deny", "bash": {"*": "ask"}},
        "tools": {"write": false},
        "options": {},
        "temperature": 0.2
    });
    let agent: Agent = serde_json::from_value(raw).unwrap();
    assert_eq!(agent.name, "plan");
    assert_eq!(
        agent.description.as_deref(),
        Some("Read-only analysis. Cannot edit files.")
    );
    assert_eq!(agent.mode, AgentMode::Primary);
    assert!(agent.built_in);
    assert!(agent.is_primary());
}

/// A subagent is invoked by another agent, never chosen by a person, so
/// it must not be offered as something a chat can run on.
#[test]
fn a_subagent_is_not_selectable_but_all_is() {
    let subagent: Agent = serde_json::from_value(json!({
        "name": "reviewer", "mode": "subagent", "builtIn": false
    }))
    .unwrap();
    assert!(!subagent.is_primary());

    let both: Agent = serde_json::from_value(json!({"name": "general", "mode": "all"})).unwrap();
    assert!(both.is_primary());
}

/// A mode this client has not heard of, or none at all, still names an
/// agent a person can pick — guessing "subagent" would make one word of
/// server vocabulary empty the whole picker.
#[test]
fn an_unknown_mode_is_still_selectable() {
    for raw in [
        json!({"name": "build"}),
        json!({"name": "build", "mode": null}),
        json!({"name": "build", "mode": "supervisor"}),
    ] {
        let agent: Agent = serde_json::from_value(raw).unwrap();
        assert_eq!(agent.mode, AgentMode::All);
        assert!(agent.is_primary());
    }
}

fn agents(rows: &[(&str, &str)]) -> Vec<Agent> {
    rows.iter()
        .map(|(name, mode)| serde_json::from_value(json!({"name": name, "mode": mode})).unwrap())
        .collect()
}

/// A pick outranks the server's own default, and an empty string is not a
/// pick — a server that sends `"agent": ""` has said nothing.
#[test]
fn a_pick_outranks_the_servers_own_default() {
    let list = agents(&[("build", "primary"), ("plan", "primary")]);
    assert_eq!(resolve_agent(Some("plan"), &list), Some("plan"));
    assert_eq!(resolve_agent(Some(""), &list), Some("build"));
    assert_eq!(resolve_agent(None, &list), Some("build"));
}

/// `build` wins wherever it sits, not just at the front: `GET /agent`
/// marks nothing as the default, so position must not stand in for one.
#[test]
fn the_default_agent_is_found_wherever_it_sits() {
    let list = agents(&[
        ("plan", "primary"),
        ("accept-edits", "all"),
        ("build", "primary"),
    ]);
    assert_eq!(resolve_agent(None, &list), Some(DEFAULT_AGENT));
}

/// With no `build`, the first agent that may hold a session wins — and a
/// subagent never does, whatever order it arrives in.
#[test]
fn a_server_without_build_falls_to_its_first_primary() {
    let list = agents(&[
        ("general", "subagent"),
        ("plan", "primary"),
        ("review", "primary"),
    ]);
    assert_eq!(resolve_agent(None, &list), Some("plan"));
}

/// Nothing selectable resolves to nothing: a chip must not name an agent
/// the server would refuse the turn for.
#[test]
fn nothing_selectable_resolves_to_nothing() {
    assert_eq!(resolve_agent(None, &[]), None);
    assert_eq!(
        resolve_agent(None, &agents(&[("general", "subagent")])),
        None
    );
}

/// The session record reports the agent its last turn ran as, beside the
/// model. An empty or absent one is not an answer.
#[test]
fn a_session_record_reports_the_agent_it_last_ran() {
    let with: SessionMeta =
        serde_json::from_value(json!({"id": "ses_1", "agent": "plan"})).unwrap();
    assert_eq!(with.agent(), Some("plan"));
    let blank: SessionMeta = serde_json::from_value(json!({"id": "ses_1", "agent": ""})).unwrap();
    assert_eq!(blank.agent(), None);
    let absent: SessionMeta = serde_json::from_value(json!({"id": "ses_1"})).unwrap();
    assert_eq!(absent.agent(), None);
}

/// The chat's resolved config names the model it really runs — and only a
/// non-empty string is a name.
#[test]
fn a_resolved_config_names_the_model_or_nothing() {
    assert_eq!(
        config_model(&json!({"model": "opencode/deepseek-v4-flash"})),
        Some("opencode/deepseek-v4-flash".to_owned())
    );
    assert_eq!(config_model(&json!({})), None);
    assert_eq!(config_model(&json!({"model": ""})), None);
    assert_eq!(config_model(&json!({"model": "  "})), None);
    assert_eq!(config_model(&json!({"model": 42})), None);
}

/// The manager's answer, default first and marked, decoded as the picker
/// needs it. `default` is a Rust keyword on both levels of this payload.
#[test]
fn a_branch_list_decodes_with_its_default_marked() {
    let raw = json!({
        "repo": "personal-ai-setup",
        "slug": "PhillipChaffee/personal-ai-setup",
        "default": "main",
        "truncated": false,
        "branches": [
            {"name": "main", "default": true},
            {"name": "claude/budget-note-fix", "default": false}
        ]
    });
    let list: RepoBranches = serde_json::from_value(raw).unwrap();
    assert_eq!(list.default_name(), Some("main"));
    assert_eq!(list.names(), ["main", "claude/budget-note-fix"]);
    assert!(!list.truncated);
}

/// A manager that could not read the default still answers with a usable
/// list — losing the label must not read as losing the branches.
#[test]
fn a_branch_list_without_a_default_is_still_a_list() {
    let list: RepoBranches = serde_json::from_value(json!({
        "default": "",
        "branches": [{"name": "main", "default": false}]
    }))
    .unwrap();
    assert_eq!(list.default_name(), None);
    assert_eq!(list.names(), ["main"]);
}

/// A repo name goes in a URL path. It comes from the owner's own
/// allowlist, so it is trusted — but not necessarily URL-safe.
#[test]
fn a_repo_name_is_encoded_into_its_path() {
    assert_eq!(urlencode("personal-ai-setup"), "personal-ai-setup");
    assert_eq!(
        urlencode("base-image-with-debugger"),
        "base-image-with-debugger"
    );
    assert_eq!(urlencode("a b"), "a%20b");
    assert_eq!(urlencode("a/b"), "a%2Fb");
}

/// The turn carries the agent beside the model and the tier, as a bare
/// name at the top level of the body.
#[test]
fn the_prompt_body_carries_model_tier_and_agent() {
    let body = prompt_body(
        &[PromptPart::text("ship it")],
        ModelRef::parse(Some("opencode/claude-sonnet-4-5"))
            .unwrap()
            .as_ref(),
        Some("high"),
        Some("plan"),
    );
    assert_eq!(
        body["model"],
        json!({"providerID": "opencode", "modelID": "claude-sonnet-4-5"})
    );
    assert_eq!(body["variant"], json!("high"));
    assert_eq!(body["agent"], json!("plan"));
    assert_eq!(body["parts"][0]["text"], json!("ship it"));
}

/// Nothing chosen means nothing sent: the session keeps what it has.
#[test]
fn an_unchosen_field_is_left_out_of_the_body() {
    let body = prompt_body(&[PromptPart::text("hello")], None, None, None);
    assert!(body.get("model").is_none());
    assert!(body.get("variant").is_none());
    assert!(body.get("agent").is_none());

    // Empty is not a choice either — it would name an agent called "".
    assert!(ModelRef::parse(Some("no-slash")).is_err());
    let blank = prompt_body(&[PromptPart::text("hello")], None, Some(""), Some(""));
    assert!(blank.get("model").is_none());
    assert!(blank.get("variant").is_none());
    assert!(blank.get("agent").is_none());
}

// ---------------------------------------------------------- pull requests

fn pull(extra: &Value) -> PullRequest {
    let mut raw = json!({
        "number": 12,
        "title": "Tighten the README quickstart",
        "state": "open",
        "draft": false,
        "mergeable": true,
        "checks": "passing",
        "url": "https://github.com/me/notes/pull/12",
        "head": "agent/notes-9f2c1a",
        "base": "main",
        "created_at": "2026-08-24T09:12:31Z",
        "updated_at": "2026-08-24T10:02:04Z"
    });
    if let (Some(base), Some(extra)) = (raw.as_object_mut(), extra.as_object()) {
        for (k, v) in extra {
            base.insert(k.clone(), v.clone());
        }
    }
    serde_json::from_value(raw).unwrap()
}

#[test]
fn a_pull_decodes_every_field_of_the_contract() {
    let list = parse_pulls(&json!({"pulls": [{
        "number": 12,
        "title": "Tighten the README quickstart",
        "state": "merged",
        "draft": false,
        "mergeable": null,
        "checks": "none",
        "url": "https://github.com/me/notes/pull/12",
        "head": "agent/notes-9f2c1a",
        "base": "main",
        "created_at": "2026-08-24T09:12:31Z",
        "updated_at": "2026-08-24T10:02:04Z"
    }]}));
    let [only] = list.as_slice() else {
        panic!("expected one pull, got {list:?}")
    };
    assert_eq!(only.number, 12);
    assert_eq!(only.state, PullState::Merged);
    assert_eq!(only.checks, Checks::None);
    assert_eq!(only.mergeable, None);
    assert_eq!(only.head, "agent/notes-9f2c1a");
    assert_eq!(only.base, "main");
    // The four size counts are the detail form's, and this fixture is the
    // shape a manager whose detail call raised sends: absent.
    assert_eq!(only.commits, None);
    assert_eq!(only.additions, None);
    assert_eq!(only.deletions, None);
    assert_eq!(only.changed_files, None);
    assert_eq!(only.diffstat(), None);
}

/// The four numbers off GitHub's detail form, and the distinction the
/// whole decode exists for: **a measured zero is not an absent field.**
///
/// `deletions: 0` says the branch removed nothing and is a fact; a missing
/// `deletions` says nobody looked. A `#[serde(default)] u32` would collapse
/// those two into the same `0`, and a screen reading it could not tell a
/// pure-addition pull request from an unmeasured one.
#[test]
fn the_size_counts_tell_a_measured_zero_apart_from_an_absent_field() {
    let sized = pull(&json!({
        "commits": 4, "additions": 77, "deletions": 0, "changed_files": 3
    }));
    assert_eq!(sized.commits, Some(4));
    assert_eq!(sized.additions, Some(77));
    assert_eq!(sized.deletions, Some(0));
    assert_eq!(sized.changed_files, Some(3));
    assert_eq!(sized.diffstat(), Some((77, 0)));

    let unmeasured = pull(&json!({}));
    assert_eq!(unmeasured.deletions, None);
    assert_ne!(
        unmeasured.deletions, sized.deletions,
        "\"nobody measured\" and \"measured zero\" must not be one value"
    );
}

/// Half a diffstat is not half an answer. `+77` printed with nothing
/// beside it reads as `−0`, which is a claim about deletions that no
/// server made — so the pair arrives whole or not at all.
#[test]
fn half_a_diffstat_is_no_diffstat() {
    assert_eq!(pull(&json!({"additions": 77})).diffstat(), None);
    assert_eq!(pull(&json!({"deletions": 33})).diffstat(), None);
    assert_eq!(
        pull(&json!({"additions": 77, "deletions": 33})).diffstat(),
        Some((77, 33))
    );
}

/// A state or a check summary this client has not heard of must not read
/// as "open" or "passing": between them those two decide whether the app
/// offers to merge.
#[test]
fn words_this_client_does_not_know_read_as_unknown() {
    let odd = pull(&json!({"state": "locked", "checks": "flaky"}));
    assert_eq!(odd.state, PullState::Unknown);
    assert_eq!(odd.checks, Checks::Unknown);
    assert!(!odd.is_mergeable());
}

/// A garbled entry loses itself, not the rest of the list.
#[test]
fn one_bad_entry_does_not_take_the_list_with_it() {
    let list = parse_pulls(&json!({"pulls": [
        {"number": "twelve"},
        {"number": 13, "state": "open", "url": "https://example.invalid/13"}
    ]}));
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].number, 13);
}

#[test]
fn a_body_without_a_pulls_array_is_no_pulls() {
    assert!(parse_pulls(&json!({"error": "unknown chat"})).is_empty());
    assert!(parse_pulls(&Value::Null).is_empty());
}

/// The plane's aggregate is a MAP, and its three answers are three
/// different claims: a list, an empty list, and no key at all.
///
/// An empty list is the manager saying "nothing is open" and is a
/// measurement. A missing key is a chat it could not answer for — named in
/// `unreachable` or `no_remote` — and it must not become an empty list on
/// the way in, because the caller merges and an empty list would overwrite
/// a good answer with "no pull requests".
#[test]
fn the_plane_aggregate_keeps_an_empty_list_apart_from_an_absent_chat() {
    let by_chat = parse_pulls_by_chat(&json!({
        "pulls": {
            "notes-1": [{"number": 13, "state": "open"}],
            "notes-2": [],
        },
        "as_of": 1_756_000_000.0,
        "unreachable": ["notes-3"],
        "no_remote": ["_probe-1"],
    }));
    assert_eq!(by_chat.len(), 2);
    assert_eq!(by_chat["notes-1"].len(), 1);
    assert_eq!(by_chat["notes-1"][0].number, 13);
    assert!(by_chat["notes-2"].is_empty(), "asked, and none are open");
    assert!(
        !by_chat.contains_key("notes-3"),
        "a chat GitHub would not answer for must not arrive as an empty \
             list, which reads as \"this branch has no pull request\""
    );
    assert!(!by_chat.contains_key("_probe-1"));
}

/// One chat's bad entry loses that entry; one chat's bad list loses that
/// chat; a body with no map at all loses everything and costs the caller
/// nothing, because it merges.
#[test]
fn a_garbled_aggregate_degrades_one_key_at_a_time() {
    let by_chat = parse_pulls_by_chat(&json!({"pulls": {
        "notes-1": [{"number": "twelve"}, {"number": 13}],
        "notes-2": "not a list",
    }}));
    assert_eq!(by_chat["notes-1"].len(), 1);
    assert!(!by_chat.contains_key("notes-2"));

    assert!(parse_pulls_by_chat(&json!({"pulls": []})).is_empty());
    assert!(parse_pulls_by_chat(&json!({"error": "no such route"})).is_empty());
    assert!(parse_pulls_by_chat(&Value::Null).is_empty());
}

fn meta(stat: &Value) -> ChatMeta {
    let mut raw = json!({"id": "notes-9f2c1a", "repo": "notes", "status": "stopped"});
    if !stat.is_null() {
        raw["stat"] = stat.clone();
    }
    serde_json::from_value(raw).unwrap()
}

/// The tree's own size, and the one distinction the decode exists for:
/// **an absent stat is not a measured zero.**
///
/// A branch that was never pushed 404s the compare and arrives with no
/// `stat` at all, which is the dominant steady state for a sleeping fleet;
/// a branch identical to its base arrives with every count at `0`, which is
/// a measurement. A `#[serde(default)] u32` would make those one answer.
#[test]
fn a_tree_that_was_never_measured_is_not_a_tree_that_changed_nothing() {
    let never_pushed = meta(&Value::Null);
    assert_eq!(never_pushed.stat, None);

    let identical = meta(&json!({
        "ahead": 0, "behind": 0, "commits": 0, "files": 0,
        "additions": 0, "deletions": 0, "truncated": false
    }));
    let identical = identical.stat.unwrap();
    assert_eq!(identical.ahead, Some(0));
    assert_eq!(identical.diffstat(), Some((0, 0)));
    assert_eq!(
        identical.total_diffstat(),
        Some((0, 0)),
        "`status: identical` is the one real all-zero compare, and it is a \
             number a total may add"
    );
}

/// Every field of the block the manager splices onto a chat.
#[test]
fn a_tree_stat_decodes_every_field_of_the_contract() {
    let stat = meta(&json!({
        "ahead": 3, "behind": 7, "commits": 3, "files": 2,
        "additions": 23, "deletions": 2, "truncated": false
    }))
    .stat
    .unwrap();
    assert_eq!(stat.ahead, Some(3));
    assert_eq!(stat.behind, Some(7));
    assert_eq!(
        stat.commits, stat.ahead,
        "the manager sends `ahead_by` for both"
    );
    assert_eq!(stat.files, Some(2));
    assert_eq!(stat.diffstat(), Some((23, 2)));
    assert!(!stat.truncated);
}

/// Half a diffstat is no diffstat here either, and a manager that sent one
/// count without the other is the only wire that can produce it — which is
/// why the per-field `Option` exists rather than a whole-block one.
#[test]
fn half_a_tree_diffstat_is_no_diffstat() {
    assert_eq!(
        meta(&json!({"additions": 77})).stat.unwrap().diffstat(),
        None
    );
    assert_eq!(
        meta(&json!({"deletions": 33})).stat.unwrap().diffstat(),
        None
    );
}

/// **A truncated stat may be drawn and may not be totalled.**
///
/// GitHub stops listing files at 300, so past the cap the three sums are
/// lower bounds while the three commit counts stay exact. One tree's row
/// can say so; a sum across trees cannot, because the reader would have no
/// way to tell a total of four trees from a lower bound on one of them.
#[test]
fn a_truncated_measurement_is_a_size_but_never_a_total() {
    let cut = meta(&json!({
        "ahead": 9, "behind": 1, "commits": 9, "files": 300,
        "additions": 12_040, "deletions": 8_113, "truncated": true
    }))
    .stat
    .unwrap();
    assert!(cut.truncated);
    assert_eq!(
        cut.ahead,
        Some(9),
        "the commit counts stay exact past the cap"
    );
    assert_eq!(cut.diffstat(), Some((12_040, 8_113)));
    assert_eq!(
        cut.total_diffstat(),
        None,
        "a lower bound inside a sum is a number with no name"
    );
}

/// The merge gate, case by case. Everything here is a state GitHub really
/// reports, and each one of them is a reason not to offer the button.
#[test]
fn merging_is_offered_only_when_github_says_it_can_merge() {
    assert!(pull(&json!({})).is_mergeable());
    // Checks that have not answered yet are not a refusal.
    assert!(pull(&json!({"checks": "pending"})).is_mergeable());
    assert!(pull(&json!({"checks": "none"})).is_mergeable());

    assert!(!pull(&json!({"checks": "failing"})).is_mergeable());
    assert!(!pull(&json!({"draft": true})).is_mergeable());
    assert!(!pull(&json!({"mergeable": false})).is_mergeable());
    // Still being computed: a wait, not a yes.
    assert!(!pull(&json!({"mergeable": null})).is_mergeable());
    assert!(!pull(&json!({"state": "merged"})).is_mergeable());
    assert!(!pull(&json!({"state": "closed"})).is_mergeable());
}

#[test]
fn a_merge_answer_carries_the_refreshed_row() {
    let outcome: MergeOutcome = serde_json::from_value(json!({
        "merged": true,
        "sha": "9f2c1ad",
        "pull": {"number": 12, "state": "merged", "mergeable": false}
    }))
    .unwrap();
    assert!(outcome.merged);
    assert_eq!(outcome.sha, "9f2c1ad");
    assert_eq!(outcome.pull.unwrap().state, PullState::Merged);
}

/// A manager that answers the merge without echoing the row must not make
/// a merge that happened look like a failure.
#[test]
fn a_merge_answer_without_a_row_still_decodes() {
    let outcome: MergeOutcome =
        serde_json::from_value(json!({"merged": true, "sha": "9f2c1ad"})).unwrap();
    assert!(outcome.merged);
    assert_eq!(outcome.pull, None);
}

/// What the user is shown when the manager refuses. The status code and
/// the JSON it arrived in are not part of the sentence.
#[test]
fn a_refusal_is_shown_as_the_servers_own_sentence() {
    let refused = CodeError::Status {
        status: 409,
        body: r##"{"error": "#12 conflicts with main — it needs a rebase."}"##.to_owned(),
    };
    assert_eq!(
        refused.message(),
        "#12 conflicts with main — it needs a rebase."
    );

    let github = CodeError::Status {
        status: 422,
        body: r#"{"error": "At least 1 approving review is required."}"#.to_owned(),
    };
    assert_eq!(github.message(), "At least 1 approving review is required.");
}

/// A body that is not the manager's error shape — an HTML 502 from the
/// gateway, or nothing at all — still has to say something.
#[test]
fn an_answer_with_no_sentence_falls_back_to_the_status() {
    for body in ["", "<html>502 Bad Gateway</html>", r#"{"error": "  "}"#] {
        let e = CodeError::Status {
            status: 502,
            body: body.to_owned(),
        };
        assert_eq!(e.message(), "server said 502");
    }
    assert_eq!(CodeError::Other("no route".into()).message(), "no route");
}

/// The prompt body is the one place this client writes `OpenCode`'s own
/// schema rather than reading it, so the shape is pinned against
/// `TextPartInput | FilePartInput` verbatim.
#[test]
fn prompt_parts_serialize_to_the_sdk_shapes() {
    let parts = vec![
        PromptPart::text("what changed here"),
        PromptPart::file("image/jpeg", "IMG_0042.jpg", "QUJD"),
        PromptPart::text_file("notes.md", "QUJD"),
    ];
    assert_eq!(
        serde_json::to_value(&parts).unwrap(),
        json!([
            {"type": "text", "text": "what changed here"},
            {"type": "file", "mime": "image/jpeg", "filename": "IMG_0042.jpg",
             "url": "data:image/jpeg;base64,QUJD"},
            // Declared text/plain whatever the file is called: that is the
            // one mime the server decodes and inlines.
            {"type": "file", "mime": "text/plain", "filename": "notes.md",
             "url": "data:text/plain;base64,QUJD"},
        ])
    );
}

/// History gives an attachment back as a file part, and the transcript
/// wants its bytes — but only from a `data:` URL. A `file:` URL names a
/// path inside the container, which this device cannot read.
#[test]
fn only_a_data_url_yields_bytes_to_the_transcript() {
    let part = |url: &str| Part {
        url: Some(url.to_owned()),
        ..Part::default()
    };
    assert_eq!(
        part("data:image/png;base64,QUJD").data_url_base64(),
        Some("QUJD")
    );
    assert_eq!(part("file:///chat/workspace/a.png").data_url_base64(), None);
    assert_eq!(part("data:text/plain,hello").data_url_base64(), None);
    assert_eq!(Part::default().data_url_base64(), None);
}

/// A file part decodes out of the same `message.part.updated` envelope
/// every other part arrives in, so the fold has something to work with.
#[test]
fn dispatches_a_file_part() {
    let raw = json!({
        "type": "message.part.updated",
        "properties": {"part": {
            "id": "prt_2", "messageID": "msg_1", "sessionID": "ses_1",
            "type": "file", "mime": "image/jpeg", "filename": "IMG_0042.jpg",
            "url": "data:image/jpeg;base64,QUJD"
        }}
    });
    match dispatch_event(raw) {
        CodeEvent::PartUpdated { part, .. } => {
            assert_eq!(part.kind, "file");
            assert_eq!(part.mime.as_deref(), Some("image/jpeg"));
            assert_eq!(part.filename.as_deref(), Some("IMG_0042.jpg"));
            assert_eq!(part.data_url_base64(), Some("QUJD"));
        }
        other => panic!("wrong event: {other:?}"),
    }
}

/// The aggregate's contract, verbatim: a chat's own permission payload
/// with `chatId` spliced in beside it. Both halves have to survive the
/// flatten, because an ask without its chat cannot be answered and a
/// chat without its ask is nothing to show.
#[test]
fn an_aggregate_entry_carries_both_its_chat_and_its_ask() {
    let raw = json!({
        "permissions": [{
            "chatId": "chat_a1",
            "id": "per_1",
            "sessionID": "ses_1",
            "type": "bash",
            "title": "Run git push",
            "metadata": {"command": "git push"}
        }],
        "unreachable": ["chat_b2"]
    });
    let report: PermissionReport = serde_json::from_value(raw).unwrap();
    assert_eq!(report.permissions.len(), 1);
    let ask = &report.permissions[0];
    assert_eq!(ask.chat_id, "chat_a1");
    assert_eq!(ask.permission.id, "per_1");
    assert_eq!(ask.permission.session_id, "ses_1");
    assert_eq!(ask.permission.kind, "bash");
    assert_eq!(ask.permission.title, "Run git push");
    assert_eq!(
        ask.permission
            .metadata
            .get("command")
            .and_then(Value::as_str),
        Some("git push")
    );
    assert_eq!(report.unreachable, ["chat_b2"]);
}

/// "Nothing is waiting on you" is the common answer and must not need the
/// optional half of the contract to be spelled out.
#[test]
fn an_empty_aggregate_needs_no_optional_keys() {
    let report: PermissionReport = serde_json::from_value(json!({"permissions": []})).unwrap();
    assert!(report.permissions.is_empty());
    assert!(report.unreachable.is_empty());
}

/// The contracted shape survives the strict decode, both halves of it.
#[test]
fn the_contracted_aggregate_decodes() {
    let report = CodeClient::decode_permission_report(json!({
        "permissions": [{
            "chatId": "chat_a1", "id": "per_1", "sessionID": "ses_1",
            "type": "bash", "title": "Run git push", "metadata": {}
        }],
        "unreachable": ["chat_b2"]
    }))
    .unwrap();
    assert_eq!(report.permissions.len(), 1);
    assert_eq!(report.unreachable, ["chat_b2"]);
}

/// A 2xx whose shape this client cannot read is not an answer, and above
/// all it is not "nothing is waiting on you anywhere" — that reading is
/// what clears every card on the list, which is the failure the aggregate
/// was built to remove rather than to cause.
#[test]
fn a_body_the_client_cannot_read_is_an_error_rather_than_an_empty_report() {
    for body in [
        // A manager that serialised Python's None for "none pending".
        json!({"permissions": null}),
        json!(null),
        // A map keyed by chat where the flat list was contracted.
        json!({"permissions": {"chat_a": []}}),
        // The bare-array shapes: serde would read the empty one as a
        // struct with every field defaulted.
        json!([]),
        json!([{"chatId": "chat_a", "id": "per_1"}]),
        // An auth or captive-portal page served with a 200 through the
        // tailnet front door.
        json!("<html>sign in</html>"),
    ] {
        assert!(
            CodeClient::decode_permission_report(body.clone()).is_err(),
            "{body} must not read as an empty report"
        );
    }
}

/// A manager that grows a field must not take the aggregate down with it:
/// unknown keys are ignored, at both levels.
#[test]
fn an_aggregate_tolerates_fields_it_has_not_heard_of() {
    let raw = json!({
        "permissions": [{
            "chatId": "chat_a1", "id": "per_1", "sessionID": "ses_1",
            "type": "bash", "title": "Run git push", "metadata": {},
            "askedAt": 1_756_000_000.0
        }],
        "unreachable": [],
        "scannedAt": 1_756_000_001.0
    });
    let report: PermissionReport = serde_json::from_value(raw).unwrap();
    assert_eq!(report.permissions.len(), 1);
    assert_eq!(report.permissions[0].chat_id, "chat_a1");
}

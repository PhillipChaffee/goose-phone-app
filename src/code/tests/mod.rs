mod account_cache;
mod session_choices;
use super::events::{fold_part_into, GapSink};
use super::review::{
    checks_label, mergeability_label, pull_state_label, row_checks_label, row_pull_word, sweep_due,
    sweep_wanted, PullsState, SWEEP_FLOOR_SECS,
};
use super::{
    merge_permission_report, poll_tick, status_label, ChatItem, ChatMeta, CodePermission, HashMap,
    HashSet, PermissionReport, Tab, Tick,
};
use opencode_client::{Checks, Part, PendingAsk, PullRequest, PullState};

#[test]
fn the_transcript_cache_reaches_the_disk() {
    use dioxus::prelude::*;
    fn nothing() -> Element {
        rsx! {}
    }
    let dir = crate::testkit::storage_dir();
    crate::testkit::in_storage_scope("cachedisk-", || {
        let _ = crate::testkit::render_settled(|_| {}, nothing);
    });
    super::drain_cache_writes();
    assert!(
        dir.join("cachedisk-code_cache").is_file(),
        "mounting the app wrote no code_cache file, so every launch opens \
         a previously-read chat with a cold fetch and A11 is unmet"
    );
}

#[test]
fn the_cached_transcript_survives_the_backing_it_is_stored_through() {
    use dioxus_sdk_storage::StorageBacking as _;

    let dir = crate::testkit::storage_dir();
    let mut cache = super::cache::CodeCache::default();
    cache.chats.insert(
        "probe-9f2c".to_owned(),
        super::cache::CachedChat {
            title: "Tighten the composer".to_owned(),
            session_id: Some("ses_probe".to_owned()),
            items: vec![ChatItem::Tool {
                id: "t1".to_owned(),
                title: "edit".to_owned(),
                kind: "edit".to_owned(),
                status: "completed".to_owned(),
                output: "[diff: a.rs]".to_owned(),
                contents: vec![goose_acp_client::ToolCallContent::Diff(
                    goose_acp_client::FileDiff {
                        path: Some("a.rs".to_owned()),
                        old_text: Some("was".to_owned()),
                        new_text: Some("is".to_owned()),
                    },
                )],
            }],
            diff_seen: HashMap::from([("a.rs".to_owned(), 42)]),
            updated: 1_700_000_000,
        },
    );
    super::cache::CacheBacking::set("code_cache_probe".to_owned(), &cache);
    super::drain_cache_writes();
    assert!(
        dir.join("code_cache_probe").is_file(),
        "the cache's backing wrote no file"
    );
    let read: Option<super::cache::CodeCache> =
        super::cache::CacheBacking::get(&"code_cache_probe".to_owned());
    assert!(
        read == Some(cache),
        "a cached chat lost something on the way through the store"
    );
}

#[expect(
    clippy::significant_drop_tightening,
    reason = "the gate's whole job is to hold its lock across a wait and a notify; \
              dropping it early is what the writer thread would race on"
)]
#[test]
fn a_cache_write_leaves_the_caller_and_only_the_last_one_lands() {
    use dioxus_sdk_storage::StorageBacking as _;
    use std::sync::{Arc, Condvar, Mutex};

    #[derive(Default)]
    struct Gate {
        state: Mutex<(bool, bool)>,
        change: Condvar,
    }
    impl Gate {
        fn await_flag(&self, want: fn(&(bool, bool)) -> bool, what: &str) {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let deadline = std::time::Duration::from_secs(20);
            while !want(&state) {
                let (next, timed_out) = self
                    .change
                    .wait_timeout(state, deadline)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                state = next;
                assert!(!timed_out.timed_out(), "the cache writer never {what}");
            }
        }
    }

    let dir = crate::testkit::storage_dir();
    let key = "code_cache_ordering".to_owned();
    let _ = std::fs::remove_file(dir.join(&key));

    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    super::cache::queue_cache_write(
        "code_cache_ordering_gate".to_owned(),
        Box::new(move || {
            let mut state = held
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.0 = true;
            held.change.notify_all();
            while !state.1 {
                state = held
                    .change
                    .wait(state)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        }),
    );
    gate.await_flag(|it| it.0, "picked the parked job up");

    let ran = Arc::new(Mutex::new(Vec::new()));
    for n in 1..=3u64 {
        let mut cache = super::cache::CodeCache::default();
        cache.chats.insert(
            "burst".to_owned(),
            super::cache::CachedChat {
                updated: n,
                ..super::cache::CachedChat::default()
            },
        );
        super::cache::CacheBacking::set(key.clone(), &cache);

        let ran = Arc::clone(&ran);
        super::cache::queue_cache_write(
            "code_cache_ordering_count".to_owned(),
            Box::new(move || {
                ran.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(n);
            }),
        );
    }

    assert!(
        !dir.join(&key).is_file(),
        "the caller's thread wrote the cache file itself, so the \
         serialise-compress-and-write is still on the thread that renders"
    );

    gate.state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .1 = true;
    gate.change.notify_all();
    super::drain_cache_writes();

    assert_eq!(
        *ran.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        vec![3],
        "a write superseded while it was still queued was performed anyway"
    );
    let read: Option<super::cache::CodeCache> = super::cache::CacheBacking::get(&key);
    assert_eq!(
        read.and_then(|it| it.chats.get("burst").map(|entry| entry.updated)),
        Some(3),
        "the value on disk is not the last one written"
    );
}

fn pull(state: PullState, draft: bool, mergeable: Option<bool>, checks: Checks) -> PullRequest {
    PullRequest {
        number: 12,
        state,
        draft,
        mergeable,
        checks,
        ..PullRequest::default()
    }
}

#[test]
fn a_pulls_state_reads_as_the_thing_that_matters_about_it() {
    let open = pull(PullState::Open, false, Some(true), Checks::Passing);
    assert_eq!(pull_state_label(&open), ("dot on", "open"));

    let draft = pull(PullState::Open, true, Some(true), Checks::Passing);
    assert_eq!(pull_state_label(&draft), ("dot off", "draft"));

    let merged = pull(PullState::Merged, false, None, Checks::Passing);
    assert_eq!(pull_state_label(&merged), ("dot on", "merged"));

    let unknown = pull(PullState::Unknown, false, Some(true), Checks::Passing);
    assert_eq!(pull_state_label(&unknown), ("dot err", "state unknown"));
}

#[test]
fn a_row_names_the_pull_request_by_number_and_where_it_stands() {
    assert_eq!(
        row_pull_word(&pull(PullState::Open, false, Some(true), Checks::Passing)),
        "#12 open"
    );
    assert_eq!(
        row_pull_word(&pull(PullState::Open, true, None, Checks::Pending)),
        "#12 draft"
    );
    assert_eq!(
        row_pull_word(&pull(PullState::Merged, false, None, Checks::Passing)),
        "#12 merged"
    );
    assert_eq!(
        row_pull_word(&pull(PullState::Closed, false, None, Checks::None)),
        "#12 closed"
    );
    assert_eq!(
        row_pull_word(&pull(PullState::Unknown, false, None, Checks::Passing)),
        "#12",
        "a list row has nothing a reader can do about an unrecognised \
         state, and the number is still true"
    );
}

#[test]
fn a_row_draws_a_build_only_where_there_is_one_to_act_on() {
    assert_eq!(
        row_checks_label(&pull(PullState::Open, false, Some(true), Checks::Failing)),
        Some(("dot err", "checks failing"))
    );
    assert_eq!(
        row_checks_label(&pull(PullState::Open, true, None, Checks::Pending)),
        Some(("dot busy", "checks running")),
        "a draft is still a branch with a build running on it"
    );
    assert_eq!(
        row_checks_label(&pull(PullState::Open, false, Some(true), Checks::Passing)),
        Some(("dot on", "checks passing"))
    );
    assert_eq!(
        row_checks_label(&pull(PullState::Open, false, Some(true), Checks::None)),
        None
    );
    assert_eq!(
        row_checks_label(&pull(PullState::Open, false, Some(true), Checks::Unknown)),
        None
    );
    assert_eq!(
        row_checks_label(&pull(PullState::Merged, false, None, Checks::Failing)),
        None,
        "nobody is going to fix a red build on a branch that has landed"
    );
    assert_eq!(
        row_checks_label(&pull(PullState::Closed, false, None, Checks::Failing)),
        None
    );
}

#[test]
fn the_plane_index_tells_unasked_apart_from_answered_empty() {
    let mut state = PullsState::default();
    assert!(state.plane_pull("c1").is_none());

    state.by_chat.insert("c1".to_owned(), Vec::new());
    assert!(state.plane_pull("c1").is_none());

    let newest = PullRequest {
        number: 30,
        ..pull(PullState::Open, false, Some(true), Checks::Passing)
    };
    let older = PullRequest {
        number: 29,
        ..pull(PullState::Closed, false, None, Checks::Passing)
    };
    state.by_chat.insert("c2".to_owned(), vec![newest, older]);
    assert_eq!(
        state.plane_pull("c2").map(|p| p.number),
        Some(30),
        "the manager sorts newest first and a reopened branch is about \
         what is happening now"
    );
}

#[test]
fn a_rows_size_is_absent_for_every_reason_the_sweep_can_fail_it() {
    let mut state = PullsState::default();
    let sized = |plus, minus| PullRequest {
        additions: Some(plus),
        deletions: Some(minus),
        commits: Some(4),
        changed_files: Some(3),
        ..pull(PullState::Open, false, Some(true), Checks::Passing)
    };

    assert_eq!(
        state.plane_pull("unswept").and_then(PullRequest::diffstat),
        None
    );

    state.by_chat.insert("no-pull".to_owned(), Vec::new());
    assert_eq!(
        state.plane_pull("no-pull").and_then(PullRequest::diffstat),
        None
    );

    state.by_chat.insert(
        "unmeasured".to_owned(),
        vec![pull(PullState::Open, false, None, Checks::Pending)],
    );
    assert!(state.plane_pull("unmeasured").is_some());
    assert_eq!(
        state
            .plane_pull("unmeasured")
            .and_then(PullRequest::diffstat),
        None,
        "a pull request with no detail form has no numbers, and `0` would \
         be a claim that the branch changed nothing"
    );

    state
        .by_chat
        .insert("measured".to_owned(), vec![sized(23, 0)]);
    assert_eq!(
        state.plane_pull("measured").and_then(PullRequest::diffstat),
        Some((23, 0)),
        "a measured zero is a measurement and has to reach the row"
    );
    assert_eq!(
        state.plane_pull("measured").and_then(|p| p.commits),
        Some(4)
    );
}

#[test]
fn a_sweep_waits_out_its_floor_and_survives_a_clock_that_steps_back() {
    assert!(sweep_due(0, 0), "never swept is always due");
    assert!(sweep_due(0, 9_999));
    assert!(!sweep_due(1_000, 1_002));
    assert!(!sweep_due(1_000, 1_000 + SWEEP_FLOOR_SECS - 1));
    assert!(sweep_due(1_000, 1_000 + SWEEP_FLOOR_SECS));
    assert!(
        !sweep_due(1_000, 500),
        "a clock that stepped backwards must not make every sweep due"
    );
}

#[test]
fn a_sweep_asks_about_every_row_however_many_there_are() {
    assert!(
        sweep_wanted(80, 0, 1_000),
        "eighty trees is one request now, and a fleet that big is exactly \
         the one the old cap silently stopped answering for"
    );
    assert!(sweep_wanted(1, 0, 1_000), "a first sweep is due");
    assert!(
        !sweep_wanted(80, 1_000, 1_002),
        "inside the floor, nothing is asked"
    );
    assert!(
        !sweep_wanted(0, 0, 1_000),
        "an empty fleet must not claim the floor, or the first real list \
         arrives a floor before its builds do"
    );
}

#[test]
fn absent_checks_and_unreadable_checks_are_told_apart() {
    assert_eq!(checks_label(Checks::None), ("dot off", "no checks"));
    assert_eq!(checks_label(Checks::Unknown), ("dot off", "checks unknown"));
    assert_eq!(
        checks_label(Checks::Pending),
        ("dot busy", "checks running")
    );
    assert_eq!(checks_label(Checks::Failing), ("dot err", "checks failing"));
}

#[test]
fn passing_checks_distinguish_pull_conflicts_from_pending_mergeability() {
    assert_eq!(
        mergeability_label(&pull(PullState::Open, false, Some(false), Checks::Passing)),
        Some(("dot err", "conflicts"))
    );
    assert_eq!(
        mergeability_label(&pull(PullState::Open, false, None, Checks::Passing)),
        Some(("dot busy", "mergeability pending")),
        "mergeability GitHub has not computed is a wait, and says so"
    );
}

#[test]
fn a_row_that_already_says_why_says_it_once() {
    assert_eq!(
        mergeability_label(&pull(PullState::Open, false, Some(true), Checks::Passing)),
        None,
        "a row with a Merge button needs no explanation"
    );
    assert_eq!(
        mergeability_label(&pull(PullState::Merged, false, Some(false), Checks::None)),
        None,
        "nobody wonders why a merged pull request cannot be merged"
    );
    assert_eq!(
        mergeability_label(&pull(PullState::Open, true, Some(false), Checks::Failing)),
        None,
        "draft outranks the rest: marking it ready is the first move"
    );
    assert_eq!(
        mergeability_label(&pull(PullState::Open, false, None, Checks::Failing)),
        None,
        "the checks chip is already carrying this row's reason"
    );
}

fn text_part(id: &str, message_id: &str, text: &str) -> Part {
    Part {
        id: id.to_owned(),
        message_id: message_id.to_owned(),
        session_id: "ses_1".to_owned(),
        kind: "text".to_owned(),
        text: Some(text.to_owned()),
        ..Part::default()
    }
}

fn file_part(id: &str, message_id: &str, name: &str) -> Part {
    Part {
        id: id.to_owned(),
        message_id: message_id.to_owned(),
        session_id: "ses_1".to_owned(),
        kind: "file".to_owned(),
        mime: Some("image/jpeg".to_owned()),
        filename: Some(name.to_owned()),
        url: Some("data:image/jpeg;base64,QUJD".to_owned()),
        ..Part::default()
    }
}

fn text_file_part(id: &str, message_id: &str, name: &str) -> Part {
    Part {
        mime: Some("text/plain".to_owned()),
        url: Some("data:text/plain;base64,QUJD".to_owned()),
        ..file_part(id, message_id, name)
    }
}

fn synthetic_part(id: &str, message_id: &str, text: &str) -> Part {
    Part {
        synthetic: true,
        ..text_part(id, message_id, text)
    }
}

fn optimistic(text: &str, name: &str, mime: &str) -> ChatItem {
    ChatItem::User {
        text: text.to_owned(),
        attachments: vec![crate::attach::Attachment {
            name: name.to_owned(),
            mime: mime.to_owned(),
            size: 3,
            thumb: String::new(),
        }],
    }
}

fn fold(
    items: &mut Vec<ChatItem>,
    index: &mut HashMap<String, usize>,
    roles: &HashMap<String, String>,
    part: &Part,
) {
    let (mut marks, mut last_at) = (Vec::new(), 0);
    fold_part_into(
        items,
        index,
        roles,
        part,
        None,
        &mut GapSink {
            marks: &mut marks,
            last_at: &mut last_at,
        },
    );
}

fn roles_of(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(id, role)| ((*id).to_owned(), (*role).to_owned()))
        .collect()
}

fn attachments_of(item: &ChatItem) -> &[crate::attach::Attachment] {
    match item {
        ChatItem::User { attachments, .. } => attachments,
        _ => &[],
    }
}

#[test]
fn a_replayed_file_part_lands_on_the_message_it_belongs_to() {
    let mut items = Vec::new();
    let mut index = HashMap::new();
    let roles = roles_of(&[("msg_1", "user")]);

    fold(
        &mut items,
        &mut index,
        &roles,
        &text_part("p1", "msg_1", "look at this"),
    );
    fold(
        &mut items,
        &mut index,
        &roles,
        &file_part("p2", "msg_1", "shot.jpg"),
    );

    assert_eq!(items.len(), 1);
    assert_eq!(attachments_of(&items[0]).len(), 1);
    assert_eq!(attachments_of(&items[0])[0].name, "shot.jpg");
    assert_eq!(index.get("p2"), Some(&0));
}

#[test]
fn the_echo_of_an_attachment_is_not_a_second_copy_of_it() {
    let mut items = vec![ChatItem::User {
        text: "look".to_owned(),
        attachments: vec![crate::attach::Attachment {
            name: "shot.jpg".to_owned(),
            mime: "image/jpeg".to_owned(),
            size: 3,
            thumb: "THUMB".to_owned(),
        }],
    }];
    let mut index = HashMap::new();
    let roles = roles_of(&[("msg_1", "user")]);

    fold(
        &mut items,
        &mut index,
        &roles,
        &text_part("p1", "msg_1", "look"),
    );
    fold(
        &mut items,
        &mut index,
        &roles,
        &file_part("p2", "msg_1", "shot.jpg"),
    );

    assert_eq!(items.len(), 1);
    assert_eq!(attachments_of(&items[0]).len(), 1);
    assert_eq!(
        attachments_of(&items[0])[0].thumb,
        "THUMB",
        "the phone's own thumbnail is the one that stays"
    );
}

#[test]
fn the_server_inlining_a_text_attachment_adds_no_bubbles() {
    let mut items = vec![optimistic("look at this", "notes.md", "text/markdown")];
    let mut index = HashMap::new();
    let roles = roles_of(&[("msg_1", "user")]);

    for part in [
        text_part("p1", "msg_1", "look at this"),
        synthetic_part(
            "p2",
            "msg_1",
            r#"Called the Read tool with the following input: {"filePath":"notes.md"}"#,
        ),
        synthetic_part("p3", "msg_1", "# notes\n\nthe whole file, decoded"),
        text_file_part("p4", "msg_1", "notes.md"),
    ] {
        fold(&mut items, &mut index, &roles, &part);
    }

    assert_eq!(items.len(), 1, "one message, one bubble");
    let ChatItem::User { text, .. } = &items[0] else {
        unreachable!()
    };
    assert_eq!(text, "look at this");
    assert_eq!(attachments_of(&items[0]).len(), 1);
}

#[test]
fn the_echo_of_a_text_attachment_is_not_a_second_chip() {
    let mut items = vec![optimistic("read this", "notes.md", "text/markdown")];
    let mut index = HashMap::new();
    let roles = roles_of(&[("msg_1", "user")]);

    fold(
        &mut items,
        &mut index,
        &roles,
        &text_file_part("p1", "msg_1", "notes.md"),
    );

    let names: Vec<&str> = attachments_of(&items[0])
        .iter()
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(names, ["notes.md"]);
}

#[test]
fn an_agents_own_file_part_makes_no_user_bubble() {
    let mut items = Vec::new();
    let mut index = HashMap::new();
    let roles = roles_of(&[("msg_1", "assistant")]);

    fold(
        &mut items,
        &mut index,
        &roles,
        &file_part("p1", "msg_1", "chart.png"),
    );

    assert!(items.is_empty());
}

#[test]
fn server_echo_adopts_the_optimistic_prompt() {
    let mut items = vec![ChatItem::User {
        text: "refactor the folding".to_owned(),
        attachments: Vec::new(),
    }];
    let mut part_index = HashMap::new();
    let mut roles = HashMap::new();
    roles.insert("msg_1".to_owned(), "user".to_owned());
    let (mut marks, mut last_at) = (Vec::new(), 0);

    fold_part_into(
        &mut items,
        &mut part_index,
        &roles,
        &text_part("prt_1", "msg_1", "refactor the folding"),
        None,
        &mut GapSink {
            marks: &mut marks,
            last_at: &mut last_at,
        },
    );

    assert_eq!(items.len(), 1, "the echo should not add a second bubble");
    assert_eq!(
        part_index.get("prt_1"),
        Some(&0),
        "echo bound to the bubble"
    );
}

#[test]
fn the_same_prompt_twice_stays_two_bubbles() {
    let mut items = Vec::new();
    let mut part_index = HashMap::new();
    let mut roles = HashMap::new();
    roles.insert("msg_1".to_owned(), "user".to_owned());
    roles.insert("msg_2".to_owned(), "user".to_owned());
    let (mut marks, mut last_at) = (Vec::new(), 0);

    for (n, msg) in [("prt_1", "msg_1"), ("prt_2", "msg_2")] {
        items.push(ChatItem::User {
            text: "again".to_owned(),
            attachments: Vec::new(),
        });
        fold_part_into(
            &mut items,
            &mut part_index,
            &roles,
            &text_part(n, msg, "again"),
            None,
            &mut GapSink {
                marks: &mut marks,
                last_at: &mut last_at,
            },
        );
    }

    assert_eq!(items.len(), 2);
    assert_eq!(part_index.get("prt_1"), Some(&0));
    assert_eq!(part_index.get("prt_2"), Some(&1));
}

#[test]
fn an_assistant_reply_is_still_its_own_item() {
    let mut items = vec![ChatItem::User {
        text: "hello".to_owned(),
        attachments: Vec::new(),
    }];
    let mut part_index = HashMap::new();
    let mut roles = HashMap::new();
    roles.insert("msg_2".to_owned(), "assistant".to_owned());
    let (mut marks, mut last_at) = (Vec::new(), 0);

    fold_part_into(
        &mut items,
        &mut part_index,
        &roles,
        &text_part("prt_2", "msg_2", "hello"),
        None,
        &mut GapSink {
            marks: &mut marks,
            last_at: &mut last_at,
        },
    );

    assert_eq!(items.len(), 2);
    assert!(matches!(items[1], ChatItem::Assistant { .. }));
}

fn ask(chat: &str, id: &str) -> PendingAsk {
    PendingAsk {
        chat_id: chat.to_owned(),
        permission: CodePermission {
            id: id.to_owned(),
            session_id: "ses_1".to_owned(),
            title: "Run git push".to_owned(),
            kind: "bash".to_owned(),
            ..CodePermission::default()
        },
    }
}

fn report(permissions: Vec<PendingAsk>, unreachable: &[&str]) -> PermissionReport {
    PermissionReport {
        permissions,
        unreachable: unreachable.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn ids(queue: &[(String, CodePermission)]) -> Vec<(&str, &str)> {
    queue
        .iter()
        .map(|(c, p)| (c.as_str(), p.id.as_str()))
        .collect()
}

#[test]
fn an_ask_from_a_chat_you_have_not_opened_reaches_the_queue() {
    let mut queue = Vec::new();
    let mut answered = HashSet::new();
    merge_permission_report(
        &mut queue,
        &mut answered,
        &report(vec![ask("chat_a", "per_1")], &[]),
        None,
    );
    assert_eq!(ids(&queue), [("chat_a", "per_1")]);
}

#[test]
fn an_ask_the_snapshot_drops_leaves_the_queue() {
    let mut queue = vec![("chat_a".to_owned(), ask("chat_a", "per_1").permission)];
    let mut answered = HashSet::new();
    merge_permission_report(&mut queue, &mut answered, &report(Vec::new(), &[]), None);
    assert!(queue.is_empty());
}

#[test]
fn a_container_that_did_not_answer_keeps_its_ask() {
    let mut queue = vec![
        ("chat_a".to_owned(), ask("chat_a", "per_1").permission),
        ("chat_b".to_owned(), ask("chat_b", "per_2").permission),
    ];
    let mut answered = HashSet::new();
    merge_permission_report(
        &mut queue,
        &mut answered,
        &report(Vec::new(), &["chat_b"]),
        None,
    );
    assert_eq!(ids(&queue), [("chat_b", "per_2")]);
}

#[test]
fn an_ask_answered_here_is_not_re_added_by_a_stale_snapshot() {
    let mut queue = Vec::new();
    let mut answered = HashSet::from([super::PermissionKey::new(
        "chat_a",
        &ask("chat_a", "per_1").permission,
    )]);
    merge_permission_report(
        &mut queue,
        &mut answered,
        &report(vec![ask("chat_a", "per_1")], &[]),
        None,
    );
    assert!(
        queue.is_empty(),
        "the tombstone holds while the server lags"
    );
    assert_eq!(answered.len(), 1, "and holds until the server agrees");
}

#[test]
fn a_tombstone_clears_once_the_server_agrees() {
    let mut queue = Vec::new();
    let mut answered = HashSet::from([super::PermissionKey::new(
        "chat_a",
        &ask("chat_a", "per_1").permission,
    )]);
    merge_permission_report(&mut queue, &mut answered, &report(Vec::new(), &[]), None);
    assert!(answered.is_empty());
}

#[test]
fn the_chat_with_a_live_stream_is_left_to_it() {
    let mut queue = vec![("chat_a".to_owned(), ask("chat_a", "per_live").permission)];
    let mut answered = HashSet::new();
    merge_permission_report(
        &mut queue,
        &mut answered,
        &report(vec![ask("chat_a", "per_old")], &[]),
        Some("chat_a"),
    );
    assert_eq!(
        ids(&queue),
        [("chat_a", "per_live")],
        "neither dropped nor added behind the stream's back"
    );
}

#[test]
fn a_chat_with_no_stream_of_its_own_is_reported_by_the_aggregate() {
    let mut queue = Vec::new();
    let mut answered = HashSet::new();
    merge_permission_report(
        &mut queue,
        &mut answered,
        &report(vec![ask("chat_a", "per_1"), ask("chat_b", "per_2")], &[]),
        Some("chat_b"),
    );
    assert_eq!(ids(&queue), [("chat_a", "per_1")]);
}

#[test]
fn an_entry_with_no_chat_is_ignored() {
    let mut queue = Vec::new();
    let mut answered = HashSet::new();
    merge_permission_report(
        &mut queue,
        &mut answered,
        &report(vec![ask("", "per_1"), ask("chat_a", "")], &[]),
        None,
    );
    assert!(queue.is_empty());
}

#[test]
fn a_repeated_snapshot_does_not_duplicate_a_card() {
    let mut queue = Vec::new();
    let mut answered = HashSet::new();
    let snapshot = report(vec![ask("chat_a", "per_1")], &[]);
    merge_permission_report(&mut queue, &mut answered, &snapshot, None);
    merge_permission_report(&mut queue, &mut answered, &snapshot, None);
    assert_eq!(ids(&queue), [("chat_a", "per_1")]);
}

#[test]
fn a_poll_loop_is_retired_only_by_a_newer_poll_loop() {
    assert_eq!(poll_tick(1, 1, Tab::Code, true), Tick::Fetch);
    assert_eq!(poll_tick(1, 2, Tab::Code, true), Tick::Retire);
    assert_eq!(
        poll_tick(1, 1, Tab::Home, true),
        Tick::Idle,
        "another tab is a pause, not an exit — the list is still there"
    );
    assert_eq!(
        poll_tick(1, 1, Tab::Code, false),
        Tick::Idle,
        "nothing to ask until there is a client to ask with"
    );
}

fn chat_meta(status: &str) -> ChatMeta {
    ChatMeta {
        id: "chat_a".to_owned(),
        repo: "testrepo".to_owned(),
        title: "Wire up the aggregate".to_owned(),
        branch: "agent/testrepo-9f3403".to_owned(),
        base: String::new(),
        status: status.to_owned(),
        model: None,
        last_active: 0.0,
        stat: None,
    }
}

#[test]
fn a_chat_parked_on_an_ask_does_not_call_itself_idle() {
    assert_eq!(
        status_label(&chat_meta("running"), false, true),
        ("dot wait", "waiting on you".to_owned())
    );
    assert_eq!(
        status_label(&chat_meta("running"), false, false),
        ("dot on", "idle".to_owned()),
        "and a chat with nothing pending still reports its container"
    );
    assert_eq!(
        status_label(&chat_meta("stopped"), false, true),
        ("dot wait", "waiting on you".to_owned())
    );
}

#[test]
fn diff_refresh_interrupted_before_a_new_request_keeps_last_good_files() {
    use super::review::{DiffState, DiffStatus};
    use dioxus::prelude::*;

    crate::testkit::with_ctx(
        |ctx| {
            ctx.code.chat.clone().write().chat_id = Some("chat_a".to_owned());
            ctx.code.diff.clone().set(DiffState {
                status: DiffStatus::Refreshing,
                last_good: Some(vec![opencode_client::FileDiff {
                    file: "a.rs".to_owned(),
                    ..opencode_client::FileDiff::default()
                }
                .into()]),
                ..DiffState::default()
            });
        },
        |ctx| {
            let check = || {
                let diff = ctx.code.diff.peek();
                assert!(matches!(diff.status, DiffStatus::Failed(_)));
                assert_eq!(diff.files()[0].info.file, "a.rs");
            };
            super::retire_manager(ctx, false);
            check();
            ctx.code.diff.clone().write().status = DiffStatus::Refreshing;
            assert!(!super::review::fetch_diff(ctx, false));
            check();
            ctx.code.diff.clone().write().status = DiffStatus::Refreshing;
            ctx.code.chat.clone().write().session_id = Some("session_a".to_owned());
            assert!(!super::review::fetch_diff(ctx, false));
            check();
        },
    );
}

#[test]
fn missing_session_marks_diff_loaded_and_empty() {
    use dioxus::prelude::*;

    crate::testkit::with_ctx(
        |ctx| {
            let mut chat = ctx.code.chat;
            chat.set(super::CodeChatState {
                chat_id: Some("chat_a".to_owned()),
                session_id: None,
                session_list_empty: true,
                ..super::CodeChatState::default()
            });
        },
        |ctx| {
            assert!(
                ctx.code.diff.peek().last_good.is_none(),
                "a chat starts having asked nothing"
            );
            super::review::fetch_diff(ctx, false);
            let diff = ctx.code.diff.peek();
            assert!(
                diff.last_good.is_some(),
                "no session is an answer — there is no tree to have \
                 changed — and leaving it unanswered strands the chip"
            );
            assert!(diff.files().is_empty(), "and the answer is: nothing");
        },
    );
}

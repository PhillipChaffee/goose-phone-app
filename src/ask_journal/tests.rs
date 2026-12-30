mod overflow;
use super::{
    acknowledge, forget_open, lose_open, loss_count, losses_in, note, prune, reconcile_at_startup,
    resolve, sentence, AskRecord, AskState, LostCause, MAX_ENTRIES,
};

const NOW: i64 = 1_800_000_000;

fn key(tool_call_id: &str) -> super::JournalKey {
    super::JournalKey {
        scope: crate::state::ownership::Owner::fresh().scope,
        session: super::GooseSessionId("20260827_3".into()),
        tool_call_id: tool_call_id.to_owned(),
    }
}

fn ask(tool_call_id: &str) -> AskRecord {
    AskRecord::open(
        "20260827_3".to_owned(),
        "Run uname command".to_owned(),
        tool_call_id.to_owned(),
        "shell · uname -a".to_owned(),
        NOW,
    )
}

#[test]
fn an_ask_the_app_was_killed_on_is_a_loss_at_the_next_launch() {
    let mut journal = Vec::new();
    note(&mut journal, ask("call_01a0"), NOW);

    let carried = serde_json::to_vec(&journal).unwrap();
    let mut journal: Vec<AskRecord> = serde_json::from_slice(&carried).unwrap();

    assert!(reconcile_at_startup(&mut journal, NOW + 90));
    assert_eq!(
        journal[0].state,
        AskState::Lost {
            at: NOW + 90,
            cause: LostCause::AppEnded
        }
    );
    assert_eq!(losses_in(&journal, "20260827_3").len(), 1);
    let notice = sentence(&journal[0]);
    assert!(notice.contains("shell · uname -a"));
    assert!(
        notice.contains("when the app closed"),
        "the notice should identify when the app closed: {notice}"
    );
}

#[test]
fn a_clean_journal_costs_no_write_at_startup() {
    let mut journal = Vec::new();
    assert!(!reconcile_at_startup(&mut journal, NOW));

    let mut journal = vec![ask("call_01a0")];
    lose_open(&mut journal, LostCause::Connection, NOW);
    assert!(!reconcile_at_startup(&mut journal, NOW + 5));
    assert_eq!(
        journal[0].state,
        AskState::Lost {
            at: NOW,
            cause: LostCause::Connection
        },
        "a loss already dated must not be re-dated by a restart"
    );
}

#[test]
fn an_answered_or_withdrawn_ask_leaves_no_trace() {
    let mut journal = Vec::new();
    note(&mut journal, ask("call_01a0"), NOW);
    resolve(&mut journal, &key("call_01a0"));
    assert!(journal.is_empty());

    note(&mut journal, ask("call_01a0"), NOW);
    lose_open(&mut journal, LostCause::Connection, NOW);
    resolve(&mut journal, &key("call_01a0"));
    assert!(journal.is_empty());
}

#[test]
fn a_deliberate_disconnect_narrates_nothing() {
    let mut journal = Vec::new();
    note(&mut journal, ask("call_01a0"), NOW);
    forget_open(&mut journal, NOW);
    assert!(journal.is_empty());
}

#[test]
fn a_re_raised_ask_takes_its_own_record_back() {
    let mut journal = Vec::new();
    note(&mut journal, ask("call_01a0"), NOW);
    lose_open(&mut journal, LostCause::Connection, NOW + 1);
    assert_eq!(loss_count(&journal, "20260827_3"), 1);

    note(&mut journal, ask("call_01a0"), NOW + 30);
    assert_eq!(journal.len(), 1, "two records for one ask");
    assert!(journal[0].is_open());
    assert_eq!(loss_count(&journal, "20260827_3"), 0);
}

#[test]
fn a_dismissed_loss_stops_being_reported() {
    let mut journal = Vec::new();
    note(&mut journal, ask("call_01a0"), NOW);
    lose_open(&mut journal, LostCause::Connection, NOW);
    acknowledge(&mut journal, &key("call_01a0"), NOW + 5);
    assert_eq!(loss_count(&journal, "20260827_3"), 0);
    assert!(losses_in(&journal, "20260827_3").is_empty());

    assert!(!reconcile_at_startup(&mut journal, NOW + 10));
    assert_eq!(loss_count(&journal, "20260827_3"), 0);
}

#[test]
fn losses_are_reported_against_the_session_that_lost_them() {
    let mut journal = Vec::new();
    note(&mut journal, ask("call_a"), NOW);
    let mut other = ask("call_b");
    other.session_id = "20260827_4".to_owned();
    note(&mut journal, other, NOW);
    lose_open(&mut journal, LostCause::Connection, NOW);

    assert_eq!(loss_count(&journal, "20260827_3"), 1);
    assert_eq!(loss_count(&journal, "20260827_4"), 1);
    assert_eq!(loss_count(&journal, "20260827_9"), 0);
    assert_eq!(losses_in(&journal, "20260827_3")[0].0, "call_a");
}

#[test]
fn the_cap_sheds_what_has_already_been_read() {
    let mut journal = Vec::new();
    for n in 0..MAX_ENTRIES {
        note(&mut journal, ask(&format!("call_{n}")), NOW);
        lose_open(
            &mut journal,
            LostCause::Connection,
            NOW + n.try_into().unwrap_or(0),
        );
    }
    acknowledge(&mut journal, &key("call_5"), NOW);
    note(&mut journal, ask("one_more_loss"), NOW + 90);
    lose_open(&mut journal, LostCause::Connection, NOW + 91);
    note(&mut journal, ask("call_new"), NOW + 100);

    assert_eq!(journal.len(), MAX_ENTRIES + 1);
    assert!(
        !journal.iter().any(|e| e.tool_call_id == "call_5"),
        "the dismissed one should have gone first"
    );
    assert!(journal.iter().any(|e| e.tool_call_id == "call_0"));
    assert!(journal.iter().any(|e| e.tool_call_id == "call_new"));
}

#[test]
fn a_stale_entry_ages_out() {
    let mut journal = vec![ask("call_old")];
    lose_open(&mut journal, LostCause::Connection, NOW);
    prune(&mut journal, NOW + 8 * 86_400);
    assert!(journal.is_empty());
}

#[test]
fn the_journals_storage_backing_really_reaches_the_disk() {
    use super::Backing;
    use dioxus_sdk_storage::StorageBacking;

    let dir = crate::testkit::storage_dir();

    let mut journal = Vec::new();
    note(&mut journal, ask("call_01a0"), NOW);
    Backing::set("lost_asks_test".to_owned(), &journal);

    assert!(
        dir.join("lost_asks_test").is_file(),
        "the journal's backing wrote no file, so nothing here survives a \
         restart — which is the one thing it is for"
    );
    let read: Option<Vec<AskRecord>> = Backing::get(&"lost_asks_test".to_owned());
    assert_eq!(read.as_ref(), Some(&journal));
}

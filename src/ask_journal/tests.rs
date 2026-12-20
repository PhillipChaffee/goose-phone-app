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

/// The measured case, end to end, and the one no drain-time hook can
/// reach: the ask arrives, the process dies without running another line,
/// and the next launch has to be able to say so.
///
/// The kill is modelled by a serialize/deserialize round trip rather than
/// by calling a "we are shutting down" function, because there is no such
/// function — that is the point.
#[test]
fn an_ask_the_app_was_killed_on_is_a_loss_at_the_next_launch() {
    let mut journal = Vec::new();
    note(&mut journal, ask("call_01a0"), NOW);

    // Everything after this line is a different process.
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

/// A launch that finds nothing to fix must not write, or every cold start
/// rewrites the file for no reason.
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

/// Answering is the ordinary path and it leaves nothing behind. So does
/// the agent withdrawing its own question.
#[test]
fn an_answered_or_withdrawn_ask_leaves_no_trace() {
    let mut journal = Vec::new();
    note(&mut journal, ask("call_01a0"), NOW);
    resolve(&mut journal, &key("call_01a0"));
    assert!(journal.is_empty());

    note(&mut journal, ask("call_01a0"), NOW);
    lose_open(&mut journal, LostCause::Connection, NOW);
    // Even a loss can be resolved: goose re-raises its outstanding asks
    // on `session/load`, and an answer to the re-raised one settles it.
    resolve(&mut journal, &key("call_01a0"));
    assert!(journal.is_empty());
}

/// The user pressing Disconnect is not a failure, and the app must not
/// report it as one. This is the same code path as a dropped tailnet
/// everywhere except in the cause the transport reports, which is why
/// `DisconnectCause` had to be carried on the event.
#[test]
fn a_deliberate_disconnect_narrates_nothing() {
    let mut journal = Vec::new();
    note(&mut journal, ask("call_01a0"), NOW);
    forget_open(&mut journal, NOW);
    assert!(journal.is_empty());
}

/// goose re-raises the asks it still holds when a session is loaded. An
/// entry this journal already gave up for lost becomes open again and
/// clears the old notice.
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

/// A dismissal has to survive the next sighting of the journal, and it
/// has to stop the card coming back.
#[test]
fn a_dismissed_loss_stops_being_reported() {
    let mut journal = Vec::new();
    note(&mut journal, ask("call_01a0"), NOW);
    lose_open(&mut journal, LostCause::Connection, NOW);
    acknowledge(&mut journal, &key("call_01a0"), NOW + 5);
    assert_eq!(loss_count(&journal, "20260827_3"), 0);
    assert!(losses_in(&journal, "20260827_3").is_empty());

    // And a restart must not resurrect it.
    assert!(!reconcile_at_startup(&mut journal, NOW + 10));
    assert_eq!(loss_count(&journal, "20260827_3"), 0);
}

/// One session's losses are not another's — the modal already names the
/// session an ask came from, and the transcript card is per-chat.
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

/// The cap is on the write path of every permission ask, so it has to
/// hold, and it has to give up the least useful entry: one already shown
/// to the reader before one that never was.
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

/// A notification queue, not an archive: a loss nobody came back for
/// inside a week is not news any more.
#[test]
fn a_stale_entry_ages_out() {
    let mut journal = vec![ask("call_old")];
    lose_open(&mut journal, LostCause::Connection, NOW);
    prune(&mut journal, NOW + 8 * 86_400);
    assert!(journal.is_empty());
}

/// The claim the whole design rests on, run rather than read: [`Backing`]
/// actually writes a file, and a value put through it comes back after
/// the process that wrote it is gone.
///
/// This is a gate and not a demonstration. The obvious backing —
/// `use_persistent`, which every persisted key in this app went through
/// until #220 — resolves to an in-memory `HashMap` on every target this
/// app builds for. Everything else in this file would still typecheck and
/// still pass with it, and the journal would evaporate on exactly the
/// event it exists to survive. So the alias is what `crate::state` is
/// required to name, and this is what the alias is required to be.
///
/// Nothing in `src/` calls `use_persistent` any more: `settings`,
/// `code_cache` and `inspector_open` joined the journal on [`Backing`] in
/// #220's two halves, and `code::tests::the_transcript_cache_reaches_the_disk`
/// is the same gate for the largest of them. This test is still the one
/// that proves the BACKING, which is why it is here and not there.
///
/// `set_directory` writes a process-wide `OnceLock` and `.unwrap()`s the
/// result, so exactly ONE caller in a test binary may set it. This test
/// used to be that caller and claimed the binary for itself; it is not any
/// more, because `crate::testkit` has to reach the same storage to mount a
/// view and the second caller panics. `testkit::storage_dir` is the single
/// owner and hands back the path — still a temp path, so `cargo test`
/// writes nothing anyone would keep.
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

    // NO `remove_dir_all` HERE, and that is the fix rather than an
    // omission. This test used to wipe the directory on its way out, back
    // when it owned it; `crate::testkit::storage_dir` now hands the same
    // path to every test that mounts a view, and those run concurrently
    // with this one. `LocalStorage::set` does `create_dir_all` and then
    // `File::create` as two steps (`client_storage/fs.rs:36-39`), so a
    // delete landing between them panics the second — and Dioxus swallows
    // a panic thrown during render, so the symptom is not this test failing
    // but some unrelated view rendering zero bytes.
    //
    // Measured rather than reasoned: 2 failures in 30 `cargo test -p
    // goose-mobile` runs with the line present, always inside a view mount
    // and never here, against 0 in 30 with it gone.
    //
    // Nothing leaks. `storage_dir` builds a per-process temp path and wipes
    // it on creation, so the next run starts clean and `cargo test` still
    // keeps nothing anyone would want.
}

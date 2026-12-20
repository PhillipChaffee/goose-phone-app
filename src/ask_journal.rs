//! A durable record of permission asks and interruptions on this client.
//!
//! # Why this exists, and why it is written when it is
//!
//! MEASURED, not read (`docs/permission-durability.md` section 0): goose
//! 1.46.0, `mode = approve`, a client that receives an ask and never answers.
//! Seventy-five seconds later a fresh client called `session/load` and got
//! back four things — the user's message, two usage reports and the command
//! list. No tool call. No assistant message. No decline. The prompt and its
//! generated title survived that disconnect.
//!
//! The journal reports the local interruption independently of what the
//! server replays.
//!
//! The one design decision worth defending is *when* the note is written: at
//! the moment the ask **arrives**, not at the moment it is lost. The case
//! this exists for is the app being killed — iOS jetsam after a suspension is
//! the shape section 0 was built to imitate — and no Rust in this process
//! runs at that moment. A note taken on the way out is a note that is never
//! taken. So the last instant we are guaranteed to be alive is the one we
//! use, and an entry left `Open` by a process that did not come back is
//! reconciled into a loss at the next startup.
//!
//! Everything here is a plain function over a `Vec`, and that is deliberate
//! too: it is the half of this feature that can be tested without a renderer.
//! The signal, the storage backing and the four call sites are in
//! `crate::state`.

use serde::{Deserialize, Serialize};

use crate::state::ownership::{GooseSessionId, ServerScope};

/// The account selects the journal file. Only the session and tool call
/// belong in each record, so existing files need no migration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct JournalKey {
    pub scope: ServerScope,
    pub session: GooseSessionId,
    pub tool_call_id: String,
}

impl JournalKey {
    fn matches(&self, entry: &AskRecord) -> bool {
        !entry.unassigned
            && entry.session_id == self.session.0
            && entry.tool_call_id == self.tool_call_id
    }
}

/// Where every persisted key in this app is kept, named here rather than
/// written at the call sites in `crate::state` so that a test in this file can
/// hold it to account.
///
/// It has to be `LocalStorage`. `use_persistent`, which every key here went
/// through until #220, resolves to `SessionStorage` — an in-memory `HashMap`
/// hung off the root context on every non-wasm target (dioxus-sdk-storage
/// `persistence.rs:34`, `client_storage/mod.rs:32-41`, `memory.rs:13-28`) —
/// and a journal kept there would evaporate on exactly the event it exists to
/// survive. `the_journals_storage_backing_really_reaches_the_disk` is the
/// gate: swap this alias and that test fails.
///
/// It is named here rather than inlined at the call sites because FOUR keys
/// now share it: this journal, `inspector_open`, `code_cache` (#220's first
/// half) and `settings` (#220's second). Three of them name it directly;
/// `code_cache` reaches it through `crate::code::CacheBacking`, which is this
/// store called from a thread of its own rather than a store of its own (#310).
///
/// AND THIS JOURNAL MUST NOT FOLLOW IT THERE. The module comment above is the
/// whole reason: the note is written at the moment the ask ARRIVES, because
/// the case it exists for is a process that never runs Rust again. A journal
/// entry handed to a background thread is an entry the next jetsam can eat, so
/// `lost_asks` pays the write on the spot and is small enough to.
///
/// STILL A BARE ALIAS after #220, and that is a decision rather than an
/// oversight. The obvious way to isolate one test binary's nine hundred mounts
/// from each other was a wrapper type here that put a namespace in front of
/// every key it was handed. It works, and it is wrong in one specific way:
/// `LocalStorage::set` is called from a task Dioxus polls long after the render
/// that spawned it, so a namespace read at call time has to be kept alive by
/// whatever is holding the dom — which means every bespoke test harness in this
/// repository has to know about it, and there are ten. The namespace is instead
/// baked into the KEY at mount time by `crate::state::use_app_ctx_provider`,
/// where there is exactly one of it and it cannot be forgotten. This alias
/// stays what it always was.
pub(crate) type Backing = dioxus_sdk_storage::LocalStorage;

/// How many settled entries are kept. The storage backing rewrites a key's whole file
/// on every change, and that write is on the path of every permission ask, so
/// the journal's size is a cost paid per ask rather than per loss.
const MAX_ENTRIES: usize = 20;

/// How long a loss is worth reporting. A week: long enough to survive a phone
/// left in a drawer over a weekend, short enough that nothing here becomes an
/// archive. This is a notification queue, not an audit log.
const MAX_AGE_SECS: i64 = 7 * 86_400;

/// One permission ask this client received, and what became of it.
///
/// Answered and withdrawn asks are **removed**, not retained: an entry exists
/// only while it has something left to say.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AskRecord {
    pub session_id: String,
    /// What the session was called when the ask arrived.
    ///
    /// Kept rather than looked up later because the generated title is the
    /// one string the server is known to keep (section 0.2), so it is the
    /// only thing certain to still mean something when the reader comes back.
    pub session_title: String,
    /// The ACP `toolCallId` within this session. The JSON-RPC
    /// request id belongs to a socket that is, by the time this matters,
    /// gone.
    pub tool_call_id: String,
    /// `"shell · uname -a"` — resolved with the same fallback chain the modal
    /// uses, so the card names the ask the way the modal named it.
    pub title: String,
    pub asked_at: i64,
    pub state: AskState,
    /// Recovery can interpret an older journal without assigning it to
    /// anyone. Only a bound journal can supply notices.
    #[serde(skip)]
    unassigned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum AskState {
    /// On screen, unanswered, and the connection is believed live.
    Open,
    /// Queued for writing. Persist only this fact, never the decision.
    Writing,
    Lost {
        at: i64,
        cause: LostCause,
    },
    /// Reported and dismissed. Kept briefly rather than deleted so a second
    /// sighting of the same ask cannot undo a dismissal.
    Acknowledged {
        at: i64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum LostCause {
    /// The socket died under it and this process was awake to see it.
    Connection,
    /// Found `Open` at startup: the app itself went away, which is the case
    /// section 0 measured and the one no drain-time hook can catch.
    AppEnded,
    /// No evidence that the decision reached the server.
    DeliveryUnknown,
}

impl AskRecord {
    /// A fresh, unanswered ask.
    pub(crate) const fn open(
        session_id: String,
        session_title: String,
        tool_call_id: String,
        title: String,
        asked_at: i64,
    ) -> Self {
        Self {
            session_id,
            session_title,
            tool_call_id,
            title,
            asked_at,
            state: AskState::Open,
            unassigned: false,
        }
    }

    pub(crate) const fn is_open(&self) -> bool {
        matches!(self.state, AskState::Open | AskState::Writing)
    }

    /// Whether this is a loss the reader has not yet been shown.
    pub(crate) const fn is_unreported_loss(&self) -> bool {
        !self.unassigned && matches!(self.state, AskState::Lost { .. })
    }

    /// When this entry last changed, for ageing it out.
    const fn touched_at(&self) -> i64 {
        match self.state {
            AskState::Open | AskState::Writing => self.asked_at,
            AskState::Lost { at, .. } | AskState::Acknowledged { at } => at,
        }
    }
}

/// Note an ask that has just arrived.
///
/// Replaces the same session’s `tool_call_id` rather than adding a second
/// one. That is not tidiness: `session/load` makes goose re-raise the asks it
/// still holds, so an ask this journal already gave up for lost can arrive
/// again on the next connection. Reopening the entry clears the old notice
/// while the new request is actionable.
pub(crate) fn note(journal: &mut Vec<AskRecord>, record: AskRecord, now: i64) {
    journal.retain(|entry| {
        entry.unassigned
            || entry.session_id != record.session_id
            || entry.tool_call_id != record.tool_call_id
    });
    journal.push(record);
    prune(journal, now);
}

/// The ask got its answer, or the agent took the question back. Either way
/// there is nothing left to tell anyone.
pub(crate) fn resolve(journal: &mut Vec<AskRecord>, key: &JournalKey) {
    journal.retain(|entry| !key.matches(entry));
}

/// A close can race the write receipt. Recovery cannot infer whether
/// the service received a queued decision.
pub(crate) fn writing(journal: &mut [AskRecord], key: &JournalKey) {
    for entry in journal
        .iter_mut()
        .filter(|entry| key.matches(entry) && entry.is_open())
    {
        entry.state = AskState::Writing;
    }
}

pub(crate) fn interrupt(journal: &mut [AskRecord], key: &JournalKey, now: i64) {
    for entry in journal
        .iter_mut()
        .filter(|entry| key.matches(entry) && entry.is_open())
    {
        entry.state = AskState::Lost {
            at: now,
            cause: LostCause::DeliveryUnknown,
        };
    }
}

/// The connection died under us with asks still open.
///
/// Every `Open` entry, not just the ones still sitting in `ctx.goose_pending_permissions`.
/// The queue is drained by whichever of two tasks the runtime wakes first
/// (`send_prompt`'s post-turn sweep, or the pump's `Disconnected` arm), and a
/// design that read the queue here would report nothing at all in the single
/// case that matters — a lone session with a turn in flight, which is the
/// whole bug.
pub(crate) fn lose_open(journal: &mut [AskRecord], cause: LostCause, now: i64) {
    for entry in journal.iter_mut().filter(|entry| entry.is_open()) {
        let cause = if entry.state == AskState::Writing {
            LostCause::DeliveryUnknown
        } else {
            cause
        };
        entry.state = AskState::Lost { at: now, cause };
    }
}

/// A deliberate close dismisses unanswered prompts. A decision already
/// queued for writing can still take effect, so keep its outcome uncertain.
pub(crate) fn forget_open(journal: &mut Vec<AskRecord>, now: i64) {
    journal.retain(|entry| entry.state != AskState::Open);
    lose_open(journal, LostCause::DeliveryUnknown, now);
}

/// The reader has seen this one and dismissed it.
pub(crate) fn acknowledge(journal: &mut [AskRecord], key: &JournalKey, now: i64) {
    for entry in journal
        .iter_mut()
        .filter(|entry| key.matches(entry) && entry.is_unreported_loss())
    {
        entry.state = AskState::Acknowledged { at: now };
    }
}

/// Read unassigned records without publishing notices or changing the file.
pub(crate) fn unassigned(key: &String, now: i64) -> Vec<AskRecord> {
    use dioxus_sdk_storage::StorageBacking as _;
    let mut records = Backing::get(key).unwrap_or_default();
    reconcile_at_startup(&mut records, now);
    for record in &mut records {
        record.unassigned = true;
    }
    records
}

/// What the app makes of the journal it finds on disk at startup.
///
/// An entry still marked `Open` was written by a process that never got to
/// say what happened to it — which is precisely the measured case: the app
/// was killed, so the `Disconnected` arm never ran, so nothing marked it.
/// This is the only place [`LostCause::AppEnded`] is ever set, and it is the
/// step the whole "write it early" decision exists to make possible.
///
/// Returns whether anything changed, so a startup with a clean journal costs
/// no write.
pub(crate) fn reconcile_at_startup(journal: &mut Vec<AskRecord>, now: i64) -> bool {
    let before = journal.clone();
    // Cap the historical notices before converting live requests to losses.
    // Every interrupted request needs a chance to be seen on this launch.
    prune(journal, now);
    lose_open(journal, LostCause::AppEnded, now);
    *journal != before
}

/// Keep the journal small and current.
///
/// Oldest `Acknowledged` first, then oldest `Lost`: a loss the reader has
/// already been shown is worth less than one they have not.
fn prune(journal: &mut Vec<AskRecord>, now: i64) {
    journal
        .retain(|entry| entry.is_open() || now.saturating_sub(entry.touched_at()) < MAX_AGE_SECS);
    let live = journal.iter().filter(|entry| entry.is_open()).count();
    while journal.len() - live > MAX_ENTRIES {
        let victim = journal
            .iter()
            .enumerate()
            .filter(|(_, entry)| !entry.is_open())
            .min_by_key(|(_, entry)| {
                (
                    !matches!(entry.state, AskState::Acknowledged { .. }),
                    entry.touched_at(),
                )
            })
            .map(|(index, _)| index);
        match victim {
            Some(index) => drop(journal.remove(index)),
            None => break,
        }
    }
}

/// The losses to narrate in one session's transcript, oldest first, as
/// `(tool call id, sentence)`.
///
/// Owned pairs rather than borrows on purpose: the caller reads this out of a
/// signal, and a view that held that read guard while rendering a button
/// whose handler writes the same signal is a re-entrant borrow panic.
pub(crate) fn losses_in(journal: &[AskRecord], session_id: &str) -> Vec<(String, String)> {
    journal
        .iter()
        .filter(|entry| entry.session_id == session_id && entry.is_unreported_loss())
        .map(|entry| (entry.tool_call_id.clone(), sentence(entry)))
        .collect()
}

/// How many unreported losses a session has, for the Chats list.
pub(crate) fn loss_count(journal: &[AskRecord], session_id: &str) -> usize {
    journal
        .iter()
        .filter(|entry| entry.session_id == session_id && entry.is_unreported_loss())
        .count()
}

/// The sentence a lost ask gets, in the open chat's transcript.
///
/// The local cause distinguishes an unanswered request from a reply whose
/// delivery is uncertain. Either can be reported before history loads.
fn sentence(record: &AskRecord) -> String {
    let when = match record.state {
        AskState::Lost {
            cause: LostCause::DeliveryUnknown,
            ..
        } => {
            return format!("The permission reply for {} was interrupted. Check the result before trying again.", record.title);
        }
        AskState::Lost {
            cause: LostCause::AppEnded,
            ..
        } => "when the app closed",
        _ => "when the connection dropped",
    };
    format!(
        "{} was waiting on your answer {when}. Review the chat before trying again.",
        record.title
    )
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    reason = "test assertions: a failing unwrap is the failing check"
)]
mod tests;

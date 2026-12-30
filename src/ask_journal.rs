use serde::{Deserialize, Serialize};

use crate::state::ownership::{GooseSessionId, ServerScope};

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

pub(crate) type Backing = dioxus_sdk_storage::LocalStorage;

const MAX_ENTRIES: usize = 20;

const MAX_AGE_SECS: i64 = 7 * 86_400;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AskRecord {
    pub session_id: String,
    pub session_title: String,
    pub tool_call_id: String,
    pub title: String,
    pub asked_at: i64,
    pub state: AskState,
    #[serde(skip)]
    unassigned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum AskState {
    Open,
    Writing,
    Lost { at: i64, cause: LostCause },
    Acknowledged { at: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum LostCause {
    Connection,
    AppEnded,
    DeliveryUnknown,
}

impl AskRecord {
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

    pub(crate) const fn is_unreported_loss(&self) -> bool {
        !self.unassigned && matches!(self.state, AskState::Lost { .. })
    }

    const fn touched_at(&self) -> i64 {
        match self.state {
            AskState::Open | AskState::Writing => self.asked_at,
            AskState::Lost { at, .. } | AskState::Acknowledged { at } => at,
        }
    }
}

pub(crate) fn note(journal: &mut Vec<AskRecord>, record: AskRecord, now: i64) {
    journal.retain(|entry| {
        entry.unassigned
            || entry.session_id != record.session_id
            || entry.tool_call_id != record.tool_call_id
    });
    journal.push(record);
    prune(journal, now);
}

pub(crate) fn resolve(journal: &mut Vec<AskRecord>, key: &JournalKey) {
    journal.retain(|entry| !key.matches(entry));
}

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

pub(crate) fn forget_open(journal: &mut Vec<AskRecord>, now: i64) {
    journal.retain(|entry| entry.state != AskState::Open);
    lose_open(journal, LostCause::DeliveryUnknown, now);
}

pub(crate) fn acknowledge(journal: &mut [AskRecord], key: &JournalKey, now: i64) {
    for entry in journal
        .iter_mut()
        .filter(|entry| key.matches(entry) && entry.is_unreported_loss())
    {
        entry.state = AskState::Acknowledged { at: now };
    }
}

pub(crate) fn unassigned(key: &String, now: i64) -> Vec<AskRecord> {
    use dioxus_sdk_storage::StorageBacking as _;
    let mut records = Backing::get(key).unwrap_or_default();
    reconcile_at_startup(&mut records, now);
    for record in &mut records {
        record.unassigned = true;
    }
    records
}

pub(crate) fn reconcile_at_startup(journal: &mut Vec<AskRecord>, now: i64) -> bool {
    let before = journal.clone();
    prune(journal, now);
    lose_open(journal, LostCause::AppEnded, now);
    *journal != before
}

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

pub(crate) fn losses_in(journal: &[AskRecord], session_id: &str) -> Vec<(String, String)> {
    journal
        .iter()
        .filter(|entry| entry.session_id == session_id && entry.is_unreported_loss())
        .map(|entry| (entry.tool_call_id.clone(), sentence(entry)))
        .collect()
}

pub(crate) fn loss_count(journal: &[AskRecord], session_id: &str) -> usize {
    journal
        .iter()
        .filter(|entry| entry.session_id == session_id && entry.is_unreported_loss())
        .count()
}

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

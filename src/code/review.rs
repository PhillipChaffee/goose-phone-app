use std::collections::{HashMap, HashSet};

use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use opencode_client::{Checks, FileDiff, MergeOutcome, PullRequest, PullState};

use super::cache::write_cache;
use super::{now_secs, spawn_code, spawn_read, target, CodeScreen, Read};
use crate::diff::{DiffLine, Gap};
use crate::state::{show_toast, AppCtx};

#[derive(Clone, PartialEq, Default)]
pub(crate) struct DiffState {
    pub last_good: Option<Vec<DiffFile>>,
    pub status: DiffStatus,
    pub view: HashMap<String, FileView>,
}

#[derive(Clone, PartialEq, Eq, Default)]
pub(crate) enum DiffStatus {
    #[default]
    Initial,
    Loading,
    Ready,
    Refreshing,
    Failed(String),
}

#[derive(Clone, PartialEq)]
pub(crate) struct DiffFile {
    pub info: FileDiff,
    pub fingerprint: u64,
    pub lines: Vec<DiffLine>,
    pub gaps: Vec<Gap>,
}

impl From<FileDiff> for DiffFile {
    fn from(info: FileDiff) -> Self {
        let lines = crate::diff::parse(&info.patch);
        Self {
            fingerprint: crate::diff::fingerprint(&info.patch),
            gaps: crate::diff::gaps(&lines),
            lines,
            info,
        }
    }
}

#[derive(Clone, PartialEq, Default)]
pub(crate) struct FileView {
    pub open: Option<bool>,
    pub reviewed_fingerprint: Option<u64>,
    pub expanded: HashMap<usize, usize>,
    pub show_removed: bool,
}

impl DiffState {
    pub(crate) fn files(&self) -> &[DiffFile] {
        self.last_good.as_deref().unwrap_or_default()
    }

    pub(super) fn interrupt_refresh(&mut self) {
        if matches!(self.status, DiffStatus::Loading | DiffStatus::Refreshing) {
            self.status = DiffStatus::Failed("Reading changes was interrupted.".to_owned());
        }
    }

    fn apply_files(&mut self, files: Vec<FileDiff>) {
        self.view = marks_to_view(&self.marks());
        self.last_good = Some(files.into_iter().map(DiffFile::from).collect());
        self.status = DiffStatus::Ready;
    }

    pub(crate) fn is_reviewed(&self, file: &DiffFile) -> bool {
        self.view
            .get(&file.info.file)
            .and_then(|v| v.reviewed_fingerprint)
            == Some(file.fingerprint)
    }

    pub(crate) fn is_open(&self, file: &DiffFile) -> bool {
        self.view
            .get(&file.info.file)
            .and_then(|v| v.open)
            .unwrap_or_else(|| !self.is_reviewed(file))
    }

    pub(crate) fn reviewed_file_count(&self) -> usize {
        self.files().iter().filter(|f| self.is_reviewed(f)).count()
    }

    pub(crate) fn totals(&self) -> (u32, u32) {
        self.files().iter().fold((0, 0), |(a, d), f| {
            (
                a.saturating_add(f.info.additions),
                d.saturating_add(f.info.deletions),
            )
        })
    }

    pub(super) fn marks(&self) -> HashMap<String, u64> {
        self.view
            .iter()
            .filter_map(|(path, v)| v.reviewed_fingerprint.map(|hash| (path.clone(), hash)))
            .collect()
    }
}

pub(super) fn marks_to_view(marks: &HashMap<String, u64>) -> HashMap<String, FileView> {
    marks
        .iter()
        .map(|(path, hash)| {
            (
                path.clone(),
                FileView {
                    reviewed_fingerprint: Some(*hash),
                    ..FileView::default()
                },
            )
        })
        .collect()
}

#[derive(Clone, PartialEq, Eq, Default)]
pub(crate) struct PullsState {
    pub pulls: Vec<PullRequest>,
    pub loading: bool,
    pub loaded: bool,
    pub error: Option<String>,
    pub merging: Option<u64>,
    pub by_chat: HashMap<String, Vec<PullRequest>>,
    pub swept: u64,
}

impl PullsState {
    fn begin_merge(&mut self, number: u64) -> bool {
        if self.merging.is_some()
            || self.loading
            || !self
                .pulls
                .iter()
                .any(|row| row.number == number && can_offer_merge(row))
        {
            return false;
        }
        self.merging = Some(number);
        self.error = None;
        true
    }

    pub(crate) fn plane_pull(&self, chat_id: &str) -> Option<&PullRequest> {
        self.by_chat.get(chat_id)?.first()
    }
}

pub(crate) fn open_code_diff(ctx: &AppCtx) {
    let request_started = fetch_diff(ctx, true);
    if request_started {
        ctx.code.screen.clone().set(CodeScreen::Diff);
    }
}

pub(crate) fn refresh_code_diff(ctx: &AppCtx) {
    fetch_diff(ctx, true);
}

pub(super) fn fetch_diff(ctx: &AppCtx, show_start_errors: bool) -> bool {
    let request = {
        let mut requests = ctx.code.requests;
        let mut state = requests.write();
        state.diff_request = state.diff_request.next();
        state.diff_request
    };
    let Some(target) = target::CodeTarget::current(ctx) else {
        let message = if ctx.code.chat.peek().session_list_empty {
            ctx.code.diff.clone().write().apply_files(Vec::new());
            "No changes yet — the chat has no session"
        } else {
            let message = "Cannot read changes until the session is available.";
            ctx.code.diff.clone().write().status = DiffStatus::Failed(message.to_owned());
            message
        };
        if show_start_errors {
            show_toast(ctx, message);
        }
        return false;
    };
    let Some(client) = ctx.code.client.peek().clone() else {
        let message = "Code server not connected — check Settings";
        ctx.code.diff.clone().write().status = DiffStatus::Failed(message.to_owned());
        if show_start_errors {
            show_toast(ctx, message);
        }
        return false;
    };
    {
        let mut diff = ctx.code.diff;
        let mut d = diff.write();
        d.status = if d.last_good.is_some() {
            DiffStatus::Refreshing
        } else {
            DiffStatus::Loading
        };
    }
    let ctx = *ctx;
    let epoch = *ctx.code.code_chat_generation.peek();
    spawn_code(&ctx, async move {
        let result = target.diff(&client).await;
        if ctx.code.requests.peek().diff_request != request
            || *ctx.code.code_chat_generation.peek() != epoch
        {
            return;
        }
        let mut diff = ctx.code.diff;
        if !target.matches_chat(&ctx) {
            diff.write().interrupt_refresh();
            return;
        }
        let mut d = diff.write();
        match result {
            Ok(files) => d.apply_files(files),
            Err(error) => d.status = DiffStatus::Failed(error.message()),
        }
    });
    true
}

pub(crate) fn toggle_diff_file(ctx: &AppCtx, path: &str) {
    let mut diff = ctx.code.diff;
    let open = {
        let d = diff.peek();
        d.files()
            .iter()
            .find(|f| f.info.file == path)
            .map(|f| d.is_open(f))
    };
    let Some(open) = open else { return };
    diff.write().view.entry(path.to_owned()).or_default().open = Some(!open);
}

pub(crate) fn toggle_diff_reviewed(ctx: &AppCtx, path: &str, fingerprint: u64) {
    let mut diff = ctx.code.diff;
    {
        let mut d = diff.write();
        let entry = d.view.entry(path.to_owned()).or_default();
        if entry.reviewed_fingerprint == Some(fingerprint) {
            entry.reviewed_fingerprint = None;
            entry.open = Some(true);
        } else {
            entry.reviewed_fingerprint = Some(fingerprint);
            entry.open = Some(false);
        }
    }
    write_cache(ctx);
}

pub(crate) fn mark_all_diff_reviewed(ctx: &AppCtx) {
    let mut diff = ctx.code.diff;
    {
        let mut d = diff.write();
        let marks: Vec<(String, u64)> = d
            .files()
            .iter()
            .map(|f| (f.info.file.clone(), f.fingerprint))
            .collect();
        for (path, fingerprint) in marks {
            let entry = d.view.entry(path).or_default();
            entry.reviewed_fingerprint = Some(fingerprint);
            entry.open = Some(false);
        }
    }
    write_cache(ctx);
}

pub(crate) fn expand_diff_gap(ctx: &AppCtx, path: &str, key: usize, hidden: usize) {
    let mut diff = ctx.code.diff;
    let mut d = diff.write();
    let entry = d.view.entry(path.to_owned()).or_default();
    let revealed = entry.expanded.entry(key).or_insert(0);
    *revealed = crate::diff::expand_to(*revealed, hidden);
}

pub(crate) fn reveal_removed_lines(ctx: &AppCtx, path: &str) {
    let mut diff = ctx.code.diff;
    diff.write()
        .view
        .entry(path.to_owned())
        .or_default()
        .show_removed = true;
}

pub(crate) fn open_code_pulls(ctx: &AppCtx) {
    ctx.code.screen.clone().set(CodeScreen::Pulls);
    refresh_pulls(ctx);
}

pub(crate) fn refresh_pulls(ctx: &AppCtx) {
    if ctx.code.pulls.peek().merging.is_some() {
        return;
    }
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    let mut pulls = ctx.code.pulls;
    let Some(client) = ctx.code.client.peek().clone() else {
        pulls.write().error = Some("Code server not connected — check Settings".to_owned());
        return;
    };
    {
        let mut p = pulls.write();
        p.loading = true;
        p.error = None;
    }
    let ctx = *ctx;
    spawn_read(&ctx, Read::Pulls, async move {
        let result = client.pulls(&chat_id).await;
        if ctx.code.chat.peek().chat_id.as_deref() != Some(chat_id.as_str()) {
            return;
        }
        let mut pulls = ctx.code.pulls;
        let mut p = pulls.write();
        p.loading = false;
        match result {
            Ok(list) => {
                p.by_chat.insert(chat_id, list.clone());
                p.pulls = list;
                p.loaded = true;
                p.error = None;
            }
            Err(e) => p.error = Some(e.message()),
        }
    });
}

pub(super) const SWEEP_FLOOR_SECS: u64 = 60;

pub(super) const fn sweep_due(swept: u64, now: u64) -> bool {
    swept == 0 || now.saturating_sub(swept) >= SWEEP_FLOOR_SECS
}

pub(super) const fn sweep_wanted(chats: usize, swept: u64, now: u64) -> bool {
    chats > 0 && sweep_due(swept, now)
}

pub(crate) fn refresh_plane_pulls(ctx: &AppCtx) {
    let mut pulls = ctx.code.pulls;
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let now = now_secs();
    {
        let mut p = pulls.write();
        if !sweep_wanted(ctx.code.chats.peek().len(), p.swept, now) {
            return;
        }
        p.swept = now;
    }
    let ctx = *ctx;
    spawn_read(&ctx, Read::AllPulls, async move {
        let Ok(by_chat) = client.all_pulls().await else {
            return;
        };
        if ctx.code.client.peek().is_none() {
            return;
        }
        let live: HashSet<String> = ctx.code.chats.peek().iter().map(|c| c.id.clone()).collect();
        let mut slot = ctx.code.pulls;
        let mut p = slot.write();
        p.by_chat.extend(by_chat);
        p.by_chat.retain(|id, _| live.contains(id));
    });
}

pub(crate) const fn can_offer_merge(pull: &PullRequest) -> bool {
    pull.is_mergeable()
}

fn consistent_merge(number: u64, outcome: &MergeOutcome) -> bool {
    outcome.merged
        && outcome
            .pull
            .as_ref()
            .is_none_or(|pull| pull.number == number && pull.state == PullState::Merged)
}

fn confirmed_merge(number: u64, outcome: &MergeOutcome) -> bool {
    consistent_merge(number, outcome) && !outcome.sha.trim().is_empty()
}

fn update_merged_row(
    rows: &mut [PullRequest],
    number: u64,
    fresh: Option<&PullRequest>,
    confirmed: bool,
) {
    let Some(row) = rows.iter_mut().find(|row| row.number == number) else {
        return;
    };
    if let Some(updated) = fresh {
        row.clone_from(updated);
    } else if confirmed {
        row.state = PullState::Merged;
    }
}

pub(crate) fn merge_pull(ctx: &AppCtx, number: u64) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    let Some(client) = ctx.code.client.peek().clone() else {
        show_toast(ctx, "Code server not connected — check Settings");
        return;
    };
    if !ctx.code.pulls.clone().write().begin_merge(number) {
        return;
    }
    let epoch = *ctx.code.code_chat_generation.peek();
    let ctx = *ctx;
    spawn_code(&ctx, async move {
        let result = client.merge_pull(&chat_id, number).await;
        if *ctx.code.code_chat_generation.peek() != epoch {
            return;
        }
        let mut confirmed = result
            .as_ref()
            .is_ok_and(|outcome| confirmed_merge(number, outcome));
        let mut fresh = result
            .as_ref()
            .ok()
            .and_then(|outcome| outcome.pull.clone());
        if !confirmed {
            ctx.code.pulls.clone().write().error = Some(match &result {
                Err(error @ opencode_client::CodeError::Status { .. }) => error.message(),
                _ => format!("Merge #{number} unconfirmed"),
            });
            fresh = client.pulls(&chat_id).await.ok().and_then(|rows| {
                let mut matches = rows.into_iter().filter(|row| row.number == number);
                let row = matches.next()?;
                matches.next().is_none().then_some(row)
            });
            if *ctx.code.code_chat_generation.peek() != epoch {
                return;
            }
            confirmed = result
                .as_ref()
                .is_ok_and(|outcome| consistent_merge(number, outcome))
                && fresh
                    .as_ref()
                    .is_some_and(|pull| pull.state == PullState::Merged);
        }
        let mut pulls = ctx.code.pulls;
        let mut state = pulls.write();
        state.merging = None;
        update_merged_row(&mut state.pulls, number, fresh.as_ref(), confirmed);
        if let Some(rows) = state.by_chat.get_mut(&chat_id) {
            update_merged_row(rows, number, fresh.as_ref(), confirmed);
        }
        if confirmed {
            state.error = None;
            drop(state);
            show_toast(&ctx, format!("Merged #{number}"));
        }
    });
}

pub(crate) const fn pull_state_label(pull: &PullRequest) -> (&'static str, &'static str) {
    match pull.state {
        PullState::Merged => ("dot on", "merged"),
        PullState::Closed => ("dot off", "closed"),
        PullState::Open if pull.draft => ("dot off", "draft"),
        PullState::Open => ("dot on", "open"),
        PullState::Unknown => ("dot err", "state unknown"),
    }
}

pub(crate) const fn checks_label(checks: Checks) -> (&'static str, &'static str) {
    match checks {
        Checks::Passing => ("dot on", "checks passing"),
        Checks::Failing => ("dot err", "checks failing"),
        Checks::Pending => ("dot busy", "checks running"),
        Checks::None => ("dot off", "no checks"),
        Checks::Unknown => ("dot off", "checks unknown"),
    }
}

pub(crate) const fn mergeability_label(pull: &PullRequest) -> Option<(&'static str, &'static str)> {
    if !matches!(pull.state, PullState::Open)
        || pull.draft
        || matches!(pull.checks, Checks::Failing)
    {
        return None;
    }
    match pull.mergeable {
        Some(true) => None,
        Some(false) => Some(("dot err", "conflicts")),
        None => Some(("dot busy", "mergeability pending")),
    }
}

pub(crate) fn row_pull_word(pull: &PullRequest) -> String {
    if matches!(pull.state, PullState::Unknown) {
        return format!("#{}", pull.number);
    }
    let (_, word) = pull_state_label(pull);
    format!("#{} {word}", pull.number)
}

pub(crate) const fn row_checks_label(pull: &PullRequest) -> Option<(&'static str, &'static str)> {
    if !matches!(pull.state, PullState::Open) {
        return None;
    }
    match pull.checks {
        Checks::Passing | Checks::Failing | Checks::Pending => Some(checks_label(pull.checks)),
        Checks::None | Checks::Unknown => None,
    }
}

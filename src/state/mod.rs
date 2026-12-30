pub(crate) mod connection;
pub(crate) mod ownership;
mod remote;

#[cfg(test)]
pub(crate) use remote::ListStatus;
pub(crate) use remote::{load_remote, RemoteList};

use crate::chats::sessions::Delivery;
use dioxus_sdk_storage::StorageBacking as _;
use ownership::{is_current, Accounts, GooseSessionId, Owner, RequestId};
use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasher as _, RandomState};
use std::time::Duration;

use dioxus::dioxus_core::{spawn_forever, Task};
use dioxus::prelude::*;
use goose_acp_client::{AcpClient, AcpError, ConfigOption, ToolCallContent};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Settings,
    Sessions,
    Chat,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Home,
    Code,
    Recipes,
    Skills,
    Scheduler,
    Extensions,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub server_url: String,
    #[serde(skip_serializing)]
    pub secret_key: String,
    pub fingerprint: String,
    pub working_dir: String,
    pub code_server_url: String,
    #[serde(skip_serializing)]
    pub code_password: String,
}

macro_rules! dev_seed {
    ($name:literal) => {{
        #[cfg(debug_assertions)]
        {
            option_env!($name).unwrap_or("").to_owned()
        }
        #[cfg(not(debug_assertions))]
        {
            String::new()
        }
    }};
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            server_url: dev_seed!("GOOSE_DEV_SERVER_URL"),
            secret_key: dev_seed!("GOOSE_DEV_SECRET_KEY"),
            fingerprint: dev_seed!("GOOSE_DEV_FINGERPRINT"),
            working_dir: dev_seed!("GOOSE_DEV_WORKING_DIR"),
            code_server_url: dev_seed!("GOOSE_DEV_CODE_URL"),
            code_password: dev_seed!("GOOSE_DEV_CODE_PASSWORD"),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum ConnState {
    Disconnected,
    Connecting,
    Connected { agent: String },
    Failed(String),
}

impl ConnState {
    pub(crate) const fn is_connected(&self) -> bool {
        matches!(self, Self::Connected { .. })
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ChatItem {
    User {
        text: String,
        #[serde(default)]
        attachments: Vec<crate::attach::Attachment>,
    },
    Assistant {
        message_id: Option<String>,
        text: String,
    },
    Thought {
        message_id: Option<String>,
        text: String,
    },
    Tool {
        id: String,
        title: String,
        kind: String,
        status: String,
        output: String,
        #[serde(default)]
        contents: Vec<ToolCallContent>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReplayStatus {
    Loading,
    Incomplete,
    Complete,
}

impl ChatState {
    pub(crate) const fn loading(&self) -> bool {
        matches!(self.replay, Some(ReplayStatus::Loading))
    }

    pub(crate) const fn can_send(&self) -> bool {
        !self.running && matches!(self.replay, None | Some(ReplayStatus::Complete))
    }
}

#[derive(Clone, PartialEq, Default)]
pub(crate) struct ChatState {
    pub session_id: Option<String>,
    pub cwd: String,
    pub title: String,
    pub items: Vec<ChatItem>,
    pub marks: Vec<(usize, i64)>,
    pub last_at: i64,
    pub running: bool,
    pub replay: Option<ReplayStatus>,
    pub deliveries: Vec<(usize, Delivery)>,
    pub attach_replay: Vec<crate::attach::Attachment>,
}

pub(crate) type Usage = (u64, u64);

pub(crate) fn spawn_goose(ctx: &AppCtx, task: impl std::future::Future<Output = ()> + 'static) {
    let ctx = *ctx;
    let owner = ctx.goose_owner.peek().clone();
    let mut task = Box::pin(task);
    spawn_forever(std::future::poll_fn(move |cx| {
        if ctx.owns_goose(&owner) {
            task.as_mut().poll(cx)
        } else {
            std::task::Poll::Ready(())
        }
    }));
}

#[derive(Clone, Copy)]
pub(crate) struct AppCtx {
    pub screen: Signal<Screen>,
    pub settings: Signal<Settings>,
    pub goose_owner: Signal<Owner>,
    pub goose_attempt: Signal<RequestId>,
    pub goose_login: Signal<bool>,
    pub accounts: Signal<Accounts>,
    pub active_journal: Signal<Option<(ownership::StoredKey, Journal)>>,
    pub conn: Signal<ConnState>,
    pub client: Signal<Option<AcpClient>>,
    pub want_connected: Signal<bool>,
    pub permission_journal: Signal<Vec<crate::ask_journal::AskRecord>>,
    pub toast: Signal<Option<String>>,
    pub toast_timer: Signal<ToastTimer>,
    pub attach_reading: Signal<Vec<crate::attach::Pick>>,

    pub tab: Signal<Tab>,
    pub drawer_open: Signal<bool>,
    pub chats: crate::chats::Ctx,
    pub code: crate::code::Ctx,
    pub recipes: crate::recipes::Ctx,
    pub skills: crate::skills::Ctx,
    pub scheduler: crate::scheduler::Ctx,
    pub extensions: crate::extensions::Ctx,
}

pub(crate) fn use_app_ctx_provider() -> AppCtx {
    #[cfg(test)]
    let prefix: String = use_hook(crate::testkit::mount_prefix);
    #[cfg(not(test))]
    let prefix = String::new();
    let accounts = use_signal(|| Accounts::load(prefix.clone()));
    let key = move |name: &str| format!("{prefix}{name}");

    let settings = dioxus_sdk_storage::use_storage::<crate::ask_journal::Backing, Settings>(
        key("settings"),
        Settings::default,
    );
    use_hook(|| crate::code::cache::initialize_cache(key("code_cache")));
    let permission_journal =
        use_signal(|| crate::ask_journal::unassigned(&key("lost_asks"), now_secs()));
    let ctx = AppCtx {
        screen: use_signal(|| Screen::Settings),
        settings,
        goose_owner: use_signal(Owner::fresh),
        goose_attempt: use_signal(RequestId::default),
        goose_login: use_signal(|| false),
        accounts,
        active_journal: use_signal(|| None),
        conn: use_signal(|| ConnState::Disconnected),
        client: use_signal(|| None),
        want_connected: use_signal(|| false),
        chats: crate::chats::use_ctx(),
        permission_journal,
        toast: use_signal(|| None),
        toast_timer: use_signal(Default::default),
        attach_reading: use_signal(Vec::new),
        tab: use_signal(|| Tab::Home),
        drawer_open: use_signal(|| false),
        code: crate::code::use_ctx(),

        extensions: crate::extensions::use_ctx(),
        skills: crate::skills::use_ctx(),
        recipes: crate::recipes::use_ctx(),
        scheduler: crate::scheduler::use_ctx(),
    };
    use_context_provider(|| ctx);
    ctx
}

pub(crate) fn use_app_ctx() -> AppCtx {
    use_context()
}

#[derive(Clone, Copy, Default)]
pub(crate) enum ToastTimer {
    #[default]
    Idle,
    Focused,
    Running(Task),
}

pub(crate) fn show_toast(ctx: &AppCtx, message: impl Into<String>) {
    let mut toast = ctx.toast;
    toast.set(Some(message.into()));
    if !matches!(*ctx.toast_timer.peek(), ToastTimer::Focused) {
        set_toast_focus(ctx, false);
    }
}

pub(crate) fn set_toast_focus(ctx: &AppCtx, focused: bool) {
    let mut timer = ctx.toast_timer;
    let mut toast = ctx.toast;
    if let ToastTimer::Running(task) = *timer.peek() {
        task.cancel();
    }
    if toast.peek().is_none() {
        timer.set(ToastTimer::Idle);
    } else if focused {
        timer.set(ToastTimer::Focused);
    } else {
        timer.set(ToastTimer::Running(spawn_forever(async move {
            tokio::time::sleep(Duration::from_secs(4)).await;
            timer.set(ToastTimer::Idle);
            toast.set(None);
        })));
    }
}

type Journal = Signal<Vec<crate::ask_journal::AskRecord>>;

impl AppCtx {
    pub(crate) fn journal(&self) -> Journal {
        self.active_journal
            .read()
            .as_ref()
            .map_or(self.permission_journal, |(_, journal)| *journal)
    }

    pub(crate) fn update_journal(
        &self,
        edit: impl FnOnce(&mut Vec<crate::ask_journal::AskRecord>),
    ) {
        let mut journal = self.journal();
        let before = journal.peek().clone();
        edit(&mut journal.write());
        if let Some((key, _)) = self.active_journal.peek().as_ref() {
            let key = key.name();
            if *journal.peek() != before
                && ownership::read_or_empty::<Vec<crate::ask_journal::AskRecord>>(&key).is_ok()
            {
                crate::ask_journal::Backing::set(key, &*journal.peek());
            }
        }
    }

    pub(crate) fn owns_goose(&self, owner: &Owner) -> bool {
        is_current(&self.goose_owner.peek(), owner)
    }
}

impl Settings {
    pub(crate) fn same_goose_login(&self, other: &Self) -> bool {
        self.server_url == other.server_url
            && self.secret_key == other.secret_key
            && self.fingerprint == other.fingerprint
    }
}

const GAP_SECS: i64 = 600;

pub(crate) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().cast_signed())
}

pub(crate) fn mark_gap(items_len: usize, marks: &mut Vec<(usize, i64)>, last_at: &mut i64) {
    let now = now_secs();
    if *last_at != 0 && now - *last_at >= GAP_SECS {
        marks.push((items_len, now));
    }
    *last_at = now;
}

const fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn rfc3339_to_epoch(ts: &str) -> Option<i64> {
    let (date, time) = ts.split_at_checked(10)?;
    let (year, month_day) = date.split_at_checked(4)?;
    let (month, day) = month_day.strip_prefix('-')?.split_at_checked(2)?;
    let year = if let Some(digits) = year.strip_prefix('-') {
        -timestamp_digits(digits)?
    } else {
        timestamp_digits(year)?
    };
    let month = timestamp_digits(month)?;
    let day = timestamp_digits(day.strip_prefix('-')?)?;
    let last_day = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=last_day).contains(&day) {
        return None;
    }

    let midnight = days_from_civil(year, month, day) * 86_400;
    if time.is_empty() {
        return Some(midnight);
    }
    Some(midnight + timestamp_time_to_utc(time)?)
}

fn timestamp_digits(field: &str) -> Option<i64> {
    if !field.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    field.parse().ok()
}

fn timestamp_hours_minutes(text: &str) -> Option<(i64, &str)> {
    let (hours, tail) = text.split_at_checked(2)?;
    let (minutes, tail) = tail.strip_prefix(':')?.split_at_checked(2)?;
    let hours = timestamp_digits(hours)?;
    let minutes = timestamp_digits(minutes)?;
    (hours < 24 && minutes < 60).then_some((hours * 3_600 + minutes * 60, tail))
}

fn timestamp_time_to_utc(time: &str) -> Option<i64> {
    let (time_secs, tail) = timestamp_hours_minutes(time.strip_prefix(['T', 't'])?)?;
    let (seconds, zone) = tail.strip_prefix(':')?.split_at_checked(2)?;
    let seconds = timestamp_digits(seconds)?;
    if seconds >= 60 {
        return None;
    }

    let zone = if let Some(fraction) = zone.strip_prefix('.') {
        let zone = fraction.trim_start_matches(|ch: char| ch.is_ascii_digit());
        if zone.len() == fraction.len() {
            return None;
        }
        zone
    } else {
        zone
    };
    let offset_secs = match zone {
        "Z" | "z" => 0,
        _ => {
            let (sign, offset) = zone.split_at_checked(1)?;
            let (offset_secs, tail) = timestamp_hours_minutes(offset)?;
            match (sign, tail) {
                ("+", "") => offset_secs,
                ("-", "") => -offset_secs,
                _ => return None,
            }
        }
    };
    Some(time_secs + seconds - offset_secs)
}

#[cfg(test)]
mod date_tests;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[expect(
    clippy::cast_possible_truncation,
    reason = "sub-second precision is irrelevant to a row badge, and the               value is many orders of magnitude inside i64"
)]
pub(crate) fn relative_time_secs(epoch: f64) -> String {
    relative_time(epoch as i64)
}

pub(crate) fn relative_time(epoch: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().cast_signed());
    let age = now - epoch;
    match age {
        ..60 => "now".to_owned(),
        60..3_600 => format!("{}m", age / 60),
        3_600..86_400 => format!("{}h", age / 3_600),
        86_400..604_800 => format!("{}d", age / 86_400),
        _ => {
            let mut days = epoch.div_euclid(86_400) + 719_468;
            let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
            days -= era * 146_097;
            let yoe = (days - days / 1_460 + days / 36_524 - days / 146_096) / 365;
            let doy = days - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let d = doy - (153 * mp + 2) / 5 + 1;
            let m = if mp < 10 { mp + 3 } else { mp - 9 };
            MONTHS
                .get(usize::try_from(m - 1).unwrap_or(0))
                .map_or_else(|| "earlier".to_owned(), |name| format!("{name} {d}"))
        }
    }
}

#[cfg(test)]
mod config_tests;

enum ConfigConfirmation {
    Metadata(RequestId),
    Options(RequestId),
}

struct CompletedConfig {
    request: ConfigRequest,
    snapshot_hash: Option<u64>,
}

#[derive(Default)]
pub(crate) struct ConfigRequests {
    sequence: RequestId,
    pub(crate) session: RequestId,
    revision: RequestId,
    latest: HashMap<String, RequestId>,
    confirmed: HashMap<String, ConfigConfirmation>,
    unconfirmed: HashMap<String, RequestId>,
    pending: Vec<ConfigRequest>,
    recent: VecDeque<CompletedConfig>,
    snapshot_hasher: RandomState,
}

impl ConfigRequests {
    pub(crate) fn retire(&mut self) {
        self.session = self.session.next();
        self.revision = self.revision.next();
        self.latest.clear();
        self.confirmed.clear();
        self.unconfirmed.clear();
    }

    pub(crate) fn begin_load(ctx: &AppCtx) -> RequestId {
        ctx.chats.config_options.clone().write().clear();
        let mut requests = ctx.chats.config_requests;
        let mut requests = requests.write();
        requests.retire();
        requests.revision
    }

    pub(crate) fn apply_load(ctx: &AppCtx, revision: RequestId, raw: &Value) {
        if ctx.chats.config_requests.peek().revision == revision {
            ctx.chats
                .config_options
                .clone()
                .set(goose_acp_client::config_options_from(raw));
        }
    }

    pub(crate) fn unconfirmed(&self, option: &ConfigOption) -> bool {
        self.unconfirmed.contains_key(&option.config_id)
    }

    fn finish(&mut self, id: RequestId, result: &Result<Vec<ConfigOption>, AcpError>) {
        const RECENT_LIMIT: usize = 64;
        let Some(index) = self.pending.iter().position(|r| r.id == id) else {
            return;
        };
        let request = self.pending.remove(index);
        let snapshot_hash = match result {
            Ok(options) => Some(self.snapshot_hasher.hash_one(options)),
            Err(AcpError::Timeout) => None,
            Err(_) => return,
        };
        if self.recent.len() == RECENT_LIMIT {
            self.recent.pop_front();
        }
        self.recent.push_back(CompletedConfig {
            request,
            snapshot_hash,
        });
    }

    fn take_echo(&mut self, session_id: &str, options: &[ConfigOption]) -> Option<ConfigRequest> {
        let matches = |request: &ConfigRequest| {
            request.target.0 == session_id
                && options.iter().any(|option| {
                    option.config_id == request.option
                        && option.current_value.as_ref() == Some(&request.value)
                })
        };
        if let Some(index) = self.pending.iter().rposition(matches) {
            let request = self.pending.remove(index);
            self.recent.retain(|old| {
                old.snapshot_hash.is_none()
                    || old.request.id > request.id
                    || old.request.target.0 != session_id
                    || old.request.option != request.option
            });
            return Some(request);
        }
        let snapshot_hash = self.snapshot_hasher.hash_one(options);
        let index = self.recent.iter().rposition(|old| {
            old.request.target.0 == session_id
                && match old.snapshot_hash {
                    None => matches(&old.request),
                    Some(hash) => hash == snapshot_hash,
                }
        })?;
        self.recent.remove(index).map(|old| old.request)
    }
}

fn accepts_config_reply(
    active: &GooseSessionId,
    target: &GooseSessionId,
    latest: RequestId,
    reply: RequestId,
) -> bool {
    active.0 == target.0 && latest == reply
}

#[derive(Clone)]
struct ConfigRequest {
    owner: Owner,
    target: GooseSessionId,
    option: String,
    value: String,
    id: RequestId,
    session: Option<RequestId>,
    revision: RequestId,
}

impl ConfigRequest {
    fn start(ctx: &AppCtx, session_id: &str, option: &str, value: &str) -> Self {
        let mut requests = ctx.chats.config_requests;
        let mut requests = requests.write();
        requests.sequence = requests.sequence.next();
        let target = GooseSessionId(session_id.to_owned());
        let request = Self {
            owner: ctx.goose_owner.peek().clone(),
            session: target.is_open(ctx).then_some(requests.session),
            target,
            option: option.to_owned(),
            value: value.to_owned(),
            id: requests.sequence,
            revision: requests.revision,
        };
        if request.session.is_some() {
            requests.latest.insert(request.option.clone(), request.id);
        }
        requests.pending.push(request.clone());
        request
    }

    fn current(&self, ctx: &AppCtx) -> bool {
        if !ctx.owns_goose(&self.owner) {
            return false;
        }
        let Some(active) = ctx.chats.chat.peek().session_id.clone() else {
            return false;
        };
        let requests = ctx.chats.config_requests.peek();
        self.session == Some(requests.session)
            && requests.latest.get(&self.option).is_some_and(|latest| {
                accepts_config_reply(&GooseSessionId(active), &self.target, *latest, self.id)
            })
    }

    fn affects(&self, field: &str) -> bool {
        self.option == field
            || matches!(
                (self.option.as_str(), field),
                ("provider", "model" | "thinking_effort") | ("model", "thinking_effort")
            )
    }

    fn superseded(&self, requests: &ConfigRequests, field: &str) -> bool {
        if requests
            .unconfirmed
            .get(field)
            .is_some_and(|id| *id > self.id)
        {
            return true;
        }
        match requests.confirmed.get(field) {
            Some(ConfigConfirmation::Options(id)) => *id >= self.id,
            Some(ConfigConfirmation::Metadata(id)) => *id > self.id,
            None => false,
        }
    }

    fn merge_options(
        &self,
        requests: &mut ConfigRequests,
        merged: &mut Vec<ConfigOption>,
        options: &[ConfigOption],
    ) {
        let full = requests.revision == self.revision;
        if full {
            merged.retain(|option| {
                self.affects(&option.config_id)
                    || options.iter().any(|o| o.config_id == option.config_id)
            });
        }
        for option in options {
            let field = &option.config_id;
            if (!full && !self.affects(field)) || self.superseded(requests, field) {
                continue;
            }
            if let Some(old) = merged.iter_mut().find(|old| old.config_id == *field) {
                old.clone_from(option);
            } else {
                merged.push(option.clone());
            }
            if requests
                .unconfirmed
                .get(field)
                .is_some_and(|id| *id <= self.id)
            {
                requests.unconfirmed.remove(field);
            }
        }
    }

    fn confirm(&self, ctx: &AppCtx, options: &[ConfigOption]) -> bool {
        let mut requests = ctx.chats.config_requests;
        let mut requests = requests.write();
        if !self.target.is_open(ctx)
            || self.session != Some(requests.session)
            || self.superseded(&requests, &self.option)
            || options.is_empty()
        {
            return false;
        }
        let mut merged = ctx.chats.config_options.peek().clone();
        self.merge_options(&mut requests, &mut merged, options);
        for option in &merged {
            let field = &option.config_id;
            if self.affects(field) && !self.superseded(&requests, field) {
                requests
                    .confirmed
                    .insert(field.clone(), ConfigConfirmation::Options(self.id));
                if !options
                    .iter()
                    .any(|o| o.config_id == *field && o.current_value.is_some())
                {
                    requests.unconfirmed.insert(field.clone(), self.id);
                }
            }
        }
        requests.revision = requests.revision.next();
        ctx.chats.config_options.clone().set(merged);
        true
    }

    fn apply(self, ctx: &AppCtx, result: &Result<Vec<ConfigOption>, AcpError>) -> bool {
        if !ctx.owns_goose(&self.owner) {
            return false;
        }
        ctx.chats
            .config_requests
            .clone()
            .write()
            .finish(self.id, result);
        if let Ok(options) = result {
            return self.confirm(ctx, options);
        }
        if !self.current(ctx) || self.superseded(&ctx.chats.config_requests.peek(), &self.option) {
            return false;
        }
        if matches!(result, Err(AcpError::Timeout)) {
            let mut requests = ctx.chats.config_requests;
            let mut requests = requests.write();
            for option in ctx.chats.config_options.peek().iter() {
                if self.affects(&option.config_id) && !self.superseded(&requests, &option.config_id)
                {
                    requests
                        .unconfirmed
                        .insert(option.config_id.clone(), self.id);
                }
            }
            drop(requests);
            let ctx = *ctx;
            spawn_forever(async move { self.reconcile(&ctx).await });
        }
        true
    }

    async fn reconcile(&self, ctx: &AppCtx) {
        if !self.current(ctx) {
            return;
        }
        let Some(client) = ctx.client.peek().clone() else {
            return;
        };
        let Ok(info) = client.session_info(&self.target.0).await else {
            return;
        };
        if !self.current(ctx) {
            return;
        }
        let Some(meta) = info.meta else { return };
        let mut requests = ctx.chats.config_requests;
        let mut requests = requests.write();
        for option in ctx.chats.config_options.clone().write().iter_mut() {
            let field = &option.config_id;
            if requests.unconfirmed.get(field) != Some(&self.id) {
                continue;
            }
            let key = match field.as_str() {
                "model" => "modelId",
                "provider" => "providerId",
                _ => continue,
            };
            if let Some(value) = meta[key].as_str().filter(|v| !v.is_empty()) {
                option.current_value = Some(value.to_owned());
                requests
                    .confirmed
                    .insert(field.clone(), ConfigConfirmation::Metadata(self.id));
                requests.unconfirmed.remove(field);
                requests.revision = requests.revision.next();
            }
        }
    }
}

pub(crate) fn apply_config_update(ctx: &AppCtx, session_id: &str, options: Vec<ConfigOption>) {
    if options.is_empty() {
        return;
    }
    let mut requests = ctx.chats.config_requests;
    let echo = requests.write().take_echo(session_id, &options);
    if let Some(request) = echo {
        request.confirm(ctx, &options);
    } else {
        let mut requests = requests.write();
        requests.revision = requests.revision.next();
        if ctx.chats.chat.peek().session_id.as_deref() == Some(session_id) {
            requests.unconfirmed.retain(|id, _| {
                !options
                    .iter()
                    .any(|option| option.config_id == *id && option.current_value.is_some())
            });
        }
        ctx.chats.config_options.clone().set(options);
    }
}

pub(crate) fn set_config_option(ctx: &AppCtx, config_id: &str, value: &str) {
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let Some(session_id) = ctx.chats.chat.peek().session_id.clone() else {
        return;
    };
    let ctx = *ctx;
    let request = ConfigRequest::start(&ctx, &session_id, config_id, value);
    spawn_forever(async move {
        if !ctx.owns_goose(&request.owner) {
            return;
        }
        let result = client
            .set_config_option(&session_id, &request.option, &request.value)
            .await;
        if !request.apply(&ctx, &result) {
            return;
        }
        match result {
            Ok(_) => {}
            Err(AcpError::Timeout) => {
                show_toast(&ctx, "Change timed out. Checking session settings…");
            }
            Err(e) => show_toast(&ctx, format!("Could not switch: {e}")),
        }
    });
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test assertions: a failing unwrap, expect or wrong-variant panic is the \
              failing check"
)]
#[expect(
    clippy::significant_drop_tightening,
    reason = "a mounted `App` holds the lock that keeps two of them from sharing the ask \
              journal's process-global storage; dropping it early is exactly what must \
              not happen, and the test's last line is where its turn ends"
)]
mod tests;

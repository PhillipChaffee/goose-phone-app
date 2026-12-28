//! Shared application state, connection ownership and persisted settings.
//!
//! Every task that must outlive the screen that started it (the event pump,
//! reconnects, RPC calls that navigate, toast timers) is spawned with
//! `spawn_forever` onto the root scope — a plain `spawn` belongs to the
//! current component and is cancelled when that screen unmounts.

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

/// Which destination's stack is on screen. Each tab keeps its own navigation
/// state (`AppCtx::screen` for Home, `code.screen` for Code), so
/// switching tabs never resets where you were.
///
/// The routing that reads this is `src/nav.rs`; a feature adds a variant here
/// and a row there, and nothing else in the shell changes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Home,
    Code,
    Recipes,
    Skills,
    Scheduler,
    Extensions,
    // Session history (PR 7) gets no variant: it is the Chats list growing
    // kinds, rename and search, not a destination of its own.
}

/// Fields missing from older saved settings use the current defaults. Saved
/// endpoints, fingerprint and working directory take precedence over build
/// defaults, including when a saved field was deliberately cleared.
///
/// The serializer omits both credentials. Missing credentials use the debug
/// seeds in a development build and empty defaults in release builds.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub server_url: String,
    /// NEVER PERSISTED. See the type's own note: the file may not hold a
    /// credential, and `serde(default)` refills this from `dev_seed!` on load
    /// so a development build does not pay for that with a retype per launch.
    #[serde(skip_serializing)]
    pub secret_key: String,
    pub fingerprint: String,
    pub working_dir: String,
    /// Code-agent gateway on the brain, e.g. `https://brain.tailnet.ts.net:4300`.
    pub code_server_url: String,
    /// `OPENCODE_SERVER_PASSWORD`. Never persisted, for `secret_key`'s reason.
    #[serde(skip_serializing)]
    pub code_password: String,
}

/// A compile-time seed for a development build.
///
/// Installing over the app wipes its container, so every rebuild otherwise
/// means retyping four fields before anything can be tested against a local
/// server. Setting these when you build fills them in instead:
///
/// ```sh
/// GOOSE_DEV_SERVER_URL=http://127.0.0.1:3285 \
/// GOOSE_DEV_SECRET_KEY=mock-secret \
/// GOOSE_DEV_CODE_URL=http://127.0.0.1:4399 \
/// GOOSE_DEV_CODE_PASSWORD=mock-code-secret \
///   dx build --ios
/// ```
///
/// For a self-signed Goose server, add `GOOSE_DEV_FINGERPRINT`:
/// a `goose serve` holding its own TLS is self-signed, and without the pin the
/// client falls back to chain verification and refuses the certificate.
///
/// # A SEED IS ONLY THE DEFAULT, AND A SAVED FILE OUTRANKS IT
///
/// The saved server addresses, fingerprint and working directory override
/// the corresponding seeds. Check Settings after switching between mock
/// and live servers (#279). Credentials are excluded from the saved file,
/// so debug builds take their defaults from the seeds on every launch.
///
/// `option_env!` is read by the COMPILER, not at run time. Cargo does track it
/// — rustc records env dependencies in its dep-info, so changing a seed does
/// rebuild this crate, and no `build.rs` is needed to make that happen
/// (measured, because the opposite is an easy thing to assume). What it cannot
/// do is reach a `dx serve` that was started without the variables set: the
/// value is baked from the environment of the process that BUILDS, so an
/// already-running server keeps handing out whatever it was launched with.
/// Every field arriving empty means the build ran without the seeds, not that
/// the app ignored them.
///
/// A release build expands to an empty string no matter what was set, so a
/// development endpoint cannot ride along into one.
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
            // Seeded like the rest, and it has to be: a `goose serve` that
            // holds its own TLS presents a SELF-SIGNED certificate, so an empty
            // fingerprint is not "no pinning, carry on" — `parse_fingerprint`
            // returns `Ok(None)`, the client falls back to ordinary chain
            // verification, and the connection fails. Every other field could
            // be seeded and the run would still not reach a real brain.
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

/// One rendered transcript item. Serde derives exist for the Code tab's
/// on-device transcript cache (issue #2, A11) — goose chats are never cached.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ChatItem {
    User {
        text: String,
        /// Files sent with this message. A field rather than an item of its
        /// own, so an attachment cannot shift the indices `marks` and
        /// `CodeChatState::part_index` hold into `items` — and because one
        /// message with three photos is one turn, not four.
        ///
        /// `serde(default)` is load-bearing the same way it is on `Settings`:
        /// a transcript cached by an older build has no such field, and a
        /// parse failure would take the whole cache down with it.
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
        /// The same result, still structured — ACP's `content` array as
        /// [`ToolCallContent`], which is where a file edit keeps its path and
        /// BOTH halves of its text.
        ///
        /// ALONGSIDE `output`, not instead of it. `output` is
        /// `content_text()`, byte for byte what it has always been, and the
        /// `<pre>` under every other kind of tool result still renders it; it
        /// is also not derivable from this field, because
        /// the [transcript fold](crate::chats::transcript::apply_update) falls back
        /// to `raw_output` when the content array is empty. Two views of one result, and the flat one is the
        /// one that must not move.
        ///
        /// A diff is dropped TWICE on the way to a transcript when this is
        /// missing: `content_text` flattens `{"type":"diff"}` to
        /// `"[diff: path]"` plus the new text — #191 fixed that half in the
        /// client — and then this item flattened it again. The deletions are
        /// the half a reader opens a diff for, and nothing downstream could
        /// recover them by parsing prose the server never promised.
        ///
        /// `serde(default)` for the reason it is on `User::attachments`: a
        /// transcript cached by an older build carries no such field, and a
        /// parse failure would take the whole cache down rather than one item.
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
    /// Where a long pause happened: `(index of the item after the pause,
    /// unix seconds)`. Kept beside `items` rather than as an item of its own
    /// because `CodeChatState::part_index` holds indices into that vector and
    /// inserting into it would silently misroute streamed part updates.
    pub marks: Vec<(usize, i64)>,
    /// When the last item was appended, for deciding the above.
    pub last_at: i64,
    pub running: bool,
    /// None means no replay attempted. A new draft can send immediately
    /// but its first reopen still asks Goose for history.
    pub replay: Option<ReplayStatus>,
    /// Local bubbles have no ACP message ID. Their indices remain stable
    /// until the entire transcript is replaced by a session/load.
    pub deliveries: Vec<(usize, Delivery)>,
    /// What the transcript knew about its attachments before a replay
    /// cleared it, waiting for the replay to bring them back so it can hand
    /// each one its name and its picture again. See
    /// `crate::attach::sent_attachments` for why goose needs this and the
    /// Code tab does not.
    pub attach_replay: Vec<crate::attach::Attachment>,
}

/// Context-window usage: (tokens used, context limit).
pub(crate) type Usage = (u64, u64);

/// Feature actions survive navigation, but each resumption after an await
/// must still belong to the connection that accepted the action. In
/// particular, an old edit must never start a follow-up fetch on a new client.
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
    /// Asks whose answer never reached goose, and what became of the round
    /// they belonged to.
    ///
    /// Written when an ask ARRIVES, not when it is lost. See
    /// [`crate::ask_journal`] for why that is the whole design, and
    /// `docs/permission-durability.md` section 0 for the measurement it is
    /// built against: the round is destroyed on the server, nothing here
    /// recovers it, and this exists so the loss is stated rather than silent.
    ///
    /// The one signal in this struct backed by a real file. Its own storage
    /// key, never merged into `settings`: the backing rewrites a key's whole
    /// file with no fsync and no atomic rename, so the blast radius of a torn
    /// write has to be the journal.
    pub permission_journal: Signal<Vec<crate::ask_journal::AskRecord>>,
    pub toast: Signal<Option<String>>,
    pub toast_timer: Signal<ToastTimer>,
    /// The picks the browser is still reading. Held so the tray can say so:
    /// resizing three photos takes seconds, and a composer that just sits
    /// there is indistinguishable from one that lost the pick.
    ///
    /// A list, and each entry naming its own pick and conversation, because
    /// two reads can overlap and either can outlive the chat it was started
    /// in — see `crate::attach::Pick`.
    pub attach_reading: Signal<Vec<crate::attach::Pick>>,

    pub tab: Signal<Tab>,
    /// The navigation drawer. It replaced a bottom tab bar, which cost 100px
    /// of every screen to show two destinations.
    pub drawer_open: Signal<bool>,
    pub chats: crate::chats::Ctx,
    pub code: crate::code::Ctx,
    pub recipes: crate::recipes::Ctx,
    pub skills: crate::skills::Ctx,
    pub scheduler: crate::scheduler::Ctx,
    pub extensions: crate::extensions::Ctx,
}

pub(crate) fn use_app_ctx_provider() -> AppCtx {
    // On native targets SessionStorage is in memory. Settings need
    // LocalStorage to survive a relaunch, with secrets excluded by serde.
    // The journal and Code cache have their own durability requirements.
    // THE NAMESPACE IS BAKED INTO THE KEY, HERE, AND NOWHERE ELSE. `key` is the
    // identity function in a shipping build — the app writes a file called
    // `settings` exactly as it always would have — and under `cfg(test)` it
    // carries a per-mount namespace, so a test binary writes one set of files
    // per mount and no test can be handed another's state.
    //
    // Read ONCE, in a `use_hook`, so it is fixed for the life of this mount.
    // That is the reason it is here and not in the storage backing: a wrapper
    // backing would read the namespace at WRITE time, and
    // `save_to_storage_on_change` writes from a task Dioxus polls long after
    // this function has returned — so the namespace would have to be kept alive
    // by whatever is holding the dom, and every one of the ten test harnesses
    // in this repository would have to know that. This is the one place all ten
    // of them pass through.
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
        // Always start on Settings; connecting is an explicit user action.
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
        // One line per feature, each calling its own module's hook. There was
        // no placeholder here to replace — the struct above has them and this
        // literal does not — so a sibling branch adding its own field lands
        // in this same hunk and resolves by keeping both lines.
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

/// Each app owns one timer. A replacement updates the same status element,
/// so it retains keyboard focus even when its message changes.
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

    // The app can be killed before the next render. Write synchronously,
    // including for changes that remove or acknowledge an open request.
    pub(crate) fn update_journal(
        &self,
        edit: impl FnOnce(&mut Vec<crate::ask_journal::AskRecord>),
    ) {
        let mut journal = self.journal();
        let before = journal.peek().clone();
        edit(&mut journal.write());
        if let Some((key, _)) = self.active_journal.peek().as_ref() {
            let key = key.name();
            // Disconnect can close an open request before the next bind
            // checks its file. Only a journal mutation needs this check.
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

/// A pause long enough that the reader wants to know when things resumed.
/// Ten minutes: shorter and an ordinary think-time would litter the
/// transcript with rules.
const GAP_SECS: i64 = 600;

/// Unix seconds now.
pub(crate) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().cast_signed())
}

/// Record a time mark before the item about to be appended at `items_len`,
/// if enough time has passed since the last one.
///
/// Only live appends are stamped. History arrives from the server in one
/// burst with no per-message times, so a replayed transcript carries no
/// marks — which is honest: we do not know when those turns happened.
pub(crate) fn mark_gap(items_len: usize, marks: &mut Vec<(usize, i64)>, last_at: &mut i64) {
    let now = now_secs();
    if *last_at != 0 && now - *last_at >= GAP_SECS {
        marks.push((items_len, now));
    }
    *last_at = now;
}

/// Days since the Unix epoch for a civil date, by Howard Hinnant's
/// `days_from_civil`. Written out rather than pulling in a date crate: this
/// and `relative_time` below are the only date arithmetic the app does.
const fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Convert an RFC 3339 timestamp to its containing Unix second.
/// A bare date means UTC midnight. The four-character signed year used in
/// old fixtures is also supported.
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
    // A leap second has no distinct Unix second.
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

/// Age of a floating-point Unix timestamp, as the `OpenCode` API reports it.
/// The fractional part is sub-second and the value is far inside i64, so the
/// saturating cast cannot lose anything that matters here.
#[expect(
    clippy::cast_possible_truncation,
    reason = "sub-second precision is irrelevant to a row badge, and the               value is many orders of magnitude inside i64"
)]
pub(crate) fn relative_time_secs(epoch: f64) -> String {
    relative_time(epoch as i64)
}

/// Age of `epoch` as a list-row badge: "now", "5m", "2h", "3d", then a date.
/// Recent things get a duration because that is what you are tracking; old
/// things get a date because "47d" is not a fact anybody holds in their head.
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
            // Walk back from the epoch day to a civil date for the label: the
            // exact inverse of `days_from_civil` above, Hinnant's
            // `civil_from_days`. The `yoe` line is the load-bearing one and it
            // has to be his: the obvious `days / 365` estimate overshoots by a
            // year on the last few days before a March, and this used to say
            // "Mar 0" for the 29th of February.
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
    // A late full notification for this same write can still fill in the
    // dependent fields that session/info does not expose.
    Metadata(RequestId),
    Options(RequestId),
}

struct CompletedConfig {
    request: ConfigRequest,
    // Goose can update effort support without changing the selected
    // values. Match the full snapshot without retaining every catalogue.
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
    // Notifications on this connection may still belong to the previous chat.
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

    // The socket actor sends RPC results and updates over separate channels.
    // Even an already completed RPC may have a notification queued for the
    // UI. Bound this history for agents that send no paired notification.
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
        // No ACP request ID is attached to a notification. A matching raw
        // choice is the strongest evidence available before the RPC returns.
        let matches = |request: &ConfigRequest| {
            request.target.0 == session_id
                && options.iter().any(|option| {
                    option.config_id == request.option
                        && option.current_value.as_ref() == Some(&request.value)
                })
        };
        if let Some(index) = self.pending.iter().rposition(matches) {
            let request = self.pending.remove(index);
            // The notification channel is FIFO. Older successful responses
            // for this choice no longer need a marker after a later update.
            // Timed-out writes may still be in progress on the server.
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

    // A later tap can fail. Order successful choices separately from pending
    // intent, and preserve provider -> model -> effort dependencies when
    // merging snapshots that overlap another confirmation.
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

    // session/load replays history and can resume a pending turn. Goose
    // session/info exposes saved provider/model IDs, but mode and effort
    // must wait for an authoritative option set.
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

/// A refused change must leave the chip showing what the agent confirmed.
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

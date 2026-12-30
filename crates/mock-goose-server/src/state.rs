use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

#[derive(Clone, Default)]
pub(crate) struct SessionData {
    pub(crate) cwd: String,
    pub(crate) title: String,
    pub(crate) conversation: Vec<Value>,
    pub(crate) message_count: u64,
    pub(crate) snippet: String,
    pub(crate) kind: Kind,
    pub(crate) user_set_name: bool,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) sort_at: String,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Kind {
    #[default]
    User,
    Scheduled,
    Acp,
}

impl Kind {
    pub(crate) const ALL: [Self; 3] = [Self::User, Self::Scheduled, Self::Acp];

    pub(crate) const fn as_wire(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Scheduled => "scheduled",
            Self::Acp => "acp",
        }
    }

    pub(crate) fn from_wire(wire: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_wire() == wire)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Fixtures {
    Full,
    Empty,
    Broken,
}

impl Fixtures {
    fn from_env() -> Self {
        match std::env::var("MOCK_FIXTURES").as_deref() {
            Ok("empty") => Self::Empty,
            Ok("broken") => Self::Broken,
            _ => Self::Full,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Empty => "empty",
            Self::Broken => "broken",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum SessionListFailure {
    FixtureDefault,
    AwaitPagination,
    NextRefresh,
    Spent,
}

pub(crate) struct State {
    pub(crate) scenario: crate::workload::Scenario,
    pub(crate) sessions: HashMap<String, SessionData>,
    pub(crate) config: SessionConfig,
    pub(crate) fixtures: Fixtures,
    pub(crate) extensions: crate::features::extensions::Store,
    pub(crate) skills_broken_spent: bool,
    pub(crate) session_list_failure: SessionListFailure,
    pub(crate) no_scheduler: bool,
    pub(crate) die_on_close: DieOnClose,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DieOnClose {
    #[default]
    Park,
    Abort,
}

impl DieOnClose {
    fn from_env() -> Self {
        match std::env::var("MOCK_DIE_ON_CLOSE").as_deref() {
            Ok("abort") => Self::Abort,
            _ => Self::Park,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Park => "park",
            Self::Abort => "abort",
        }
    }
}

#[derive(Clone)]
pub(crate) struct SessionConfig {
    pub(crate) provider: String,
    pub(crate) mode: String,
    pub(crate) model: String,
    pub(crate) thinking_effort: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            scenario: crate::workload::Scenario::default(),
            sessions: HashMap::new(),
            config: SessionConfig {
                provider: "anthropic".to_string(),
                mode: "auto".to_string(),
                model: "claude-sonnet-5".to_string(),
                thinking_effort: "off".to_string(),
            },
            fixtures: Fixtures::Full,
            extensions: crate::features::extensions::Store::default(),
            skills_broken_spent: false,
            session_list_failure: SessionListFailure::FixtureDefault,
            no_scheduler: false,
            die_on_close: DieOnClose::Park,
        }
    }
}

impl State {
    pub(crate) fn from_env() -> Self {
        let fixtures = Fixtures::from_env();
        Self {
            fixtures,
            extensions: crate::features::extensions::Store::new(fixtures),
            session_list_failure: if matches!(fixtures, Fixtures::Full)
                && std::env::var("MOCK_FAIL_SESSION_REFRESH_ONCE").is_ok_and(|v| v == "1")
            {
                SessionListFailure::AwaitPagination
            } else {
                SessionListFailure::FixtureDefault
            },
            no_scheduler: std::env::var("MOCK_NO_SCHEDULER").is_ok_and(|v| v == "1"),
            die_on_close: DieOnClose::from_env(),
            ..Self::default()
        }
    }

    pub(crate) fn mint_session_id(&self, day: &str) -> String {
        let used = self.sessions.keys().filter_map(|id| {
            id.strip_prefix(day)
                .and_then(|rest| rest.strip_prefix('_'))
                .and_then(|n| n.parse::<u64>().ok())
        });
        format!("{day}_{}", used.max().unwrap_or(0) + 1)
    }
}

pub(crate) fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs().cast_signed())
}

pub(crate) struct Stamp {
    pub(crate) rfc3339: String,
    pub(crate) day: String,
}

pub(crate) fn stamp(epoch: i64) -> Stamp {
    let mut days = epoch.div_euclid(86_400) + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    days -= era * 146_097;
    let year_of_era = (days - days / 1460 + days / 36_524 - days / 146_096) / 365;
    let day_of_year = days - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_of_era = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_of_era + 2) / 5 + 1;
    let month = if month_of_era < 10 {
        month_of_era + 3
    } else {
        month_of_era - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    let secs = epoch.rem_euclid(86_400);
    let (hour, minute, second) = (secs / 3_600, (secs / 60) % 60, secs % 60);
    Stamp {
        rfc3339: format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"),
        day: format!("{year:04}{month:02}{day:02}"),
    }
}

pub(crate) type Shared = Arc<Mutex<State>>;

struct Fixture {
    ago: i64,
    kind: Kind,
    cwd: &'static str,
    title: &'static str,
    snippet: &'static str,
    conversation: Vec<Value>,
}

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

fn fixtures() -> Vec<Fixture> {
    vec![
        Fixture {
            ago: 6 * DAY + 2 * HOUR,
            kind: Kind::Scheduled,
            cwd: "/home/demo",
            title: "Weekly changelog digest",
            snippet: "Eleven pull requests landed this week; the session list is the headline.",
            conversation: vec![
                json!({"sessionUpdate":"user_message_chunk",
                       "content":{"type":"text","text":"Summarise the merged pull requests for the changelog."}}),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"digest_m1",
                       "content":{"type":"text","text":"Eleven pull requests landed this week; the session list is the headline."}}),
            ],
        },
        Fixture {
            ago: 2 * DAY + 3 * HOUR,
            kind: Kind::User,
            cwd: "/home/demo",
            title: "Draft the release notes for 0.4",
            snippet: "Six bullets drafted. The pull-to-refresh change still wants a screenshot.",
            conversation: vec![
                json!({"sessionUpdate":"user_message_chunk",
                       "content":{"type":"text","text":"Draft the release notes for 0.4 from the merged PRs."}}),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"notes_m1",
                       "content":{"type":"text","text":"Six bullets drafted. The pull-to-refresh change still wants a screenshot."}}),
            ],
        },
        Fixture {
            ago: DAY + HOUR,
            kind: Kind::Acp,
            cwd: "/home/demo/tools",
            title: "Sub-agent: summarise the audit",
            snippet: "Summary written to audit.md.",
            conversation: vec![json!({"sessionUpdate":"agent_message_chunk","messageId":"acp_m1",
                       "content":{"type":"text","text":"Summary written to audit.md."}})],
        },
        Fixture {
            ago: 9 * HOUR,
            kind: Kind::Scheduled,
            cwd: "/home/demo",
            title: "Nightly dependency audit",
            snippet: "No new advisories since yesterday.",
            conversation: vec![
                json!({"sessionUpdate":"user_message_chunk",
                       "content":{"type":"text","text":"Audit dependencies for advisories."}}),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"sched_m1",
                       "content":{"type":"text","text":"No new advisories since yesterday."}}),
            ],
        },
        Fixture {
            ago: 6 * HOUR,
            kind: Kind::User,
            cwd: "/home/demo",
            title: "Seeded example chat",
            snippet: "Your project contains Cargo.toml, a src/ directory\u{2026}",
            conversation: vec![
                json!({"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"What files are in my project?"}}),
                json!({"sessionUpdate":"tool_call","toolCallId":"seed_tc1","title":"shell: ls","kind":"execute","status":"pending",
                       "rawInput":{"command":"ls"},
                       "_meta":{"goose":{"toolCall":{"toolName":"developer__shell","extensionName":"developer"}}}}),
                json!({"sessionUpdate":"tool_call_update","toolCallId":"seed_tc1","status":"completed",
                       "content":[{"type":"content","content":{"type":"text","text":"Cargo.toml\nsrc\nREADME.md"}}]}),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"seed_m1",
                       "content":{"type":"text","text":"Your project contains **Cargo.toml**, a `src/` directory, and a README."}}),
            ],
        },
        Fixture {
            ago: 2 * HOUR,
            kind: Kind::User,
            cwd: "/home/demo",
            title: "Tailscale certificate rotation",
            snippet: "Re-issued the certificate and restarted the listener on 3285.",
            conversation: vec![
                json!({"sessionUpdate":"user_message_chunk",
                       "content":{"type":"text","text":"The phone cannot reach the server since the certificate rotated."}}),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"cert_m1",
                       "content":{"type":"text","text":"Re-issued the certificate and restarted the listener on 3285."}}),
            ],
        },
        Fixture {
            ago: 4 * MINUTE,
            kind: Kind::User,
            cwd: "/home/demo",
            title: "Why does the transcript jump to the bottom when a tool call finishes while I am scrolled up in a long session?",
            snippet: "The scroll anchor is re-attached on every update, so the view follows the newest node instead of staying where you left it.",
            conversation: vec![
                json!({"sessionUpdate":"user_message_chunk",
                       "content":{"type":"text","text":"Why does the transcript jump to the bottom when a tool call finishes while I am scrolled up in a long session?"}}),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"scroll_m1",
                       "content":{"type":"text","text":"The scroll anchor is re-attached on every update, so the view follows the newest node instead of staying where you left it."}}),
            ],
        },
    ]
}

fn visible_messages(conversation: &[Value]) -> u64 {
    conversation
        .iter()
        .filter(|update| {
            matches!(
                update.get("sessionUpdate").and_then(Value::as_str),
                Some("user_message_chunk" | "agent_message_chunk")
            )
        })
        .count()
        .try_into()
        .unwrap_or(u64::MAX)
}

pub(crate) fn seed(state: &Shared) {
    let mut s = state.lock().unwrap();
    if matches!(s.fixtures, Fixtures::Empty) {
        return;
    }

    let now = now_epoch();
    for mut fixture in fixtures() {
        if let crate::workload::Scenario::History(items) = s.scenario {
            if fixture.title == "Seeded example chat" {
                fixture.snippet = "Question 1";
                fixture.conversation = crate::workload::history(items);
            }
        }
        let at = stamp(now - fixture.ago);
        let id = s.mint_session_id(&at.day);
        s.sessions.insert(
            id,
            SessionData {
                cwd: fixture.cwd.to_string(),
                title: fixture.title.to_string(),
                message_count: visible_messages(&fixture.conversation),
                conversation: fixture.conversation,
                snippet: fixture.snippet.to_string(),
                kind: fixture.kind,
                user_set_name: false,
                created_at: at.rfc3339.clone(),
                updated_at: at.rfc3339.clone(),
                sort_at: at.rfc3339,
            },
        );
    }
}

#[cfg(test)]
mod tests;

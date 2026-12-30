use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or_default()
}

pub(crate) fn now_ms() -> i64 {
    ms(now())
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "an epoch millisecond is ~2^41, well inside i64, and a fixture \
              that lands a millisecond either side of where it meant to is a \
              fixture that still works"
)]
pub(crate) fn ms(secs: f64) -> i64 {
    (secs * 1000.0) as i64
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fixtures {
    Full,
    Empty,
}

#[derive(Clone)]
pub(crate) struct Chat {
    pub(crate) id: String,
    pub(crate) repo: String,
    pub(crate) title: String,
    pub(crate) branch: String,
    pub(crate) base: String,
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    pub(crate) status: String,
    pub(crate) created: f64,
    pub(crate) last_active: f64,
    pub(crate) session: Session,
    pub(crate) asks: Vec<Ask>,
    pub(crate) diff: Vec<FileDiff>,
    pub(crate) pulls: Vec<Pull>,
    pub(crate) stat: Option<Stat>,
}

#[derive(Clone)]
pub(crate) struct Session {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) created_ms: i64,
    pub(crate) updated_ms: i64,
    pub(crate) messages: Vec<Message>,
    pub(crate) diff_history_reads: Option<u8>,
}

#[derive(Clone)]
pub(crate) struct Message {
    pub(crate) id: String,
    pub(crate) role: String,
    pub(crate) created_ms: i64,
    pub(crate) parts: Vec<Part>,
}

#[derive(Clone)]
pub(crate) struct Part {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) text: String,
    pub(crate) tool: Option<Tool>,
}

#[derive(Clone)]
pub(crate) struct Tool {
    pub(crate) name: String,
    pub(crate) status: String,
    pub(crate) title: String,
    pub(crate) output: String,
}

#[derive(Clone)]
pub(crate) struct Ask {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) command: String,
}

#[derive(Clone)]
pub(crate) struct FileDiff {
    pub(crate) file: String,
    pub(crate) patch: String,
    pub(crate) additions: u32,
    pub(crate) deletions: u32,
    pub(crate) status: String,
}

#[derive(Clone)]
pub(crate) struct Pull {
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) state: String,
    pub(crate) draft: bool,
    pub(crate) mergeable: Option<bool>,
    pub(crate) checks: String,
    pub(crate) head: String,
    pub(crate) base: String,
    pub(crate) counts: Option<PullCounts>,
}

#[derive(Clone, Copy)]
pub(crate) struct Stat {
    pub(crate) ahead: u32,
    pub(crate) behind: u32,
    pub(crate) files: u32,
    pub(crate) additions: u32,
    pub(crate) deletions: u32,
    pub(crate) truncated: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct PullCounts {
    pub(crate) commits: u32,
    pub(crate) additions: u32,
    pub(crate) deletions: u32,
    pub(crate) changed_files: u32,
}

#[derive(Clone)]
pub(crate) struct Repo {
    pub(crate) name: String,
    pub(crate) url: String,
    pub(crate) default_branch: String,
    pub(crate) branches: Vec<String>,
    pub(crate) public_throwaway: bool,
}

pub(crate) struct State {
    pub(crate) password: String,
    pub(crate) chats: Vec<Chat>,
    pub(crate) repos: Vec<Repo>,
    pub(crate) unreachable: Vec<String>,
    pub(crate) pending: HashMap<String, Vec<Step>>,
}

#[derive(Clone)]
pub(crate) enum Step {
    Message { id: String, role: String },
    Part { message: String, part: Part },
    Ask(Ask),
    Idle,
    Beat(u64),
}

impl State {
    pub(crate) fn next_step(&mut self, chat_id: &str) -> Option<Step> {
        let queue = self.pending.get_mut(chat_id).filter(|q| !q.is_empty())?;
        let step = queue.remove(0);
        if let Some(chat) = self.chat_mut(chat_id) {
            crate::workload::record_step(&mut chat.session, &step);
        }
        Some(step)
    }

    pub(crate) fn from_env(code_diff: bool) -> Self {
        let password =
            std::env::var("MOCK_CODE_PASSWORD").unwrap_or_else(|_| "mock-code-secret".to_owned());
        let fixtures = match std::env::var("MOCK_FIXTURES").as_deref() {
            Ok("empty") => Fixtures::Empty,
            _ => Fixtures::Full,
        };
        let mut state = Self {
            password,
            chats: Vec::new(),
            repos: Vec::new(),
            unreachable: Vec::new(),
            pending: HashMap::new(),
        };
        if code_diff || fixtures == Fixtures::Full {
            state.seed(code_diff);
        } else {
            state.repos = repos();
        }
        state
    }

    fn seed(&mut self, code_diff: bool) {
        let t = now();
        self.repos = repos();
        let mut reviewed = reviewed_chat(t);
        if code_diff {
            crate::workload::seed_diff(&mut reviewed);
        }
        self.chats = vec![
            waiting_chat(t),
            awake_chat(t),
            reviewed,
            asleep_chat(
                t,
                "goose-phone-app",
                "Add a --no-color flag",
                4.0 * 3600.0,
                vec![pull(
                    121,
                    "open",
                    "failing",
                    Some(true),
                    Some(PullCounts {
                        commits: 4,
                        additions: 77,
                        deletions: 33,
                        changed_files: 3,
                    }),
                )],
                Some(Stat {
                    ahead: 4,
                    behind: 0,
                    files: 3,
                    additions: 77,
                    deletions: 33,
                    truncated: false,
                }),
            ),
            asleep_chat(
                t,
                "notes-public",
                "Fix the broken anchor links",
                26.0 * 3600.0,
                vec![pull(
                    109,
                    "merged",
                    "passing",
                    None,
                    Some(PullCounts {
                        commits: 1,
                        additions: 84,
                        deletions: 0,
                        changed_files: 5,
                    }),
                )],
                Some(Stat {
                    ahead: 1,
                    behind: 1,
                    files: 5,
                    additions: 84,
                    deletions: 0,
                    truncated: false,
                }),
            ),
        ];
        self.unreachable = vec!["notes-public-4b71de".to_owned()];
    }

    pub(crate) fn chat(&self, id: &str) -> Option<&Chat> {
        self.chats.iter().find(|c| c.id == id)
    }

    pub(crate) fn chat_mut(&mut self, id: &str) -> Option<&mut Chat> {
        self.chats.iter_mut().find(|c| c.id == id)
    }
}

fn goose_phone_app_branches() -> Vec<String> {
    [
        "main",
        "desktop-match-the-designs",
        "agent/goose-phone-app-9f2c1a",
        "agent/goose-phone-app-4b71de",
        "release-4",
        "release-3",
        "spike/push-notifications",
        "spike/tailscale-funnel",
        "fix/composer-chip-row",
        "docs/design-guide",
    ]
    .iter()
    .map(|&b| b.to_owned())
    .collect()
}

fn repos() -> Vec<Repo> {
    vec![
        Repo {
            name: "goose-phone-app".to_owned(),
            url: "https://github.com/PhillipChaffee/goose-phone-app.git".to_owned(),
            default_branch: "main".to_owned(),
            branches: goose_phone_app_branches(),
            public_throwaway: false,
        },
        Repo {
            name: "personal-ai-setup".to_owned(),
            url: "https://github.com/PhillipChaffee/personal-ai-setup.git".to_owned(),
            default_branch: "main".to_owned(),
            branches: vec!["main".to_owned()],
            public_throwaway: false,
        },
        Repo {
            name: "notes-public".to_owned(),
            url: "https://github.com/PhillipChaffee/notes-public.git".to_owned(),
            default_branch: "main".to_owned(),
            branches: vec!["main".to_owned(), "drafts".to_owned()],
            public_throwaway: true,
        },
    ]
}

fn waiting_chat(t: f64) -> Chat {
    let id = "goose-phone-app-9f2c1a";
    Chat {
        id: id.to_owned(),
        repo: "goose-phone-app".to_owned(),
        title: "Tighten the composer's chip row".to_owned(),
        branch: format!("agent/{id}"),
        base: "main".to_owned(),
        model: Some("opencode/claude-sonnet-4-5".to_owned()),
        effort: None,
        status: "running".to_owned(),
        created: t - 3.0 * 3600.0,
        last_active: t - 240.0,
        session: session(
            "ses_9f2c1a",
            "Tighten the composer's chip row",
            t,
            vec![
                user_message(
                    "msg_1",
                    t - 3.0 * 3600.0,
                    "Tighten the composer's chip row so the model name stops being cut at 360pt.",
                ),
                Message {
                    id: "msg_2".to_owned(),
                    role: "assistant".to_owned(),
                    created_ms: ms(t - 3.0 * 3600.0 + 6.0),
                    parts: vec![
                        text_part("prt_2a", "Reading the composer's stylesheet first."),
                        Part {
                            id: "prt_2b".to_owned(),
                            kind: "tool".to_owned(),
                            text: String::new(),
                            tool: Some(Tool {
                                name: "read".to_owned(),
                                status: "completed".to_owned(),
                                title: "assets/shared.css".to_owned(),
                                output: "3140 lines".to_owned(),
                            }),
                        },
                        text_part(
                            "prt_2c",
                            "The chip row is a flex line with no `min-width: 0`, so the model \
                             name cannot shrink below its content and the whole row overflows \
                             instead. I want to push the branch and let CI measure it.",
                        ),
                    ],
                },
            ],
        ),
        asks: vec![Ask {
            id: "per_1f4a".to_owned(),
            kind: "bash".to_owned(),
            title: "Run git push".to_owned(),
            command: format!("git push -u origin agent/{id}"),
        }],
        diff: vec![],
        pulls: vec![],
        stat: None,
    }
}

fn awake_chat(t: f64) -> Chat {
    let id = "personal-ai-setup-3c7e01";
    Chat {
        id: id.to_owned(),
        repo: "personal-ai-setup".to_owned(),
        title: "Document the code-agent ports".to_owned(),
        branch: format!("agent/{id}"),
        base: "main".to_owned(),
        model: Some("opencode/claude-sonnet-4-5".to_owned()),
        effort: None,
        status: "running".to_owned(),
        created: t - 40.0 * 60.0,
        last_active: t - 35.0,
        session: session(
            "ses_3c7e01",
            "Document the code-agent ports",
            t,
            vec![user_message(
                "msg_1",
                t - 40.0 * 60.0,
                "Document which ports the code-agent manager and its chats listen on.",
            )],
        ),
        asks: vec![],
        diff: vec![],
        pulls: vec![Pull {
            draft: true,
            mergeable: None,
            counts: None,
            head: format!("agent/{id}"),
            title: "Document the code-agent ports".to_owned(),
            ..pull(126, "open", "pending", None, None)
        }],
        stat: Some(Stat {
            ahead: 2,
            behind: 5,
            files: 1,
            additions: 18,
            deletions: 4,
            truncated: false,
        }),
    }
}

fn reviewed_chat(t: f64) -> Chat {
    let id = "goose-phone-app-7b13de";
    Chat {
        id: id.to_owned(),
        repo: "goose-phone-app".to_owned(),
        title: "Give the sidebar a search box".to_owned(),
        branch: format!("agent/{id}"),
        base: "main".to_owned(),
        model: Some("opencode/claude-sonnet-4-5".to_owned()),
        effort: None,
        status: "stopped".to_owned(),
        created: t - 30.0 * 3600.0,
        last_active: t - 2.0 * 3600.0,
        session: session(
            "ses_7b13de",
            "Give the sidebar a search box",
            t,
            vec![
                user_message("msg_1", t - 30.0 * 3600.0, "Give the sidebar a search box."),
                Message {
                    id: "msg_2".to_owned(),
                    role: "assistant".to_owned(),
                    created_ms: ms(t - 30.0 * 3600.0 + 30.0),
                    parts: vec![text_part(
                        "prt_2a",
                        "Done — the box filters the plane's own list and asks the server for a \
                         message search when the text is longer than two characters.",
                    )],
                },
            ],
        ),
        asks: vec![],
        diff: vec![
            FileDiff {
                file: "src/shell/desktop/sidebar.rs".to_owned(),
                patch: PATCH_SIDEBAR.to_owned(),
                additions: 14,
                deletions: 2,
                status: "modified".to_owned(),
            },
            FileDiff {
                file: "assets/desktop/30-sidebar-list.css".to_owned(),
                patch: PATCH_CSS.to_owned(),
                additions: 9,
                deletions: 0,
                status: "modified".to_owned(),
            },
        ],
        pulls: vec![Pull {
            number: 118,
            title: "Give the sidebar a search box".to_owned(),
            state: "open".to_owned(),
            draft: false,
            mergeable: Some(true),
            checks: "passing".to_owned(),
            head: format!("agent/{id}"),
            base: "main".to_owned(),
            counts: Some(PullCounts {
                commits: 3,
                additions: 23,
                deletions: 2,
                changed_files: 2,
            }),
        }],
        stat: Some(Stat {
            ahead: 3,
            behind: 7,
            files: 2,
            additions: 23,
            deletions: 2,
            truncated: false,
        }),
    }
}

fn pull(
    number: u64,
    state: &str,
    checks: &str,
    mergeable: Option<bool>,
    counts: Option<PullCounts>,
) -> Pull {
    Pull {
        number,
        title: String::new(),
        state: state.to_owned(),
        draft: false,
        mergeable,
        checks: checks.to_owned(),
        head: String::new(),
        base: "main".to_owned(),
        counts,
    }
}

fn asleep_chat(
    t: f64,
    repo: &str,
    title: &str,
    ago: f64,
    mut pulls: Vec<Pull>,
    stat: Option<Stat>,
) -> Chat {
    let id = format!(
        "{repo}-{:x}",
        (ago as u64).wrapping_mul(2_654_435_761) & 0xff_ffff
    );
    for p in &mut pulls {
        p.head = format!("agent/{id}");
        p.title = title.to_owned();
    }
    Chat {
        id: id.clone(),
        repo: repo.to_owned(),
        title: title.to_owned(),
        branch: format!("agent/{id}"),
        base: "main".to_owned(),
        model: Some("opencode/claude-sonnet-4-5".to_owned()),
        effort: None,
        status: "stopped".to_owned(),
        created: t - ago - 600.0,
        last_active: t - ago,
        session: session(
            &format!("ses_{id}"),
            title,
            t,
            vec![user_message("msg_1", t - ago - 600.0, title)],
        ),
        asks: vec![],
        diff: vec![],
        pulls,
        stat,
    }
}

fn session(id: &str, title: &str, t: f64, messages: Vec<Message>) -> Session {
    Session {
        id: id.to_owned(),
        title: title.to_owned(),
        created_ms: ms(t - 3.0 * 3600.0),
        updated_ms: ms(t),
        messages,
        diff_history_reads: None,
    }
}

fn user_message(id: &str, at: f64, text: &str) -> Message {
    Message {
        id: id.to_owned(),
        role: "user".to_owned(),
        created_ms: ms(at),
        parts: vec![text_part(&format!("prt_{id}"), text)],
    }
}

pub(crate) fn text_part(id: &str, text: &str) -> Part {
    Part {
        id: id.to_owned(),
        kind: "text".to_owned(),
        text: text.to_owned(),
        tool: None,
    }
}

const PATCH_SIDEBAR: &str = "Index: src/shell/desktop/sidebar.rs\n\
===================================================================\n\
--- src/shell/desktop/sidebar.rs\n\
+++ src/shell/desktop/sidebar.rs\n\
@@ -1,12 +1,24 @@\n\
 //! The sidebar's own list.\n\
 \n\
 use dioxus::prelude::*;\n\
+use crate::state::AppCtx;\n\
 \n\
 pub(crate) fn rows_for(ctx: &AppCtx, plane: Plane, now: i64) -> Vec<Row> {\n\
-    match plane {\n\
-        Plane::Chat => chat_rows(ctx, now),\n\
-        Plane::Code => code_rows(ctx, now),\n\
-    }\n\
+    let rows = match plane {\n\
+        Plane::Chat => chat_rows(ctx, now),\n\
+        Plane::Code => code_rows(ctx, now),\n\
+    };\n\
+    let needle = (ctx.search)().trim().to_lowercase();\n\
+    if needle.is_empty() {\n\
+        return rows;\n\
+    }\n\
+    rows.into_iter()\n\
+        .filter(|row| {\n\
+            row.title.to_lowercase().contains(&needle)\n\
+                || row.subtitle.as_deref().is_some_and(|s| {\n\
+                    s.to_lowercase().contains(&needle)\n\
+                })\n\
+        })\n\
+        .collect()\n\
 }\n";

const PATCH_CSS: &str = "Index: assets/desktop/30-sidebar-list.css\n\
===================================================================\n\
--- assets/desktop/30-sidebar-list.css\n\
+++ assets/desktop/30-sidebar-list.css\n\
@@ -1,6 +1,15 @@\n\
 .nav-search {\n\
   margin: 0 8px 8px;\n\
 }\n\
+\n\
+/* The box says what it filters, because a search that reaches the server and\n\
+ * one that filters the rows in front of you are different promises. */\n\
+.nav-search .field {\n\
+  width: 100%;\n\
+  min-height: 2rem;\n\
+  padding: 0 0.625rem;\n\
+  font-size: var(--text-xs);\n\
+}\n";

pub(crate) fn new_chat(repo: &str, task: &str, base: &str, model: Option<&str>) -> Chat {
    let t = now();
    let id = format!(
        "{repo}-{:06x}",
        (t as u64).wrapping_mul(2_654_435_761) & 0xff_ffff
    );
    Chat {
        id: id.clone(),
        repo: repo.to_owned(),
        title: if task.trim().is_empty() {
            "New session".to_owned()
        } else {
            task.chars().take(60).collect()
        },
        branch: format!("agent/{id}"),
        base: base.to_owned(),
        model: model.map(ToOwned::to_owned),
        effort: None,
        status: "running".to_owned(),
        created: t,
        last_active: t,
        session: Session {
            id: format!("ses_{id}"),
            title: task.to_owned(),
            created_ms: now_ms(),
            updated_ms: now_ms(),
            messages: Vec::new(),
            diff_history_reads: None,
        },
        asks: Vec::new(),
        diff: Vec::new(),
        pulls: Vec::new(),
        stat: None,
    }
}

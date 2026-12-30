use dioxus::prelude::*;
use goose_acp_client::{
    AcpClient, AcpError, GooseExtension, GooseExtensionEntry, HttpHeader, HttpMcpServer, McpServer,
    StdioMcpServer,
};

use crate::state::{load_remote, show_toast, AppCtx, RemoteList};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    List,
    Detail,
}

pub(crate) const fn dump_key(screen: Screen) -> &'static str {
    match screen {
        Screen::List => "extensions",
        Screen::Detail => "extensions-detail",
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sheet {
    Closed,
    Picking,
    Picked(usize),
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Toggle {
    pub key: String,
    pub failed: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Ctx {
    pub screen: Signal<Screen>,
    pub list: Signal<RemoteList<GooseExtensionEntry>>,
    pub warnings: Signal<Vec<String>>,
    pub open: Signal<Option<String>>,
    pub toggle: Signal<Option<Toggle>>,
    pub sheet: Signal<Sheet>,
    pub busy: Signal<bool>,
    pub setup: Signal<Option<Setup>>,
}

pub(crate) fn use_ctx() -> Ctx {
    Ctx {
        screen: use_signal(|| Screen::List),
        list: use_signal(RemoteList::new),
        warnings: use_signal(Vec::new),
        open: use_signal(|| None),
        toggle: use_signal(|| None),
        sheet: use_signal(|| Sheet::Closed),
        busy: use_signal(|| false),
        setup: use_signal(|| None),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowState {
    On,
    Off,
    Busy,
    Failed,
}

impl RowState {
    pub(crate) const fn of(enabled: bool, busy: bool, failed: bool) -> Self {
        if busy {
            Self::Busy
        } else if failed {
            Self::Failed
        } else if enabled {
            Self::On
        } else {
            Self::Off
        }
    }

    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::On => "On",
            Self::Off => "Off",
            Self::Busy => "Switching…",
            Self::Failed => "Failed",
        }
    }

    pub(crate) const fn dot(self) -> &'static str {
        match self {
            Self::On => "dot on",
            Self::Off => "dot off",
            Self::Busy => "dot busy",
            Self::Failed => "dot err",
        }
    }
}

pub(crate) fn kind_copy(transport: &str) -> &'static str {
    match transport {
        "stdio" => "Local command",
        "http" | "streamable_http" => "Remote",
        "builtin" | "platform" => "Built in",
        _ => "Extension",
    }
}

pub(crate) fn meta_line(state: RowState, transport: &str) -> String {
    format!("{} · {}", state.word(), kind_copy(transport))
}

pub(crate) fn tool_summary(entry: &GooseExtensionEntry) -> String {
    let tools = entry.extension.available_tools();
    match tools.len() {
        0 => "every tool this server publishes".to_string(),
        1 => tools[0].clone(),
        n if n <= 3 => tools.join(", "),
        n => format!("{}, and {} more", tools[..2].join(", "), n - 2),
    }
}

pub(crate) fn title_for(extension: &GooseExtension) -> String {
    display_name(extension).map_or_else(|| humanize(extension.name()), ToString::to_string)
}

fn display_name(extension: &GooseExtension) -> Option<&str> {
    match extension {
        GooseExtension::Builtin { display_name, .. }
        | GooseExtension::Platform { display_name, .. } => display_name.as_deref(),
        GooseExtension::Mcp { .. } => None,
    }
}

pub(crate) fn humanize(raw: &str) -> String {
    let mut words = raw.replace(['_', '-'], " ");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

pub(crate) struct CatalogSecret {
    pub key: &'static str,
    pub prompt: &'static str,
}

pub(crate) struct CatalogEntry {
    pub id: &'static str,
    pub display_name: &'static str,
    pub summary: &'static str,
    pub secrets: &'static [CatalogSecret],
    pub tier: u8,
    pub scope: &'static str,
    pub build: fn() -> GooseExtension,
}

const SERVICES: [CatalogEntry; 3] = [
    CatalogEntry {
        id: "todoist",
        display_name: "Todoist",
        summary: "Tasks and projects through Doist's own remote MCP server.",
        secrets: &[CatalogSecret {
            key: "TODOIST_API_KEY",
            prompt: "API token from Todoist → Settings → Integrations → Developer",
        }],
        tier: 2,
        scope: "Reads tasks and projects, and can add, update, complete and \
                reschedule them. There is no delete tool to withhold.",
        build: todoist_extension,
    },
    CatalogEntry {
        id: "mail-imap",
        display_name: "Mail (IMAP)",
        summary: "Any IMAP mailbox, using a provider app password.",
        secrets: &[CatalogSecret {
            key: "MCP_EMAIL_SERVER_PASSWORD",
            prompt: "App password from your mail provider (not your login password)",
        }],
        tier: 2,
        scope: "Lists and reads mail, marks messages read and saves drafts. \
                It cannot send and it cannot delete: no such tool is allowed.",
        build: mail_extension,
    },
    CatalogEntry {
        id: "cal-caldav",
        display_name: "Calendar (CalDAV)",
        summary: "Read-only calendar and tasks over CalDAV.",
        secrets: &[
            CatalogSecret {
                key: "CALDAV_BASE_URL",
                prompt: "CalDAV URL, e.g. https://caldav.example.com/dav/",
            },
            CatalogSecret {
                key: "CALDAV_USERNAME",
                prompt: "CalDAV username",
            },
            CatalogSecret {
                key: "CALDAV_PASSWORD",
                prompt: "App password for CalDAV",
            },
        ],
        tier: 2,
        scope: "Read-only: lists calendars, events and todos. No create or \
                update tool is allowed.",
        build: caldav_extension,
    },
];

#[cfg(not(test))]
pub(crate) const CATALOG: &[CatalogEntry] = &SERVICES;

#[cfg(test)]
pub(crate) static CATALOG: std::sync::LazyLock<Vec<CatalogEntry>> =
    std::sync::LazyLock::new(|| {
        let mut entries = Vec::from(SERVICES);
        entries.push(crate::support::extensions::SAMPLE);
        entries
    });

fn todoist_extension() -> GooseExtension {
    GooseExtension::mcp(
        McpServer::Http(HttpMcpServer::new(
            "todoist",
            "https://ai.todoist.net/mcp",
            vec![HttpHeader::new(
                "Authorization",
                "Bearer ${TODOIST_API_KEY}",
            )],
        )),
        vec!["TODOIST_API_KEY".to_string()],
        "Todoist tasks via Doist's first-party remote MCP",
        [
            "get-overview",
            "find-tasks",
            "find-tasks-by-date",
            "find-projects",
            "add-tasks",
            "update-tasks",
            "complete-tasks",
            "reschedule-tasks",
        ]
        .map(str::to_string)
        .to_vec(),
    )
}

fn mail_extension() -> GooseExtension {
    GooseExtension::mcp(
        McpServer::Stdio(StdioMcpServer::new(
            "mail-imap",
            "uvx",
            vec!["mcp-email-server@1.4.2".to_string(), "stdio".to_string()],
        )),
        vec!["MCP_EMAIL_SERVER_PASSWORD".to_string()],
        "IMAP/SMTP mail via a provider app password",
        [
            "list_available_accounts",
            "list_mailboxes",
            "list_emails_metadata",
            "get_emails_content",
            "mark_emails_as_read",
            "save_to_mailbox",
        ]
        .map(str::to_string)
        .to_vec(),
    )
}

fn caldav_extension() -> GooseExtension {
    GooseExtension::mcp(
        McpServer::Stdio(StdioMcpServer::new(
            "cal-caldav",
            "npx",
            vec!["--yes".to_string(), "caldav-mcp@0.10.0".to_string()],
        )),
        vec![
            "CALDAV_BASE_URL".to_string(),
            "CALDAV_USERNAME".to_string(),
            "CALDAV_PASSWORD".to_string(),
        ],
        "CalDAV calendar and tasks via a provider app password",
        ["list-calendars", "list-events", "list-todos"]
            .map(str::to_string)
            .to_vec(),
    )
}

pub(crate) async fn refresh(ctx: &AppCtx) {
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let mut warnings = ctx.extensions.warnings;
    let setup = *ctx.extensions.busy.peek();
    load_remote(
        ctx,
        ctx.extensions.list,
        async move {
            client.config_extensions_list().await.map_err(|error| {
                if setup && !error.is_unsupported() {
                    AcpError::Config("Could not refresh extensions. Try again.".into())
                } else {
                    error
                }
            })
        },
        move |listed| {
            warnings.set(listed.warnings);
            listed.extensions
        },
    )
    .await;
}

pub(crate) fn set_enabled(ctx: &AppCtx, config_key: &str, enabled: bool) {
    let Some(client) = ctx.client.peek().clone() else {
        show_toast(ctx, "Not connected — reconnect in Settings");
        return;
    };
    let (ctx, config_key) = (*ctx, config_key.to_owned());
    let mut toggle = ctx.extensions.toggle;
    toggle.set(Some(Toggle {
        key: config_key.clone(),
        failed: false,
    }));
    crate::state::spawn_goose(&ctx, async move {
        let outcome = client
            .config_extension_set_enabled(&config_key, enabled)
            .await;
        refresh(&ctx).await;
        if outcome.is_ok() {
            toggle.set(None);
        } else {
            toggle.set(Some(Toggle {
                key: config_key.clone(),
                failed: true,
            }));
            show_toast(&ctx, format!("Could not change {config_key}. Try again."));
        }
    });
}

#[cfg(test)]
mod setup_tests;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SetupStage {
    Secret(usize),
    Configure,
    Verify,
    Start,
}

#[derive(Clone)]
pub(crate) struct Setup {
    index: usize,
    edited: std::collections::BTreeSet<usize>,
    stage: SetupStage,
    pub error: String,
}

fn validate_fields(keys: &[String], values: &[String]) -> Result<(), usize> {
    for (position, key) in keys.iter().enumerate() {
        if key.trim().is_empty()
            || keys[..position].contains(key)
            || values
                .get(position)
                .is_none_or(|value| value.trim().is_empty())
        {
            return Err(position);
        }
    }
    if values.len() > keys.len() {
        return Err(keys.len());
    }
    Ok(())
}

impl Setup {
    pub(crate) const fn new(index: usize) -> Self {
        Self {
            index,
            edited: std::collections::BTreeSet::new(),
            stage: SetupStage::Secret(0),
            error: String::new(),
        }
    }

    pub(crate) fn edited(&mut self, position: usize) {
        self.edited.insert(position);
    }

    async fn store(
        &mut self,
        mut progress: Signal<Option<Self>>,
        client: &AcpClient,
        keys: &[String],
        values: Vec<String>,
    ) -> Result<(), String> {
        for (position, (key, value)) in keys.iter().zip(values).enumerate() {
            let next = self.stage == SetupStage::Secret(position);
            if !next && !self.edited.contains(&position) {
                continue;
            }
            client.store_secret(key, &value).await.map_err(|_| {
                format!("Could not store {key}. Check the field and retry. Earlier credentials may already be saved.")
            })?;
            self.edited.remove(&position);
            if next {
                self.stage = SetupStage::Secret(position + 1);
            }
            progress.set(Some(self.clone()));
        }
        Ok(())
    }

    fn verification_error(&self) -> String {
        let name = CATALOG[self.index].display_name;
        format!("Could not verify {name}. Check the server configuration and retry.")
    }

    async fn verified_row(
        &self,
        client: &AcpClient,
        extension: &GooseExtension,
    ) -> Result<Option<GooseExtensionEntry>, String> {
        let name = CATALOG[self.index].display_name;
        let reply = client
            .config_extensions_list()
            .await
            .map_err(|_| self.verification_error())?;
        let mut rows = reply
            .extensions
            .into_iter()
            .filter(|row| row.extension.name() == extension.name());
        let Some(row) = rows.next() else {
            return if self.stage == SetupStage::Configure && reply.warnings.is_empty() {
                Ok(None)
            } else {
                Err(self.verification_error())
            };
        };
        if rows.next().is_some() || !same_service(extension, &row.extension) {
            return Err(self.verification_error());
        }
        if extension.verify_allowlist(&row.extension).is_err() {
            let problem = if row.extension.available_tools().is_empty() {
                "NO tool allowlist"
            } else {
                "a different tool allowlist"
            };
            let status = if !row.enabled && self.stage == SetupStage::Verify {
                " It is switched off on the server and was never started."
            } else {
                ""
            };
            return Err(format!("Could not verify {name}. It has {problem}.{status} Check the server configuration and retry."));
        }
        Ok(Some(row))
    }

    async fn configure(
        &mut self,
        mut progress: Signal<Option<Self>>,
        client: &AcpClient,
        extension: &GooseExtension,
        keys: &[String],
        values: Vec<String>,
    ) -> Result<(), String> {
        let name = CATALOG[self.index].display_name;
        if extension.available_tools().is_empty() {
            return Err(self.verification_error());
        }
        let existing = if matches!(self.stage, SetupStage::Secret(_)) {
            None
        } else {
            self.verified_row(client, extension).await?
        };
        self.store(progress, client, keys, values).await?;
        let row = if let Some(row) = existing {
            row
        } else {
            self.stage = SetupStage::Configure;
            progress.set(Some(self.clone()));
            client.config_extension_add(extension, false).await.map_err(|_| {
                format!("Could not add {name}. Credentials are saved. Retry to check the configuration.")
            })?;
            self.stage = SetupStage::Verify;
            progress.set(Some(self.clone()));
            self.verified_row(client, extension)
                .await?
                .ok_or_else(|| self.verification_error())?
        };
        if self.stage != SetupStage::Start && !row.enabled {
            let key = row
                .config_key
                .filter(|key| !key.is_empty())
                .ok_or_else(|| self.verification_error())?;
            client
                .config_extension_set_enabled(&key, true)
                .await
                .map_err(|_| {
                    format!("Could not enable {name}. Check the server configuration and retry.")
                })?;
        }
        self.stage = SetupStage::Start;
        progress.set(Some(self.clone()));
        Ok(())
    }
}

fn same_service(expected: &GooseExtension, actual: &GooseExtension) -> bool {
    matches!((expected, actual),
        (GooseExtension::Mcp { server: a, env_keys: ak, socket: a_socket, .. },
         GooseExtension::Mcp { server: b, env_keys: bk, socket: b_socket, .. })
            if a.same_launch_settings(b) && ak == bk && a_socket == b_socket)
}

pub(crate) fn add_from_catalog(ctx: &AppCtx, index: usize, values: Vec<String>) {
    let Some(entry) = CATALOG.get(index) else {
        return;
    };
    if *ctx.extensions.busy.peek() {
        return;
    }
    let Some(client) = ctx.client.peek().clone() else {
        show_toast(ctx, "Not connected — reconnect in Settings");
        return;
    };

    let ctx = *ctx;
    let mut progress = ctx.extensions.setup;
    let mut setup = progress
        .peek()
        .clone()
        .filter(|setup| setup.index == index)
        .unwrap_or_else(|| Setup::new(index));
    let keys: Vec<_> = entry
        .secrets
        .iter()
        .map(|field| field.key.to_owned())
        .collect();
    if let Err(position) = validate_fields(&keys, &values) {
        setup.error = keys.get(position).map_or_else(
            || "Check the number of credentials and retry.".to_owned(),
            |key| format!("Fill in {key} before connecting."),
        );
        progress.set(Some(setup));
        return;
    }

    let session_id = ctx.chats.chat.peek().session_id.clone();
    let cwd = handshake_cwd(&ctx);
    let mut busy = ctx.extensions.busy;
    busy.set(true);
    "Setup was interrupted. Try again to continue.".clone_into(&mut setup.error);
    progress.set(Some(setup.clone()));
    crate::state::spawn_goose(&ctx, async move {
        let name = entry.display_name;
        let result = async {
            let extension = (entry.build)();
            setup
                .configure(progress, &client, &extension, &keys, values)
                .await?;
            client
                .verify_extension_starts_with_callback(
                    session_id.as_deref(),
                    &cwd,
                    &extension,
                    || {
                        progress.set(None);
                        ctx.extensions.sheet.clone().set(Sheet::Closed);
                    },
                )
                .await
                .map_err(|_| {
                    format!(
                        "{name} is configured, but would not start. Try again. \
                         Mistyped a credential? Re-enter it above to overwrite it."
                    )
                })
        }
        .await;
        let started = result.is_ok();
        if let Err(message) = result {
            setup.error = message;
            progress.set(Some(setup));
        }
        refresh(&ctx).await;
        busy.set(false);
        if started {
            show_toast(&ctx, format!("{name} connected"));
        }
    });
}

fn handshake_cwd(ctx: &AppCtx) -> String {
    let configured = ctx.settings.peek().working_dir.trim().to_string();
    if configured.starts_with('/') {
        configured
    } else {
        "/".to_string()
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test scaffolding: a fixture that will not serialize, or a call \
              the assertion is about that was never made, is the failing check"
)]
mod tests;

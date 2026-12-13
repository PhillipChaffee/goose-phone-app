//! Live work belongs to one transport. Durable data belongs to an explicit
//! local account, independent of credentials, connection IDs and server IDs.

use std::collections::HashMap;

use dioxus::prelude::*;
use dioxus_sdk_storage::{StorageBacking as _, StorageEntryTrait as _};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{AppCtx, Settings};
use crate::ask_journal::{AskRecord, Backing};
use crate::code::{CacheBacking, CodeCache};

use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(crate) struct ServerScope(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ConnectionId(u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RequestId(u64);

impl RequestId {
    pub(crate) const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Owner {
    pub(crate) scope: ServerScope,
    pub(crate) connection: ConnectionId,
}

impl Default for Owner {
    fn default() -> Self {
        Self::fresh()
    }
}

impl Owner {
    pub(crate) fn picker_tag(&self) -> &str {
        &self.scope.0
    }

    pub(crate) fn fresh() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self {
            scope: ServerScope(NEXT.fetch_add(1, Ordering::Relaxed).to_string()),
            connection: ConnectionId(0),
        }
    }

    pub(crate) fn reconnected(&self) -> Self {
        Self {
            scope: self.scope.clone(),
            connection: ConnectionId(self.connection.0.wrapping_add(1)),
        }
    }
}

pub(crate) fn is_current(active: &Owner, captured: &Owner) -> bool {
    active == captured
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AccountChoice {
    Reconnect,
    New,
    Saved(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Backend {
    Goose,
    Code,
}

#[derive(PartialEq, Eq, Clone, Serialize, Deserialize)]
struct Endpoint {
    backend: Backend,
    base_url: String,
    fingerprint: Option<[u8; 32]>,
}

impl Backend {
    fn endpoint(self, draft: &Settings) -> Option<Endpoint> {
        let (base, fingerprint) = match self {
            Self::Goose => (
                goose_acp_client::normalize_base_url(&draft.server_url).ok()?,
                goose_acp_client::parse_fingerprint(&draft.fingerprint).ok()?,
            ),
            Self::Code => (
                draft
                    .code_server_url
                    .trim()
                    .trim_end_matches('/')
                    .to_owned(),
                None,
            ),
        };
        let url = url::Url::parse(&base).ok()?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return None;
        }
        Some(Endpoint {
            backend: self,
            base_url: url.to_string(),
            fingerprint,
        })
    }

    fn credential(self, settings: &Settings) -> &str {
        match self {
            Self::Goose => &settings.secret_key,
            Self::Code => &settings.code_password,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct SavedScope(#[serde(with = "uuid::serde::simple")] Uuid);

/// Display numbers are local to an endpoint. Rebuilding a lost account
/// directory must never reconnect a new account to an orphaned file.
#[derive(Clone, Serialize, Deserialize)]
struct Profiles {
    endpoint: Endpoint,
    scopes: Vec<SavedScope>,
    selected: SavedScope,
}

/// Each file keeps its original value schema. Neither endpoint text nor
/// server-provided resource IDs enter the filesystem path.
#[derive(Clone, Hash, PartialEq, Eq)]
struct StoredKey {
    scope: ServerScope,
    resource_id: String,
}

impl StoredKey {
    fn name(&self) -> String {
        format!("{}.{}", self.resource_id, self.scope.0)
    }
}

#[derive(Default)]
pub(crate) struct Accounts {
    prefix: Option<String>,
    profiles: Vec<Profiles>,
    // Retain a single signal per account across switches. In particular a
    // switch back can race the asynchronous cache writer.
    caches: HashMap<StoredKey, Signal<CodeCache>>,
    journals: HashMap<StoredKey, Signal<Vec<AskRecord>>>,
}

impl Accounts {
    pub(super) fn load(prefix: String) -> Self {
        Self {
            profiles: Backing::get(&format!("{prefix}accounts")).unwrap_or_default(),
            prefix: Some(prefix),
            ..Self::default()
        }
    }

    fn select(&mut self, endpoint: Endpoint, choice: AccountChoice) -> Result<StoredKey, String> {
        let backend = endpoint.backend;
        let profiles = self.profiles.iter_mut().find(|p| p.endpoint == endpoint);
        let unavailable =
            || "Choose a saved account for this server or create a new one.".to_owned();
        let scope = if let Some(profiles) = profiles {
            let selected = match choice {
                AccountChoice::Reconnect => profiles.selected,
                AccountChoice::Saved(number) => {
                    let index = usize::try_from(number)
                        .ok()
                        .and_then(|n| n.checked_sub(1))
                        .ok_or_else(unavailable)?;
                    *profiles.scopes.get(index).ok_or_else(unavailable)?
                }
                AccountChoice::New => {
                    let id = SavedScope(Uuid::new_v4());
                    profiles.scopes.push(id);
                    id
                }
            };
            if !profiles.scopes.contains(&selected) {
                return Err(unavailable());
            }
            profiles.selected = selected;
            selected
        } else {
            if matches!(choice, AccountChoice::Saved(_)) {
                return Err(unavailable());
            }
            let selected = SavedScope(Uuid::new_v4());
            self.profiles.push(Profiles {
                endpoint,
                scopes: vec![selected],
                selected,
            });
            selected
        };
        let prefix = self.prefix.as_deref().unwrap_or_default();
        if self.prefix.is_some() {
            Backing::set(format!("{prefix}accounts"), &self.profiles);
        }
        let resource = match backend {
            Backend::Goose => "lost_asks",
            Backend::Code => "code_cache",
        };
        Ok(StoredKey {
            scope: ServerScope(scope.0.simple().to_string()),
            resource_id: format!("{prefix}{resource}"),
        })
    }
}

impl AppCtx {
    pub(crate) fn saved_accounts(&self, backend: Backend, draft: &Settings) -> Vec<(u64, bool)> {
        let Some(endpoint) = backend.endpoint(draft) else {
            return Vec::new();
        };
        let accounts = self.accounts.read();
        let Some(profiles) = accounts.profiles.iter().find(|p| p.endpoint == endpoint) else {
            return Vec::new();
        };
        (1..)
            .zip(
                profiles
                    .scopes
                    .iter()
                    .map(|scope| *scope == profiles.selected),
            )
            .collect()
    }

    pub(crate) fn account_choice(
        &self,
        backend: Backend,
        draft: &Settings,
        choice: AccountChoice,
    ) -> AccountChoice {
        let previous = self.settings.read();
        if choice == AccountChoice::Reconnect
            && !backend.credential(&previous).is_empty()
            && backend.credential(&previous) != backend.credential(draft)
            && backend.endpoint(&previous) == backend.endpoint(draft)
        {
            AccountChoice::New
        } else {
            choice
        }
    }

    // Only call after the attempt check and successful authentication. A
    // failed replacement leaves settings describing the previous login, so
    // the next attempt can still distinguish changed live credentials.
    pub(crate) fn bind_account(
        &self,
        backend: Backend,
        draft: &Settings,
        choice: AccountChoice,
    ) -> Result<(), String> {
        let endpoint = backend
            .endpoint(draft)
            .ok_or_else(|| "Check the server URL in Settings.".to_owned())?;
        let choice = self.account_choice(backend, draft, choice);
        let mut accounts = self.accounts;
        let mut accounts = accounts.write();
        let key = accounts.select(endpoint, choice)?;
        if accounts.prefix.is_none() {
            return Ok(());
        }
        // These signals and their subscriptions outlive Settings and the
        // particular screen that initiated an automatic retry.
        dioxus::dioxus_core::Runtime::current().in_scope(ScopeId::ROOT, || match backend {
            Backend::Goose => {
                let name = key.name();
                let journal = accounts.journals.entry(key).or_insert_with(|| {
                    let entry = dioxus_sdk_storage::new_synced_storage_entry::<
                        Backing,
                        Vec<AskRecord>,
                    >(name.clone(), Vec::new);
                    entry.subscribe_to_storage();
                    let mut entries = *entry.data();
                    if crate::ask_journal::reconcile_at_startup(
                        &mut entries.write(),
                        super::now_secs(),
                    ) {
                        entry.save();
                    }
                    entries
                });
                self.active_journal.clone().set(Some((name, *journal)));
            }
            Backend::Code => {
                let cache = accounts.caches.entry(key.clone()).or_insert_with(|| {
                    dioxus_sdk_storage::new_storage::<CacheBacking, CodeCache>(
                        key.name(),
                        CodeCache::default,
                    )
                });
                self.code_cache.clone().set(Some(*cache));
            }
        });
        Ok(())
    }
}

pub(super) struct GooseSessionId(pub(super) String);

impl GooseSessionId {
    pub(super) fn is_open(&self, ctx: &AppCtx) -> bool {
        ctx.chat.peek().session_id.as_ref() == Some(&self.0)
    }
}

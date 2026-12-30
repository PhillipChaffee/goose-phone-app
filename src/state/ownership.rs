//! Live work belongs to one transport. Durable data belongs to an explicit
//! local account, independent of credentials, connection IDs and server IDs.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

use dioxus::prelude::*;
use dioxus_sdk_storage::{StorageBacking as _, StorageEntryTrait as _};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{AppCtx, Settings};
use crate::ask_journal::{AskRecord, Backing};
use crate::code::cache::{CacheBacking, CodeCache};

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(crate) struct ServerScope(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ConnectionId(u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum Backend {
    Goose,
    Code,
}

#[derive(PartialEq, Eq, Clone, Hash, Serialize, Deserialize)]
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
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Profiles {
    endpoint: Endpoint,
    scopes: Vec<SavedScope>,
    selected: SavedScope,
}

/// Each file keeps its original value schema. Neither endpoint text nor
/// server-provided resource IDs enter the filesystem path.
#[derive(Clone, Hash, PartialEq, Eq)]
pub(crate) struct StoredKey {
    pub(crate) scope: ServerScope,
    resource_id: String,
}

impl StoredKey {
    pub(super) fn name(&self) -> String {
        format!("{}.{}", self.resource_id, self.scope.0)
    }
}

#[derive(Default)]
pub(crate) struct Accounts {
    prefix: Option<String>,
    profiles: Vec<Profiles>,
    // Deliberately process-local. Returning to a visited endpoint after
    // leaving it requires a choice because we retain no previous secret.
    visited: HashSet<Endpoint>,
    transient: HashMap<Backend, Endpoint>,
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

    fn select(
        &self,
        endpoint: Endpoint,
        choice: AccountChoice,
    ) -> Result<(StoredKey, Vec<Profiles>), String> {
        let backend = endpoint.backend;
        let mut next = self.profiles.clone();
        let profiles = next.iter_mut().find(|p| p.endpoint == endpoint);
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
            next.push(Profiles {
                endpoint,
                scopes: vec![selected],
                selected,
            });
            selected
        };
        let prefix = self.prefix.as_deref().unwrap_or_default();
        let resource = match backend {
            Backend::Goose => "lost_asks",
            Backend::Code => "code_cache",
        };
        let key = StoredKey {
            scope: ServerScope(scope.0.simple().to_string()),
            resource_id: format!("{prefix}{resource}"),
        };
        Ok((key, next))
    }

    // Refuse to replace an unreadable directory, or a newer version from
    // another window. A torn write to the temporary file leaves the last
    // completed selection intact.
    fn commit(&mut self, next: Vec<Profiles>) -> Result<(), ()> {
        let name = format!("{}accounts", self.prefix.as_ref().ok_or(())?);
        let current: Vec<Profiles> = read_or_empty(&name)?;
        if current != self.profiles {
            return Err(());
        }
        if current != next {
            replace_file(&name, &next)?;
            self.profiles = next;
        }
        Ok(())
    }

    fn open(
        &mut self,
        ctx: &AppCtx,
        backend: Backend,
        key: StoredKey,
        next: Vec<Profiles>,
    ) -> Result<(), ()> {
        let name = key.name();
        match backend {
            Backend::Goose => {
                // Revalidate on every bind. Only the first open seeds the
                // signal, so a valid disk snapshot never rolls back live work.
                let loaded = read_or_empty::<Vec<AskRecord>>(&name)?;
                self.commit(next)?;
                let journal = self.journals.entry(key.clone()).or_insert_with(|| {
                    let entry =
                        dioxus_sdk_storage::SyncedStorageEntry::<Backing, Vec<AskRecord>>::new(
                            name.clone(),
                            loaded,
                        );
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
                ctx.active_journal.clone().set(Some((key, *journal)));
            }
            Backend::Code => {
                let loaded = read_cache(&name)?;
                self.commit(next)?;
                let cache = self.caches.entry(key).or_insert_with(|| {
                    let entry = dioxus_sdk_storage::StorageEntry::<CacheBacking, CodeCache>::new(
                        name, loaded,
                    );
                    entry.save_to_storage_on_change();
                    *entry.data()
                });
                ctx.code.cache.clone().set(Some(*cache));
            }
        }
        Ok(())
    }
}

// The writer can already be serializing a review mark when a reconnect
// finds its destination unreadable. Serialize the read with only the final
// rename, keeping compression and queued work off the render thread.
static UNREADABLE_CACHES: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

fn read_cache(name: &String) -> Result<CodeCache, ()> {
    let mut unreadable = UNREADABLE_CACHES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let result = read_or_empty(name);
    if result.is_ok() {
        unreadable.remove(name);
    } else {
        unreadable.insert(name.clone());
    }
    drop(unreadable);
    result
}

/// Stage the serialized value beside its destination. A rebind racing a
/// cache write must see a complete snapshot, even if it is one mark behind.
pub(crate) fn replace_file<T: Serialize + Send + Sync + Clone + 'static>(
    name: &str,
    value: &T,
) -> Result<(), ()> {
    let temporary = format!("{name}.{}.tmp", Uuid::new_v4().simple());
    let source = storage_path(&temporary).ok_or(())?;
    let target = storage_path(name).ok_or(())?;
    let staged = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Backing::set(temporary, value);
    }));
    #[cfg(test)]
    {
        crate::testkit::discard_staged_if_marked(&target, &source);
    }
    let published = {
        let unreadable = UNREADABLE_CACHES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        staged.is_ok() && !unreadable.contains(name) && std::fs::rename(&source, target).is_ok()
    };
    if !published {
        let _ = std::fs::remove_file(source);
        return Err(());
    }
    Ok(())
}

/// Use the SDK's directory to distinguish missing from unreadable data.
fn storage_path(key: &str) -> Option<PathBuf> {
    #[cfg(test)]
    let directory = Some(crate::testkit::storage_dir());
    #[cfg(all(not(test), target_os = "android"))]
    let directory = crate::android::storage_dir();
    #[cfg(all(not(test), not(target_os = "android")))]
    let directory =
        directories::BaseDirs::new().map(|dirs| dirs.data_local_dir().join(env!("CARGO_PKG_NAME")));
    directory.map(|path| path.join(key))
}

pub(crate) fn storage_file_missing(key: &str) -> bool {
    storage_path(key).is_some_and(|path| {
        path.symlink_metadata()
            .is_err_and(|err| err.kind() == std::io::ErrorKind::NotFound)
    })
}

pub(super) fn read_or_empty<T: serde::de::DeserializeOwned + Clone + Default + 'static>(
    name: &String,
) -> Result<T, ()> {
    if storage_file_missing(name) {
        Ok(T::default())
    } else {
        Backing::get(name).ok_or(())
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
        if choice != AccountChoice::Reconnect {
            return choice;
        }
        let Some(endpoint) = backend.endpoint(draft) else {
            return choice;
        };
        let previous = self.settings.read();
        let same_endpoint = backend.endpoint(&previous).as_ref() == Some(&endpoint);
        let visited = self.accounts.read().visited.contains(&endpoint);
        let changed = backend.credential(&previous) != backend.credential(draft);
        if (visited && !same_endpoint)
            || (same_endpoint && changed && (visited || !backend.credential(&previous).is_empty()))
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
        let (key, next) = accounts.select(endpoint.clone(), choice)?;
        accounts.visited.insert(endpoint.clone());
        if accounts.prefix.is_none() {
            accounts.profiles = next;
            return Ok(());
        }
        // A retry must never fall through to another selected profile when
        // the chosen one was unreadable. Keep this connection in memory.
        if choice == AccountChoice::Reconnect && accounts.transient.get(&backend) == Some(&endpoint)
        {
            return Ok(());
        }
        // Storage signals and their subscriptions outlive Settings.
        let result = dioxus::dioxus_core::Runtime::current()
            .in_scope(ScopeId::ROOT, || accounts.open(self, backend, key, next));
        if result.is_ok() {
            accounts.transient.remove(&backend);
        } else {
            accounts.transient.insert(backend, endpoint);
            match backend {
                Backend::Goose => {
                    self.active_journal.clone().set(None);
                    self.permission_journal.clone().set(Vec::new());
                }
                Backend::Code => {
                    self.code.cache.clone().set(Some(Signal::new_in_scope(
                        CodeCache::default(),
                        ScopeId::ROOT,
                    )));
                }
            }
            super::show_toast(self, "Local recovery is unavailable for this connection. Changes will stay in memory only.");
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GooseSessionId(pub(crate) String);

impl GooseSessionId {
    pub(crate) fn is_open(&self, ctx: &AppCtx) -> bool {
        ctx.chats.chat.peek().session_id.as_ref() == Some(&self.0)
    }
}

/// An overlapping refresh can supersede a reply even on the same socket.
pub(crate) fn accepts_reply(
    active: &Owner,
    latest: RequestId,
    source: &Owner,
    reply: RequestId,
) -> bool {
    is_current(active, source) && latest == reply
}

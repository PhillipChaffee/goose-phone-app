//! Code transcript caching, persistence and ordered writes.

use std::collections::HashMap;

use dioxus::prelude::{warn, ReadableExt as _, WritableExt as _};
use serde::{Deserialize, Serialize};

use super::now_secs;
use crate::state::{AppCtx, ChatItem};

/// On-device transcript cache (issue #2, A11): instant open while the
/// container wakes, read-only offline. LRU-capped; server is authoritative.
#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct CodeCache {
    pub chats: HashMap<String, CachedChat>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct CachedChat {
    pub title: String,
    pub session_id: Option<String>,
    pub items: Vec<ChatItem>,
    /// path -> the patch fingerprint that was marked reviewed. Persisted
    /// because a review is a task you leave and come back to, and the app
    /// being backgrounded while a container wakes is the normal case here.
    pub diff_seen: HashMap<String, u64>,
    /// Unix seconds of the last cache write — the LRU eviction key.
    pub updated: u64,
}

const CACHE_MAX_CHATS: usize = 15;
const CACHE_MAX_ITEMS: usize = 300;

/// Keep the initial empty cache readable by earlier app versions. The SDK
/// cannot distinguish an absent file from a decode failure, so only a
/// confirmed missing path at its configured directory permits creation.
pub(crate) fn initialize_cache(key: String) {
    use dioxus_sdk_storage::StorageBacking as _;
    if crate::state::ownership::storage_file_missing(&key) {
        CacheBacking::set(key, &CodeCache::default());
    }
}

/// The store the `code.cache` signal is written through: the same files
/// [`crate::ask_journal::Backing`] writes, on a thread that is not the one
/// drawing the screen.
///
/// # What was on the render thread, and how it got there
///
/// [`write_cache`] only mutates the signal, and the expensive half happens one
/// turn later somewhere else. `dioxus-sdk-storage` hangs a reactive task off
/// every stored signal (`dioxus-sdk-storage-0.7.0/src/lib.rs:276-299`) which
/// deep-compares the old value against the new, deep-clones it and calls
/// `save()`; `save()` reaches `serde_to_string` (`lib.rs:551-571`), which runs
/// ciborium over the WHOLE `CodeCache`, compresses it with zlib at
/// `CompressionLevel::BestSize` — level 9, the maximum-effort setting — and
/// then hex-encodes the result two characters per byte, doubling it back out.
/// `create_dir_all` + `File::create` + `write_all` finish the job
/// (`client_storage/fs.rs:32-41`).
///
/// So the work is not inside the click handler, but it is on the thread the
/// click handler blocks. That task is polled by `poll_vdom`
/// (`dioxus-desktop-0.7.10/src/webview.rs:537-590`), on the tao event loop, in
/// the same pass as `dom.render_immediate` — and every listened-to DOM event
/// gets there through `handleVirtualdomEventSync`
/// (`dioxus-interpreter-js-0.7.10/src/ts/native.ts:407`), whose body is
/// `xhr.open("POST", endpoint, false)`: a synchronous XHR that holds the
/// webview until the poll returns. Two of the six callers of [`write_cache`]
/// are the reader's own hand — [`super::review::toggle_diff_reviewed`] and [`super::review::mark_all_diff_reviewed`],
/// which is one click per file in a review.
///
/// # Why move it when it costs nothing today
///
/// Because [`CACHE_MAX_CHATS`] and [`CACHE_MAX_ITEMS`] say how much it is
/// allowed to cost tomorrow, and nothing else does. MEASURED here, this repo's
/// own prose as the corpus, the whole path from `into_writer` to `write_all`,
/// as the time the CALLING thread does not get back — before this backing, and
/// after it:
///
/// | cache | file on disk | dev | release |
/// |---|---|---|---|
/// | 1 chat, 4 short items — about the size a real one is | 878 B | 0.20 -> 0.003 ms | 0.08 -> 0.002 ms |
/// | 5 chats x 100 items | 270 KB | 85.8 -> 0.045 ms | 17.9 -> 0.031 ms |
/// | 15 x 300, 760-char items — exactly what the two constants permit | 2.4 MB | 779 -> 0.34 ms | 163 -> 0.21 ms |
///
/// What is left on the calling thread is the clone and a `HashMap::insert`
/// under a mutex, and it does not grow the way the write does: the whole work
/// still takes 779 ms, it is just no longer taken out of the frame. Making it
/// SMALLER is a different change and a deliberately separate one — the zlib
/// level is hardcoded in the dependency (`lib.rs:557`) and a key per chat is a
/// change to what is cached rather than to where it is written.
///
/// # Reopening while a write is pending
///
/// The first successful connection for a local account seeds its signal
/// from disk. Later connections revalidate the file and keep the signal,
/// which can already include another review mark. The writer stages each
/// snapshot separately and publishes it by rename unless a reconnect found
/// that destination unreadable. One pending slot per key lets a newer write
/// supersede a queued one.
///
/// The coalescing is not a bonus, it is the thing that makes deferral safe at
/// the sizes above. A plain queue would have fifteen clicks in a review put
/// fifteen full serialisations behind each other — off the render thread, but
/// nearly twelve seconds of them in a `dev` build, with the file lagging the
/// screen the whole way. Superseding gives the same last value for one write.
///
/// What it costs is a crash window: the app dying between a click and the
/// writer finishing loses the last cache write, where before it could only lose
/// a click the vdom had not been polled for yet. That window is one thread
/// wakeup plus the 0.20 ms the write takes, this is a cache the server is
/// authoritative for, and the `diff_seen` marks are the only thing in it a
/// reader would notice missing.
///
/// # Which writes can wait
///
/// `settings` is small. `lost_asks`
/// is the one that must NOT move: `crate::ask_journal`'s whole argument is that
/// the note is written at the moment the ask ARRIVES, because the case it
/// exists for is a process that never runs Rust again — and a journal entry
/// handed to a background thread is an entry that iOS jetsam can eat. The code
/// cache is the opposite kind of data and the only one whose size is
/// unbounded-by-design.
///
/// [`crate::ask_journal::Backing`] handles serialization in the same directory
/// as the journal. The target key carries its namespace into the writer.
#[derive(Clone, Debug)]
pub(crate) struct CacheBacking;

impl dioxus_sdk_storage::StorageBacking for CacheBacking {
    type Key = String;

    /// Reads are synchronous so the first paint can show cached history.
    fn get<T: serde::de::DeserializeOwned + Clone + 'static>(key: &String) -> Option<T> {
        <crate::ask_journal::Backing as dioxus_sdk_storage::StorageBacking>::get(key)
    }

    fn set<T: Serialize + Send + Sync + Clone + 'static>(key: String, value: &T) {
        // The clone is the only cost left on this thread, and it is one the
        // caller was already paying twice over: `save_to_storage_on_change`
        // clones the value to keep as `old` (`lib.rs:291`) and `LocalStorage`
        // clones it again before writing (`client_storage/fs.rs:61`).
        let value = value.clone();
        let target = key.clone();
        enqueue_cache_write(
            key,
            Box::new(move || crate::state::ownership::replace_file(&target, &value)),
        );
    }
}

/// One deferred write, with the value it is going to write already inside it.
type PendingWrite = Box<dyn FnOnce() -> Result<(), ()> + Send + 'static>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CacheWriteResult {
    Stored,
    Failed,
}

// Test barriers and counters share the queue with real writes.
#[cfg(test)]
pub(super) fn queue_cache_write(key: String, write: Box<dyn FnOnce() + Send>) {
    enqueue_cache_write(
        key,
        Box::new(move || {
            write();
            Ok(())
        }),
    );
}

fn perform_cache_write(key: &str, write: PendingWrite) {
    let outcome = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(write)) {
        Ok(Ok(())) => CacheWriteResult::Stored,
        Ok(Err(())) | Err(_) => CacheWriteResult::Failed,
    };
    if outcome == CacheWriteResult::Failed {
        warn!("Code cache write failed");
    }
    #[cfg(test)]
    {
        WRITE_OUTCOMES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key.to_owned(), outcome);
    }
    #[cfg(not(test))]
    let _ = key;
}

#[cfg(test)]
static WRITE_OUTCOMES: std::sync::LazyLock<std::sync::Mutex<HashMap<String, CacheWriteResult>>> =
    std::sync::LazyLock::new(std::sync::Mutex::default);

/// The writer thread's mailbox: at most one outstanding write per key, and
/// whether one is being performed right now.
///
/// `in_flight` is not bookkeeping for its own sake — it is the difference
/// between "the queue is empty" and "the disk is up to date", and
/// `drain_cache_writes` needs the second one.
#[derive(Default)]
struct WriteQueue {
    pending: HashMap<String, PendingWrite>,
    in_flight: bool,
}

/// The mailbox, and the condition variable that wakes whoever is waiting on
/// it — the writer for work, a drainer for quiet.
fn write_queue() -> &'static (std::sync::Mutex<WriteQueue>, std::sync::Condvar) {
    static QUEUE: std::sync::OnceLock<(std::sync::Mutex<WriteQueue>, std::sync::Condvar)> =
        std::sync::OnceLock::new();
    QUEUE.get_or_init(|| {
        (
            std::sync::Mutex::new(WriteQueue::default()),
            std::sync::Condvar::new(),
        )
    })
}

/// Hand a write to the writer thread, starting it if this is the first.
///
/// The fallback is deliberate rather than defensive: if the thread cannot be
/// spawned at all then the choice is between the old cost and no cache, and the
/// old cost was measured at 0.20 ms on a real one.
#[expect(
    clippy::significant_drop_tightening,
    reason = "the guard is the condition variable's: `notify_all` has to be called while \
              it is still held, or a writer between its predicate and its `wait` misses \
              the wakeup and sleeps on a queue that is not empty"
)]
fn enqueue_cache_write(key: String, write: PendingWrite) {
    static WRITER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let running = *WRITER.get_or_init(|| {
        std::thread::Builder::new()
            .name("code-cache-writer".to_owned())
            .spawn(writer_loop)
            .is_ok()
    });
    if !running {
        perform_cache_write(&key, write);
        return;
    }
    let (mailbox, wake) = write_queue();
    let mut queue = mailbox
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    queue.pending.insert(key, write);
    wake.notify_all();
}

/// Take writes one at a time, newest-per-key, forever.
///
/// Serialization and replacement run outside the lock. A failed write
/// leaves the worker available for later snapshots.
#[expect(
    clippy::significant_drop_tightening,
    reason = "the guard is what `Condvar::wait` consumes and hands back, so the loop \
              cannot drop it early; the one place it IS dropped early is the block \
              around the take, which is what keeps the write itself off the lock"
)]
fn writer_loop() {
    let (mailbox, wake) = write_queue();
    loop {
        let (key, write) = {
            let mut queue = mailbox
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            loop {
                if let Some(key) = queue.pending.keys().next().cloned() {
                    if let Some(write) = queue.pending.remove(&key) {
                        queue.in_flight = true;
                        break (key, write);
                    }
                }
                queue.in_flight = false;
                wake.notify_all();
                queue = wake
                    .wait(queue)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        perform_cache_write(&key, write);
        let mut queue = mailbox
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        queue.in_flight = false;
        wake.notify_all();
    }
}

/// Block until every queued write has been performed.
///
/// Tests that inspect the file must wait for the writer. A reconnect
/// checks the file and keeps the live signal without draining the queue.
#[cfg(test)]
pub(crate) fn drain_cache_writes() -> HashMap<String, CacheWriteResult> {
    let (mailbox, wake) = write_queue();
    let mut queue = mailbox
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    while !queue.pending.is_empty() || queue.in_flight {
        queue = wake
            .wait(queue)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }
    drop(queue);
    WRITE_OUTCOMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// Write-through of the open chat's transcript into the persisted cache,
/// truncated and LRU-capped.
pub(crate) fn write_cache(ctx: &AppCtx) {
    let chat = ctx.code.chat.peek();
    let Some(chat_id) = chat.chat_id.clone() else {
        return;
    };
    let mut items = chat.items.clone();
    if let Some(index) = chat.optimistic_index {
        items.remove(index);
    }
    if items.len() > CACHE_MAX_ITEMS {
        items.drain(..items.len() - CACHE_MAX_ITEMS);
    }
    let entry = CachedChat {
        title: chat.title.clone(),
        session_id: chat.session_id.clone(),
        items,
        diff_seen: ctx.code.diff.peek().marks(),
        updated: now_secs(),
    };
    drop(chat);
    update_cache(ctx, |c| {
        c.chats.insert(chat_id, entry);
        while c.chats.len() > CACHE_MAX_CHATS {
            if let Some(oldest) = c
                .chats
                .iter()
                .min_by_key(|(_, v)| v.updated)
                .map(|(k, _)| k.clone())
            {
                c.chats.remove(&oldest);
            } else {
                break;
            }
        }
    });
}

pub(super) fn update_cache(ctx: &AppCtx, update: impl FnOnce(&mut CodeCache)) {
    if let Some(mut cache) = *ctx.code.cache.peek() {
        update(&mut cache.write());
    }
}

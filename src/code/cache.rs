use std::collections::HashMap;

use dioxus::prelude::{warn, ReadableExt as _, WritableExt as _};
use serde::{Deserialize, Serialize};

use super::now_secs;
use crate::state::{AppCtx, ChatItem};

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
    pub diff_seen: HashMap<String, u64>,
    pub updated: u64,
}

const CACHE_MAX_CHATS: usize = 15;
const CACHE_MAX_ITEMS: usize = 300;

pub(crate) fn initialize_cache(key: String) {
    use dioxus_sdk_storage::StorageBacking as _;
    if crate::state::ownership::storage_file_missing(&key) {
        CacheBacking::set(key, &CodeCache::default());
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CacheBacking;

impl dioxus_sdk_storage::StorageBacking for CacheBacking {
    type Key = String;

    fn get<T: serde::de::DeserializeOwned + Clone + 'static>(key: &String) -> Option<T> {
        <crate::ask_journal::Backing as dioxus_sdk_storage::StorageBacking>::get(key)
    }

    fn set<T: Serialize + Send + Sync + Clone + 'static>(key: String, value: &T) {
        let value = value.clone();
        let target = key.clone();
        enqueue_cache_write(
            key,
            Box::new(move || crate::state::ownership::replace_file(&target, &value)),
        );
    }
}

type PendingWrite = Box<dyn FnOnce() -> Result<(), ()> + Send + 'static>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CacheWriteResult {
    Stored,
    Failed,
}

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

#[derive(Default)]
struct WriteQueue {
    pending: HashMap<String, PendingWrite>,
    in_flight: bool,
}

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

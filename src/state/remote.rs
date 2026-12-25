//! Request ownership and loading state shared by Goose feature lists.

use dioxus::prelude::{ReadableExt as _, Signal, WritableExt as _};
use goose_acp_client::AcpError;

use super::ownership::{self, Owner, RequestId};
use super::{show_toast, AppCtx};

/// Unsupported is a capability verdict. A failed request remains retryable
/// and leaves the last successful rows available to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListStatus {
    Initial,
    Loading,
    Ready,
    Refreshing,
    Unsupported,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RemoteList<T> {
    pub(crate) items: Vec<T>,
    pub(crate) status: ListStatus,
    /// A failure that must stay on screen after a toast would fade.
    pub(crate) inline_error: Option<String>,
    latest: RequestId,
}

pub(crate) struct ListRequest {
    owner: Owner,
    id: RequestId,
}

impl<T> Default for RemoteList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> RemoteList<T> {
    pub(crate) fn new() -> Self {
        Self {
            items: Vec::new(),
            status: ListStatus::Initial,
            inline_error: None,
            latest: RequestId::default(),
        }
    }

    pub(crate) const fn loading(&self) -> bool {
        matches!(self.status, ListStatus::Loading | ListStatus::Refreshing)
    }

    pub(crate) const fn unsupported(&self) -> bool {
        matches!(self.status, ListStatus::Unsupported)
    }

    /// A quiet poll competes with user refreshes without arming a spinner.
    pub(crate) fn claim(&mut self, ctx: &AppCtx) -> ListRequest {
        self.latest = self.latest.next();
        ListRequest {
            owner: ctx.goose_owner.peek().clone(),
            id: self.latest,
        }
    }

    pub(crate) fn accepts(&self, ctx: &AppCtx, request: &ListRequest) -> bool {
        ownership::accepts_reply(
            &ctx.goose_owner.peek(),
            self.latest,
            &request.owner,
            request.id,
        )
    }

    pub(crate) fn begin(&mut self) {
        self.status = if self.items.is_empty()
            && !matches!(self.status, ListStatus::Ready | ListStatus::Refreshing)
        {
            ListStatus::Loading
        } else {
            ListStatus::Refreshing
        };
        self.inline_error = None;
    }

    pub(crate) fn settle(&mut self, items: Vec<T>) {
        self.items = items;
        self.status = ListStatus::Ready;
        self.inline_error = None;
    }

    /// Reconnecting can fail before any new list starts. Retire the old
    /// spinner immediately while keeping the last readable rows.
    pub(super) const fn retire(&mut self) {
        self.latest = self.latest.next();
        self.status = match self.status {
            ListStatus::Loading => ListStatus::Initial,
            ListStatus::Refreshing => ListStatus::Ready,
            other => other,
        };
    }

    /// Closing and reopening the same job must retire its outstanding history.
    pub(crate) fn clear(&mut self) {
        self.latest = self.latest.next();
        self.items.clear();
        self.status = ListStatus::Initial;
        self.inline_error = None;
    }

    /// A failure over readable rows gets a toast. On an empty screen its
    /// explanation must stay visible until the next attempt.
    pub(crate) fn fail(&mut self, error: &AcpError) -> Option<String> {
        if error.is_unsupported() {
            self.items.clear();
            self.inline_error = None;
            self.status = ListStatus::Unsupported;
            return None;
        }
        self.status = ListStatus::Failed;
        let message = error.to_string();
        if self.items.is_empty() {
            self.inline_error = Some(message);
            return None;
        }
        Some(message)
    }
}

/// Claim synchronously, before spawning. The callback publishes warnings
/// only after the same owner and request check that protects the rows.
pub(crate) fn load_remote<T: 'static, R>(
    ctx: &AppCtx,
    mut slot: Signal<RemoteList<T>>,
    fetch: impl std::future::Future<Output = Result<R, AcpError>>,
    rows: impl FnOnce(R) -> Vec<T>,
) -> impl std::future::Future<Output = ()> {
    let ctx = *ctx;
    let request = slot.write().claim(&ctx);
    slot.write().begin();
    async move {
        if !ctx.owns_goose(&request.owner) {
            return;
        }
        let result = fetch.await;
        if !slot.peek().accepts(&ctx, &request) {
            return;
        }
        match result {
            Ok(response) => {
                let items = rows(response);
                slot.write().settle(items);
            }
            Err(e) => {
                let toast = slot.write().fail(&e);
                if let Some(message) = toast {
                    show_toast(&ctx, message);
                }
            }
        }
    }
}

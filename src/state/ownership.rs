//! Live ownership ends at logout or process exit. These identifiers are
//! deliberately absent from every saved format.

use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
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

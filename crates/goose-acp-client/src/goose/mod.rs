mod recipes;

mod scheduler;
pub use scheduler::*;

mod extensions;
pub use extensions::*;

mod providers;
pub use providers::*;

use std::collections::HashMap;
use std::sync::{MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::Value;

pub use recipes::{
    Recipe, RecipeInputType, RecipeListEntry, RecipeListResponse, RecipeParameter,
    RecipeRequirement, RecipeSettings,
};

use crate::client::{AcpClient, MethodState};
use crate::error::{string_data, AcpError, Feature};

mod skills;

pub use skills::*;

/// The prefix on every method goose adds to ACP.
///
/// `unstable` is goose's word, not ours: the shapes behind it change between
/// releases with no deprecation window, which is why a `-32601` here means a
/// feature is missing rather than a server is broken.
pub const GOOSE_NAMESPACE: &str = "_goose/unstable/";

pub(crate) const LIST_TIMEOUT: Duration = Duration::from_secs(30);

pub(crate) const MUTATE_TIMEOUT: Duration = Duration::from_secs(30);

impl MethodState {
    const fn begin(&mut self) -> Option<u64> {
        let Self::Requested(latest) = self else {
            return None;
        };
        *latest = latest.wrapping_add(1);
        Some(*latest)
    }

    fn mark_unsupported(&mut self, request_generation: u64) {
        if *self == Self::Requested(request_generation) {
            *self = Self::Unsupported;
        }
    }
}

impl AcpClient {
    pub(crate) async fn goose_request(
        &self,
        method: &'static str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, AcpError> {
        let Some(request_generation) = self
            .method_states()
            .entry(method)
            .or_insert(MethodState::Requested(0))
            .begin()
        else {
            return Err(AcpError::Unsupported {
                feature: Feature::of_method(method),
                method: method.to_string(),
                reason: None,
            });
        };

        match self.request_with_timeout(method, params, timeout).await {
            Err(AcpError::Rpc {
                code: -32601, data, ..
            }) => {
                if let Some(state) = self.method_states().get_mut(method) {
                    state.mark_unsupported(request_generation);
                }
                Err(AcpError::Unsupported {
                    feature: Feature::of_method(method),
                    method: method.to_string(),
                    reason: string_data(data.as_ref()).map(str::to_string),
                })
            }
            other => other,
        }
    }

    fn method_states(&self) -> MutexGuard<'_, HashMap<&'static str, MethodState>> {
        self.methods.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

//! The iOS renderer needs a scene delegate. Android needs Wry 0.53's activity callbacks.

#[cfg(not(target_os = "ios"))]
pub use legacy::*;
#[cfg(target_os = "ios")]
pub use scenes::*;

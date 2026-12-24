//! The stylesheet, assembled at compile time.
//!
//! Embedded so the phone needs no external stylesheet.
//!
//! It is a `concat!` rather than one file because `assets/shared.css` is one
//! file five branches would all be appending to at once. A feature that needs
//! rules of its own brings `assets/features/<feature>.css` and replaces its
//! own placeholder line below; nothing else in this list moves. The directory
//! is part of the contract: `docs/audit.js` links `shared.css` plus everything
//! in `assets/features/`, so a stylesheet parked anywhere else audits as
//! markup with no rules against it. `assets/platform/` is the one exception,
//! and it is one on purpose — see [`PLATFORM`].

/// Every stylesheet in the app, in cascade order. `shared.css` is the design
/// system — tokens, chrome, the shared components — so it comes first and
/// everything after it is a feature's own additions.
pub(crate) const STYLES: &str = concat!(
    include_str!("../assets/shared.css"),
    include_str!("../assets/features/recipes.css"),
    include_str!("../assets/features/skills.css"),
    include_str!("../assets/features/scheduler.css"),
    include_str!("../assets/features/extensions.css"),
    // session history (PR 7): the search box above the chats list, and the
    // rename sheet's field
    include_str!("../assets/features/session-history.css"),
);

/// `assets/shared.css` ALONE, which [`STYLES`] is not — that is this sheet
/// plus the five in `assets/features/`.
#[cfg(test)]
pub(crate) const SHARED: &str = include_str!("../assets/shared.css");

/// `css` with every `/* ... */` taken out.
///
/// Ignore braces and selectors quoted in stylesheet comments.
#[cfg(test)]
pub(crate) fn without_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(open) = rest.find("/*") {
        out.push_str(rest.get(..open).unwrap_or_default());
        let after = rest.get(open + 2..).unwrap_or_default();
        rest = after
            .find("*/")
            .and_then(|close| after.get(close + 2..))
            .unwrap_or_default();
    }
    out.push_str(rest);
    out
}

/// The platform-conditional sheet, emitted after [`STYLES`]. One per
/// platform that has one, and never more than one in a binary.
#[cfg(target_os = "ios")]
pub(crate) const PLATFORM: &str = include_str!("../assets/platform/ios.css");

#[cfg(not(target_os = "ios"))]
pub(crate) const PLATFORM: &str = "";

#[cfg(test)]
mod tests;

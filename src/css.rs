pub(crate) const STYLES: &str = concat!(
    include_str!("../assets/shared.css"),
    include_str!("../assets/features/recipes.css"),
    include_str!("../assets/features/skills.css"),
    include_str!("../assets/features/scheduler.css"),
    include_str!("../assets/features/extensions.css"),
    include_str!("../assets/features/session-history.css"),
);

#[cfg(test)]
pub(crate) const SHARED: &str = include_str!("../assets/shared.css");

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

#[cfg(target_os = "ios")]
pub(crate) const PLATFORM: &str = include_str!("../assets/platform/ios.css");

#[cfg(not(target_os = "ios"))]
pub(crate) const PLATFORM: &str = "";

#[cfg(test)]
mod tests;

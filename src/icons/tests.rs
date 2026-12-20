use super::{path_for, Icon, STROKE};
use dioxus::prelude::*;

/// Every arm of the parent module's icon table, read out of the source rather than
/// repeated here.
///
/// A second copy of the list is a list that goes stale, and the question
/// below is "is every arm in the table reachable" — which only the table
/// can answer. An arm is a line whose first non-space character is a quote
/// and whose name is followed by `=>`, which is how all 43 are written.
fn arms() -> Vec<String> {
    include_str!("../icons.rs")
        .lines()
        .filter_map(|line| {
            let (name, tail) = line.trim_start().strip_prefix('"')?.split_once('"')?;
            tail.trim_start().starts_with("=>").then(|| name.to_owned())
        })
        .collect()
}

/// The parse above is a guess about Rust source, so it is checked before
/// anything is concluded from it: a scan that matched nothing would make
/// every assertion in this module vacuously true, which is the failure
/// mode a source-reading test exists to avoid rather than to have.
#[test]
fn every_arm_in_the_table_resolves_to_a_path() {
    let arms = arms();
    assert!(
        arms.len() > 40,
        "parsed only {} arms out of this file's table",
        arms.len()
    );
    for name in &arms {
        let d = path_for(name).unwrap_or_default();
        assert!(!d.is_empty(), "{name} resolves to nothing");
        // Every glyph is one stroked path, so it opens with a move.
        assert!(
            d.starts_with(['M', 'm']),
            "{name} does not begin with a move: {d}"
        );
    }
    assert!(path_for("no-such-icon").is_none());
}

/// The whole of [`STROKE`]'s argument, as arithmetic rather than as prose:
/// 1.5 on the mockups' 16-unit grid is 0.09375 of ink per pixel of box —
/// the median of all 118 stroked `<svg>` in E-options — and the same
/// weight on this file's 24-unit grid is 2.25. The band assertion is the
/// guard against the two values this issue rejects: 2.55 and above is
/// heavier than anything the mockups draw, 2.10 and below is their floor.
#[test]
fn the_stroke_is_the_mockups_median_weight_rescaled_to_this_grid() {
    let stroke: f64 = STROKE.parse().unwrap_or_default();
    let ink_per_px = stroke / 24.0;
    assert!(
        (ink_per_px - 1.5 / 16.0).abs() < 1e-12,
        "{STROKE} on a 24 grid is {ink_per_px} of ink per px, not the mockups' {}",
        1.5 / 16.0
    );
    assert!(ink_per_px > 1.4 / 16.0, "lighter than the mockups' floor");
    assert!(ink_per_px < 1.7 / 16.0, "heavier than the mockups' ceiling");
}

/// The constant reaching the markup is the entire change, and it is the
/// half no gate in this repo can see: `docs/audit.js` walks pointer-target
/// geometry and composited contrast, and a stroke width moves neither.
#[test]
fn the_component_draws_that_stroke_on_a_24_unit_box() {
    let html = crate::testkit::render(|| rsx! { Icon { name: "gear".to_string() } });
    assert!(html.contains(r#"stroke-width="2.25""#), "{html}");
    assert!(html.contains(r#"viewBox="0 0 24 24""#), "{html}");
}

/// A name with no path renders nothing at all, rather than an empty 1em
/// box that would take a row's icon gutter and draw no glyph in it.
#[test]
fn an_unknown_name_renders_no_box() {
    let html = crate::testkit::render(|| rsx! { Icon { name: "no-such-icon".to_string() } });
    assert!(!html.contains("<svg"), "{html}");
}

use super::{path_for, Icon, STROKE};
use dioxus::prelude::*;

use crate::selfscan::{groups, literal, writer_sources_cached};
use crate::views::{chat::tool_icon, session_settings::mode_icon, sessions::session_icon};
use goose_acp_client::SessionKind;
use proc_macro2::TokenTree;
use std::collections::BTreeSet;

fn literal_icon(token: Option<&TokenTree>, names: &mut BTreeSet<String>) {
    if let Some(name) = token.and_then(literal).filter(|s| !s.contains(['{', '}'])) {
        names.insert(name);
    }
}

fn collect_literal_icons(source: &str, names: &mut BTreeSet<String>) {
    let stream = source.parse();
    assert!(stream.is_ok(), "invalid Rust tokens in a phone view");
    groups(stream.unwrap_or_default(), &mut |tokens| {
        for (index, token) in tokens.iter().enumerate() {
            let TokenTree::Ident(key) = token else {
                continue;
            };
            let rest = &tokens[index + 1..];
            if key == "icon"
                && matches!(rest.first(), Some(TokenTree::Punct(p)) if p.as_char() == ':')
            {
                literal_icon(rest.get(1), names);
            }
            if key == "Icon" {
                if let Some(TokenTree::Group(props)) = rest.first() {
                    let fields: Vec<_> = props.stream().into_iter().collect();
                    for field in fields.windows(3) {
                        if matches!(&field[0], TokenTree::Ident(k) if k == "name") {
                            literal_icon(field.get(2), names);
                        }
                    }
                }
            }
            if key == "RowFace" && matches!(rest.get(2), Some(TokenTree::Ident(f)) if f == "plain")
            {
                if let Some(TokenTree::Group(args)) = rest.get(3) {
                    literal_icon(args.stream().into_iter().nth(2).as_ref(), names);
                }
            }
        }
    });
}

#[test]
fn every_rendered_icon_resolves() {
    let mut names = BTreeSet::new();
    for source in writer_sources_cached().values() {
        if source.contains("Icon") || source.contains("icon:") || source.contains("RowFace") {
            collect_literal_icons(source, &mut names);
        }
    }
    assert!(
        names.contains("menu") && names.contains("pencil"),
        "missing phone icon call sites"
    );
    names.extend(
        [
            "execute", "read", "edit", "delete", "move", "search", "fetch", "think", "unknown",
        ]
        .map(|kind| tool_icon(kind).to_owned()),
    );
    names.extend(
        ["plan", "chat", "approve", "build", "explore", "auto"]
            .map(|mode| mode_icon(mode).to_owned()),
    );
    names.extend(SessionKind::ALL.map(|kind| session_icon(Some(kind)).to_owned()));
    names.insert(session_icon(None).to_owned());

    for name in names {
        let path = path_for(&name).unwrap_or_default();
        assert!(
            path.starts_with(['M', 'm']),
            "missing drawing for phone icon {name}"
        );
        let mut dom = VirtualDom::new_with_props(Icon, super::IconProps { name: name.clone() });
        dom.rebuild_in_place();
        assert!(
            dioxus_ssr::render(&dom).contains(&format!("d=\"{path}\"")),
            "phone icon {name} did not render its path"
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

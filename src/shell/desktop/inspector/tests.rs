use super::{
    code_facts, context_meter, diff_bars, extension_chips, plane_facts, session_facts,
    tool_timeline, touched_files, Chord, Inspector, CHORDS,
};
use crate::nav::Plane;
use crate::state::{ChatItem, ConnState};
use dioxus::prelude::*;

/// THE LEGEND MAY NOT PROMISE A CHORD NOTHING BINDS.
///
/// This is the panel's honesty check and the one a reader catches you out
/// on fastest, because they press it. The mockups' legends list ten
/// shortcuts — ⌘N, ⌘⇧K, ⌘1/⌘2, ⌘K, ⌘⇧N, ⌘D, ⌘⇧P, J/K, V, ⌘↵ — and this
/// shell listens for four.
///
/// Held BOTH ways, which is what makes it more than a spelling test: every
/// row of the legend must name a chord some script matches, and the number
/// of keydown listeners in the shell must equal the number of rows. Add a
/// row without a listener and the first half fails; bind a chord without
/// listing it and the second does.
///
/// REPRODUCED: delete `INSP_KEY`'s listener and the count drops to 3 while
/// `CHORDS` still has 4 — fails. Add a fifth `Chord` — fails. Put both
/// back and it is green.
#[test]
fn the_legend_promises_only_chords_the_shell_binds() {
    let shell = crate::selfscan::code_of("src/shell/desktop/mod.rs", include_str!("../mod.rs"));
    let listeners = shell.matches("addEventListener('keydown'").count();
    assert_eq!(
        listeners,
        CHORDS.len(),
        "the shell binds {listeners} keydown listeners and the inspector's \
         legend lists {} chords. A legend row with nothing behind it is \
         worse than a wrong number, because the reader presses it",
        CHORDS.len()
    );

    // And each row names a key some script actually tests for. The scripts
    // match on the CHARACTER, so the last character of the chord is the
    // one to look for — 'esc' is the exception and matches by name.
    for Chord { keys, what } in CHORDS {
        // The scripts match on the CHARACTER, so the last character of
        // the chord is the one to look for. Lowercased, because
        // `REFRESH_KEY` compares `e.key.toLowerCase()` — a chord's glyph
        // is upper case and the key it is is not. Escape is the one that
        // matches by name rather than by character.
        let needle = match keys {
            "esc" => "Escape".to_owned(),
            other => format!(
                "'{}'",
                other
                    .chars()
                    .next_back()
                    .unwrap_or('?')
                    .to_lowercase()
                    .collect::<String>()
            ),
        };
        assert!(
            shell.contains(&needle),
            "the legend offers `{keys}` for \"{what}\" and no script in the \
             shell tests for {needle}"
        );
    }
}

/// THE TWO THE BAND ALSO DRAWS ARE THE TWO THIS LEGEND LISTS. #138.
///
/// `NAV_CHORD` and `INSP_CHORD` are indices into [`CHORDS`], so a reorder
/// of that array — adding a fifth chord at the top, say — would silently
/// relabel both keycaps in the window's bar. Nothing else in the repo can
/// see that: the band's markup would still be valid, the capture store
/// would still hold the class, and `docs/audit.js` would measure a chip
/// whose text is a chord that does something else.
///
/// REPRODUCED: swap the first two rows of `CHORDS` and both assertions
/// fail at once.
#[test]
fn the_panel_chords_are_the_two_this_legend_lists() {
    assert!(
        super::NAV_CHORD.what.contains("sidebar"),
        "`NAV_CHORD` is now \"{}\", so the band's left keycap names \
         something other than the panel beside it",
        super::NAV_CHORD.what
    );
    assert!(
        super::INSP_CHORD.what.contains("inspector"),
        "`INSP_CHORD` is now \"{}\", so the band's right keycap names \
         something other than the panel beside it",
        super::INSP_CHORD.what
    );
    assert_ne!(
        super::NAV_CHORD.keys,
        super::INSP_CHORD.keys,
        "both keycaps in the band now read the same chord"
    );
}

/// THE ONE METER WITH A SOURCE, and a zero limit is not one.
///
/// `Usage` is `(tokens used, context limit)` — the fact this shell's own
/// comments got wrong twice — so the mockups' `Context 83k / 1M · 8%` is
/// honest. A `contextLimit` of 0 is a server that did not answer, not a
/// window with no room in it, and `views::chat::crowding` guards the same
/// way for the same reason.
///
/// REPRODUCED: drop the `limit == 0` return and the second half fails.
#[test]
fn the_context_meter_reads_the_window_and_refuses_a_zero() {
    let meter = crate::testkit::with_ctx(
        |ctx| {
            let mut usage = ctx.usage;
            usage.set(Some((83_000, 1_000_000)));
        },
        context_meter,
    );
    assert!(
        meter.is_some(),
        "a usage update arrived, so there is a meter"
    );
    let meter = meter.unwrap_or_else(|| super::Meter {
        label: "Context",
        value: String::new(),
        pct: 0,
        warn: false,
    });
    assert_eq!(meter.pct, 8, "83k of 1M is 8%");
    assert!(meter.value.contains("83k"), "{}", meter.value);
    assert!(meter.value.contains("1.0M"), "{}", meter.value);
    assert!(!meter.warn, "8% is not crowding");

    let none = crate::testkit::with_ctx(
        |ctx| {
            let mut usage = ctx.usage;
            usage.set(Some((0, 0)));
        },
        context_meter,
    );
    assert!(
        none.is_none(),
        "a zero limit was rendered as a window with no room in it"
    );
}

/// Past the point `crowding` speaks up, the meter says so.
#[test]
fn a_crowded_window_is_marked_as_one() {
    let meter = crate::testkit::with_ctx(
        |ctx| {
            let mut usage = ctx.usage;
            usage.set(Some((900_000, 1_000_000)));
        },
        context_meter,
    );
    let meter = meter.expect("a usage update arrived");
    assert_eq!(meter.pct, 90);
    assert!(
        meter.warn,
        "90% of the window is past the point `views::chat::crowding` \
         already treats as worth telling the reader about, and the two \
         must not disagree"
    );
}

/// The server block says where it is talking to, and nothing it cannot
/// know. The mockup's other two rows — a round-trip percentile and a
/// tailnet ACL pair — have no source at all.
#[test]
fn the_server_block_says_only_what_this_client_knows() {
    let facts = crate::testkit::with_ctx(
        |ctx| {
            let mut settings = ctx.settings;
            settings.write().server_url = "https://tail-mini.ts.net:3285/acp".to_owned();
            let mut conn = ctx.conn;
            conn.set(ConnState::Connected {
                agent: "goose 1.47.0".to_owned(),
            });
        },
        |ctx| plane_facts(ctx, Plane::Chat),
    );
    let by = |k: &str| {
        facts
            .iter()
            .find(|f| f.key == k)
            .map(|f| f.value.clone())
            .unwrap_or_default()
    };
    assert_eq!(by("host"), "tail-mini.ts.net:3285", "scheme and path kept");
    assert_eq!(by("agent"), "goose 1.47.0");
    assert!(!by("transport").is_empty());
    for fact in &facts {
        assert!(
            !fact.value.contains("ms") && !fact.value.contains('$'),
            "a row is quoting a latency or a price, neither of which any \
             server here reports: {} = {}",
            fact.key,
            fact.value
        );
    }
}

/// A disconnected client names no agent — it has not been told one. The
/// URL is set, so the block exists and the absence is the agent row's.
#[test]
fn an_unopened_socket_names_no_agent() {
    let facts = crate::testkit::with_ctx(
        |ctx| {
            let mut settings = ctx.settings;
            settings.write().server_url = "https://tail-mini.ts.net:3285/acp".to_owned();
        },
        |ctx| plane_facts(ctx, Plane::Chat),
    );
    assert!(!facts.is_empty(), "a URL was set, so there is a block");
    assert!(
        facts.iter().all(|f| f.key != "agent"),
        "an agent was named over a socket nobody has opened"
    );
}

/// THE CODE HALF SAYS WHERE IT IS TALKING TO, on every screen it has.
///
/// It said nothing anywhere: `facts` was `Plane::Code => Vec::new()`, so
/// the code endpoint appeared in no part of the window, and the Code home
/// was 344px of "Nothing to inspect yet. Connect, then open something."
/// shown to a reader who was connected. The chat half prints `host` on
/// every screen it has.
///
/// Held against the OTHER plane's settings as well, because the failure
/// this replaces is a column confidently describing the wrong wire —
/// `mod.rs::conn_of` exists for the same reason, and this calls it.
///
/// REPRODUCED: point the `Code` arm of either `match` in `plane_facts` at
/// the chat settings and the host assertion fails naming the goose host.
#[test]
fn the_code_half_says_where_it_is_talking_to() {
    let facts = crate::testkit::with_ctx(
        |ctx| {
            let mut settings = ctx.settings;
            let mut write = settings.write();
            write.server_url = "https://goose.ts.net:3285/acp".to_owned();
            write.code_server_url = "https://code.ts.net:4399".to_owned();
            drop(write);
            let mut conn = ctx.code_conn;
            conn.set(ConnState::Connected {
                agent: "code agents (2 active)".to_owned(),
            });
        },
        |ctx| plane_facts(ctx, Plane::Code),
    );
    let by = |k: &str| {
        facts
            .iter()
            .find(|f| f.key == k)
            .map(|f| f.value.clone())
            .unwrap_or_default()
    };
    assert_eq!(by("host"), "code.ts.net:4399", "the code half named");
    assert_eq!(by("agent"), "code agents (2 active)");
    assert_eq!(by("transport"), "REST + SSE over HTTP");
    for fact in &facts {
        assert!(
            !fact.value.contains("queue")
                && !fact.value.contains("runners")
                && !fact.value.contains("image"),
            "a row is quoting the mockup's queue depth, runner count or \
             container image, none of which the manager reports: {} = {}",
            fact.key,
            fact.value
        );
    }
}

/// THE CODE HOME IS NO LONGER ONE GREY SENTENCE, rendered.
///
/// `desktop-code-list` in `docs/gallery-states.json` is the whole of what
/// this column used to be on that screen: `<p class="insp-empty">Nothing to
/// inspect yet. Connect, then open something.</p>`, shown to a reader who
/// is connected, in 344px.
#[test]
fn the_code_home_names_its_endpoint_instead_of_telling_you_to_connect() {
    let html = crate::testkit::render_settled(
        |ctx| {
            let mut settings = ctx.settings;
            settings.write().code_server_url = "https://code.ts.net:4399".to_owned();
            let mut conn = ctx.code_conn;
            conn.set(ConnState::Connected {
                agent: "code agents (2 active)".to_owned(),
            });
        },
        || rsx! { Inspector { plane: Plane::Code, on_subject: false } },
    );
    assert!(
        !html.contains("insp-empty"),
        "a connected reader is still being told to connect: {html}"
    );
    assert!(html.contains("code agents"), "{html}");
    assert!(html.contains("code.ts.net:4399"), "{html}");
    assert!(
        !html.contains("goose server"),
        "the code half is flying the other wire's heading: {html}"
    );
}

/// NO URL, NO BLOCK — which is what keeps the empty state reachable.
///
/// The transport row exists to say what the host row means, so on its own
/// it is a heading over a sentence about a server nobody has named. Drop
/// this guard and `insp-empty` becomes unreachable on both planes and the
/// rule styling it becomes dead.
#[test]
fn an_unconfigured_half_gets_no_block_at_all() {
    for plane in [Plane::Chat, Plane::Code] {
        let facts = crate::testkit::with_ctx(|_| {}, |ctx| plane_facts(ctx, plane));
        assert!(facts.is_empty(), "{plane:?}: {facts:?}");
    }
}

/// The session block is the server's OWN option list, all of it — not the
/// mockup's hardcoded primary/fallback pair. goose sends no `fallback` and
/// a server that grows a fourth option gets a row for free.
#[test]
fn the_session_block_is_whatever_the_server_offers() {
    let facts = crate::testkit::with_ctx(
        |ctx| {
            let mut opts = ctx.config_options;
            opts.set(vec![
                option("model", "Model", "opus", "Claude Opus 5"),
                option("mode", "Mode", "auto", "Auto"),
            ]);
        },
        session_facts,
    );
    assert_eq!(facts.len(), 2);
    assert_eq!(facts[0].key, "Model");
    assert_eq!(facts[0].value, "Claude Opus 5");
    assert!(facts[0].accent, "the model is the block's subject");
    assert!(!facts[1].accent, "and it is the only one");
}

/// An option the server sent no current value for is not a row: a key with
/// nothing after it is a slot pretending to be a fact.
#[test]
fn an_option_with_no_answer_is_not_a_row() {
    let facts = crate::testkit::with_ctx(
        |ctx| {
            let mut opts = ctx.config_options;
            opts.set(vec![serde_json::from_value(serde_json::json!({
                "id": "model", "name": "Model", "options": [],
            }))
            .expect("a config option this test wrote")]);
        },
        session_facts,
    );
    assert!(facts.is_empty(), "{facts:?}");
}

/// With no code chat open the working-tree block is absent rather than a
/// heading over nothing.
#[test]
fn no_open_tree_means_no_tree_block() {
    let facts = crate::testkit::with_ctx(|_| {}, code_facts);
    assert!(facts.is_empty());
}

/// "2 of 5 viewed" is real on both halves: the count is the files, and
/// "viewed" is the fingerprint comparison the review screen itself uses to
/// decide whether a file is still read after the agent changed it again.
///
/// REPRODUCED: compare `seen` against anything but `fingerprint` — against
/// `Some(_)`, say — and the stale row counts as viewed and this fails.
#[test]
fn a_file_is_viewed_only_while_its_fingerprint_still_matches() {
    let (files, seen) = crate::testkit::with_ctx(
        |ctx| {
            let mut diff = ctx.code_diff;
            // a.rs was read at the fingerprint it still has; b.rs was read
            // and then changed underneath the reader.
            let view = [("src/a.rs", 7_u64), ("src/b.rs", 4)]
                .into_iter()
                .map(|(path, seen)| {
                    (
                        path.to_owned(),
                        crate::code::FileView {
                            reviewed_fingerprint: Some(seen),
                            ..crate::code::FileView::default()
                        },
                    )
                })
                .collect();
            diff.set(crate::code::DiffState {
                status: crate::code::DiffStatus::Ready,
                last_good: Some(vec![
                    diff_file("src/a.rs", 12, 3, 7),
                    diff_file("src/b.rs", 1, 0, 9),
                ]),
                view,
            });
        },
        touched_files,
    );
    assert_eq!(files.len(), 2);
    assert_eq!(
        seen, 1,
        "the file that changed after it was read still counted"
    );
    assert_eq!(files[0].added, 12);
    assert_eq!(files[0].removed, 3);
}

/// THE PROPORTION BAR IS A SPLIT AND NEVER A SCALE.
///
/// Five blocks, all of them spent on the additions/deletions ratio, so the
/// bar states nothing about how big the change is — "big" is a threshold in
/// lines that neither wire sends, and this shell does not invent one. The
/// empty rung therefore means exactly one thing, and the last case is it.
///
/// REPRODUCED: make the bar a magnitude — light `min(5, total / 4)` blocks
/// — and the first and last rows collide, because +1/−0 and +200/−0 stop
/// being the same picture.
#[test]
fn the_proportion_bar_is_a_split_and_never_a_scale() {
    for (added, removed, want) in [
        (1_u32, 0_u32, ["add", "add", "add", "add", "add"]),
        (200, 0, ["add", "add", "add", "add", "add"]),
        (12, 3, ["add", "add", "add", "add", "del"]),
        (0, 7, ["del", "del", "del", "del", "del"]),
        (1, 1, ["add", "add", "add", "del", "del"]),
    ] {
        assert_eq!(
            diff_bars(added, removed),
            want,
            "+{added} \u{2212}{removed}"
        );
    }
}

/// Both ends are pinned, so the one thing that made a file interesting is
/// not rounded away: a single deletion among two hundred additions keeps a
/// red block, and a single addition among two hundred deletions a green.
#[test]
fn a_lone_count_is_never_rounded_off_the_bar() {
    let bars = diff_bars(200, 1);
    assert_eq!(bars[4], "del", "{bars:?}");
    assert_eq!(bars[0], "add", "{bars:?}");
    let bars = diff_bars(1, 200);
    assert_eq!(bars[0], "add", "{bars:?}");
    assert_eq!(bars[4], "del", "{bars:?}");
}

/// A FILE WITH NO LINE CHANGES LIGHTS NOTHING, which is the empty rung's
/// one real meaning — a rename, or a mode change. Without this the ratio
/// divides by zero.
#[test]
fn a_file_with_no_line_changes_lights_no_block() {
    assert_eq!(diff_bars(0, 0), ["", "", "", "", ""]);
}

/// THE THREE SHAPES THE SHEET WAS WRITTEN FOR, RENDERED.
///
/// `.insp-chip > i`, `.insp-file-tick`'s glyph rules and the bar blocks
/// were all styled before anything drew them, which no gate in this repo
/// can see: `docs/audit.js` measures the elements it is given, and an
/// element that is never emitted is never given to it. This asks the
/// markup instead.
///
/// REPRODUCED: drop the `i {}` from the chip, the `"\u{2713}"` from the
/// tick or the bar loop from the count cell, and one of the three
/// assertions names it.
#[test]
fn the_column_draws_the_shapes_its_own_sheet_styles() {
    let html = crate::testkit::render_settled(
        |ctx| {
            let mut list = ctx.extensions.list;
            list.write().items = vec![extension("developer", true)];
        },
        || rsx! { Inspector { plane: Plane::Chat, on_subject: true } },
    );
    assert!(
        html.contains("<span class=\"insp-chip\"><i></i>developer</span>"),
        "the extension chip has no status dot, so its 7px/9px padding \
         leaves the label off-centre and on/off is text colour alone: {html}"
    );

    let html = crate::testkit::render_settled(
        |ctx| {
            let mut diff = ctx.code_diff;
            diff.set(crate::code::DiffState {
                status: crate::code::DiffStatus::Ready,
                last_good: Some(vec![diff_file("src/a.rs", 12, 3, 7)]),
                ..crate::code::DiffState::default()
            });
        },
        || rsx! { Inspector { plane: Plane::Code, on_subject: true } },
    );
    assert!(
        html.contains('\u{2713}'),
        "the viewed tick is a filled box with no check in it, and the \
         `color`/`font-size`/centring rules written for the glyph do \
         nothing: {html}"
    );
    assert_eq!(
        html.matches("<i class=").count(),
        5,
        "the file row's proportion bar is not five blocks: {html}"
    );
}

/// The timeline is capped and reads oldest-first, so the newest call is at
/// the bottom where the eye already is.
#[test]
fn the_timeline_is_capped_and_ends_with_the_newest() {
    let steps = crate::testkit::with_ctx(
        |ctx| {
            let mut chat = ctx.chat;
            chat.write().items = (0..12)
                .map(|n| ChatItem::Tool {
                    id: format!("t{n}"),
                    title: format!("tool {n}"),
                    kind: "execute".to_owned(),
                    status: "completed".to_owned(),
                    output: String::new(),
                    contents: Vec::new(),
                })
                .collect();
        },
        |ctx| tool_timeline(ctx, 4),
    );
    let names: Vec<&str> = steps.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["tool 8", "tool 9", "tool 10", "tool 11"]);
}

/// A running call is marked live, so the block says what is happening now
/// rather than only what happened.
#[test]
fn a_call_still_running_is_marked_as_one() {
    let steps = crate::testkit::with_ctx(
        |ctx| {
            let mut chat = ctx.chat;
            chat.write().items = vec![ChatItem::Tool {
                id: "t".to_owned(),
                title: "cargo test".to_owned(),
                kind: "execute".to_owned(),
                status: "in_progress".to_owned(),
                output: String::new(),
                contents: Vec::new(),
            }];
        },
        |ctx| tool_timeline(ctx, 8),
    );
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].dot, "live");
}

/// Extensions are chips with a state, because "loaded" and "on" are not
/// the same thing and the composer's own count says so too.
#[test]
fn the_extension_chips_carry_whether_each_is_on() {
    let chips = crate::testkit::with_ctx(
        |ctx| {
            let mut list = ctx.extensions.list;
            list.write().items = vec![extension("developer", true), extension("todoist", false)];
        },
        extension_chips,
    );
    assert_eq!(chips.len(), 2);
    assert!(chips[0].on);
    assert!(!chips[1].on);
}

/// THE COLUMN INVENTS NOTHING, rendered.
///
/// The unit tests above hold each source; this holds the thing a reader
/// sees. Every category on the never-fake register at once, against a
/// context with a connection and a session — the state in which the panel
/// has the most to say and so the most room to say something it cannot
/// know.
#[test]
fn the_inspector_paints_no_figure_it_has_no_source_for() {
    let html = crate::testkit::render_settled(
        |ctx| {
            let mut conn = ctx.conn;
            conn.set(ConnState::Connected {
                agent: "goose 1.47.0".to_owned(),
            });
            let mut usage = ctx.usage;
            usage.set(Some((83_000, 1_000_000)));
        },
        || rsx! { Inspector { plane: Plane::Chat, on_subject: true } },
    );
    assert!(html.contains("insp-scroll"), "the column did not render");
    for forbidden in ["$", " ms", "p50", "p99", "warm", "uptime", "queue"] {
        assert!(
            !html.contains(forbidden),
            "the inspector printed {forbidden:?}, which no server on either \
             wire reports — the mockups' panel is where nearly every \
             invented number in the design lives, and this is the check \
             that keeps them out"
        );
    }
}

/// THE METER BELONGS TO A CONVERSATION, so on the half's home screen there
/// is none — and this is the render nobody did.
///
/// Every test that touched the meter before this one either called
/// `context_meter` directly or rendered the column with `on_subject: true`,
/// so the one arrangement the defect lived in was never built: chat plane,
/// no subject, `ctx.usage` holding the conversation you walked out of. The
/// capture cannot see it either — `desktop-chats` in
/// `docs/gallery-states.json` carries no `.insp-meter` at all, because that
/// process reached the home screen without a `usage_update` ever arriving.
///
/// Both halves, because suppressing the bar is only half the claim: the
/// same seed on an open conversation must still paint it, or the fix is a
/// meter nobody ever sees.
///
/// REPRODUCED: drop `on_subject &&` from the `meter` binding and the first
/// assertion fails with `insp-meter` in the markup of a home screen.
#[test]
fn the_context_meter_is_absent_on_a_screen_with_no_conversation_on_it() {
    let seed: fn(&crate::state::AppCtx) = |ctx| {
        let mut usage = ctx.usage;
        usage.set(Some((23_000, 1_000_000)));
    };
    let home = crate::testkit::render_settled(seed, || {
        rsx! { Inspector { plane: Plane::Chat, on_subject: false } }
    });
    assert!(
        !home.contains("insp-meter"),
        "the chat home is drawing a context bar for the conversation the \
         reader left, and `pump` goes on moving it while that turn streams: \
         {home}"
    );

    let open = crate::testkit::render_settled(seed, || {
        rsx! { Inspector { plane: Plane::Chat, on_subject: true } }
    });
    assert!(
        open.contains("insp-meter"),
        "the meter is gone from the screen it is FOR, so the guard is \
         suppression rather than scoping: {open}"
    );
}

/// With nothing connected and nothing open the column says so, rather than
/// rendering a stack of empty headings.
#[test]
fn an_empty_inspector_says_it_is_empty() {
    let html =
        crate::testkit::render(|| rsx! { Inspector { plane: Plane::Code, on_subject: false } });
    assert!(html.contains("insp-empty"), "{html}");
}

/// Built through serde for `home::tests::recipe`'s reason: these DTOs gain
/// fields as the protocol does.
fn option(id: &str, name: &str, value: &str, label: &str) -> goose_acp_client::ConfigOption {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "name": name,
        "currentValue": value,
        "options": [{ "value": value, "name": label }],
    }))
    .expect("a config option this test wrote")
}

/// `home::tests::extension`'s shape, with the flag as a parameter.
fn extension(name: &str, enabled: bool) -> goose_acp_client::GooseExtensionEntry {
    goose_acp_client::GooseExtensionEntry {
        extension: goose_acp_client::GooseExtension::mcp(
            goose_acp_client::McpServer::Stdio(goose_acp_client::StdioMcpServer::new(
                name,
                "uvx",
                Vec::new(),
            )),
            Vec::new(),
            "test",
            Vec::new(),
        ),
        enabled,
        config_key: Some(name.to_owned()),
        extra: serde_json::Map::new(),
    }
}

fn diff_file(path: &str, added: u32, removed: u32, fingerprint: u64) -> crate::code::DiffFile {
    crate::code::DiffFile {
        info: opencode_client::FileDiff {
            file: path.to_owned(),
            additions: added,
            deletions: removed,
            ..opencode_client::FileDiff::default()
        },
        fingerprint,
        lines: Vec::new(),
        gaps: Vec::new(),
    }
}

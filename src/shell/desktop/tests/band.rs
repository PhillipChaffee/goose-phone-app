use super::*;

/// THE BAND REPORTS THE HALF IT IS OVER, and it did not.
///
/// `docs/gallery-states.json`'s `desktop-code-list` was captured showing a
/// green dot and "goose-mock 1.47.0" — the CHAT server's agent string —
/// across the top of a pane whose every row comes from the other wire.
/// `views::ConnBadge` reads `ctx.conn` outright, which is right on a phone
/// and wrong in a window with a plane switch in it.
///
/// REPRODUCED: point `conn_of`'s `Code` arm at `(ctx.conn)()` — the state
/// this shipped in — and this fails on the second assertion.
#[test]
fn the_band_reports_the_half_it_is_over() {
    let (chat, code) = crate::testkit::with_ctx(
        |ctx| {
            let mut conn = ctx.conn;
            conn.set(ConnState::Connected {
                agent: "goose 1.47.0".to_owned(),
            });
            // The code gateway is not answering, which is the ordinary
            // case on the desktop until something dials it.
            let mut code = ctx.code_conn;
            code.set(ConnState::Disconnected);
        },
        |ctx| (conn_of(ctx, Plane::Chat), conn_of(ctx, Plane::Code)),
    );
    assert!(
        chat.is_connected(),
        "the chat half's own connection was lost"
    );
    assert!(
        !code.is_connected(),
        "the band reported the chat server's connection over the code \
         plane — a green dot for a socket nobody has opened, which is the \
         worst thing a status indicator can be"
    );
}

/// A COUNT IS ONLY OFFERED BY A HALF THAT ANSWERED.
///
/// `home::standing`'s rule — "saying 12 conversations over a dead socket
/// is the kind of confident wrongness that makes a reader stop trusting
/// the whole screen" — applied to the band and the switch. It matters more
/// here: the code half is not connected until something dials it, and the
/// band is on screen the entire time, so an ungated count paints a
/// confident `0` beside "Code" at every launch.
///
/// REPRODUCED: drop the `is_connected()` gate from either function and the
/// matching assertion fails.
#[test]
fn a_count_is_only_offered_by_a_half_that_answered() {
    fn seeded(ctx: &AppCtx) {
        let mut sessions = ctx.sessions;
        sessions.set(vec![session("s1"), session("s2")]);
    }
    fn seeded_and_up(ctx: &AppCtx) {
        seeded(ctx);
        let mut conn = ctx.conn;
        conn.set(ConnState::Connected {
            agent: "goose".to_owned(),
        });
    }
    let offline = crate::testkit::with_ctx(seeded, |ctx| {
        (
            seg_count(ctx, Plane::Chat),
            band_after(ctx, Plane::Chat),
            standing_line(ctx, Plane::Chat),
        )
    });
    assert_eq!(offline.0, None, "a count over a socket nobody opened");
    assert_eq!(offline.1, None);
    assert_eq!(offline.2, None);

    let online = crate::testkit::with_ctx(seeded_and_up, |ctx| {
        (
            seg_count(ctx, Plane::Chat),
            band_after(ctx, Plane::Chat),
            standing_line(ctx, Plane::Chat),
        )
    });
    assert_eq!(online.0, Some(2));
    let after = online.1.unwrap_or_default();
    assert!(after.starts_with("2 conversations"), "{after}");
    assert!(
        after.contains("nothing waiting on you"),
        "the band should answer the question rather than leave the clause \
         out when the answer is none: {after}"
    );
    assert_eq!(online.2.as_deref(), Some("2 conversations kept"));
}

/// THE CRUMB NAMES THE THING INSIDE THE THING IT IS IN, and never itself
/// twice.
///
/// Three arms and each is a different shape. An open detail is
/// `parent / leaf`; a home screen is `parent / the half's own word`; a
/// destination's own root is the leaf alone, because "Recipes / Recipes"
/// is a stutter rather than a path. The fourth case is the one this
/// shipped wrong: Settings is reachable as a detail AND is its own
/// destination, so its crumb title and its label are the same string.
///
/// REPRODUCED: write the first arm as an unconditional
/// `parent: Some(dest.label)` — the state this shipped in — and the
/// Settings assertion fails with "Settings / Settings".
#[test]
fn the_crumb_names_the_thing_inside_the_thing_it_is_in() {
    let chats = crate::nav::DESTINATIONS
        .iter()
        .find(|d| d.id == "chats")
        .unwrap_or(&crate::nav::DESTINATIONS[0]);

    let open = crumb_parts(
        chats,
        Plane::Chat,
        false,
        Some(crate::nav::Crumb {
            title: "A conversation".to_owned(),
            subtitle: None,
        }),
    );
    assert_eq!(open.parent, Some("Chats"));
    assert_eq!(open.leaf, "A conversation");

    let home = crumb_parts(chats, Plane::Chat, true, None);
    assert_eq!(home.leaf, "All conversations");
    assert_eq!(
        home.qualifier, None,
        "a home screen's name qualifies itself with nothing — the half's \
         counts are `band_counts`', beside the crumb rather than in it"
    );

    let root = crumb_parts(chats, Plane::Chat, false, None);
    assert_eq!(
        root.parent, None,
        "a destination's own root named itself either side of a slash"
    );
    assert_eq!(root.leaf, "Chats");

    let itself = crumb_parts(
        chats,
        Plane::Chat,
        false,
        Some(crate::nav::Crumb {
            title: "Chats".to_owned(),
            subtitle: None,
        }),
    );
    assert_eq!(
        itself.parent, None,
        "the band read `Chats / Chats`, which is a stutter and not a path"
    );
}

/// A HOME SCREEN'S CRUMB NAMES THE HALF, NOT THE ROW THAT GOT YOU THERE.
///
/// The home arm answered `dest.label`, which is the plane badge's own word
/// one character apart, so the Code band read `CODE  Code / Working trees`
/// — the same word twice, 10px from itself. The detail arm has guarded
/// against precisely this since the `Settings / Settings` stutter and the
/// home arm had no equivalent guard against the badge.
///
/// Held against the badge rather than against a literal, so the day
/// `Plane::label` changes this fails instead of quietly re-creating the
/// repeat it exists to remove.
///
/// REPRODUCED: put `Some(dest.label)` back in the home arm and the second
/// assertion of each pair fails naming the pair.
#[test]
fn a_home_crumb_does_not_repeat_the_plane_badge_beside_it() {
    for plane in Plane::ALL {
        let dest = crate::nav::primary(plane);
        let home = crumb_parts(dest, plane, true, None);
        let parent = home.parent.unwrap_or_default();
        assert!(
            !parent.is_empty(),
            "{plane:?}'s home crumb has no parent at all, so the band shows \
             a leaf with nothing to place it in"
        );
        let badge = plane.label();
        assert!(
            !parent.eq_ignore_ascii_case(badge)
                && !parent.eq_ignore_ascii_case(&format!("{badge}s")),
            "{plane:?}'s home band reads `{badge}  {parent} / {}` — the \
             badge's own word, repeated as the crumb's parent 10px away. \
             The parent names what the half IS (the mockups' \"goose \
             server\" and \"code plane\"); the badge already names which \
             half it is",
            home.leaf
        );
    }
}

/// WITH THE SIDEBAR SHUT, THE HALF'S COUNTS COME BACK INTO THE BAND.
///
/// They otherwise live in two places and shutting the column takes both:
/// `.plane-seg-count` is inside the sidebar, and the band said them on the
/// home screen only. So a chat open behind a collapsed sidebar — the
/// arrangement mockups 30 and 32 are drawn for, and two of the four shell
/// cells `docs/audit.js` walks — said nothing at all about how much the
/// half held or whether any of it was waiting on you.
///
/// AND #286 IS WHY THIS IS A FUNCTION OF ITS OWN. The counts used to share
/// `.chrome-sub` with the open thing's subtitle, arbitrated by a priority;
/// `assets/desktop/55-panes.css` now hides `.chrome-title` on every screen
/// whose pane header names itself, so a count inside that group would have
/// gone off screen in exactly the arrangement above. The subtitle stays
/// behind — it is the pane header's own `.subtitle`, from the same
/// expression — and the counts have `.chrome-sub` to themselves.
///
/// REPRODUCED, both ways: drop the `nav_open` term and the second assertion
/// passes but the fourth fails (the counts never leave the home screen);
/// drop the `on_home` term and the first fails, because the home screen is
/// the one place the sidebar being open does not settle the question.
#[test]
fn a_shut_sidebar_puts_the_halfs_counts_back_in_the_band() {
    fn up(ctx: &AppCtx) {
        let mut conn = ctx.conn;
        conn.set(ConnState::Connected {
            agent: "goose".to_owned(),
        });
        let mut sessions = ctx.sessions;
        sessions.set(vec![session("s1"), session("s2")]);
    }
    let at = |on_home: bool, nav_open: bool| {
        crate::testkit::with_ctx(up, move |ctx| {
            band_counts(ctx, Plane::Chat, on_home, nav_open)
        })
    };

    assert!(
        at(true, true).is_some(),
        "the home screen is the band's own subject and its counts are the \
         qualifier of the name beside them"
    );
    assert!(
        at(false, true).is_none(),
        "with the sidebar OPEN the counts are already on screen in the \
         plane switch, so the band saying them again is one fact in two \
         places three inches apart"
    );
    assert!(
        at(true, false).is_some(),
        "shutting the sidebar took the counts off the home screen, which is \
         the screen they belong to"
    );
    let shut = at(false, false).unwrap_or_default();
    assert!(
        shut.starts_with("2 conversations"),
        "with the sidebar shut and a chat open, the band says nothing about \
         the half — and `.plane-seg-count`, the only other place that says \
         it, is inside the column that just closed: {shut}"
    );

    // AND THE OPEN THING'S OWN SUBTITLE IS NOT IN THE BAND AT ALL, which is
    // the half of #286 that is a deletion rather than a move. It is the
    // string the pane header's `.titlegroup > .subtitle` renders, from this
    // very `nav::Crumb`, so a copy in the band is the duplication the whole
    // change is about. What still reads it is `window_title`.
    let titled = crumb_parts(
        crate::nav::primary(Plane::Chat),
        Plane::Chat,
        false,
        Some(crate::nav::Crumb {
            title: "Nightly digest".to_owned(),
            subtitle: Some("paused".to_owned()),
        }),
    );
    assert_eq!(titled.qualifier.as_deref(), Some("paused"));
    assert_eq!(
        window_title(&titled),
        "Nightly digest \u{2014} paused",
        "the open thing's own qualifier reaches nothing at all: it is out \
         of the band by design and the window's title is the only place \
         left that can carry it"
    );
}

/// THE WINDOW HAS A NAME EVEN WHERE THE BAND NO LONGER SHOWS ONE.
///
/// This is #286's third question answered — with the crumb given back to
/// the pane, a second window, a Mission Control thumbnail and a screenshot
/// of the whole desktop would all have said "Goose" and nothing else,
/// because `src/main.rs` sets that constant at launch and never touches it
/// again. `document::Title` in the band hands this string to the tao
/// window on every render that changes it.
///
/// THE ORDER IS THE CRUMB'S INVERTED, deliberately: a crumb is a path and
/// leads with where you are, a window title is a document name and leads
/// with what it is, because macOS lists it beside every other window on the
/// machine and truncates from the end.
///
/// REPRODUCED: make the tail `crumb.parent.or(qualifier)` instead and the
/// second assertion fails — an open chat would be placed by the nav row it
/// was reached through rather than by the repository and branch it is a
/// tree of.
#[test]
fn the_window_is_named_by_the_crumb_the_band_gave_up() {
    let plain = CrumbParts {
        parent: None,
        leaf: "Settings".to_owned(),
        qualifier: None,
    };
    assert_eq!(
        window_title(&plain),
        "Settings",
        "a name with nothing to place it took a separator and an empty tail"
    );

    let both = CrumbParts {
        parent: Some("Chats"),
        leaf: "Give the sidebar a search box".to_owned(),
        qualifier: Some("goose-phone-app \u{b7} agent/goose-phone-app-7b13".to_owned()),
    };
    assert_eq!(
        window_title(&both),
        "Give the sidebar a search box \u{2014} goose-phone-app \u{b7} agent/goose-phone-app-7b13",
        "the window took the nav row's word over the tree the chat is in, \
         which is the less specific of the two placements"
    );

    let home = crumb_parts(crate::nav::primary(Plane::Code), Plane::Code, true, None);
    assert_eq!(
        window_title(&home),
        "Working trees \u{2014} code plane",
        "a home screen's window title lost the half it belongs to"
    );
}

/// The two halves say different things, in their own vocabulary.
#[test]
fn each_half_counts_in_its_own_words() {
    let code = crate::testkit::with_ctx(
        |ctx| {
            let mut conn = ctx.code_conn;
            conn.set(ConnState::Connected {
                agent: "opencode".to_owned(),
            });
            let mut chats = ctx.code_chats;
            chats.set(vec![tree("c1", "one"), tree("c2", "two")]);
        },
        |ctx| band_after(ctx, Plane::Code).unwrap_or_default(),
    );
    assert!(code.contains("2 working trees"), "{code}");
    assert!(code.contains("2 repos"), "{code}");
    assert!(
        !code.contains("conversation"),
        "the code half borrowed the chat half's noun: {code}"
    );
}

fn session(id: &str) -> goose_acp_client::SessionInfo {
    goose_acp_client::SessionInfo {
        session_id: id.to_owned(),
        cwd: None,
        title: Some(id.to_owned()),
        updated_at: None,
        meta: None,
    }
}

fn tree(id: &str, repo: &str) -> opencode_client::ChatMeta {
    opencode_client::ChatMeta {
        id: id.to_owned(),
        repo: repo.to_owned(),
        title: id.to_owned(),
        branch: String::new(),
        base: String::new(),
        status: "stopped".to_owned(),
        model: None,
        last_active: 0.0,
        stat: None,
    }
}

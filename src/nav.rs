//! Navigation as data.
//!
//! Adding a destination used to mean editing five separate `match`es in
//! `app.rs` — the route arm, the dump-key arm, the `Destination` variant, the
//! drawer button and the `navigate` arm — every one of them a place two
//! branches touch the same lines. With five features arriving in parallel
//! that is the worst merge surface in the app, so the five `match`es are one
//! table instead: a destination is a row, and adding one is adding a row.
//!
//! The rules the table encodes, both of which predate it:
//!
//!   - Each destination keeps its own back stack, so leaving via the drawer
//!     and coming back lands you where you were.
//!   - A destination is "here" only when its stack is at its root. From a
//!     chat, Chats is somewhere to go *back* to, not where you are.
//!
//! WHICH IS WHY THERE ARE TWO WAYS IN, [`Destination::go`] and
//! [`Destination::go_root`]. The first rule is the drawer's and the second is
//! what a control called "New" means, and they are the same journey for
//! exactly one row — Chats, which shares the Home screen signal with Settings
//! and so has to name its root on the way in whether it wants to or not.
//! Reading that coincidence as a general truth is what left the desktop
//! sidebar's **New code session** button writing `Tab::Code` over `Tab::Code`
//! and re-rendering the conversation the reader was trying to leave (#197).

use dioxus::prelude::*;

use crate::code::CodeScreen;
use crate::state::{AppCtx, Screen, Tab};
use crate::views;

/// What to call the screen the detail column is showing.
///
/// A value rather than an `Element`, and that is the whole reason it exists.
/// Dioxus has no portal, so nothing rendered inside a pane can be moved into
/// the window's own bar — but a `String` travels anywhere. The desktop shell
/// paints this in `.shell-chrome` (`src/shell/desktop/mod.rs`) and
/// `assets/desktop/` takes the same heading back out of the pane below, so
/// there is one title per window rather than one per column.
///
/// The subtitle sits BESIDE the title rather than under it, which is a
/// constraint rather than a taste: `--chrome-h` is 52px measured off a real
/// macOS window, the toggle beside it is a 32px control centred on the traffic
/// lights at y 16, and a two-line group centred on that same 16 would start
/// above the top of the window. One line clears both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Crumb {
    pub title: String,
    /// Where the thing lives, what it is part of — the same string the pane's
    /// own `.subtitle` carries, from the same expression.
    pub subtitle: Option<String>,
}

impl Crumb {
    /// A name and nothing else.
    pub(crate) fn plain(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
        }
    }

    /// A name and where it lives. `None` is the same as [`Crumb::plain`] —
    /// several screens compute a subtitle that is legitimately absent.
    pub(crate) fn detailed(title: impl Into<String>, subtitle: Option<String>) -> Self {
        Self {
            title: title.into(),
            subtitle,
        }
    }
}

/// Whatever a destination has pushed on top of its root: the screen itself,
/// and what to call it.
///
/// ONE function returns both, deliberately. The pair could have been two
/// fields on [`Destination`] — a `detail` and a `detail_title`, each matching
/// the same screen enum — and then the only thing keeping them in step would
/// be whoever edited the row last: the app would render a diff and the window
/// bar would name the chat it came from, with nothing to say so. This is the
/// same argument the `root`/`detail` pair is already built on, one level down.
pub(crate) struct Detail {
    /// Dead on a phone, deliberately. One screen is on a phone at a time and
    /// it names itself in its own header; there is no window bar to hand a
    /// name to, so `Destination::screen` drops this on the floor. The
    /// `expect` is scoped to those two targets rather than blanket-allowed, so
    /// the day the phone does read it the exception fails the build instead of
    /// rotting.
    #[cfg_attr(
        any(target_os = "ios", target_os = "android"),
        expect(
            dead_code,
            reason = "the window bar this names is the desktop shell's alone"
        )
    )]
    pub crumb: Crumb,
    pub view: Element,
}

impl Detail {
    pub(crate) const fn new(crumb: Crumb, view: Element) -> Self {
        Self { crumb, view }
    }
}

/// Where a destination sits in the drawer.
///
/// The groups are about *whose* thing it is: [`Group::Work`] is what you are
/// doing, [`Group::Library`] is what you have saved, [`Group::Server`] is the
/// machine's own configuration. Only the last two carry a header — the first
/// group needs no label, because everything above the first rule is obviously
/// the top of the list.
///
/// THE PHONE'S TAXONOMY, and now only the phone's — the desktop arranges its
/// nav by [`Plane`]. The two are held equal by
/// `the_two_taxonomies_are_one_table` below, and this one is queued for
/// deletion: when the phone adopts the switch, `Group`, `Group::ALL`,
/// `Group::header`, [`Destination::group`] and `shell::render_group` go
/// together.
///
/// **Why the drawer-only items below carry `allow` and not `expect`**, which is
/// a deviation from this repo's policy and is deliberate. They are read by
/// `render_group`, compiled on phones only, and by the tests in this file,
/// which run on the host. So in a desktop build they are dead in the BINARY and
/// live in the TEST binary of the same invocation, and `#[expect]` cannot say
/// that: `cargo clippy --all-targets` builds both, the lint fires in one and
/// not the other, and the half where it does not fire then fails as
/// `unfulfilled_lint_expectation` under `-D warnings`. Measured rather than
/// assumed — `expect` was written first and that is exactly what it did. The
/// policy's reason for preferring `expect` is that an exception which stops
/// being needed should fail the build rather than rot; what answers that here
/// is the deletion above, which takes the attributes with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Work,
    Library,
    Server,
}

impl Group {
    /// Drawer order. Iterated rather than derived so the order is stated in
    /// one place instead of following from where a row happens to sit.
    #[cfg_attr(
        not(any(target_os = "ios", target_os = "android")),
        allow(dead_code, reason = "the phone drawer's alone; see `Group`")
    )]
    pub(crate) const ALL: [Self; 3] = [Self::Work, Self::Library, Self::Server];

    /// The section header, or `None` for the group that does not take one.
    #[cfg_attr(
        not(any(target_os = "ios", target_os = "android")),
        allow(dead_code, reason = "the phone drawer's alone; see `Group`")
    )]
    pub(crate) const fn header(self) -> Option<&'static str> {
        match self {
            Self::Work => None,
            Self::Library => Some("Library"),
            Self::Server => Some("Server"),
        }
    }
}

/// Which half of the app a destination belongs to.
///
/// The desktop splits at the top level into a **Chat** half — goose's own
/// things, where nothing touches a repo — and a **Code** half, which is the
/// `OpenCode` plane and its working trees. The two are completely separate: own
/// list, own library, own vocabulary, no screen that shows both and no
/// abstraction over the pair. That is the decision this enum records, not a
/// limitation of it.
///
/// [`Group`] says the same thing in the shape the PHONE drawer needs, and the
/// two are held equal by `the_two_taxonomies_are_one_table` below for as long
/// as both exist. That test is the point of having both: the phone keeps its
/// flat drawer through this change, and when it adopts the switch `Group` is
/// DELETED rather than reconciled — nothing in the plane taxonomy reads it, so
/// there is no second derivation to redo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Plane {
    Chat,
    Code,
}

impl Plane {
    /// Switch order, left to right. Iterated rather than derived, following
    /// [`Group::ALL`]: the order is stated in one place instead of following
    /// from where a row happens to sit.
    #[cfg_attr(
        any(target_os = "ios", target_os = "android"),
        expect(
            dead_code,
            reason = "the plane taxonomy is the desktop shell's until the phone \
                      adopts the switch, at which point this expectation fails \
                      and takes itself out"
        )
    )]
    pub(crate) const ALL: [Self; 2] = [Self::Chat, Self::Code];

    /// What the segment says. The segment is the ONE control that names a
    /// whole half of the app, so the word is a value here rather than a
    /// literal in the shell — same reason [`Group::header`] is.
    #[cfg_attr(
        any(target_os = "ios", target_os = "android"),
        expect(
            dead_code,
            reason = "the plane taxonomy is the desktop shell's until the phone \
                      adopts the switch, at which point this expectation fails \
                      and takes itself out"
        )
    )]
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Chat => "Chat",
            Self::Code => "Code",
        }
    }

    /// The glyph beside the label, from `src/icons.rs`.
    ///
    /// Deliberately the same two icons the `chats` and `code` destinations
    /// already carry: the segment IS those destinations' plane, and a switch
    /// that used a third pair of glyphs would be naming the same two things
    /// twice in two alphabets.
    ///
    /// Code's is `git-branch` and not `code`, which was `</>` — #130. The
    /// mockups name this half in three places (the segment, the band's badge,
    /// the branch chip) and put the same three-node branch mark on all three,
    /// so which half is open is recognisable without reading; `src/icons.rs`
    /// has drawn exactly that mark since #171. Angle brackets say "source
    /// code", which is not what this plane is: it is a working tree with
    /// branches, and the phone has been saying so with this same glyph on its
    /// base-branch pill (`src/views/code.rs`) the whole time.
    #[cfg_attr(
        any(target_os = "ios", target_os = "android"),
        expect(
            dead_code,
            reason = "the plane taxonomy is the desktop shell's until the phone \
                      adopts the switch, at which point this expectation fails \
                      and takes itself out"
        )
    )]
    pub(crate) const fn icon(self) -> &'static str {
        match self {
            Self::Chat => "message",
            Self::Code => "git-branch",
        }
    }
}

/// The destination a plane opens on, and whose list is the plane's own.
///
/// A `match` and not a search of [`DESTINATIONS`], so the compiler makes it
/// total. The search version answers with an `Option`, and this file cannot
/// unwrap one — `unwrap_used` and `expect_used` are on in the workspace lint
/// table — so it would need [`current`]'s escape hatch instead: a fallback to
/// `CHATS` that is unreachable and that nothing can prove is unreachable. On
/// the Code plane that fallback would quietly render the chat list.
///
/// The cost is that the pairing is stated here rather than read off the table.
/// `every_plane_opens_on_a_list_of_its_own` and
/// `the_two_taxonomies_are_one_table` below are what keep the two in step.
#[cfg_attr(
    any(target_os = "ios", target_os = "android"),
    expect(
        dead_code,
        reason = "the plane taxonomy is the desktop shell's until the phone \
                  adopts the switch, at which point this expectation fails and \
                  takes itself out"
    )
)]
pub(crate) const fn primary(plane: Plane) -> &'static Destination {
    match plane {
        Plane::Chat => &CHATS,
        Plane::Code => &CODE,
    }
}

/// The rest of the plane: what you have saved, as against what you are doing.
///
/// Derived from [`primary`] rather than from [`Group::Library`], and that is
/// the whole design of this pair. The plane taxonomy reads no part of the group
/// taxonomy, so `Group` can be deleted whole when the phone adopts the switch.
///
/// Compared by `id` and not by pointer: `primary` returns a promoted `&CHATS`,
/// which is a different address from the `CHATS` copy inside `DESTINATIONS`,
/// so `ptr::eq` here would answer `false` for every row and put the primary in
/// its own library.
#[cfg_attr(
    any(target_os = "ios", target_os = "android"),
    expect(
        dead_code,
        reason = "the plane taxonomy is the desktop shell's until the phone \
                  adopts the switch, at which point this expectation fails and \
                  takes itself out"
    )
)]
pub(crate) fn library(plane: Plane) -> Vec<&'static Destination> {
    DESTINATIONS
        .iter()
        .filter(|dest| dest.plane == Some(plane) && dest.id != primary(plane).id)
        .collect()
}

/// The destinations that belong to no half, which the desktop keeps in the
/// sidebar's footer so they are reachable from either one.
///
/// A filter rather than a named `SETTINGS` const, so that the day a second
/// plane-free row arrives it is a row in the table and not an edit here. What
/// stops that from being a silent hole is `only_settings_belongs_to_neither_half`
/// below: today this is Settings and the test says so out loud.
#[cfg_attr(
    any(target_os = "ios", target_os = "android"),
    expect(
        dead_code,
        reason = "the plane taxonomy is the desktop shell's until the phone \
                  adopts the switch, at which point this expectation fails and \
                  takes itself out"
    )
)]
pub(crate) fn plane_free() -> Vec<&'static Destination> {
    DESTINATIONS
        .iter()
        .filter(|dest| dest.plane.is_none())
        .collect()
}

/// One drawer destination and everything the shell needs to know about it.
///
/// The five function pointers are what keep the table honest: a row that
/// cannot say how to reach itself, whether it is showing, what it lists, what
/// it has open and what to call the dump is not a destination, it is a button.
#[derive(Debug)]
pub(crate) struct Destination {
    /// Stable identifier, and the stem of the dump keys this destination's
    /// screens use (`code` → `code-list`, `code-new`, …). The keys are
    /// spelled out in [`Destination::key`] rather than built from `id`: the
    /// gallery and `docs/audit.js` have been keyed on the existing names
    /// since before this table existed.
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    /// Which drawer section the PHONE files this under. See [`Group`] for why
    /// this one is `allow` rather than `expect`, and what deletes it.
    #[cfg_attr(
        not(any(target_os = "ios", target_os = "android")),
        allow(dead_code, reason = "the phone drawer's alone; see `Group`")
    )]
    pub group: Group,
    /// Which half of the app this belongs to, or `None` for the one row that
    /// belongs to neither.
    ///
    /// Settings is that row: it configures the connection to BOTH servers, so
    /// filing it under a plane would hide the code gateway's fields behind the
    /// chat half. The desktop reaches it from the sidebar's footer, which is
    /// present in either plane, rather than from a plane's own list.
    #[cfg_attr(
        any(target_os = "ios", target_os = "android"),
        expect(
            dead_code,
            reason = "the plane taxonomy is the desktop shell's until the phone \
                      adopts the switch, at which point this expectation fails \
                      and takes itself out"
        )
    )]
    pub plane: Option<Plane>,
    /// Make this destination the one on screen.
    ///
    /// It names a screen only where it has to. Chats and Settings share the
    /// Home `screen` signal, so entering either means saying which — and for
    /// Chats that is its root, since a pushed chat is not something the
    /// drawer navigates *to*. A destination that owns its own screen signal
    /// sets the tab and nothing else, which is what keeps its back stack
    /// across a trip through the drawer.
    pub go: fn(&AppCtx),
    /// Make this destination the one on screen AND pop whatever it had
    /// pushed — the journey that ends where [`Destination::at_root`] is true,
    /// from wherever it started.
    ///
    /// THE OTHER HALF OF `go`, and the two are deliberately not one function.
    /// `go` restores; this resets. On Chats they are the same two writes,
    /// because Chats shares the Home screen signal with Settings and so has to
    /// name its root on the way in — and that coincidence is exactly what made
    /// the desktop sidebar's **New code session** button look like it worked
    /// when the same expression was used for both. `CODE.go` sets the tab and
    /// nothing else, and the button only renders on a screen where the tab is
    /// already `Tab::Code`, so the press wrote `Tab::Code` over `Tab::Code` and
    /// the conversation the reader was trying to leave re-rendered (#197).
    ///
    /// A field on the row rather than a `match` over the two primaries beside
    /// [`primary`]: which signal a destination's stack lives in is a fact about
    /// the row, and a second place that knew it would be a second thing to keep
    /// in step. `opening_a_destination_lands_on_its_own_root` holds every row
    /// of it at once, from a pushed screen.
    ///
    /// NOT what the plane switch presses. That control is "show me the other
    /// half", and a half you are already on has nothing to reset; it keeps
    /// `go`, so crossing to Chat and back lands on the code session you left.
    #[cfg_attr(
        any(target_os = "ios", target_os = "android"),
        expect(
            dead_code,
            reason = "the phone drawer navigates and never resets, so this is \
                      the desktop shell's until the phone grows a New control \
                      of its own"
        )
    )]
    pub go_root: fn(&AppCtx),
    /// True only when this destination's own stack is at its root — which is
    /// what the drawer marks as active.
    pub at_root: fn(&AppCtx) -> bool,
    /// The screen at the BOTTOM of this destination's stack — the list the
    /// desktop shell keeps in its middle column while a detail fills the
    /// third.
    ///
    /// `None` is a destination with nothing to list. Settings is one screen, so
    /// on the desktop it takes the content area whole rather than half of it,
    /// and the shell draws two columns instead of three.
    pub root: Option<fn(&AppCtx) -> Element>,
    /// Whatever this destination has pushed ON TOP of its root, or `None` when
    /// it is at its root.
    ///
    /// The pair is deliberately a root plus a detail rather than a root plus a
    /// "render whichever is on top": those two would each carry their own copy
    /// of the root arm, and the only thing keeping the copies equal would be
    /// whoever edited the row last. Swapping a list component would then move
    /// the phone and leave the desktop's middle column rendering the old one,
    /// and no phone gate could see it. Here the root is written once and
    /// `Destination::screen` composes the two, so they cannot disagree.
    ///
    /// A phone reads it only through `screen`, which is a destination's whole
    /// stack collapsed to the one screen a phone shows — and drops the
    /// [`Crumb`], which is the desktop's window bar's alone.
    pub detail: fn(&AppCtx) -> Option<Detail>,
    /// The dump key for the mounted screen, or `None` when this destination's
    /// stack is not the one on screen.
    ///
    /// One function answers both "is it mounted" and "what is it showing"
    /// because they are one lookup: two functions could disagree, and then
    /// the app would render one screen and file the dump under another.
    pub key: fn(&AppCtx) -> Option<&'static str>,
}

impl Destination {
    /// This destination's whole stack collapsed to the one screen on top of it.
    ///
    /// The phone's answer, and only the phone's: the desktop reads `root` and
    /// `detail` separately, because its whole point is that the two are on
    /// screen at once and a closed detail is a column with a sentence in it
    /// rather than the list repeated. So this is `cfg`-gated to the targets
    /// that call it, the same way `desktop::MIN_INNER` is gated to the one
    /// that has a window — an ungated helper with one caller behind a `cfg` is
    /// dead code on every other target, and `cargo clippy -D warnings` is
    /// right to say so.
    ///
    /// `cargo check --target aarch64-apple-ios` is what compiles it. A
    /// destination with neither a detail nor a root would render nothing, and
    /// no row of the table is one: the six with lists are covered by
    /// `every_destination_but_settings_lists_something`, and the seventh is
    /// Settings, whose detail is unconditional.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    pub(crate) fn screen(&self, ctx: &AppCtx) -> Element {
        (self.detail)(ctx)
            .map(|detail| detail.view)
            .or_else(|| self.root.map(|root| root(ctx)))
            .unwrap_or_else(|| rsx! {})
    }
}

/// Chats: the goose session list and the chat pushed on top of it.
///
/// Named separately from the table so [`current`] has something total to fall
/// back to — there is always a screen on the phone, and picking the first
/// destination beats an index that could panic.
const CHATS: Destination = Destination {
    id: "chats",
    label: "Chats",
    icon: "message",
    group: Group::Work,
    plane: Some(Plane::Chat),
    go: |ctx| {
        let (mut tab, mut screen) = (ctx.tab, ctx.screen);
        tab.set(Tab::Home);
        screen.set(Screen::Sessions);
    },
    // THE ONE ROW WHERE THE TWO ARE THE SAME WRITES, and the whole reason the
    // pair had to be pulled apart: Chats shares `screen` with Settings, so
    // `go` already has to name a screen, and the one it names is this root.
    // Written out rather than aliased — a const cannot refer to itself, and
    // `opening_a_destination_lands_on_its_own_root` is what holds the copies
    // equal.
    go_root: |ctx| {
        let (mut tab, mut screen) = (ctx.tab, ctx.screen);
        tab.set(Tab::Home);
        screen.set(Screen::Sessions);
    },
    at_root: |ctx| (ctx.tab)() == Tab::Home && (ctx.screen)() == Screen::Sessions,
    root: Some(|_| rsx! { views::sessions::SessionsView {} }),
    detail: |ctx| match (ctx.screen)() {
        Screen::Chat => Some(Detail::new(
            views::chat::crumb(ctx),
            rsx! { views::chat::ChatView {} },
        )),
        _ => None,
    },
    key: |ctx| {
        ((ctx.tab)() == Tab::Home)
            .then(|| chats_key((ctx.screen)()))
            .flatten()
    },
};

/// Code: the working trees on the `OpenCode` plane, and whatever one has open.
///
/// Named separately from the table for [`primary`]'s sake, which is the same
/// reason [`CHATS`] is: a plane's opening destination has to be nameable from
/// a `match`, or the pairing becomes a search that answers with an `Option`
/// this file is not allowed to unwrap.
const CODE: Destination = Destination {
    id: "code",
    label: "Code",
    // Moved with [`Plane::icon`] and for its reasons (#130), because
    // `the_switch_wears_the_glyphs_of_the_destinations_it_opens` holds the
    // two equal — one mark for this half wherever it is named, which is what
    // the row, the segment, the band's badge and the empty column all draw.
    icon: "git-branch",
    group: Group::Work,
    plane: Some(Plane::Code),
    // Nothing to name: Code owns `code_screen` outright, so it is left
    // exactly where it was left.
    go: |ctx| {
        let mut tab = ctx.tab;
        tab.set(Tab::Code);
    },
    // And here is what `go` deliberately does not do. The desktop's **New code
    // session** button presses this; the plane switch presses `go`.
    go_root: |ctx| {
        let (mut tab, mut screen) = (ctx.tab, ctx.code_screen);
        tab.set(Tab::Code);
        screen.set(CodeScreen::List);
    },
    // Root only, the same reading Chats has always had: from a code chat
    // Code is where you came from. The drawer used to mark Code active
    // anywhere inside the tab, which said "here" about a screen two
    // pushes away.
    at_root: |ctx| (ctx.tab)() == Tab::Code && (ctx.code_screen)() == CodeScreen::List,
    root: Some(|_| rsx! { views::code::CodeSessionsView {} }),
    detail: |ctx| match (ctx.code_screen)() {
        CodeScreen::List => None,
        CodeScreen::New => Some(Detail::new(
            views::code::new_crumb(),
            rsx! { views::code::CodeNewView {} },
        )),
        CodeScreen::Chat => Some(Detail::new(
            views::code::chat_crumb(ctx),
            rsx! { views::code::CodeChatView {} },
        )),
        CodeScreen::Diff => Some(Detail::new(
            views::code::diff_crumb(ctx),
            rsx! { views::code::CodeDiffView {} },
        )),
        CodeScreen::Pulls => Some(Detail::new(
            views::code::pulls_crumb(ctx),
            rsx! { views::code::CodePullsView {} },
        )),
    },
    key: |ctx| ((ctx.tab)() == Tab::Code).then(|| code_key((ctx.code_screen)())),
};

/// Every drawer destination, in drawer order.
///
/// The blank-line-separated comments are placeholders, one per feature branch
/// that adds a destination. Each branch replaces its own line and nothing
/// else, so four concurrent branches merge without ever touching the same
/// hunk. Session history has no line: it is the Chats list growing kinds,
/// rename and search, and arrives inside a destination that already exists.
pub(crate) const DESTINATIONS: &[Destination] = &[
    CHATS,
    CODE,
    Destination {
        id: "recipes",
        label: "Recipes",
        icon: "book",
        group: Group::Library,
        plane: Some(Plane::Chat),
        // Recipes owns `recipes.screen` outright, so — like Code — the
        // drawer leaves it wherever it was left.
        go: |ctx| {
            let mut tab = ctx.tab;
            tab.set(Tab::Recipes);
        },
        go_root: |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.recipes.screen);
            tab.set(Tab::Recipes);
            screen.set(crate::recipes::Screen::List);
        },
        at_root: |ctx| {
            (ctx.tab)() == Tab::Recipes && (ctx.recipes.screen)() == crate::recipes::Screen::List
        },
        root: Some(|_| rsx! { views::recipes::RecipesView {} }),
        detail: |ctx| match (ctx.recipes.screen)() {
            crate::recipes::Screen::List => None,
            crate::recipes::Screen::Detail => Some(Detail::new(
                views::recipes::crumb(ctx),
                rsx! { views::recipes::RecipeDetailView {} },
            )),
        },
        // Spelled inline rather than as a `recipes_key` beside `code_key`:
        // one destination is one hunk, and five branches each adding a
        // free function to the bottom of this file is five overlapping ones.
        key: |ctx| {
            ((ctx.tab)() == Tab::Recipes).then(|| match (ctx.recipes.screen)() {
                crate::recipes::Screen::List => "recipes-list",
                crate::recipes::Screen::Detail => "recipes-detail",
            })
        },
    },
    Destination {
        id: "skills",
        label: "Skills",
        icon: "sparkle",
        group: Group::Library,
        plane: Some(Plane::Chat),
        // Nothing to name: Skills owns its own screen signal, so the drawer
        // leaves it where it was left — including on a skill's detail.
        go: |ctx| {
            let mut tab = ctx.tab;
            tab.set(Tab::Skills);
        },
        go_root: |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.skills.screen);
            tab.set(Tab::Skills);
            screen.set(crate::skills::Screen::List);
        },
        at_root: |ctx| {
            (ctx.tab)() == Tab::Skills && (ctx.skills.screen)() == crate::skills::Screen::List
        },
        root: Some(|_| rsx! { views::skills::SkillsView {} }),
        detail: |ctx| match (ctx.skills.screen)() {
            crate::skills::Screen::List => None,
            crate::skills::Screen::Detail => Some(Detail::new(
                views::skills::crumb(ctx),
                rsx! { views::skills::SkillDetailView {} },
            )),
        },
        // The key mapping lives in `crate::skills` rather than here, so that
        // adding this destination is one row in this table and not a row plus
        // a function plus a test.
        key: |ctx| {
            ((ctx.tab)() == Tab::Skills).then(|| crate::skills::dump_key((ctx.skills.screen)()))
        },
    },
    Destination {
        id: "scheduler",
        label: "Scheduler",
        icon: "clock",
        // Library, beside Recipes, because a schedule is a thing you made out
        // of a recipe rather than a setting of the machine: Recipes is where
        // one is born, Scheduler is where it is watched.
        group: Group::Library,
        plane: Some(Plane::Chat),
        // Nothing to name: Scheduler owns its own screen signal, so the drawer
        // leaves it where it was left — including on a job's detail.
        go: |ctx| {
            let mut tab = ctx.tab;
            tab.set(Tab::Scheduler);
        },
        go_root: |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.scheduler.screen);
            tab.set(Tab::Scheduler);
            screen.set(crate::scheduler::Screen::List);
        },
        at_root: |ctx| {
            (ctx.tab)() == Tab::Scheduler
                && (ctx.scheduler.screen)() == crate::scheduler::Screen::List
        },
        root: Some(|_| rsx! { views::scheduler::SchedulerView {} }),
        detail: |ctx| match (ctx.scheduler.screen)() {
            crate::scheduler::Screen::List => None,
            crate::scheduler::Screen::Detail => Some(Detail::new(
                views::scheduler::crumb(ctx),
                rsx! { views::scheduler::ScheduledJobView {} },
            )),
        },
        // The key mapping is a free function in `crate::scheduler`, next to the
        // enum it reads, so it can be tested without a Dioxus runtime.
        key: |ctx| {
            ((ctx.tab)() == Tab::Scheduler)
                .then(|| crate::scheduler::dump_key((ctx.scheduler.screen)()))
        },
    },
    Destination {
        id: "extensions",
        label: "Extensions",
        icon: "package",
        group: Group::Server,
        // Chat, not Server, and this is the one row where the two taxonomies
        // genuinely disagree about shape rather than about spelling. An
        // extension is a goose extension — it changes what the chat half can
        // do and nothing about a working tree — so on the desktop it sits in
        // the Chat library. The phone drawer goes on filing it under Server,
        // because `Group` is a fact about the drawer and this is a fact about
        // the plane; `the_two_taxonomies_are_one_table` covers exactly this by
        // comparing Library and Server together against both libraries.
        plane: Some(Plane::Chat),
        // Nothing to name: Extensions owns `extensions.screen` outright, so a
        // trip through the drawer leaves it exactly where it was.
        go: |ctx| {
            let mut tab = ctx.tab;
            tab.set(Tab::Extensions);
        },
        go_root: |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.extensions.screen);
            tab.set(Tab::Extensions);
            screen.set(crate::extensions::Screen::List);
        },
        // Root only, the same reading Chats and Code have: from an
        // extension's detail screen, Extensions is where you came from.
        at_root: |ctx| {
            (ctx.tab)() == Tab::Extensions
                && (ctx.extensions.screen)() == crate::extensions::Screen::List
        },
        root: Some(|_| rsx! { views::extensions::ExtensionsView {} }),
        detail: |ctx| match (ctx.extensions.screen)() {
            crate::extensions::Screen::List => None,
            crate::extensions::Screen::Detail => Some(Detail::new(
                views::extensions::crumb(ctx),
                rsx! { views::extensions::ExtensionDetailView {} },
            )),
        },
        // The key mapping is a free function in `crate::extensions`, next to
        // the enum it reads, so it can be tested without a Dioxus runtime.
        key: |ctx| {
            ((ctx.tab)() == Tab::Extensions)
                .then(|| crate::extensions::dump_key((ctx.extensions.screen)()))
        },
    },
    Destination {
        id: "settings",
        label: "Settings",
        icon: "gear",
        group: Group::Server,
        // The one row that belongs to neither half — see the field's own
        // comment. It configures both servers at once.
        plane: None,
        go: |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.screen);
            tab.set(Tab::Home);
            screen.set(Screen::Settings);
        },
        // Nothing to pop: one screen, which is its own detail. The row where
        // the pair is identical because there is no stack, rather than because
        // of a shared signal.
        go_root: |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.screen);
            tab.set(Tab::Home);
            screen.set(Screen::Settings);
        },
        at_root: |ctx| (ctx.tab)() == Tab::Home && (ctx.screen)() == Screen::Settings,
        // One screen, no list. On the desktop that is a two-column shell:
        // a placeholder column beside Settings would be a column of nothing.
        // The screen is the detail, then — the one row where the detail is
        // unconditional, which is the same fact said in the table's own terms.
        root: None,
        detail: |_| {
            Some(Detail::new(
                views::settings::crumb(),
                rsx! { views::settings::SettingsView {} },
            ))
        },
        key: |ctx| {
            ((ctx.tab)() == Tab::Home && (ctx.screen)() == Screen::Settings).then_some("settings")
        },
    },
];

/// The destination whose stack is on screen.
pub(crate) fn current(ctx: &AppCtx) -> &'static Destination {
    DESTINATIONS
        .iter()
        .find(|dest| (dest.key)(ctx).is_some())
        .unwrap_or(&CHATS)
}

/// The dump key for the Home tab, or `None` when Home is showing Settings —
/// which is a destination of its own, not a screen of this one.
///
/// A free function over the plain enum rather than a closure over signals, so
/// the resolution can be tested without a Dioxus runtime (the same reason
/// `SettingRow::select` and `code_chip_label` are free functions).
const fn chats_key(screen: Screen) -> Option<&'static str> {
    match screen {
        Screen::Sessions => Some("chats"),
        // Singular: the gallery and docs/audit.js have been keyed on these
        // names since before this table existed, and re-capturing every state
        // to rename one is not what a refactor is for.
        Screen::Chat => Some("chat"),
        Screen::Settings => None,
    }
}

const fn code_key(screen: CodeScreen) -> &'static str {
    match screen {
        CodeScreen::List => "code-list",
        CodeScreen::New => "code-new",
        CodeScreen::Chat => "code-chat",
        CodeScreen::Diff => "code-diff",
        CodeScreen::Pulls => "code-pulls",
    }
}

#[cfg(test)]
mod tests;

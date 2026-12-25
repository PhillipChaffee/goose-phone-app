//! The drawer and the gallery use the same registry. Each row owns its
//! route, active state, screen and capture keys. A row is active only at
//! its root, even when another screen in its stack is showing.

use dioxus::prelude::*;

use crate::code::CodeScreen;
use crate::state::{AppCtx, Screen, Tab};
use crate::views;

/// Where a destination sits in the drawer.
///
/// The groups are about *whose* thing it is: [`Group::Work`] is what you are
/// doing, [`Group::Library`] is what you have saved, [`Group::Server`] is the
/// machine's own configuration. Only the last two carry a header — the first
/// group needs no label, because everything above the first rule is obviously
/// the top of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Work,
    Library,
    Server,
}

impl Group {
    /// Drawer order. Iterated rather than derived so the order is stated in
    /// one place instead of following from where a row happens to sit.
    pub(crate) const ALL: [Self; 3] = [Self::Work, Self::Library, Self::Server];

    /// The section header, or `None` for the group that does not take one.
    pub(crate) const fn header(self) -> Option<&'static str> {
        match self {
            Self::Work => None,
            Self::Library => Some("Library"),
            Self::Server => Some("Server"),
        }
    }
}

/// The drawer opens a destination with `go`. Connecting to a different
/// Code account uses `go_root` so a previous chat cannot be restored.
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
    pub group: Group,
    /// Make this destination the one on screen.
    ///
    /// It names a screen only where it has to. Chats and Settings share the
    /// Home `screen` signal, so entering either means saying which — and for
    /// Chats that is its root, since a pushed chat is not something the
    /// drawer navigates *to*. A destination that owns its own screen signal
    /// sets the tab and nothing else, which is what keeps its back stack
    /// across a trip through the drawer.
    pub go: fn(&AppCtx),
    pub go_root: fn(&AppCtx),
    /// True only when this destination's own stack is at its root — which is
    /// what the drawer marks as active.
    pub at_root: fn(&AppCtx) -> bool,
    pub screen: fn(&AppCtx) -> Element,
    /// The dump key for the mounted screen, or `None` when this destination's
    /// stack is not the one on screen.
    ///
    /// One function answers both "is it mounted" and "what is it showing"
    /// because they are one lookup: two functions could disagree, and then
    /// the app would render one screen and file the dump under another.
    pub key: fn(&AppCtx) -> Option<&'static str>,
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
    go: |ctx| {
        let (mut tab, mut screen) = (ctx.tab, ctx.screen);
        tab.set(Tab::Home);
        screen.set(Screen::Sessions);
    },
    go_root: |ctx| {
        let (mut tab, mut screen) = (ctx.tab, ctx.screen);
        tab.set(Tab::Home);
        screen.set(Screen::Sessions);
    },
    at_root: |ctx| (ctx.tab)() == Tab::Home && (ctx.screen)() == Screen::Sessions,
    screen: |ctx| match (ctx.screen)() {
        Screen::Chat => rsx! { views::chat::ChatView {} },
        Screen::Sessions | Screen::Settings => rsx! { views::sessions::SessionsView {} },
    },
    key: |ctx| {
        ((ctx.tab)() == Tab::Home)
            .then(|| chats_key((ctx.screen)()))
            .flatten()
    },
};

pub(crate) const CODE: Destination = Destination {
    id: "code",
    label: "Code",
    icon: "git-branch",
    group: Group::Work,
    go: |ctx| {
        let mut tab = ctx.tab;
        tab.set(Tab::Code);
    },
    // A Code-only connection in Settings must open the selected manager’s
    // list even when a previous account left a chat open.
    go_root: |ctx| {
        let (mut tab, mut screen) = (ctx.tab, ctx.code.screen);
        tab.set(Tab::Code);
        screen.set(CodeScreen::ChatList);
    },
    at_root: |ctx| (ctx.tab)() == Tab::Code && (ctx.code.screen)() == CodeScreen::ChatList,
    screen: |ctx| match (ctx.code.screen)() {
        CodeScreen::ChatList => rsx! { views::code::CodeChatListView {} },
        CodeScreen::New => rsx! { views::code::NewCodeChatView {} },
        CodeScreen::ChatDetail => rsx! { views::code::CodeChatView {} },
        CodeScreen::Diff => rsx! { views::code::CodeDiffView {} },
        CodeScreen::Pulls => rsx! { views::code::CodePullsView {} },
    },
    key: |ctx| ((ctx.tab)() == Tab::Code).then(|| code_key((ctx.code.screen)())),
};

/// Every drawer destination, in drawer order.
pub(crate) const DESTINATIONS: &[Destination] = &[
    CHATS,
    CODE,
    Destination {
        id: "recipes",
        label: "Recipes",
        icon: "book",
        group: Group::Library,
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
        screen: |ctx| match (ctx.recipes.screen)() {
            crate::recipes::Screen::List => rsx! { views::recipes::RecipesView {} },
            crate::recipes::Screen::Detail => rsx! { views::recipes::RecipeDetailView {} },
        },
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
        screen: |ctx| match (ctx.skills.screen)() {
            crate::skills::Screen::List => rsx! { views::skills::SkillsView {} },
            crate::skills::Screen::Detail => rsx! { views::skills::SkillDetailView {} },
        },
        key: |ctx| {
            ((ctx.tab)() == Tab::Skills).then(|| crate::skills::dump_key((ctx.skills.screen)()))
        },
    },
    Destination {
        id: "scheduler",
        label: "Scheduler",
        icon: "clock",
        group: Group::Library,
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
        screen: |ctx| match (ctx.scheduler.screen)() {
            crate::scheduler::Screen::List => rsx! { views::scheduler::SchedulerView {} },
            crate::scheduler::Screen::Detail => rsx! { views::scheduler::ScheduledJobView {} },
        },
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
        go: |ctx| {
            let mut tab = ctx.tab;
            tab.set(Tab::Extensions);
        },
        go_root: |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.extensions.screen);
            tab.set(Tab::Extensions);
            screen.set(crate::extensions::Screen::List);
        },
        at_root: |ctx| {
            (ctx.tab)() == Tab::Extensions
                && (ctx.extensions.screen)() == crate::extensions::Screen::List
        },
        screen: |ctx| match (ctx.extensions.screen)() {
            crate::extensions::Screen::List => rsx! { views::extensions::ExtensionsView {} },
            crate::extensions::Screen::Detail => rsx! { views::extensions::ExtensionDetailView {} },
        },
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
        go: |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.screen);
            tab.set(Tab::Home);
            screen.set(Screen::Settings);
        },
        go_root: |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.screen);
            tab.set(Tab::Home);
            screen.set(Screen::Settings);
        },
        at_root: |ctx| (ctx.tab)() == Tab::Home && (ctx.screen)() == Screen::Settings,
        screen: |_| rsx! { views::settings::SettingsView {} },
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
        CodeScreen::ChatList => "code-list",
        CodeScreen::New => "code-new",
        CodeScreen::ChatDetail => "code-chat",
        CodeScreen::Diff => "code-diff",
        CodeScreen::Pulls => "code-pulls",
    }
}

#[cfg(test)]
mod tests;

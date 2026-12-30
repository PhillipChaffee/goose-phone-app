use dioxus::prelude::*;

use crate::code::CodeScreen;
use crate::state::{AppCtx, Screen, Tab};
use crate::views;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Work,
    Library,
    Server,
}

impl Group {
    pub(crate) const ALL: [Self; 3] = [Self::Work, Self::Library, Self::Server];

    pub(crate) const fn header(self) -> Option<&'static str> {
        match self {
            Self::Work => None,
            Self::Library => Some("Library"),
            Self::Server => Some("Server"),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Destination {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub group: Group,
    pub go: fn(&AppCtx),
    pub go_root: fn(&AppCtx),
    pub at_root: fn(&AppCtx) -> bool,
    pub screen: fn(&AppCtx) -> Element,
    pub key: fn(&AppCtx) -> Option<&'static str>,
}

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

pub(crate) fn current(ctx: &AppCtx) -> &'static Destination {
    DESTINATIONS
        .iter()
        .find(|dest| (dest.key)(ctx).is_some())
        .unwrap_or(&CHATS)
}

const fn chats_key(screen: Screen) -> Option<&'static str> {
    match screen {
        Screen::Sessions => Some("chats"),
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

use super::*;

use std::cell::Cell;

// The only way the table's row functions can be run at all.
//
// `go`, `at_root`, `screen` and `key` each take an `&AppCtx`, and
// an `AppCtx` is a bundle of Dioxus signals that exists only inside a
// mounted component. `crate::testkit::render_seeded` mounts one — but the
// view it takes is a bare `fn() -> Element` with nothing to capture with,
// so the question goes in through a thread-local and the answer comes back
// as the markup the mount rendered. One `#[test]` is one thread, so there
// is nothing here for two tests to collide over.
/// Something to ask the live context, answered as one line of text.
type Question = fn(&AppCtx) -> String;
/// Something to build out of the live context and render, the way the
/// shell renders a screen.
type Scene = fn(&AppCtx) -> Element;

thread_local! {
    static ASKED: Cell<Option<Question>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Scene>> = const { Cell::new(None) };
}

fn asked_view() -> Element {
    let ctx = crate::state::use_app_ctx();
    let answer = ASKED
        .take()
        .map_or_else(String::new, |question| question(&ctx));
    rsx! { "{answer}" }
}

fn shown_view() -> Element {
    let ctx = crate::state::use_app_ctx();
    SHOWN.take().map_or_else(|| rsx! {}, |view| view(&ctx))
}

/// Run `question` against a live `AppCtx` and hand back what it answered.
///
/// Every caller asserts on an EXACT expected string rather than on a
/// substring, and that is not fussiness: Dioxus swallows a panic thrown
/// during render and renders nothing, so a mount that never reached the
/// question answers `""`. Against an exact expectation that is a loud
/// failure; against `contains` it would be a quiet pass over a test that
/// ran no production code at all.
fn ask(question: fn(&AppCtx) -> String) -> String {
    ASKED.set(Some(question));
    crate::testkit::render_seeded(|_| {}, asked_view)
}

/// Render whatever `view` builds out of a live `AppCtx`, and hand back the
/// markup — the half of the harness that can run the table's `root` and
/// `detail` screens rather than only ask about them.
fn show(view: fn(&AppCtx) -> Element) -> String {
    SHOWN.set(Some(view));
    crate::testkit::render_seeded(|_| {}, shown_view)
}

/// One answer per row, in table order, joined into a single line — so a
/// failure prints the whole table with the broken row named in it instead
/// of `false != true`.
fn per_destination(mut line: impl FnMut(&'static Destination) -> String) -> String {
    DESTINATIONS
        .iter()
        .map(&mut line)
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Push whatever this destination stacks on top of its root.
///
/// Settings is deliberately absent: it has no stack: one screen, which is
/// its own detail. The tests that call this say so in their expectations.
fn push_detail(ctx: &AppCtx, id: &str) {
    let (mut screen, mut code) = (ctx.screen, ctx.code.screen);
    let (mut recipes, mut skills) = (ctx.recipes.screen, ctx.skills.screen);
    let (mut scheduler, mut extensions) = (ctx.scheduler.screen, ctx.extensions.screen);
    match id {
        "chats" => screen.set(Screen::Chat),
        "code" => code.set(CodeScreen::ChatDetail),
        "recipes" => recipes.set(crate::recipes::Screen::Detail),
        "skills" => skills.set(crate::skills::Screen::Detail),
        "scheduler" => scheduler.set(crate::scheduler::Screen::Detail),
        "extensions" => extensions.set(crate::extensions::Screen::Detail),
        _ => {}
    }
}

/// Settings shares the Home `screen` signal with Chats but is a
/// destination of its own, so the Chats stack has to disown it — or the
/// drawer marks Chats as where you are while Settings is on screen.
#[test]
fn settings_is_not_a_screen_of_chats() {
    assert_eq!(chats_key(Screen::Settings), None);
    assert_eq!(chats_key(Screen::Sessions), Some("chats"));
    assert_eq!(chats_key(Screen::Chat), Some("chat"));
}

/// Two screens under one dump key means the second overwrites the first
/// in the gallery, and whatever it was showing sits outside everything
/// `docs/audit.js` checks — which has happened, to a whole branch of it.
#[test]
fn every_screen_dumps_under_a_key_of_its_own() {
    let mut keys: Vec<&str> = [Screen::Settings, Screen::Sessions, Screen::Chat]
        .into_iter()
        .filter_map(chats_key)
        .chain(["settings"])
        .chain(
            [
                CodeScreen::ChatList,
                CodeScreen::New,
                CodeScreen::ChatDetail,
                CodeScreen::Diff,
                CodeScreen::Pulls,
            ]
            .into_iter()
            .map(code_key),
        )
        .collect();
    let count = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), count, "two screens share a dump key");
}

/// Two destinations sharing a dump key means two screens overwriting each
/// other in the gallery — which is how a whole branch of new UI once came
/// to sit outside everything `docs/audit.js` checks.
#[test]
fn destination_ids_are_unique() {
    let mut ids: Vec<&str> = DESTINATIONS.iter().map(|dest| dest.id).collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count, "two destinations share an id");
}

#[test]
fn drawer_groups_keep_all_seven_destinations_in_order() {
    let groups = Group::ALL.map(|group| {
        DESTINATIONS
            .iter()
            .filter(|dest| dest.group == group)
            .map(|dest| dest.id)
            .collect::<Vec<_>>()
    });
    assert_eq!(
        groups,
        [
            vec!["chats", "code"],
            vec!["recipes", "skills", "scheduler"],
            vec!["extensions", "settings"],
        ]
    );
}

/// Every destination has to be reachable from the drawer: a row in a
/// group the drawer does not paint is a screen with no way in.
#[test]
fn every_destination_sits_in_a_painted_group() {
    for dest in DESTINATIONS {
        assert!(
            Group::ALL.contains(&dest.group),
            "{} is in a group the drawer never renders",
            dest.id
        );
    }
}

/// The drawer draws a rule and a header before a group that has one and
/// nothing before the group that does not. Give `Work` a header and the
/// top of the list gains a label above the first row; drop `Library`'s and
/// Recipes, Skills and Scheduler run on from Chats with no break.
#[test]
fn only_the_groups_that_want_a_label_carry_one() {
    assert_eq!(
        Group::ALL.map(Group::header),
        [None, Some("Library"), Some("Server")],
        "the drawer's section headers moved"
    );
}

/// Reset from a pushed screen so leaving the tab unchanged cannot pass.
#[test]
fn opening_a_destination_lands_on_its_own_root() {
    assert_eq!(
        ask(|ctx| per_destination(|dest| {
            (dest.go)(ctx);
            push_detail(ctx, dest.id);
            (dest.go_root)(ctx);
            format!(
                "{}={},{}",
                dest.id,
                (dest.at_root)(ctx),
                (dest.key)(ctx).unwrap_or("missing")
            )
        })),
        "chats=true,chats | code=true,code-list | recipes=true,recipes-list | skills=true,skills | scheduler=true,scheduler | extensions=true,extensions | settings=true,settings"
    );
}

/// Chats and Settings share a screen signal. The other five tabs keep
/// their own stacks even when the drawer takes the reader elsewhere.
#[test]
fn coming_back_through_the_drawer_lands_where_you_left() {
    assert_eq!(
        ask(|ctx| per_destination(|dest| {
            (dest.go)(ctx);
            push_detail(ctx, dest.id);
            // Out of the destination entirely, and back in the way the
            // drawer does it.
            (CHATS.go)(ctx);
            (dest.go)(ctx);
            format!("{}={}", dest.id, (dest.key)(ctx).unwrap_or("missing"))
        })),
        "chats=chats | code=code-chat | recipes=recipes-detail | skills=skill | scheduler=scheduler-detail | extensions=extensions-detail | settings=settings",
        "a destination reopened from the drawer no longer shows the screen \
         it was left on"
    );
}

/// Exactly one row is highlighted at a time. Two would be the drawer
/// claiming you are in two places; none would be a drawer with nothing lit
/// while a screen of its own is up.
///
/// Shown to fail: drop `(ctx.tab)() == Tab::Home &&` from Chats' `at_root`
/// and every count from `code` onward becomes 2, because the Home screen
/// signal is still parked on `Sessions` underneath the tab you left it for.
#[test]
fn arriving_somewhere_leaves_everywhere_else() {
    assert_eq!(
        ask(|ctx| per_destination(|dest| {
            (dest.go)(ctx);
            let lit = DESTINATIONS.iter().filter(|d| (d.at_root)(ctx)).count();
            format!("{}={lit}", dest.id)
        })),
        "chats=1 | code=1 | recipes=1 | skills=1 | scheduler=1 | \
         extensions=1 | settings=1",
        "the drawer highlights something other than exactly one row"
    );
}

/// The second of the two rules this module exists to hold: a destination
/// is "here" only when its stack is at its root. From a chat, Chats is
/// somewhere to go BACK to — but it is still the destination whose stack
/// is on screen, which is why `at_root` and `current` have to disagree
/// here rather than being one function.
///
/// Shown to fail: drop the screen half of any row's `at_root` and that
/// row answers `true` from two pushes deep, so the drawer says "here"
/// about a screen you would need the back chevron to reach.
///
/// Settings is the row with no stack to push — one screen, which is its
/// own detail — and its expectation says so out loud.
#[test]
fn a_pushed_screen_is_not_where_the_drawer_says_you_are() {
    assert_eq!(
        ask(|ctx| per_destination(|dest| {
            (dest.go)(ctx);
            push_detail(ctx, dest.id);
            format!("{}={},{}", dest.id, (dest.at_root)(ctx), current(ctx).id)
        })),
        "chats=false,chats | code=false,code | recipes=false,recipes | \
         skills=false,skills | scheduler=false,scheduler | \
         extensions=false,extensions | settings=true,settings",
        "a destination two screens deep either marks itself active or \
         stops owning the stack that is on screen"
    );
}

/// THE GALLERY'S KEYS, walked over every screen the app has.
///
/// `docs/style-gallery.html` and `docs/audit.js` are keyed on these exact
/// names, and a screen whose key changed silently drops out of every check
/// they run — which has happened to a whole branch of new UI before. The
/// answers are joined with `+`, so a state claimed by two destinations
/// prints as `chats+settings` and a state claimed by none prints as an
/// empty slot: one function per row answers both "is it mounted" and
/// "what is it showing", and this is what says the answers do not overlap.
#[test]
fn every_screen_reports_the_key_the_gallery_captured_it_under() {
    assert_eq!(
        ask(|ctx| {
            let (mut tab, mut screen, mut code) = (ctx.tab, ctx.screen, ctx.code.screen);
            let mut keys = Vec::new();
            let claim = |ctx: &AppCtx| {
                DESTINATIONS
                    .iter()
                    .filter_map(|dest| (dest.key)(ctx))
                    .collect::<Vec<_>>()
                    .join("+")
            };
            tab.set(Tab::Home);
            for at in [Screen::Sessions, Screen::Chat, Screen::Settings] {
                screen.set(at);
                keys.push(claim(ctx));
            }
            tab.set(Tab::Code);
            for at in [
                CodeScreen::ChatList,
                CodeScreen::New,
                CodeScreen::ChatDetail,
                CodeScreen::Diff,
                CodeScreen::Pulls,
            ] {
                code.set(at);
                keys.push(claim(ctx));
            }
            let mut recipes = ctx.recipes.screen;
            tab.set(Tab::Recipes);
            for at in [crate::recipes::Screen::List, crate::recipes::Screen::Detail] {
                recipes.set(at);
                keys.push(claim(ctx));
            }
            let mut skills = ctx.skills.screen;
            tab.set(Tab::Skills);
            for at in [crate::skills::Screen::List, crate::skills::Screen::Detail] {
                skills.set(at);
                keys.push(claim(ctx));
            }
            let mut scheduler = ctx.scheduler.screen;
            tab.set(Tab::Scheduler);
            for at in [
                crate::scheduler::Screen::List,
                crate::scheduler::Screen::Detail,
            ] {
                scheduler.set(at);
                keys.push(claim(ctx));
            }
            let mut extensions = ctx.extensions.screen;
            tab.set(Tab::Extensions);
            for at in [
                crate::extensions::Screen::List,
                crate::extensions::Screen::Detail,
            ] {
                extensions.set(at);
                keys.push(claim(ctx));
            }
            keys.join(" ")
        }),
        "chats chat settings code-list code-new code-chat code-diff \
         code-pulls recipes-list recipes-detail skills skill scheduler \
         scheduler-detail extensions extensions-detail",
        "a screen's dump key moved, so the gallery and docs/audit.js stop \
         seeing the screen they were keyed on"
    );
}

/// The heading of the first `<h1 class="title...">` in `markup`, which is
/// what every list screen in this app calls itself.
fn heading(markup: &str) -> &str {
    markup
        .split_once("<h1 class=\"title")
        .and_then(|(_, rest)| rest.split_once('>'))
        .and_then(|(_, rest)| rest.split_once("</h1>"))
        .map_or("no heading", |(text, _)| text)
}

fn screen_headings(markup: &str) -> String {
    markup
        .split("data-dest=\"")
        .skip(1)
        .map(|chunk| {
            let (id, rest) = chunk.split_once('"').unwrap_or(("unlabelled", chunk));
            format!("{id}={}", heading(rest))
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

#[test]
fn every_destination_renders_its_own_root_heading() {
    let markup = show(|ctx| {
        let ctx = *ctx;
        rsx! {
            for dest in DESTINATIONS {
                section { "data-dest": "{dest.id}", {(dest.screen)(&ctx)} }
            }
        }
    });
    assert_eq!(screen_headings(&markup),
        "chats=Chats | code=Code | recipes=Recipes | skills=Skills | scheduler=Scheduler | extensions=Extensions | settings=Settings"
    );
}

#[test]
fn every_destination_renders_its_own_detail_heading() {
    let markup = show(|ctx| {
        let ctx = *ctx;
        let (mut chat, mut code_chat) = (ctx.chats.chat, ctx.code.chat);
        chat.write().title = "Rotating the Tailscale cert".to_owned();
        code_chat.write().title = "Waking the worktree".to_owned();
        for dest in DESTINATIONS {
            push_detail(&ctx, dest.id);
        }
        rsx! {
            for dest in DESTINATIONS {
                section { "data-dest": "{dest.id}", {(dest.screen)(&ctx)} }
            }
        }
    });
    assert_eq!(screen_headings(&markup),
        "chats=Rotating the Tailscale cert | code=Waking the worktree | recipes=Recipe | skills=Skill | scheduler=Scheduled job | extensions=Extension | settings=Settings"
    );
}

#[test]
fn each_code_screen_has_its_own_accessible_name() {
    fn render_code(ctx: &AppCtx, at: CodeScreen) -> Element {
        let (mut screen, mut chat) = (ctx.code.screen, ctx.code.chat);
        screen.set(at);
        chat.write().title = "Waking the worktree".to_owned();
        (CODE.screen)(ctx)
    }
    let new_session = show(|ctx| render_code(ctx, CodeScreen::New));
    assert!(
        new_session.contains("aria-label=\"New code session\""),
        "{new_session}"
    );
    assert_eq!(
        heading(&show(|ctx| render_code(ctx, CodeScreen::ChatList))),
        "Code"
    );
    assert_eq!(
        heading(&show(|ctx| render_code(ctx, CodeScreen::ChatDetail))),
        "Waking the worktree"
    );
    assert_eq!(
        heading(&show(|ctx| render_code(ctx, CodeScreen::Diff))),
        "Review"
    );
    assert_eq!(
        heading(&show(|ctx| render_code(ctx, CodeScreen::Pulls))),
        "Pull requests"
    );
}

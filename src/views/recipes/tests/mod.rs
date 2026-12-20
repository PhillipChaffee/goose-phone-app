use super::*;

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use dioxus::dioxus_core::{AttributeValue, ElementId, Event, Mutation};
use dioxus::html::{PlatformEventData, SerializedHtmlEventConverter, SerializedMouseData};
use serde_json::{json, Value};

use crate::cron::Repeat;
use crate::icons::path_for;
use crate::recipes::Screen;
use crate::state::{ConnState, Tab};
use crate::testkit::{render, render_seeded};

mod controls;
mod detail;
mod list;
mod schedule;

// ------------------------------------------------- pressing, not seeding

/// A mounted view that can be PRESSED, and re-read afterwards.
///
/// `testkit::render_seeded` renders once and drops the dom, which reaches
/// every state the context holds. Four of this file's states are not in
/// the context: `confirm_delete`, `confirm_run`, `sheet_open` and the
/// sheet's own `open_row` are `use_signal`s a component keeps to itself,
/// and the only thing that writes one is a press. Without this they would
/// be four overlays no check ever sees — including both of the confirms
/// that stand between a thumb and an agent running on someone's machine.
///
/// It is here rather than in `testkit.rs` because it is one file's need so
/// far; if a second screen wants it, that is when it moves.
struct Mounted {
    dom: VirtualDom,
    /// Every mutation the dom has emitted since it was mounted, in order.
    /// A re-render describes only what CHANGED, so they accumulate — and
    /// every lookup below starts at the END, which is what makes the
    /// newest thing on screen the one a press finds.
    edits: Vec<Mutation>,
    /// Where in `edits` the most recent render starts. The two positional
    /// presses below are about what THAT render put down — the confirm
    /// that just opened, the value list just drilled into — rather than
    /// about the screen as a whole.
    latest: usize,
    /// A timer for the handlers to arm. Pressing Delete or Run with no
    /// server behind it ends in `show_toast`, which calls
    /// `tokio::time::sleep` to take the toast away again — and that panics
    /// with "there is no reactor running" the moment the dom polls it.
    /// The app never builds one of these; Dioxus's own executor is running
    /// inside a tokio runtime on a device.
    timer: tokio::runtime::Runtime,
}

impl Mounted {
    fn mount(seed: fn(&AppCtx), view: fn() -> Element) -> Self {
        // The listener `dioxus-html` installs converts the platform's own
        // event into a `MouseData` before the handler sees it, through a
        // process-global converter that panics when it is missing. Setting
        // it twice is setting it once.
        dioxus::html::set_event_converter(Box::new(SerializedHtmlEventConverter));
        let _ = crate::testkit::storage_dir();
        MOUNT.set(Some((seed, view)));
        let timer = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("a current-thread tokio runtime");
        let mut dom = VirtualDom::new(Probe);
        let edits = dom.rebuild_to_vec().edits;
        Self {
            dom,
            edits,
            latest: 0,
            timer,
        }
    }

    fn html(&self) -> String {
        dioxus_ssr::render(&self.dom)
    }

    /// The control that owns `label`, whichever way the label reaches the
    /// screen.
    ///
    /// Dioxus hands a renderer an `ElementId` per element and a
    /// `NewEventListener` per handler, in the order it builds them, and it
    /// builds an element by writing its attributes, then its listeners,
    /// then filling in its dynamic children. So the two kinds of label sit
    /// on opposite sides of the listener that owns them:
    ///
    ///   - a **rendered attribute** — a row action's `title` — is written
    ///     just BEFORE its element's listener, so the owner is the first
    ///     listener after it;
    ///   - a **rendered text child** — `{row.value}`, `{choice.label}`,
    ///     a confirm's `{confirm_label}` — is created after it, so the
    ///     owner is the last listener before it.
    ///
    /// Only rendered labels are in this stream at all: a literal word
    /// lives in the compiled template and is never a mutation. That is why
    /// the FAB and Save are pressed by [`Mounted::press_last`] instead.
    fn control_for(&self, label: &str) -> ElementId {
        let is_click = |edit: &Mutation| match edit {
            Mutation::NewEventListener { name, id } if name == "click" => Some(*id),
            _ => None,
        };
        let Some(at) = self.edits.iter().rposition(|edit| match edit {
            Mutation::CreateTextNode { value, .. }
            | Mutation::SetAttribute {
                value: AttributeValue::Text(value),
                ..
            } => value == label,
            _ => false,
        }) else {
            panic!("nothing on screen says {label:?}, so there is nothing to press")
        };
        let owner = if matches!(self.edits[at], Mutation::SetAttribute { .. }) {
            self.edits[at..].iter().find_map(is_click)
        } else {
            self.edits[..at].iter().rev().find_map(is_click)
        };
        owner.unwrap_or_else(|| panic!("{label:?} is on screen but nothing around it is pressable"))
    }

    fn press(&mut self, label: &str) {
        let id = self.control_for(label);
        self.press_id(id);
    }

    /// Press the LAST control the most recent render built.
    ///
    /// For the ones whose word is a literal rather than a rendered one, so
    /// [`Mounted::control_for`] cannot see them: a screen's Run and a
    /// sheet's Save are both the last thing their render puts down. A
    /// control appearing after them is a change worth failing on.
    fn press_last(&mut self) {
        let id = self.clicks().next_back();
        self.press_id(id.unwrap_or_else(|| panic!("that render built nothing pressable")));
    }

    /// Press the FIRST control the most recent render built: a screen's
    /// leading chevron, a sheet's backdrop, a confirm's Cancel.
    fn press_first(&mut self) {
        let id = self.clicks().next();
        self.press_id(id.unwrap_or_else(|| panic!("that render built nothing pressable")));
    }

    fn clicks(&self) -> impl DoubleEndedIterator<Item = ElementId> + '_ {
        self.edits[self.latest..]
            .iter()
            .filter_map(|edit| match edit {
                Mutation::NewEventListener { name, id } if name == "click" => Some(*id),
                _ => None,
            })
    }

    fn press_id(&mut self, id: ElementId) {
        let data: Rc<dyn Any> = Rc::new(PlatformEventData::new(Box::new(
            SerializedMouseData::default(),
        )));
        let _timer = self.timer.enter();
        self.dom
            .runtime()
            .handle_event("click", Event::new(data, true), id);
        self.latest = self.edits.len();
        self.edits.extend(self.dom.render_immediate_to_vec().edits);
    }
}

/// What to put in the context, and what to render over it.
type Mount = (fn(&AppCtx), fn() -> Element);

thread_local! {
    /// What [`Probe`] is about to mount. A thread-local rather than props
    /// because `cargo test` gives every test its own thread, and this way
    /// the component needs no props type of its own.
    static MOUNT: Cell<Option<Mount>> = const { Cell::new(None) };
}

#[expect(
    non_snake_case,
    reason = "a Dioxus component is named like a component, not like a fn"
)]
fn Probe() -> Element {
    let ctx = crate::state::use_app_ctx_provider();
    let (seed, view) = MOUNT.with(Cell::get).expect("nothing was mounted");
    use_hook(|| seed(&ctx));
    view()
}

// ------------------------------------------------------------- fixtures

/// A list row as goose sends one. JSON rather than a struct literal so the
/// fixture says what is on the wire, which is what these screens read.
///
/// `last_modified` is deliberately years old: `relative_time` prints a
/// duration for anything inside a week and a calendar date beyond it, and
/// only the date is a value a test can pin.
fn entry(recipe: &Value, schedule_cron: &Value) -> RecipeListEntry {
    serde_json::from_value(json!({
        "id": "9f2c41ab6d3e0517",
        "recipe": recipe,
        "file_path": "/home/me/.config/goose/recipes/standup.yaml",
        "last_modified": "2020-01-05T09:41:00+00:00",
        "schedule_cron": schedule_cron,
        "slash_command": null,
    }))
    .unwrap()
}

/// A recipe that pins nothing, takes nothing and runs on no timer. The
/// description carries markdown so the screens have to prove which of them
/// renders it and which prints it.
fn plain() -> Value {
    json!({"title": "Morning standup", "description": "What happened **yesterday**."})
}

fn param(requirement: &str) -> Value {
    json!({
        "key": "since",
        "input_type": "string",
        "requirement": requirement,
        "description": "",
    })
}

/// The stroke data an [`Icon`] renders, which is the only thing in the
/// markup that says *which* icon it is.
fn icon(name: &str) -> &'static str {
    path_for(name).unwrap()
}

// ---------------------------------------------------------------- seeds

fn connect(ctx: &AppCtx) {
    let mut conn = ctx.conn;
    conn.set(ConnState::Connected {
        agent: "goose 1.10".to_owned(),
    });
}

fn unsupported_server(ctx: &AppCtx) {
    connect(ctx);
    let mut list = ctx.recipes.list;
    list.write().status = crate::state::ListStatus::Unsupported;
}

fn failed_fetch(ctx: &AppCtx) {
    connect(ctx);
    let mut list = ctx.recipes.list;
    list.write().inline_error = Some("recipes/list timed out after 15s".to_owned());
}

fn first_fetch_in_flight(ctx: &AppCtx) {
    connect(ctx);
    let mut list = ctx.recipes.list;
    list.write().begin();
}

fn one_plain_row(ctx: &AppCtx) {
    connect(ctx);
    let mut list = ctx.recipes.list;
    list.write().settle(vec![entry(&plain(), &Value::Null)]);
}

fn one_busy_row(ctx: &AppCtx) {
    connect(ctx);
    let mut list = ctx.recipes.list;
    list.write().settle(vec![entry(
        &json!({
            "title": "Nightly green build",
            "description": "Runs the gate.",
            "parameters": [param("optional"), param("optional")],
        }),
        &json!("0 30 8 * * 1-5"),
    )]);
}

fn one_row_with_an_unreadable_date(ctx: &AppCtx) {
    connect(ctx);
    let mut row = entry(&plain(), &Value::Null);
    row.last_modified = "whenever".to_owned();
    let mut list = ctx.recipes.list;
    list.write().settle(vec![row]);
}

/// The desktop arrangement: a list beside a detail column that has one of
/// its own rows open.
fn a_row_and_its_detail_open(ctx: &AppCtx) {
    one_plain_row(ctx);
    let (mut tab, mut screen, mut open) = (ctx.tab, ctx.recipes.screen, ctx.recipes.open);
    tab.set(Tab::Recipes);
    screen.set(Screen::Detail);
    open.set(Some(entry(&plain(), &Value::Null)));
}

fn open_plain(ctx: &AppCtx) {
    connect(ctx);
    let mut row = entry(&plain(), &Value::Null);
    row.slash_command = Some("standup".to_owned());
    let mut open = ctx.recipes.open;
    open.set(Some(row));
}

fn open_and_flagged(ctx: &AppCtx) {
    open_plain(ctx);
    let mut scan = ctx.recipes.scan;
    scan.set(ScanState::Warned);
}

fn open_and_asking_for_values(ctx: &AppCtx) {
    connect(ctx);
    let mut open = ctx.recipes.open;
    open.set(Some(entry(
        &json!({
            "title": "Draft release notes",
            "description": "Notes since the last tag.",
            "parameters": [param("required")],
        }),
        &Value::Null,
    )));
}

fn open_with_everything_pinned(ctx: &AppCtx) {
    connect(ctx);
    let mut open = ctx.recipes.open;
    open.set(Some(entry(
        &json!({
            "title": "Nightly green build",
            "description": "Runs the gate.",
            "instructions": "Run `cargo clippy` and report.",
            "prompt": "Start with the workspace lint gate.",
            "settings": {"goose_provider": "anthropic", "goose_model": "claude-sonnet-4-5",
                         "max_turns": 12},
            "extensions": [{"type": "stdio", "name": "github"}],
        }),
        &json!("0 30 8 * * 1-5"),
    )));
}

fn open_on_a_scheduler_less_server(ctx: &AppCtx) {
    open_plain(ctx);
    let mut off = ctx.recipes.scheduling_unsupported;
    off.set(true);
}

fn open_with_a_cron_this_phone_cannot_hold(ctx: &AppCtx) {
    connect(ctx);
    let mut open = ctx.recipes.open;
    open.set(Some(entry(&plain(), &json!("*/15 9-17 * * 1-5"))));
}

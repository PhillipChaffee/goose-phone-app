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

struct Mounted {
    dom: VirtualDom,
    edits: Vec<Mutation>,
    latest: usize,
    timer: tokio::runtime::Runtime,
}

impl Mounted {
    fn mount(seed: fn(&AppCtx), view: fn() -> Element) -> Self {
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

    fn press_last(&mut self) {
        let id = self.clicks().next_back();
        self.press_id(id.unwrap_or_else(|| panic!("that render built nothing pressable")));
    }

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

type Mount = (fn(&AppCtx), fn() -> Element);

thread_local! {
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

fn icon(name: &str) -> &'static str {
    path_for(name).unwrap()
}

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

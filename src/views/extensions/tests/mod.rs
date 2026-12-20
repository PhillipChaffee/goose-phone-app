use super::{
    crumb, this_device, timeout_of, AddSheet, AppCtx, ExtensionDetailView, ExtensionsView,
    GooseExtension, GooseExtensionEntry, McpServer, Screen, Sheet, Shell,
};
use crate::extensions::Toggle;
use crate::state::{ConnState, Tab};
use crate::testkit::{render, render_seeded};

use dioxus::html::{
    set_event_converter, PlatformEventData, SerializedFormData, SerializedHtmlEventConverter,
    SerializedMouseData,
};
use dioxus::prelude::*;
use goose_acp_client::{HttpHeader, HttpMcpServer, StdioMcpServer};
use serde_json::{json, Map, Value};
use std::any::Any;
use std::rc::Rc;

mod add_sheet;
mod connection;
mod controls;
mod detail;
mod list;

// -----------------------------------------------------------------------
// Fixtures. Seeds are `fn` pointers and cannot capture, so everything a
// seed needs is a free function it can call.

fn owned(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// A local MCP server, the shape `mail-imap` has on a real server.
fn stdio(name: &str, command: &str, args: &[&str], env: &[&str], tools: &[&str]) -> GooseExtension {
    GooseExtension::mcp(
        McpServer::Stdio(StdioMcpServer::new(name, command, owned(args))),
        owned(env),
        "Mail the agent can read",
        owned(tools),
    )
}

fn mail() -> GooseExtension {
    stdio(
        "mail-imap",
        "uvx",
        &["mcp-email-server@1.4.2", "stdio"],
        &["MCP_EMAIL_SERVER_PASSWORD"],
        &["list_mailboxes", "get_emails_content"],
    )
}

fn remote(name: &str, url: &str, tools: &[&str]) -> GooseExtension {
    GooseExtension::mcp(
        McpServer::Http(HttpMcpServer::new(
            name,
            url,
            vec![HttpHeader::new(
                "Authorization",
                "Bearer ${TODOIST_API_KEY}",
            )],
        )),
        owned(&["TODOIST_API_KEY"]),
        "Tasks the agent can read",
        owned(tools),
    )
}

fn builtin(name: &str, display_name: Option<&str>, timeout: Option<u64>) -> GooseExtension {
    GooseExtension::Builtin {
        name: name.to_owned(),
        description: None,
        display_name: display_name.map(ToOwned::to_owned),
        timeout,
        bundled: None,
        available_tools: Some(owned(&["shell"])),
        extra: Map::new(),
    }
}

/// Enabled, with the config key goose derives from the name.
fn entry(extension: GooseExtension) -> GooseExtensionEntry {
    let config_key = Some(extension.name().to_owned());
    GooseExtensionEntry {
        extension,
        enabled: true,
        config_key,
        extra: Map::new(),
    }
}

fn connect(ctx: &AppCtx) {
    let mut conn = ctx.conn;
    conn.set(ConnState::Connected {
        agent: "goose".to_owned(),
    });
}

/// Connected, with a list the server has already answered.
fn show(ctx: &AppCtx, items: Vec<GooseExtensionEntry>) {
    connect(ctx);
    let mut list = ctx.extensions.list;
    list.write().items = items;
}

fn list_view() -> Element {
    rsx! { super::ExtensionsView {} }
}

fn detail_view() -> Element {
    rsx! { super::ExtensionDetailView {} }
}

/// The first 600 characters, for a message that has to say what DID render.
fn head(html: &str) -> &str {
    &html[..html.len().min(600)]
}

// -----------------------------------------------------------------------
// Tapping.
//
// `src/testkit.rs` renders; it does not tap, and every control on this
// screen is an `onclick` that `dioxus_ssr` will never fire. So the whole
// of what the FAB, the rows, the catalogue and the sheet's own buttons DO
// sat outside the suite: the markup could be perfect while the FAB set the
// wrong signal.
//
// A tap needs the `VirtualDom` itself, which `render_seeded` does not hand
// back, so these mount their own — six lines, and each scenario is a plain
// `fn() -> Element` that seeds and then renders, so no harness type has to
// be rebuilt to carry them.
//
// WHICH ELEMENT IS TAPPED IS NOT GUESSED AT. Dioxus addresses an element
// by an `ElementId` assigned in creation order, and nothing in the markup
// maps back to one — picking "the fourth listener" would be a test that
// silently moves to another control the moment a button is added above it.
// So every element on the screen is tapped, each in its own fresh mount,
// and the assertion is on HOW MANY of them did the thing. "Exactly one
// control opens the catalogue" is a stronger claim than "this one does",
// and it cannot rot into pointing at the wrong element.

/// An `ElementId` past the end is ignored rather than fatal
/// (`Runtime::handle_event` does a `get`), so this only has to be larger
/// than any screen here.
const EVERY_ELEMENT: u32 = 120;

/// Mount, deliver one event to one element, and hand back the markup that
/// produced.
///
/// The listener an `onclick` installs takes a `PlatformEventData`, not a
/// `MouseData`: the shell that owns the window is what turns one into the
/// other, through a converter registered process-wide. There is no shell
/// here, so this registers the serialized one dioxus-html ships for
/// exactly this — a write of a global, but an idempotent one, and nothing
/// else in the suite delivers an event for it to affect.
fn deliver(
    app: fn() -> Element,
    name: &str,
    data: Box<dyn Any>,
    target: u32,
    bubbles: bool,
) -> String {
    let _ = crate::testkit::storage_dir();
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    // A handler that reaches `show_toast` spawns a `tokio::time::sleep`,
    // and Dioxus polls it during the re-render below.
    let reactor = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("a current-thread runtime for the toast timer to register with");
    let _guard = reactor.enter();
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    let event: Rc<dyn Any> = Rc::new(PlatformEventData::new(data));
    dom.runtime().handle_event(
        name,
        dioxus::dioxus_core::Event::new(event, bubbles),
        dioxus::dioxus_core::ElementId(target as usize),
    );
    dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
    dioxus_ssr::render(&dom)
}

/// Tap one element. Without bubbling unless the question is about
/// bubbling: a tap that walked up the tree would fire the same handler
/// once per element inside the control, and "exactly one control does this"
/// is the whole shape of the assertions below.
fn tap(app: fn() -> Element, target: u32, bubbles: bool) -> String {
    deliver(
        app,
        "click",
        Box::new(SerializedMouseData::default()),
        target,
        bubbles,
    )
}

/// How many of the screen's elements, tapped one at a time, leave it in a
/// state `outcome` recognises.
fn taps_that(app: fn() -> Element, bubbles: bool, outcome: fn(&str) -> bool) -> usize {
    (1..=EVERY_ELEMENT)
        .filter(|target| outcome(&tap(app, *target, bubbles)))
        .count()
}

/// The same, for a keystroke into one element.
fn type_into(app: fn() -> Element, target: u32, text: &str) -> String {
    deliver(
        app,
        "input",
        Box::new(SerializedFormData::new(text.to_owned(), Vec::new())),
        target,
        false,
    )
}

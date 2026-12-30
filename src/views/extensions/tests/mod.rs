use super::{
    heading, timeout_of, AddSheet, AppCtx, ExtensionDetailView, ExtensionsView, GooseExtension,
    GooseExtensionEntry, McpServer, Screen, Sheet,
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

fn owned(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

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

fn head(html: &str) -> &str {
    &html[..html.len().min(600)]
}

const EVERY_ELEMENT: u32 = 120;

fn deliver(
    app: fn() -> Element,
    name: &str,
    data: Box<dyn Any>,
    target: u32,
    bubbles: bool,
) -> String {
    let _ = crate::testkit::storage_dir();
    set_event_converter(Box::new(SerializedHtmlEventConverter));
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

fn tap(app: fn() -> Element, target: u32, bubbles: bool) -> String {
    deliver(
        app,
        "click",
        Box::new(SerializedMouseData::default()),
        target,
        bubbles,
    )
}

fn taps_that(app: fn() -> Element, bubbles: bool, outcome: fn(&str) -> bool) -> usize {
    (1..=EVERY_ELEMENT)
        .filter(|target| outcome(&tap(app, *target, bubbles)))
        .count()
}

fn type_into(app: fn() -> Element, target: u32, text: &str) -> String {
    deliver(
        app,
        "input",
        Box::new(SerializedFormData::new(text.to_owned(), Vec::new())),
        target,
        false,
    )
}

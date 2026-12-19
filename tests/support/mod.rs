pub(crate) mod chat_start;
mod code;
mod code_create;
mod code_ownership;
mod code_turns;
mod permissions;
pub(crate) use code_ownership::Manager;
pub(crate) mod extensions;
mod goose;
mod ownership;
mod replay;
mod replies;
pub(crate) mod scheduled_recipes;
pub(crate) use ownership::code_manager;
pub(crate) mod trust;

use crate::{
    nav,
    serverkit::{self, ReplyGate, Server},
    state::{use_app_ctx, Tab},
    testkit,
    views::{press, sessions::pressing::Mounted},
};
use dioxus::prelude::*;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub(crate) struct Journey {
    screen: Mounted,
    server: Server,
    prefix: String,
    code: bool,
    code_completed: tokio::sync::broadcast::Sender<String>,
}

fn view() -> Element {
    let ctx = use_app_ctx();
    let destination = nav::current(&ctx);
    let screen = (destination.detail)(&ctx)
        .map(|detail| detail.view)
        .or_else(|| destination.root.map(|root| root(&ctx)));
    rsx! {
        {screen}
        crate::views::chat::PermissionModal {}
        if let Some(message) = (ctx.toast)() {
            div { class:"toast", "{message}" }
        }
    }
}

impl Journey {
    pub(crate) fn goose() -> Self {
        Self::mount(Some(goose::sessions))
    }

    pub(crate) fn read_only_goose() -> Self {
        Self::mount(Some(goose::read_only))
    }

    pub(crate) fn code() -> Self {
        Self::mount(None)
    }

    fn mount(script: Option<serverkit::Script>) -> Self {
        Self::mount_view(script, view)
    }

    fn mount_view(script: Option<serverkit::Script>, view: fn() -> Element) -> Self {
        let prefix = testkit::mount_prefix();
        let screen = testkit::in_storage_scope(&prefix, || Mounted::mount(|_| {}, view));
        let (code_completed, _) = tokio::sync::broadcast::channel(64);
        let server = if let Some(script) = script {
            serverkit::serve(screen.runtime(), script)
        } else {
            let server = code::serve_recording(screen.runtime(), code_completed.clone(), false);
            screen.with(|ctx| {
                let mut settings = ctx.settings;
                settings.write().code_server_url = server.base_url.clone();
                settings.write().code_password = "synthetic-password".into();
                ctx.tab.clone().set(Tab::Code);
            });
            server
        };
        Self {
            screen,
            server,
            prefix,
            code: script.is_none(),
            code_completed,
        }
    }

    pub(crate) fn relaunch(&mut self) {
        crate::code::drain_cache_writes();
        testkit::in_storage_scope(&self.prefix, || self.screen.remount());
    }

    pub(crate) fn draft(&self) -> String {
        self.screen.with(|ctx| {
            if self.code {
                ctx.code_draft.peek().clone()
            } else {
                ctx.chat_draft.peek().clone()
            }
        })
    }

    pub(crate) fn visible_count(&self, scope: &str, label: &str) -> usize {
        ["click", "textbox"]
            .into_iter()
            .map(|role| press::controls(self.screen.dom(), scope, role, label).len())
            .sum()
    }

    pub(crate) fn routes(&self) -> Vec<String> {
        self.server
            .log()
            .into_iter()
            .map(|(route, _)| route)
            .filter(|route| route.contains(' '))
            .collect()
    }

    pub(crate) fn url(&self) -> String {
        self.server.base_url.clone()
    }

    pub(crate) fn hold(&self, method: &str) -> ReplyGate {
        self.server.hold(method)
    }

    pub(crate) fn received(&mut self, gate: &mut ReplyGate) -> Value {
        self.screen.pump_until(gate.received())
    }

    pub(crate) fn release_and_wait(&mut self, gate: ReplyGate) {
        self.screen.pump_until(gate.release_queued());
        self.round_trip();
    }

    // A request on the same socket puts a bound on negative assertions.
    // This pumps both the network actor and any runnable mounted handlers.
    #[expect(
        clippy::expect_used,
        reason = "a failed round trip invalidates stale reply assertions"
    )]
    pub(crate) fn round_trip(&mut self) {
        let client = self
            .screen
            .with(|ctx| ctx.client.peek().clone().expect("connected client"));
        self.screen.pump_until(async {
            client
                .request("test/round-trip", json!({}))
                .await
                .expect("round trip");
        });
    }

    pub(crate) fn tap(&mut self, scope: &str, label: &str) {
        self.screen.press_in(scope, label);
    }

    pub(crate) fn type_text(&mut self, label: &str, value: &str) {
        self.screen.type_into(label, value);
    }

    pub(crate) fn titles(&self) -> Vec<String> {
        press::rendered(self.screen.dom(), Some("session-title"))
    }

    pub(crate) fn visible(&self, text: &str) -> bool {
        press::rendered(self.screen.dom(), None)
            .iter()
            .any(|s| s.trim() == text)
    }

    pub(crate) fn wait_for(&mut self, text: &str) -> bool {
        let start = Instant::now();
        while !self.visible(text) && start.elapsed() < Duration::from_secs(5) {
            self.screen.settle_for(1);
        }
        self.visible(text)
    }

    pub(crate) fn calls(&self, method: &str) -> Vec<Value> {
        self.server
            .log()
            .into_iter()
            .filter_map(|(name, params)| {
                (name == method || name.split_once('?').is_some_and(|(path, _)| path == method))
                    .then_some(params)
            })
            .collect()
    }
}

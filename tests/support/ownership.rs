use super::{goose, Journey};
use crate::{
    ask_journal::Backing,
    state::{self, Screen},
};
use dioxus::prelude::*;
use dioxus_sdk_storage::StorageBacking as _;
use serde_json::Value;
use tokio::sync::oneshot;

impl Journey {
    pub(crate) fn goose_accounts() -> Self {
        let mut app = Self::goose();
        app.server = goose::accounts(app.screen.runtime());
        app
    }

    pub(crate) fn open_settings(&mut self) {
        self.screen.with(|ctx| {
            let mut screen = ctx.screen;
            screen.set(Screen::Settings);
        });
        self.screen.settle_for(1);
    }

    pub(crate) fn saved_settings(&self) -> Option<Value> {
        Backing::get(&format!("{}settings", self.prefix))
    }

    pub(crate) fn refresh_goose(&mut self) {
        let (send, done) = oneshot::channel();
        self.screen.with(|ctx| {
            let ctx = *ctx;
            dioxus::dioxus_core::spawn_forever(async move {
                state::refresh_sessions(&ctx, false).await;
                let _ = send.send(());
            });
        });
        assert!(self.screen.pump_until(done).is_ok());
    }

    // The button disables itself while dialing. Automatic reconnect and a
    // manual replacement can still overlap, so drive the same entry point.
    pub(crate) fn start_dial(&self, key: &str) -> oneshot::Receiver<bool> {
        let (send, done) = oneshot::channel();
        self.screen.with(|ctx| {
            let ctx = *ctx;
            let mut settings = ctx.settings.peek().clone();
            settings.server_url = self.url();
            settings.secret_key = key.to_owned();
            dioxus::dioxus_core::spawn_forever(async move {
                let _ = send.send(state::establish_with_settings(&ctx, settings).await);
            });
        });
        done
    }

    pub(crate) fn finish_dial(&mut self, done: oneshot::Receiver<bool>) -> bool {
        self.screen.pump_until(done) == Ok(true)
    }

    pub(crate) fn probe_target_b(&self) -> String {
        self.goose_probe().base_url
    }

    pub(crate) fn goose_probe(&self) -> crate::serverkit::Server {
        goose::probe_b(self.screen.runtime())
    }
    pub(crate) fn open_chats(&mut self) {
        self.screen.with(|ctx| {
            let mut screen = ctx.screen;
            screen.set(Screen::Sessions);
        });
        self.screen.settle_for(1);
    }

    // Markdown is injected as HTML and absent from the text-node driver.
    pub(crate) fn history_visible(&self, text: &str) -> bool {
        self.screen.html().contains(&format!("<p>{text}</p>"))
    }
    pub(crate) fn wait_for_history(&mut self, text: &str) -> bool {
        let start = std::time::Instant::now();
        while !self.history_visible(text) && start.elapsed() < std::time::Duration::from_secs(5) {
            self.screen.settle_for(1);
        }
        self.history_visible(text)
    }
    pub(crate) fn second_endpoint(&mut self) -> String {
        self.server = goose::accounts(self.screen.runtime());
        self.url()
    }
}

impl Journey {
    #[expect(
        clippy::expect_used,
        reason = "a missing fixture invalidates the storage check"
    )]
    pub(crate) fn legacy_goose() -> Self {
        use crate::testkit;
        let _scope = testkit::StorageScope::fresh();
        let settings: Value =
            serde_json::from_str(include_str!("../fixtures/legacy/settings.json"))
                .expect("legacy settings");
        Backing::set(testkit::storage_key("settings"), &settings);
        Self::goose_accounts()
    }
}

pub(crate) fn code_manager(rt: &tokio::runtime::Runtime) -> crate::serverkit::Server {
    super::code::serve(rt)
}

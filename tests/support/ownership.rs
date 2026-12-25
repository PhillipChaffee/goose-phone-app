use super::{goose, Journey};
use crate::{
    ask_journal::Backing,
    chats::sessions::refresh_sessions,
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
                refresh_sessions(&ctx, false).await;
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
                let _ = send.send(
                    state::connection::establish_with_settings(
                        &ctx,
                        settings,
                        crate::state::ownership::AccountChoice::Reconnect,
                    )
                    .await,
                );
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
        reason = "a missing fixture or backing file invalidates the storage check"
    )]
    pub(crate) fn legacy_goose() -> (Self, Vec<u8>) {
        use crate::testkit;
        let _scope = testkit::StorageScope::fresh();
        let settings: Value =
            serde_json::from_str(include_str!("../fixtures/legacy/settings.json"))
                .expect("legacy settings");
        let journal: Value =
            serde_json::from_str(include_str!("../fixtures/legacy/lost_asks.json"))
                .expect("legacy journal");
        Backing::set(testkit::storage_key("settings"), &settings);
        let key = testkit::storage_key("lost_asks");
        Backing::set(key.clone(), &journal);
        let bytes = std::fs::read(testkit::storage_dir().join(key)).expect("journal on disk");
        (Self::goose_accounts(), bytes)
    }

    pub(crate) fn journal_matches(&self, bytes: &[u8]) -> bool {
        let key = format!("{}lost_asks", self.prefix);
        std::fs::read(crate::testkit::storage_dir().join(key)).is_ok_and(|saved| saved == bytes)
    }
}

pub(crate) fn code_manager(rt: &tokio::runtime::Runtime) -> crate::serverkit::Server {
    super::code::serve(rt)
}

impl Journey {
    #[expect(
        clippy::expect_used,
        reason = "Every storage file in this mount must decode"
    )]
    pub(crate) fn assert_no_saved_credentials(&self) {
        crate::code::drain_cache_writes();
        let files = std::fs::read_dir(crate::testkit::storage_dir()).expect("storage directory");
        let mut found_settings = false;
        for file in files {
            let key = file
                .expect("storage file")
                .file_name()
                .into_string()
                .expect("storage key");
            if !key.starts_with(&self.prefix) {
                continue;
            }
            found_settings |= key == format!("{}settings", self.prefix);
            let value: Value = Backing::get(&key).expect("decoded storage file");
            assert!(!key.contains("synthetic-"));
            let decoded = value.to_string();
            assert!(!decoded.contains("synthetic-"));
            assert!(!decoded.contains("secret_key"));
            assert!(!decoded.contains("code_password"));
        }
        assert!(found_settings);
    }
}

impl Journey {
    #[expect(
        clippy::expect_used,
        reason = "The permission journal must be readable on disk"
    )]
    pub(crate) fn wait_for_saved_request(&mut self, title: &str) {
        let started = std::time::Instant::now();
        loop {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(5),
                "the open permission did not reach disk"
            );
            self.screen.settle_for(1);
            for file in std::fs::read_dir(crate::testkit::storage_dir()).expect("storage directory")
            {
                let key = file
                    .expect("file")
                    .file_name()
                    .into_string()
                    .expect("storage key");
                if key.starts_with(&format!("{}lost_asks", self.prefix)) {
                    let records: Vec<Value> = Backing::get(&key).expect("journal entries");
                    if records
                        .iter()
                        .any(|r| r["title"] == title && r["state"] == "Open")
                    {
                        return;
                    }
                }
            }
        }
    }
}

impl Journey {
    #[expect(
        clippy::expect_used,
        reason = "The original unassigned cache must exist before launch"
    )]
    pub(crate) fn with_unreadable_cache(bytes: &[u8]) -> Self {
        let _scope = crate::testkit::StorageScope::fresh();
        let key = crate::testkit::storage_key("code_cache");
        std::fs::write(crate::testkit::storage_dir().join(key), bytes)
            .expect("write unassigned cache");
        Self::goose()
    }
}

impl Journey {
    #[expect(
        clippy::expect_used,
        reason = "The selected account must have a scoped storage file"
    )]
    pub(crate) fn account_path(&self, resource: &str) -> std::path::PathBuf {
        crate::code::drain_cache_writes();
        let dir = crate::testkit::storage_dir();
        let accounts = format!("{}accounts", self.prefix);
        if resource == "accounts" {
            return dir.join(accounts);
        }
        let profiles: Vec<Value> = Backing::get(&accounts).expect("account directory");
        let backend = if resource == "code_cache" {
            "Code"
        } else {
            "Goose"
        };
        let profile = profiles
            .iter()
            .find(|p| p["endpoint"]["backend"] == backend)
            .expect("account profile");
        let selected = profile["selected"].as_str().expect("selected account");
        dir.join(format!("{}{resource}.{selected}", self.prefix))
    }
}

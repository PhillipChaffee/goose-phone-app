use super::{press, Journey};
use crate::code::{catalogue, chat_lifecycle};
use dioxus::prelude::*;
use std::time::Duration;

impl Journey {
    // Exercise the same selection handlers even for references a catalogue
    // wouldn't normally offer. Other notes starts with no model override.
    pub(crate) fn choose_code_options(&mut self, model: Option<&str>) {
        self.screen.with(|ctx| {
            if let Some(model) = model {
                catalogue::set_code_model(ctx, model);
            }
            catalogue::set_code_effort(ctx, Some("high"));
            catalogue::set_code_agent(ctx, "build");
        });
        self.screen.settle_for(1);
    }

    // The normal tap helper renders immediately, which can poll the spawned
    // send before the user has a chance to switch chats.
    #[expect(clippy::expect_used, reason = "the manager fixture lists both chats")]
    pub(crate) fn send_then_switch_before_dispatch(&mut self) {
        let send = press::hold_click(self.screen.dom(), "Send");
        let timer = self.screen.runtime().enter();
        send(self.screen.dom());
        self.screen.with(|ctx| {
            let next = ctx
                .code
                .chats
                .peek()
                .iter()
                .find(|chat| chat.id == "notes-1")
                .cloned()
                .expect("Quickstart");
            chat_lifecycle::open_code_chat(ctx, next);
        });
        drop(timer);
        self.screen.settle_for(1);
    }

    pub(crate) fn wait_for_code_idle(&mut self) {
        let start = std::time::Instant::now();
        while self.visible_count("", "Stop") != 0 && start.elapsed() < Duration::from_secs(5) {
            self.screen.settle_for(1);
        }
        assert_eq!(self.visible_count("", "Send"), 1);
    }

    pub(crate) fn advance_code_clock(&mut self, elapsed: Duration) {
        self.screen.runtime().block_on(async {
            tokio::time::pause();
            tokio::time::advance(elapsed).await;
            tokio::time::resume();
        });
        self.screen.settle_for(1);
    }

    pub(crate) fn code_history_count(&self, text: &str) -> usize {
        self.screen
            .html()
            .matches(&format!("class=\"bubble-text\">{text}</div>"))
            .count()
    }
}

impl Journey {
    pub(crate) fn finish_code_response(&mut self, route: &str, release: impl FnOnce()) {
        let mut completed = self.code_completed.subscribe();
        release();
        self.screen.pump_until(async {
            while let Ok(closed) = completed.recv().await {
                if closed == route {
                    return;
                }
            }
            unreachable!("no completion for {route}");
        });
        self.screen.settle_for(1);
    }
}

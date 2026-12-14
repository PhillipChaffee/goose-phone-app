use super::Journey;
use serde_json::{json, Value};

impl Journey {
    pub(crate) fn push_history(&mut self, session: &str, updates: &[Value]) {
        for update in updates {
            self.server
                .notify(&json!({"jsonrpc":"2.0","method":"session/update",
                "params":{"sessionId":session,"update":update}}));
        }
        self.round_trip();
    }

    pub(crate) fn transcript_html(&self) -> String {
        self.screen
            .html()
            .split_once("<main")
            .and_then(|(_, main)| main.split_once("</main>"))
            .map(|(main, _)| main.to_owned())
            .unwrap_or_default()
    }

    pub(crate) fn send_enabled(&self) -> bool {
        self.screen.html().split("<button").skip(1).any(|button| {
            button.split_once('>').is_some_and(|(attrs, _)| {
                attrs.contains("title=\"Send\"") && !attrs.contains("disabled")
            })
        })
    }

    #[expect(
        clippy::expect_used,
        reason = "the disconnect must happen on the active loopback connection"
    )]
    pub(crate) fn drop_goose_socket(&mut self) {
        use dioxus::prelude::*;
        let client = self
            .screen
            .with(|ctx| ctx.client.peek().clone().expect("connected client"));
        assert!(self
            .screen
            .pump_until(client.request("test/drop", json!({})))
            .is_err());
    }

    // Drive only the socket actor until both the update batch and the
    // following load result have arrived. The mounted pump still has work.
    #[expect(
        clippy::expect_used,
        reason = "the round trip must reach the same socket"
    )]
    pub(crate) fn queued_replay(&mut self, gate: super::ReplyGate, updates: &[Value]) {
        use dioxus::prelude::*;
        let client = self
            .screen
            .with(|ctx| ctx.client.peek().clone().expect("client"));
        self.server.notify(&json!(updates));
        self.screen.runtime().block_on(async {
            gate.release_queued().await;
            client
                .request_with_timeout(
                    "test/round-trip",
                    json!({}),
                    std::time::Duration::from_secs(5),
                )
                .await
                .expect("same socket");
        });
        self.round_trip();
    }
}

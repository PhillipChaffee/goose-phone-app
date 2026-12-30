use super::Journey;
use crate::chats::permissions::{answer_permission, LivePermission};
use crate::state;
use dioxus::prelude::*;
use serde_json::Value;

#[expect(
    clippy::expect_used,
    reason = "The fixture injects a fault into a live socket"
)]
impl Journey {
    pub(crate) fn emit(&mut self, frame: Value) {
        let client = self
            .screen
            .with(|ctx| ctx.client.peek().clone().expect("connected"));
        self.screen.pump_until(async {
            client.request("test/emit", frame).await.expect("sent");
        });
        self.round_trip();
    }

    pub(crate) fn hold_click(&self, label: &str) -> impl Fn(&mut Self) + use<> {
        let click = super::press::hold_click(self.screen.dom(), label);
        move |app| {
            let timer = app.screen.runtime().enter();
            click(app.screen.dom());
            drop(timer);
            app.screen.settle_for(2);
        }
    }

    pub(crate) fn unoffered_answer(&self) {
        self.screen.with(|ctx| {
            let target = LivePermission::capture(
                ctx,
                &ctx.chats.goose_pending_permissions.peek()[0].request_id,
            );
            answer_permission(ctx, &target, Some("allow_once".to_owned()));
        });
    }

    pub(crate) fn close_socket_before_pump(&self) {
        let client = self
            .screen
            .with(|ctx| ctx.client.peek().clone().expect("connected"));
        client.close();
        let result = self
            .screen
            .runtime()
            .block_on(client.request("test/round-trip", Value::Null));
        assert!(matches!(result, Err(goose_acp_client::AcpError::Closed)));
    }

    pub(crate) fn disconnect_before_receipt(&self, label: &str) {
        let _timer = self.screen.runtime().enter();
        super::press::hold_click(self.screen.dom(), label)(self.screen.dom());
        self.screen.with(state::connection::disconnect);
    }

    pub(crate) fn tap_without_client(&mut self, label: &str) {
        let client = self
            .screen
            .with(|ctx| ctx.client.clone().write().take().expect("connected"));
        self.tap("", label);
        self.screen.with(|ctx| ctx.client.clone().set(Some(client)));
    }
}

impl Journey {
    pub(crate) fn stop_traffic(&self) -> Vec<(String, Value)> {
        self.server
            .log()
            .into_iter()
            .filter(|(method, _)| matches!(method.as_str(), "test/response" | "session/cancel"))
            .collect()
    }
}

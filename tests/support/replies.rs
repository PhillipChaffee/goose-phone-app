use super::{serverkit, Journey, ReplyGate, Server};
use dioxus::prelude::*;
use goose_acp_client::AcpClient;
use serde_json::{json, Value};

pub(super) fn features(method: &str, params: &Value) -> serverkit::Reply {
    match serverkit::short(method) {
        "recipes/list" => serverkit::ok(json!({"recipes":[{
            "id":"r1","recipe":{"title":"Daily notes","description":"Summary"},
            "file_path":"/demo/r1.yaml","last_modified":"2026-08-23T18:42:11Z","schedule_cron":null
        }]})),
        "recipes/scan" => serverkit::ok(json!({"has_security_warnings":false})),
        "sources/list" if params["type"] == "skill" => serverkit::ok(json!({"sources":[{
            "name":"B skill","type":"skill","description":"Describe","content":"summary","path":"/demo/s","global":true
        }]})),
        "sources/list" => serverkit::ok(json!({"sources":[]})),
        "config/extensions/list" => {
            serverkit::ok(json!({"extensions":[{"configKey":"notes","extension":{
            "type":"builtin","name":"notes","display_name":"B extension"
        }}],"warnings":[]}))
        }
        "schedules/list" => serverkit::ok(json!({"jobs":[{
            "id":"B job","source":"/demo/r1.yaml","cron":"0 0 2 * * *","currentlyRunning":false,"paused":false
        }]})),
        "schedules/sessions/list" => serverkit::ok(
            json!({"sessions":[{"sessionId":"chat_1","cwd":"/demo","title":"B run"}]}),
        ),
        "test/drop" => (std::time::Duration::ZERO, Err(Value::Null)),
        _ => super::goose::sessions(method, params),
    }
}

pub(crate) struct DelayedConnection {
    client: AcpClient,
    server: Server,
}

impl DelayedConnection {
    pub(crate) fn calls(&self, method: &str) -> Vec<Value> {
        self.server
            .log()
            .into_iter()
            .filter_map(|(name, params)| (method == name).then_some(params))
            .collect()
    }
}

#[expect(
    clippy::expect_used,
    reason = "the stale reply must reach a live loopback socket"
)]
impl Journey {
    pub(crate) fn features() -> Self {
        Self::mount(Some(features))
    }

    pub(crate) fn features_endpoint(&mut self) -> String {
        self.server = serverkit::serve(self.screen.runtime(), features);
        self.url()
    }

    // Keep the old socket writable until the intended reply reaches its actor.
    // Otherwise closing it first converts every outcome into AcpError::Closed.
    pub(crate) fn defer_close(&self) -> DelayedConnection {
        let client = self
            .screen
            .with(|ctx| ctx.client.clone().write().take().expect("live connection"));
        DelayedConnection {
            client,
            server: self.server.clone(),
        }
    }

    pub(crate) fn finish_close(&mut self, old: &DelayedConnection, local: bool) {
        if local {
            old.client.close();
        }
        assert!(self
            .screen
            .pump_until(old.client.request("test/drop", json!({})))
            .is_err());
        self.screen.settle_for(2);
    }

    // Advance the mounted clock only after receipt, outside the network
    // barriers. Resume before waiting on a socket or polling the DOM.
    pub(crate) fn advance_config_deadline(&self) {
        self.screen.runtime().block_on(async {
            tokio::time::pause();
            tokio::time::advance(std::time::Duration::from_secs(31)).await;
            tokio::time::resume();
        });
    }

    pub(crate) fn push_config(&mut self, session: &str, mut update: Value) {
        update["sessionUpdate"] = json!("config_option_update");
        self.server
            .notify(&json!({"jsonrpc":"2.0","method":"session/update",
            "params":{"sessionId":session,"update":update}}));
        self.round_trip();
    }

    pub(crate) fn queue_reply(&mut self, gate: ReplyGate, body: Result<Value, Value>) {
        self.screen.pump_until(gate.reply(body));
    }

    pub(crate) fn reply(&mut self, gate: ReplyGate, body: Result<Value, Value>) {
        self.queue_reply(gate, body);
        self.round_trip();
    }

    pub(crate) fn reply_on(
        &mut self,
        old: &DelayedConnection,
        gate: ReplyGate,
        body: Result<Value, Value>,
    ) {
        self.screen.pump_until(gate.reply(body));
        self.screen
            .pump_until(old.client.request("test/round-trip", json!({})))
            .expect("old socket round trip");
        self.round_trip();
    }

    pub(crate) fn refresh_feature(&self, feature: &str) {
        self.screen
            .with(|ctx| crate::viewport::refresh_named(ctx, feature));
    }

    pub(crate) fn poll_scheduler(&self) {
        self.screen.with(|ctx| {
            let ctx = *ctx;
            dioxus::dioxus_core::spawn_forever(
                async move { crate::scheduler::poll_once(&ctx).await },
            );
        });
    }

    pub(crate) fn refreshing(&self) -> bool {
        self.screen.html().contains("data-refreshing=\"true\"")
    }
}

use super::{goose, serverkit, Journey};
use crate::extensions::{CatalogEntry, CatalogSecret};
use goose_acp_client::{GooseExtension, McpServer, StdioMcpServer};
use serde_json::{json, Value};

pub(crate) const SAMPLE: CatalogEntry = CatalogEntry {
    id: "sample",
    display_name: "Sample",
    summary: "Synthetic integration",
    secrets: &[
        CatalogSecret {
            key: "SAMPLE_USER",
            prompt: "User",
        },
        CatalogSecret {
            key: "SAMPLE_TOKEN",
            prompt: "Token",
        },
    ],
    tier: 2,
    scope: "Reads notes.",
    build: || {
        GooseExtension::mcp(
            McpServer::Stdio(StdioMcpServer::new("sample", "fake", vec![])),
            vec!["SAMPLE_USER".into(), "SAMPLE_TOKEN".into()],
            "Sample notes",
            vec!["read-notes".into()],
        )
    },
};

pub(crate) fn listed(enabled: bool) -> Value {
    json!({"extensions":[{
        "configKey":"stored-sample", "enabled":enabled,
        "extension":{
            "type":"mcp","server":{"name":"sample","command":"fake","args":[],"env":[]},
            "envKeys":["SAMPLE_USER","SAMPLE_TOKEN"],"description":"Sample notes",
            "timeout":300,"available_tools":["read-notes"]
        }
    }],"warnings":[]})
}

impl Journey {
    pub(crate) fn extensions() -> Self {
        Self::mount(Some(|method, params| {
            if serverkit::short(method) == "config/extensions/list" {
                serverkit::ok(listed(false))
            } else {
                goose::sessions(method, params)
            }
        }))
    }

    pub(crate) fn setup_error(&self) -> String {
        crate::views::press::rendered(self.screen.dom(), Some("error-box")).join(" ")
    }
}

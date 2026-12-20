use super::{
    clock_label, crowding, crumb, format_tokens, goose_setting_rows, is_mode_chip, mode_chip_label,
    mode_choices, permission_button_class, permission_label, tool_icon, tool_kind_phrase,
    tool_kind_word, tool_run_summary, tool_status_label, ConfigOption,
};
use crate::ask_journal::{AskRecord, AskState, LostCause};
use crate::shell::Shell;
use crate::state::{ChatItem, ChatState};
use crate::testkit::{render, render_seeded};
use dioxus::prelude::*;
use goose_acp_client::{
    ConfigChoice, FileDiff, PermissionOption, PermissionRequest, SessionInfo, ToolCallContent,
    ToolCallUpdate,
};

mod composer;
mod permissions;
mod stylesheet;
mod transcript;

fn choice(value: &str, name: &str, description: Option<&str>) -> ConfigChoice {
    ConfigChoice {
        value: value.to_owned(),
        name: name.to_owned(),
        description: description.map(str::to_owned),
    }
}

// ------------------------------------------------------- mounted views

fn chat() -> fn() -> Element {
    || rsx! { super::ChatView {} }
}

fn modal() -> fn() -> Element {
    || rsx! { super::PermissionModal {} }
}

pub(super) fn model_option() -> ConfigOption {
    ConfigOption {
        config_id: "model".to_owned(),
        name: "Model".to_owned(),
        description: None,
        category: Some("model".to_owned()),
        kind: Some("select".to_owned()),
        current_value: Some("sonnet".to_owned()),
        options: vec![
            choice("sonnet", "Claude Sonnet 5", None),
            choice("opus", "Claude Opus 5", None),
        ],
    }
}

pub(super) fn mode_option() -> ConfigOption {
    ConfigOption {
        config_id: "mode".to_owned(),
        name: "Mode".to_owned(),
        description: None,
        category: Some("mode".to_owned()),
        kind: Some("select".to_owned()),
        current_value: Some("auto".to_owned()),
        options: vec![
            choice("auto", "Auto", Some("Run tools without asking.")),
            choice("approve", "Manual approval", None),
        ],
    }
}

pub(super) fn lost(session_id: &str, title: &str) -> AskRecord {
    let mut record = AskRecord::open(
        session_id.to_owned(),
        "Rotate the certificate".to_owned(),
        format!("call-{title}"),
        title.to_owned(),
        1_800_000_000,
    );
    record.state = AskState::Lost {
        at: 1_800_000_060,
        cause: LostCause::Connection,
    };
    record
}

pub(super) fn permission_ask(session_id: &str, title: Option<&str>) -> PermissionRequest {
    PermissionRequest {
        request_id: serde_json::Value::from(7),
        session_id: session_id.to_owned(),
        tool_call: ToolCallUpdate {
            tool_call_id: "call-1".to_owned(),
            title: title.map(str::to_owned),
            ..ToolCallUpdate::default()
        },
        // Deliberately in the order a real ACP server sent them, with the
        // broadest grant first.
        options: vec![
            permission_choice("0", "allow_always"),
            permission_choice("1", "allow_once"),
            permission_choice("2", "reject_once"),
        ],
    }
}

fn permission_choice(option_id: &str, name: &str) -> PermissionOption {
    PermissionOption {
        option_id: option_id.to_owned(),
        name: Some(name.to_owned()),
        kind: None,
    }
}

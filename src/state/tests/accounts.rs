use super::{now_secs, App, Settings};
use crate::{
    ask_journal::{loss_count, losses_in, AskRecord},
    state::ownership::{AccountChoice, Backend},
    testkit,
};
use dioxus::prelude::ReadableExt as _;

#[test]
fn unassigned_journal_is_silent_before_connecting() {
    let request = AskRecord::open(
        "chat_1".into(),
        "Private".into(),
        "read".into(),
        "Private request".into(),
        now_secs(),
    );
    let app = App::mount_over(&vec![request]);
    app.run(|ctx| {
        let journal = ctx.journal();
        assert_eq!(loss_count(&journal.read(), "chat_1"), 0);
        assert!(losses_in(&journal.read(), "chat_1").is_empty());
    });
}

#[test]
fn account_selection_respects_normalized_endpoints_backend_and_trust() {
    testkit::with_ctx(
        |_| {},
        |ctx| {
            let mut draft = Settings {
                server_url: "wss://SERVER.EXAMPLE:443/acp".into(),
                code_server_url: "https://server.example/".into(),
                fingerprint: "ab".repeat(32),
                ..Settings::default()
            };
            assert!(ctx
                .bind_account(Backend::Goose, &draft, AccountChoice::New)
                .is_ok());
            draft.server_url = "https://server.example/".into();
            draft.fingerprint = ["AB"; 32].join(":");
            assert_eq!(ctx.saved_accounts(Backend::Goose, &draft), [(1, true)]);
            assert!(ctx.saved_accounts(Backend::Code, &draft).is_empty());
            assert!(ctx
                .bind_account(Backend::Code, &draft, AccountChoice::New)
                .is_ok());
            draft.code_server_url = "https://SERVER.EXAMPLE:443".into();
            assert_eq!(ctx.saved_accounts(Backend::Code, &draft), [(1, true)]);
            draft.code_server_url.push_str("/manager");
            assert!(ctx.saved_accounts(Backend::Code, &draft).is_empty());
            draft.fingerprint = "cd".repeat(32);
            assert!(ctx.saved_accounts(Backend::Goose, &draft).is_empty());
            assert!(ctx
                .bind_account(Backend::Goose, &draft, AccountChoice::Saved(1))
                .is_err());
            draft.fingerprint.clear();
            assert!(ctx.saved_accounts(Backend::Goose, &draft).is_empty());
        },
    );
}

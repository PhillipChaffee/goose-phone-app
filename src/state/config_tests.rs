use super::*;
use crate::serverkit::Harness;
use goose_acp_client::config_options_from;
use serde_json::json;

#[test]
fn a_new_background_session_cannot_take_the_open_sessions_model_request() {
    let app = Harness::offline();
    app.with(|ctx| {
        ctx.chats.chat.clone().write().session_id = Some("B".into());
        let visible = ConfigRequest::start(ctx, "B", "model", "sonnet");
        let background = ConfigRequest::start(ctx, "A", "model", "opus");
        let echo = config_options_from(&json!({"configOptions":[
            {"id":"model","type":"select","currentValue":"opus"}]}));
        apply_config_update(ctx, "A", echo.clone());
        assert!(!background.apply(ctx, &Ok(echo)));
        assert!(ctx.chats.config_options.peek().is_empty());

        let snapshot = config_options_from(&json!({"configOptions":[
            {"id":"model","type":"select","currentValue":"sonnet"},
            {"id":"thinking_effort","type":"select","currentValue":"high"}]}));
        assert!(visible.apply(ctx, &Ok(snapshot.clone())));
        assert_eq!(*ctx.chats.config_options.peek(), snapshot);
    });
}

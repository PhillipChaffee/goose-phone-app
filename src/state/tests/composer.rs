use super::*;

fn model_chip(ctx: &AppCtx) -> Option<(String, bool)> {
    let options = ctx.chats.config_options.peek();
    let option = options.iter().find(|o| o.config_id == "model")?;
    Some((option.current_label()?.to_owned(), option.is_adjustable()))
}

/// A `session/load` reply from `goose 1.46.0`, VERBATIM — the envelope,
/// the `_meta`, the `modes` block and all four options, `id`-keyed the way
/// that server keys them, with only the long lists cut: 19 extension
/// results to two and each option's choices to two of theirs (`model` had
/// 168).
///
/// The point of carrying the whole shape rather than the one array this
/// module reads is that the failure being guarded against is a decode
/// that stops working — a renamed key, a nested `configOptions`, an
/// envelope that grows a wrapper — and none of those is visible in a
/// fixture trimmed to what already parses.
fn a_real_session_load_reply() -> Value {
    json!({
      "_meta": {
        "extensionResults": [
          {"name": "workspace-mcp", "success": true},
          {"name": "Extension Manager", "success": true}
        ]
      },
      "configOptions": [
        {"category": null, "currentValue": "together", "id": "provider", "name": "Provider",
         "options": [{"name": "Goose (Default)", "value": "goose"},
                     {"name": "Alibaba (Qwen)", "value": "alibaba"}],
         "type": "select"},
        {"category": "mode", "currentValue": "auto", "id": "mode", "name": "Mode",
         "options": [{"description": "Automatically approve tool calls",
                      "name": "auto", "value": "auto"},
                     {"description": "Ask before every tool call",
                      "name": "approve", "value": "approve"}],
         "type": "select"},
        {"category": "model", "currentValue": "deepseek-ai/DeepSeek-V4-Pro-0813",
         "id": "model", "name": "Model",
         "options": [{"name": "Hcompany/Holo3-35B-A3B", "value": "Hcompany/Holo3-35B-A3B"},
                     {"name": "MiniMaxAI/MiniMax-M1-40k", "value": "MiniMaxAI/MiniMax-M1-40k"}],
         "type": "select"},
        {"category": "thought_level", "currentValue": "off",
         "description": "Controls reasoning effort for models that support extended thinking.",
         "id": "thinking_effort", "name": "Thinking effort",
         "options": [{"name": "off", "value": "off"}],
         "type": "select"}
      ],
      "modes": {
        "availableModes": [
          {"description": "Automatically approve tool calls", "id": "auto", "name": "auto"},
          {"description": "Ask before every tool call", "id": "approve", "name": "approve"}
        ],
        "currentModeId": "auto"
      }
    })
}

#[test]
fn a_real_session_load_reply_gives_the_composer_a_model() {
    fn brain(method: &str, params: &Value) -> Reply {
        if method == "session/load" {
            return ok(a_real_session_load_reply());
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let server = serve(brain);
    let _events = app.attach(&server);

    assert_eq!(
        app.run(model_chip),
        None,
        "the composer had a model before anything had said one"
    );

    let info: SessionInfo = serde_json::from_value(
        json!({"sessionId": "20260907_17", "title": "Greeting", "cwd": "/home/agent"}),
    )
    .unwrap();
    app.run(|ctx| open_session(ctx, info));
    app.settle_until(Duration::from_secs(5), |ctx| {
        !ctx.chats.chat.peek().loading()
    });

    assert_eq!(
        app.run(model_chip),
        Some(("deepseek-ai/DeepSeek-V4-Pro-0813".to_owned(), true)),
        "a real replay left nothing for the composer to show"
    );
    // And the other three options survived the same reply, because a
    // decode that dropped them would leave the chip standing and the
    // session settings sheet empty.
    app.run(|ctx| {
        let ids: Vec<String> = ctx
            .chats
            .config_options
            .peek()
            .iter()
            .map(|o| o.config_id.clone())
            .collect();
        assert_eq!(ids, ["provider", "mode", "model", "thinking_effort"]);
    });
    assert_eq!(app.toast(), None);
}

/// `providers/list`, cut to what a test needs and shaped as the server
/// sends it: `providerId` beside `configured`, models keyed on `id`.
fn a_real_provider_list() -> Value {
    json!({"entries": [
        {"providerId": "alibaba", "providerName": "Alibaba (Qwen)", "configured": false,
         "defaultModel": "qwen3.7-max", "models": [{"id": "qwen3.7-max",
                                                    "name": "Qwen3.7 Max"}]},
        {"providerId": "together", "providerName": "Together AI", "configured": true,
         "defaultModel": "Hcompany/Holo3-35B-A3B",
         "models": [{"id": "Hcompany/Holo3-35B-A3B", "name": "Hcompany/Holo3-35B-A3B"},
                    {"id": "MiniMaxAI/MiniMax-M1-40k", "name": "MiniMaxAI/MiniMax-M1-40k"}]}
    ]})
}

/// A goose that answers both of the session-free questions.
fn a_configured_goose(method: &str, params: &Value) -> Reply {
    match method {
        "_goose/unstable/config/read" => match params.get("key").and_then(Value::as_str) {
            Some("GOOSE_MODEL") => ok(json!({"value": "deepseek-ai/DeepSeek-V4-Pro-0813"})),
            Some("GOOSE_PROVIDER") => ok(json!({"value": "together"})),
            _ => ok(json!({"value": null})),
        },
        "_goose/unstable/providers/list" => ok(a_real_provider_list()),
        _ => happy(method, params),
    }
}

// Exercise the client's session-free model lookup independently of the
// connection flow. The phone only needs the options from the open chat.
fn default_model(app: &App) -> Result<Option<ConfigOption>, AcpError> {
    let client = app.run(|ctx| ctx.client.peek().clone().unwrap());
    app.drive(|_| client.default_model_option())
}

#[test]
fn the_client_reads_the_configured_model_before_the_provider_catalogue() {
    let app = App::mount();
    let server = serve(a_configured_goose);
    let _events = app.attach(&server);
    let model = default_model(&app).unwrap().unwrap();
    assert_eq!(
        model.current_label(),
        Some("deepseek-ai/DeepSeek-V4-Pro-0813")
    );
    assert!(model.is_adjustable());
    assert_eq!(
        server.methods(),
        [
            "_goose/unstable/config/read",
            "_goose/unstable/config/read",
            "_goose/unstable/providers/list"
        ],
        "the walk asked for something it did not need, or in the wrong order"
    );
    assert_eq!(
        server.params("_goose/unstable/config/read", 0),
        json!({"key": "GOOSE_MODEL"}),
        "the model is read first, so an unconfigured goose never pays for the catalogue"
    );
}

#[test]
fn an_unconfigured_server_skips_the_model_catalogue() {
    fn unconfigured(method: &str, params: &Value) -> Reply {
        if method == "_goose/unstable/config/read" {
            return ok(json!({"value": null}));
        }
        happy(method, params)
    }
    let app = App::mount();
    let server = serve(unconfigured);
    let _events = app.attach(&server);

    assert!(default_model(&app).unwrap().is_none());
    assert_eq!(server.methods(), ["_goose/unstable/config/read"]);
}

#[test]
fn an_unsupported_model_lookup_is_not_retried() {
    fn older(method: &str, params: &Value) -> Reply {
        if method.starts_with("_goose/unstable/") {
            return rpc_error(-32601, "Method not found");
        }
        happy(method, params)
    }
    let app = App::mount();
    let server = serve(older);
    let _events = app.attach(&server);

    assert!(matches!(
        default_model(&app),
        Err(AcpError::Unsupported { .. })
    ));
    assert_eq!(
        server.count("_goose/unstable/config/read"),
        1,
        "a refusal was retried rather than believed"
    );
}

#[test]
fn a_model_without_a_catalogue_is_still_worth_saying() {
    fn half(method: &str, params: &Value) -> Reply {
        if method == "_goose/unstable/providers/list" {
            return rpc_error(-32603, "the provider index is being rebuilt");
        }
        a_configured_goose(method, params)
    }
    let app = App::mount();
    let server = serve(half);
    let _events = app.attach(&server);

    let model = default_model(&app).unwrap().unwrap();
    assert_eq!(
        model.current_label(),
        Some("deepseek-ai/DeepSeek-V4-Pro-0813")
    );
    assert!(!model.is_adjustable());
    assert_eq!(server.count("_goose/unstable/providers/list"), 1);
}

#[test]
fn the_open_conversations_options_are_not_replaced_by_the_default() {
    let mut app = App::mount();
    let server = serve(a_configured_goose);

    assert!(app.dial(&server));
    app.run(|ctx| open_session(ctx, session("s1", Some("Chat"))));
    app.settle();
    app.run(|ctx| {
        assert_eq!(
            ctx.chats.config_options.peek()[0].current_value.as_deref(),
            Some("sonnet"),
            "the conversation on screen was overwritten by the server's default"
        );
    });

    assert_eq!(server.methods(), ["session/load"]);
}

/// `_meta` is how goose is told *why* a session exists — a recipe launch is
/// a session with `_meta.recipeId` on it — and it is the server that acts
/// on it, so the app cannot fake it afterwards by prompting the session
/// into character. Everything belonging to the last conversation goes with
/// the new one opening.
#[test]
fn a_new_chat_carries_its_reason_to_the_server_and_opens_what_comes_back() {
    fn picky(method: &str, params: &Value) -> Reply {
        if method == "session/new"
            && params.pointer("/_meta/recipeId").and_then(Value::as_str) == Some("boom")
        {
            return rpc_error(-32000, "the working directory does not exist");
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let server = serve(picky);
    let _events = app.attach(&server);
    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            working_dir: "  /srv/work  ".to_owned(),
            ..Settings::default()
        });
    });

    // The refusal first, so that "the screen stayed put" means something.
    app.run(|ctx| start_chat_with_metadata(ctx, String::new(), json!({"recipeId": "boom"})));
    app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
    assert_eq!(
        app.toast().as_deref(),
        Some("Failed to create session: the working directory does not exist")
    );
    app.run(|ctx| {
        assert!(
            matches!(*ctx.screen.peek(), Screen::Settings),
            "a chat that was never created was navigated into"
        );
        assert!(ctx.chats.chat.peek().session_id.is_none());
    });

    app.run(|ctx| {
        ctx.chats.usage.clone().set(Some((10, 100)));
        ctx.chats.attachments.clone().set(vec![pending("roof.jpg")]);
        start_chat_with_metadata(ctx, String::new(), json!({"recipeId": "standup"}));
    });
    app.settle_until(Duration::from_secs(5), |ctx| {
        matches!(*ctx.screen.peek(), Screen::Chat)
    });
    assert_eq!(
        server.params("session/new", 1),
        json!({"cwd": "/srv/work", "mcpServers": [],
               "_meta": {"client": "goose-mobile", "recipeId": "standup"}}),
        "the reason the session exists did not travel with the request that created it"
    );
    app.run(|ctx| {
        let chat = ctx.chats.chat.peek();
        assert_eq!(chat.session_id.as_deref(), Some("s_new"));
        assert_eq!(
            chat.cwd, "/srv/work",
            "the chat runs in the untrimmed directory the box held"
        );
        assert_eq!(chat.title, "New chat");
        assert!(!chat.loading() && !chat.running);
        assert_eq!(
            ctx.chats.config_options.peek()[0].config_id,
            "mode",
            "the options `session/new` answered with were thrown away"
        );
        assert!(
            ctx.chats.attachments.peek().is_empty(),
            "a photo picked for the last chat is sitting in the new one's tray"
        );
        assert_eq!(
            *ctx.chats.usage.peek(),
            None,
            "the last chat's context meter is still on screen"
        );
    });
}

#[test]
fn a_session_started_without_a_model_asks_the_server_for_nothing_extra() {
    fn sending(method: &str, params: &Value) -> Reply {
        if method == "session/prompt" {
            return ok(json!({"stopReason": "end_turn"}));
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let server = serve(sending);
    let _events = app.attach(&server);
    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            working_dir: "/srv/work".to_owned(),
            ..Settings::default()
        });

        start_chat(ctx);
    });
    app.settle_until(Duration::from_secs(5), |ctx| {
        matches!(*ctx.screen.peek(), Screen::Chat)
    });
    assert_eq!(server.methods(), ["session/new"]);
    app.run(|ctx| assert!(send_prompt(ctx, "summarise the run".to_owned(), &[])));
    app.settle();
    assert_eq!(server.methods(), ["session/new", "session/prompt"]);
    assert_eq!(app.items(), ["user:summarise the run:[]"]);
}

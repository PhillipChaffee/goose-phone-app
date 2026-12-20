use super::*;

// ------------------------------------- the model the home composer shows
//
// THE GAP #280 FELL THROUGH, and it was not in the rendering.
// `home::compose_chips` has always drawn the chip correctly given the
// data, and its own tests seed `ctx.config_options` directly to prove it.
// What no test in the repository asked was whether the data ARRIVES —
// against a real server it did not, and the whole chip row was a host and
// an extension count. Everything below is about arrival, and the fixtures
// are recorded responses rather than invented ones for the same reason.

/// The three questions the chat home asks of `ctx.config_options` before
/// it draws its model chip, as one answer: the label, and whether the
/// chip is a control or a fact.
///
/// A stand-in for the screen, so a test here can say "there would be a
/// chip" without mounting it — `src/shell/desktop/home.rs` finds the
/// `model` entry, reads `current_label`, and asks `is_adjustable` to
/// decide between `Chip::control` and `Chip::fact`. `None` is the state
/// this whole section exists to make rare: no chip at all.
fn home_model_chip(ctx: &AppCtx) -> Option<(String, bool)> {
    let options = ctx.config_options.peek();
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

/// THE HOLE, CLOSED: a real `session/load` reply has to leave a chip
/// behind it.
///
/// The recorded workaround for #280's cold launch was "open a conversation
/// first, then come back", and this is the test that says the workaround
/// still works — which nothing asserted before, because the only tests
/// over this path used a two-field script option of their own invention.
/// If goose renames a key, nests the array, or stops sending
/// `currentValue`, this fails and names the screen it broke.
#[test]
fn a_real_session_load_reply_gives_the_home_composer_a_model() {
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
        app.run(home_model_chip),
        None,
        "the home had a model before anything had said one"
    );

    let info: SessionInfo = serde_json::from_value(
        json!({"sessionId": "20260907_17", "title": "Greeting", "cwd": "/home/agent"}),
    )
    .unwrap();
    app.run(|ctx| open_session(ctx, info));
    app.settle_until(Duration::from_secs(5), |ctx| !ctx.chat.peek().loading());

    assert_eq!(
        app.run(home_model_chip),
        Some(("deepseek-ai/DeepSeek-V4-Pro-0813".to_owned(), true)),
        "a real replay left nothing for the composer to show"
    );
    // And the other three options survived the same reply, because a
    // decode that dropped them would leave the chip standing and the
    // session settings sheet empty.
    app.run(|ctx| {
        let ids: Vec<String> = ctx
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

/// THE FIX ITSELF: the composer knows what the next chat will run on
/// before there is a chat, which is the whole of #280.
///
/// It is a control and not a fact, because the catalogue has more than one
/// model in it — and the value it reads is `GOOSE_MODEL` rather than the
/// provider's own `defaultModel`, which on the measured server was a
/// different model entirely.
#[test]
fn a_cold_home_learns_its_model_before_any_conversation_exists() {
    let mut app = App::mount();
    let server = serve(a_configured_goose);
    let _events = app.attach(&server);

    app.drive(|ctx| async move { learn_default_model(&ctx).await });
    app.settle_until(Duration::from_secs(5), |ctx| {
        !ctx.config_options.peek().is_empty()
    });

    assert_eq!(
        app.run(home_model_chip),
        Some(("deepseek-ai/DeepSeek-V4-Pro-0813".to_owned(), true)),
        "a connected server left the composer with nothing to press"
    );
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
    assert_eq!(app.toast(), None);
}

/// The one state where there is still nothing to show, and it is now a
/// statement about the server: a goose nobody has run `goose configure`
/// against has no model, so there is no chip and no menu — design rule
/// 11's control that does nothing, refused. It costs one request, not
/// three: the catalogue is never fetched.
#[test]
fn a_goose_with_no_model_configured_leaves_the_composer_saying_nothing() {
    fn unconfigured(method: &str, params: &Value) -> Reply {
        if method == "_goose/unstable/config/read" {
            return ok(json!({"value": null}));
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let server = serve(unconfigured);
    let _events = app.attach(&server);

    app.drive(|ctx| async move { learn_default_model(&ctx).await });
    app.settle_until(Duration::from_millis(300), |_| false);

    assert_eq!(app.run(home_model_chip), None);
    assert_eq!(server.count("_goose/unstable/providers/list"), 0);
    assert_eq!(app.toast(), None, "nobody asked, so nobody is told");
}

/// An older goose has neither method. `-32601` is its own signal for "this
/// feature is absent", and the answer is the same silence: the reader gets
/// the composer that shipped, and no toast about a catalogue they never
/// asked for.
#[test]
fn a_goose_too_old_to_answer_leaves_the_composer_alone_and_stays_quiet() {
    fn older(method: &str, params: &Value) -> Reply {
        if method.starts_with("_goose/unstable/") {
            return rpc_error(-32601, "Method not found");
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let server = serve(older);
    let _events = app.attach(&server);

    app.drive(|ctx| async move { learn_default_model(&ctx).await });
    app.settle_until(Duration::from_millis(300), |_| false);

    assert_eq!(app.run(home_model_chip), None);
    assert_eq!(app.toast(), None);
    assert_eq!(
        server.count("_goose/unstable/config/read"),
        1,
        "a refusal was retried rather than believed"
    );
}

/// A catalogue that will not come costs the reader the MENU and not the
/// FACT. The composer says what the next chat runs on; it just cannot
/// offer to change it, which `is_adjustable` already draws as a fact
/// rather than as a dead control.
#[test]
fn a_model_without_a_catalogue_is_still_worth_saying() {
    fn half(method: &str, params: &Value) -> Reply {
        if method == "_goose/unstable/providers/list" {
            return rpc_error(-32603, "the provider index is being rebuilt");
        }
        a_configured_goose(method, params)
    }
    let mut app = App::mount();
    let server = serve(half);
    let _events = app.attach(&server);

    app.drive(|ctx| async move { learn_default_model(&ctx).await });
    app.settle_until(Duration::from_secs(5), |ctx| {
        !ctx.config_options.peek().is_empty()
    });

    assert_eq!(
        app.run(home_model_chip),
        Some(("deepseek-ai/DeepSeek-V4-Pro-0813".to_owned(), false)),
        "a failed catalogue took the model down with it"
    );
    assert_eq!(server.count("_goose/unstable/providers/list"), 1);
    assert_eq!(app.toast(), None);
}

/// AN OPEN CONVERSATION OUTRANKS THE DEFAULT, and the ask does not even
/// happen. A reconnect runs the replay and this walk at the same moment;
/// the replay answers with the options of the session the reader is
/// looking at, which are the truth for that screen.
#[test]
fn the_open_conversations_options_are_not_replaced_by_the_default() {
    let mut app = App::mount();
    let server = serve(a_configured_goose);
    let _events = app.attach(&server);
    app.run(|ctx| {
        ctx.config_options
            .clone()
            .set(vec![
                serde_json::from_value(wire_option("model", "sonnet")).unwrap()
            ]);
    });

    app.drive(|ctx| async move { learn_default_model(&ctx).await });
    app.settle_until(Duration::from_millis(300), |_| false);

    app.run(|ctx| {
        assert_eq!(
            ctx.config_options.peek()[0].current_value.as_deref(),
            Some("sonnet"),
            "the conversation on screen was overwritten by the server's default"
        );
    });
    assert!(
        server.methods().is_empty(),
        "the walk ran anyway: {:?}",
        server.methods()
    );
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
        assert!(ctx.chat.peek().session_id.is_none());
    });

    app.run(|ctx| {
        ctx.usage.clone().set(Some((10, 100)));
        ctx.attachments.clone().set(vec![pending("roof.jpg")]);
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
        let chat = ctx.chat.peek();
        assert_eq!(chat.session_id.as_deref(), Some("s_new"));
        assert_eq!(
            chat.cwd, "/srv/work",
            "the chat runs in the untrimmed directory the box held"
        );
        assert_eq!(chat.title, "New chat");
        assert!(!chat.loading() && !chat.running);
        assert_eq!(
            ctx.config_options.peek()[0].config_id,
            "mode",
            "the options `session/new` answered with were thrown away"
        );
        assert!(
            ctx.attachments.peek().is_empty(),
            "a photo picked for the last chat is sitting in the new one's tray"
        );
        assert_eq!(
            *ctx.usage.peek(),
            None,
            "the last chat's context meter is still on screen"
        );
    });
}

/// THE FIRST MESSAGE GOES OUT WITH THE SESSION IT WAS TYPED FOR.
///
/// The desktop home screen's composer carried the reader's sentence into
/// the new chat and left it sitting there unsent, on a written argument
/// that `send_prompt` cannot work without a `session_id` that "only arrives
/// after a round trip". The round trip is made here, and by the line after
/// `chat.set(…)` this function is holding the id — which is what this test
/// asserts, at the only place it can be asserted: a real `session/prompt`
/// on the wire, in order, after a real `session/new`.
///
/// The transcript is checked as well as the traffic, because they are two
/// different claims: one says the server was told, the other says the
/// reader can see that it was.
///
/// REPRODUCED: delete the `send_prompt` call in `create_session`'s `Ok` arm
/// and the first assertion fails with `["session/new"]`.
#[test]
fn the_home_composers_first_message_is_sent_with_the_session() {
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
        // The composer the press came from. `chat_draft` stands in for the
        // home screen's own local one, which no test can reach without
        // mounting a component — and it is the same TYPE playing the same
        // role, which is all this entry point knows about it.
        ctx.chat_draft
            .clone()
            .set("  rotate the tailscale cert  ".to_owned());
        start_chat_and_send_prompt(ctx, ctx.chat_draft, None);
    });
    app.settle_until(Duration::from_secs(5), |ctx| {
        matches!(*ctx.screen.peek(), Screen::Chat)
    });
    app.settle();

    assert_eq!(
        server.methods(),
        ["session/new", "session/prompt"],
        "the sentence the reader pressed send on never reached the server, \
         so it is sitting unsent in the composer of a chat they did not \
         have to type it into twice"
    );
    assert_eq!(
        prompt_text(&server.params("session/prompt", 0)),
        "rotate the tailscale cert",
        "the prompt went out untrimmed or carrying something else"
    );
    assert_eq!(
        app.items(),
        ["user:rotate the tailscale cert:[]"],
        "the server was told and the reader was not"
    );
    app.run(|ctx| {
        assert_eq!(
            *ctx.chat_draft.peek(),
            "",
            "the sentence was sent AND left in the composer, so the reader \
             is looking at a message they have already sent with the send \
             button lit"
        );
    });
}

/// AND THE MODEL THE HOME COMPOSER CHOSE IS ON THE SESSION BEFORE THE
/// FIRST WORD IS — #194.
///
/// The owner's report, against a real server: *"i can't actually change the
/// model or anything else from this thing."* The chip named the model and
/// could not change it, because [`set_config_option`] needs a `session_id`
/// and the home screen's whole premise is that there is not one — so the
/// choice has to travel as a value and be applied to the session this call
/// makes.
///
/// THE ORDER IS THE ASSERTION. A model applied after `session/prompt` is a
/// model that did not answer the message it was chosen for, and the traffic
/// is the only place that shows: both requests go out either way, and both
/// succeed.
///
/// REPRODUCED: move the `set_config_option` block below the `send_prompt`
/// call and this fails on the order; drop it entirely and it fails with
/// `["session/new", "session/prompt"]`.
#[test]
fn the_model_the_home_composer_chose_is_set_before_the_first_prompt() {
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
        ctx.chat_draft.clone().set("summarise the run".to_owned());
        start_chat_and_send_prompt(ctx, ctx.chat_draft, Some("claude-opus-5".to_owned()));
    });
    app.settle_until(Duration::from_secs(5), |ctx| {
        matches!(*ctx.screen.peek(), Screen::Chat)
    });
    app.settle();

    assert_eq!(
        server.methods(),
        ["session/new", "session/set_config_option", "session/prompt"],
        "the model chosen on the home screen never reached the session, or \
         reached it after the turn it was chosen for had already run"
    );
    let sent = server.params("session/set_config_option", 0);
    assert_eq!(sent["configId"], "model");
    assert_eq!(sent["value"], "claude-opus-5");
    assert_eq!(
        sent["sessionId"], "s_new",
        "the option was set on some other session than the one just created"
    );
}

/// NO CHOICE, NO ROUND TRIP.
///
/// Every caller that is not that chip passes `None`, and a session that
/// starts on whatever the server starts it on must not pay for a request
/// saying so. An empty string is the same answer: nothing offers one, and
/// setting `model` to `""` is a value the agent would have to refuse.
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
        ctx.chat_draft.clone().set("summarise the run".to_owned());
        start_chat_and_send_prompt(ctx, ctx.chat_draft, Some("   ".to_owned()));
    });
    app.settle_until(Duration::from_secs(5), |ctx| {
        matches!(*ctx.screen.peek(), Screen::Chat)
    });
    app.settle();

    assert_eq!(
        server.methods(),
        ["session/new", "session/prompt"],
        "a blank model was pushed to the server as though it were a choice"
    );
}

/// A MODEL THE SERVER REFUSES IS SAID OUT LOUD AND THE MESSAGE STILL GOES.
///
/// The session exists and the reader's sentence is in hand by the time the
/// refusal lands. Dropping the send would spend their message on the app's
/// own bookkeeping — and there would be nowhere to give it back to, since
/// the composer it came from is a screen behind.
#[test]
fn a_model_the_server_refuses_does_not_swallow_the_first_message() {
    fn refusing(method: &str, params: &Value) -> Reply {
        match method {
            "session/set_config_option" => rpc_error(-32602, "unknown model"),
            "session/prompt" => ok(json!({"stopReason": "end_turn"})),
            _ => happy(method, params),
        }
    }
    let mut app = App::mount();
    let server = serve(refusing);
    let _events = app.attach(&server);
    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            working_dir: "/srv/work".to_owned(),
            ..Settings::default()
        });
        ctx.chat_draft.clone().set("summarise the run".to_owned());
        start_chat_and_send_prompt(ctx, ctx.chat_draft, Some("gpt-9".to_owned()));
    });
    app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
    app.settle();

    assert_eq!(
        app.toast().as_deref(),
        Some("Could not start on gpt-9: unknown model"),
        "the model was refused and the reader was not told"
    );
    assert!(
        server.methods().contains(&"session/prompt".to_owned()),
        "the refusal took the reader's first message with it: {:?}",
        server.methods()
    );
}

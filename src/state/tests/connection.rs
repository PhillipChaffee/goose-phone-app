use super::*;

#[test]
fn connecting_names_the_agent_and_arms_the_reconnect_loop() {
    let mut app = App::mount();
    let server = serve(happy);
    assert!(
        app.dial(&server),
        "the handshake failed against a server that answered it"
    );
    app.run(|ctx| {
        match &*ctx.conn.peek() {
            ConnState::Connected { agent } => assert_eq!(
                agent, "goose 1.46.0",
                "the badge names the agent and the version it reported"
            ),
            _ => panic!("a handshake that succeeded did not leave the app connected"),
        }
        assert!(
            ctx.client.peek().is_some(),
            "connected with nothing to make a request over"
        );
        assert!(
            *ctx.want_connected.peek(),
            "a connection that came up did not arm the reconnect loop"
        );
    });
    app.settle();
    assert!(server.methods().is_empty(), "{:?}", server.methods());
}

#[test]
fn a_new_connection_forgets_the_last_servers_lists() {
    let app = App::mount();
    let server = serve(happy);
    let skill: goose_acp_client::SourceEntry = serde_json::from_value(json!({
        "type": "skill", "name": "deploy", "description": "", "content": "",
        "path": "/skills/deploy", "global": true,
    }))
    .unwrap();
    let extension: goose_acp_client::GooseExtensionEntry = serde_json::from_value(json!({
        "extension": {"type": "builtin", "name": "developer"}, "enabled": true,
    }))
    .unwrap();
    app.run(|ctx| {
        let mut skills = ctx.skills.list;
        skills.write().settle(vec![skill.clone()]);
        let mut scheduler = ctx.scheduler.list;
        scheduler.write().status = ListStatus::Unsupported;
        let mut recipes = ctx.recipes.list;
        recipes.write().inline_error = Some("the last goose fell over".to_owned());
        let mut extensions = ctx.extensions.list;
        extensions.write().settle(vec![extension.clone()]);
    });

    assert!(app.dial(&server), "the mock server refused the handshake");

    app.run(|ctx| {
        assert!(
            ctx.skills.list.peek().items.is_empty(),
            "the new goose's Skills screen is showing the old goose's skills"
        );
        assert!(
            !ctx.scheduler.list.peek().unsupported(),
            "a goose without the scheduler taught the app to stop offering \
             it against every goose after it"
        );
        assert!(
            ctx.recipes.list.peek().inline_error.is_none(),
            "the last server's failure is on screen under this one's list"
        );
        assert!(
            ctx.extensions.list.peek().items.is_empty(),
            "the new goose's Extensions screen is showing the old goose's"
        );
    });
}

#[test]
fn and_so_the_once_per_connection_lists_are_fetched_from_the_new_server() {
    fn with_a_skill(method: &str, params: &Value) -> Reply {
        if method == "_goose/unstable/sources/list" {
            return ok(json!({"sources": [{
                "type": "skill", "name": "deploy", "description": "",
                "content": "", "path": "/skills/deploy", "global": true,
            }]}));
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let first = serve(with_a_skill);
    let second = serve(with_a_skill);

    assert!(app.dial(&first), "the first goose refused the handshake");
    app.run(crate::skills::ensure_loaded);
    app.settle();
    assert_eq!(
        first.count("_goose/unstable/sources/list"),
        2,
        "the first fetch is two calls — filesystem skills and built-ins"
    );
    app.run(|ctx| {
        assert!(
            !ctx.skills.list.peek().items.is_empty(),
            "the setup did not land a skill, so the guard under test is \
             satisfied for the wrong reason"
        );
    });

    assert!(app.dial(&second), "the second goose refused the handshake");
    app.run(crate::skills::ensure_loaded);
    app.settle();
    assert_eq!(
        second.count("_goose/unstable/sources/list"),
        2,
        "connecting to another goose left `ensure_loaded` believing it had \
         already loaded, so this server was never asked: {:?}",
        second.methods()
    );
}

#[test]
fn an_agent_that_reports_no_version_is_named_by_itself() {
    fn versionless(method: &str, params: &Value) -> Reply {
        if method == "initialize" {
            return ok(json!({"protocolVersion": 1, "agentInfo": {"name": "goose"}}));
        }
        happy(method, params)
    }
    let app = App::mount();
    let server = serve(versionless);
    assert!(app.dial(&server));
    app.run(|ctx| match &*ctx.conn.peek() {
        ConnState::Connected { agent } => assert_eq!(agent, "goose"),
        _ => panic!("a handshake that succeeded did not leave the app connected"),
    });
}

#[test]
fn connecting_over_a_live_connection_hangs_the_old_socket_up() {
    let app = App::mount();
    let old = serve(happy);
    let mut old_events = app.attach(&old);
    let held = app
        .run(|ctx| ctx.client.peek().clone())
        .expect("the client the harness just attached");

    let fresh = serve(happy);
    assert!(app.dial(&fresh));
    assert!(
        matches!(ended(&mut old_events), Some(DisconnectCause::Local)),
        "the previous connection is still up after Connect opened another"
    );
    drop(held);
}

#[test]
fn disconnecting_hangs_the_socket_up() {
    let app = App::mount();
    let server = serve(happy);
    let mut events = app.attach(&server);
    let held = app
        .run(|ctx| ctx.client.peek().clone())
        .expect("the client the harness just attached");
    app.run(disconnect);
    assert!(
        matches!(ended(&mut events), Some(DisconnectCause::Local)),
        "Disconnect left the socket open"
    );
    drop(held);
}

#[test]
fn a_dropped_tailnet_dials_back_out_and_replays_the_open_chat() {
    let mut app = App::mount();
    let server = serve(happy);
    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            server_url: server.base_url.clone(),
            ..Settings::default()
        });
        ctx.want_connected.clone().set(true);
        ctx.chats.chat.clone().set(ChatState {
            session_id: Some("s1".to_owned()),
            cwd: "/srv/work".to_owned(),
            title: "Deploy".to_owned(),
            items: vec![ChatItem::Assistant {
                message_id: None,
                text: "before the drop".to_owned(),
            }],
            ..ChatState::default()
        });
    });
    pump_events(
        &app,
        vec![AcpEvent::Disconnected {
            reason: "socket closed".to_owned(),
            cause: DisconnectCause::Transport,
        }],
    );

    app.settle_until(Duration::from_secs(15), |ctx| {
        !ctx.chats.config_options.peek().is_empty()
    });

    app.run(|ctx| {
        assert!(
            ctx.conn.peek().is_connected(),
            "the phone never dialled back out"
        );
        assert!(ctx.client.peek().is_some());
        let chat = ctx.chats.chat.peek();
        assert!(
            chat.items.is_empty(),
            "the transcript survived the reconnect, so the replay lands underneath \
             a copy of itself"
        );
        assert!(!chat.loading(), "the replay's spinner was never taken down");
        assert_eq!(
            ctx.chats.config_options.peek()[0].config_id,
            "model",
            "the options the reload answered with were dropped, so the model \
             picker stays empty until the agent happens to push another set"
        );
    });
    assert_eq!(
        server.params("session/load", 0),
        json!({"sessionId": "s1", "cwd": "/srv/work", "mcpServers": []}),
        "the replay went out for the wrong session or against the wrong directory"
    );
}

#[test]
fn a_reconnect_gives_up_when_there_is_nothing_left_to_reconnect() {
    let app = App::mount();
    let server = serve(happy);
    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            server_url: server.base_url.clone(),
            ..Settings::default()
        });
    });

    app.drive(|ctx| async move { reconnect_loop(&ctx).await });
    app.run(|ctx| {
        assert!(
            ctx.client.peek().is_none(),
            "the phone dialled back out after the user pressed Disconnect"
        );
        assert!(matches!(*ctx.conn.peek(), ConnState::Disconnected));
    });

    app.run(|ctx| {
        ctx.want_connected.clone().set(true);
        ctx.conn.clone().set(ConnState::Connected {
            agent: "goose".to_owned(),
        });
    });
    app.drive(|ctx| async move { reconnect_loop(&ctx).await });
    app.run(|ctx| {
        assert!(
            ctx.client.peek().is_none(),
            "a second connection was opened over a live one"
        );
    });
    assert!(
        server.traffic().is_empty(),
        "the loop reached the server: {:?}",
        server.traffic()
    );
}

#[test]
fn a_reconnect_keeps_trying_until_the_server_is_there() {
    let mut app = App::mount();
    let server = serve(happy);
    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            server_url: dead_port(),
            ..Settings::default()
        });
        ctx.want_connected.clone().set(true);
        let ctx = *ctx;
        spawn_forever(async move { reconnect_loop(&ctx).await });
    });

    app.settle_until(Duration::from_secs(15), |ctx| {
        matches!(*ctx.conn.peek(), ConnState::Failed(_))
    });
    app.run(|ctx| {
        assert!(
            ctx.client.peek().is_none(),
            "a connection that was refused was kept anyway"
        );
    });

    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            server_url: server.base_url.clone(),
            ..Settings::default()
        });
    });
    app.settle_until(Duration::from_secs(20), |ctx| {
        ctx.conn.peek().is_connected()
    });
    app.run(|ctx| {
        assert!(
            ctx.conn.peek().is_connected(),
            "the loop gave up after one refused connection"
        );
    });
    assert!(
        !server
            .methods()
            .iter()
            .any(|method| method == "session/load"),
        "a reconnect with no chat open asked the server to replay one: {:?}",
        server.methods()
    );
}

#[test]
fn a_reconnect_tries_before_it_sleeps() {
    let mut app = App::mount();
    let server = serve(happy);
    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            server_url: server.base_url.clone(),
            ..Settings::default()
        });
        ctx.want_connected.clone().set(true);
        let ctx = *ctx;
        spawn_forever(async move { reconnect_loop(&ctx).await });
    });
    app.settle_until(Duration::from_secs(1), |ctx| ctx.conn.peek().is_connected());
    app.run(|ctx| {
        assert!(
            ctx.conn.peek().is_connected(),
            "a reconnect that would have succeeded instantly waited out a \
             rung of the ramp first"
        );
    });
}

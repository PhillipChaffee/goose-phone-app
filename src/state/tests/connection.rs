use super::*;

// ------------------------------------------------------- the connection

/// The successful half of Connect, which the Settings button and every
/// reconnect run through. The agent's name is what the connection badge
/// shows — the only thing on screen that says which server this is — and
/// `want_connected` is what arms the reconnect loop, so a connection that
/// came up without setting it would never come back from a tailnet blink.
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
    // ONE QUESTION, AND IT IS NOT ABOUT A SESSION. This assertion read
    // `is_empty()` until connecting started asking what model a chat begun
    // right now would run on ([`learn_default_model`], #280) — and it is
    // settled for rather than raced, because the ask is spawned beside the
    // pump and would otherwise be caught or missed by timing. This
    // `happy` has no value for `GOOSE_MODEL`, so the walk stops at the
    // first read and never reaches the 134 KB catalogue.
    app.settle_until(Duration::from_millis(500), |_| false);
    assert_eq!(
        server.methods(),
        ["_goose/unstable/config/read"],
        "connecting asked the server for something else"
    );
}

/// A connection that comes up forgets what the last one was told (#317).
///
/// All four are checked because all four are the fix: two of them
/// (`recipes`, `extensions`) re-fetch on every arrival anyway and would
/// have hidden this, and the two that do not (`skills`, `scheduler`) are
/// exactly the ones whose `ensure_loaded` guard is `items.is_empty()`. The
/// whole `RemoteList` is checked and not just `items`, because `unsupported`
/// and `inline_error` are statements about a server too — a goose that lacks the
/// scheduler must not make the next one look as though it lacks it as well.
#[test]
fn a_new_connection_forgets_the_last_servers_lists() {
    let app = App::mount();
    let server = serve(happy);
    // The shapes the mock server sends, parsed rather than constructed so
    // a test cannot seed a row no goose could answer with.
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

/// …AND THAT IS WHAT MAKES `ensure_loaded` ASK AGAIN, which is the whole
/// point of emptying them: the guard it reads is `items.is_empty()`.
///
/// Two servers rather than one, because the bug this closes is not "a list
/// went stale" — a list is allowed to be as old as its connection — it is
/// that a list outlived the goose it came from. Skills is the one checked
/// because it is the half of the Chat home's one grid that was never
/// refreshed by anything.
///
/// THE SERVER HAS TO ANSWER WITH A SKILL, and this test was vacuous until
/// it did. `happy` replies `{}` to `sources/list`, which does not parse as
/// a `ListSourcesResponse` — so `RemoteList::fail` leaves `items` EMPTY, and
/// `ensure_loaded`'s guard would have re-fetched against the second server
/// whether or not anything had been forgotten. A test that passes without
/// the change it is for is worse than no test.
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

/// The other half of the same line. goose's `agentInfo` may carry no
/// version, and joining on it unconditionally would put a trailing space
/// in the badge.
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

/// Pressing Connect over a live connection has to hang the old socket up
/// before opening another. Left running, that connection goes on answering
/// the agent's asks from a screen nobody is looking at — and holds a
/// session open on the server for as long as the app lives.
#[test]
fn connecting_over_a_live_connection_hangs_the_old_socket_up() {
    let app = App::mount();
    let old = serve(happy);
    let mut old_events = app.attach(&old);
    // A second handle on that connection, held here so that *replacing*
    // `ctx.client` cannot be what ends it. Only `close` can.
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

/// Disconnect has to reach the socket and not just the flag. The other
/// half of it — that the app stops wanting to be connected — is checked
/// above; this is the half that lets go of the connection.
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

/// The whole recovery path, end to end: the tailnet drops mid-chat, the
/// pump records it and arms a retry, the retry dials back out, and the open
/// chat is replayed.
///
/// `session/load` is the ONE channel through which goose could ever
/// re-raise an ask it still holds, so a reconnect that skipped it would
/// close the only door a parked round can come back through.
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
        ctx.chat.clone().set(ChatState {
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

    // The first attempt goes out with no rung of the ramp in front of it,
    // so the budget is slack for the round trips and nothing else.
    app.settle_until(Duration::from_secs(15), |ctx| {
        !ctx.config_options.peek().is_empty()
    });

    app.run(|ctx| {
        assert!(
            ctx.conn.peek().is_connected(),
            "the phone never dialled back out"
        );
        assert!(ctx.client.peek().is_some());
        let chat = ctx.chat.peek();
        assert!(
            chat.items.is_empty(),
            "the transcript survived the reconnect, so the replay lands underneath \
             a copy of itself"
        );
        assert!(!chat.loading(), "the replay's spinner was never taken down");
        assert_eq!(
            ctx.config_options.peek()[0].config_id,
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

/// The reconnect loop asks both of its questions immediately before every
/// attempt, so both are asked at the moment they matter.
///
/// THIS COMMENT USED TO ARGUE FOR A DIFFERENT ORDER — sleep first, ask
/// afterwards — on the grounds that "a loop that asked before sleeping
/// would dial out for a user who pressed Disconnect during the ramp, and
/// would hang a second connection off a phone that had already come back
/// some other way". Both objections are real and both are still answered,
/// because they are about where the guards sit RELATIVE TO THE ATTEMPT and
/// not about the sleep: an attempt that is preceded by its guards cannot
/// dial out for either of those readers whether it sleeps first or not.
/// What sleeping first also bought was a two-second floor under every
/// reconnect, which is what #319 took away.
///
/// So the assertion is unchanged and the property it pins is unchanged —
/// and it is now pinned in microseconds rather than in the four seconds
/// this test used to spend waiting out two first rungs, because under the
/// new order the attempt these guards refuse is the first thing the loop
/// would otherwise do.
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

    // The user pressed Disconnect before the loop got its first turn.
    app.drive(|ctx| async move { reconnect_loop(&ctx).await });
    app.run(|ctx| {
        assert!(
            ctx.client.peek().is_none(),
            "the phone dialled back out after the user pressed Disconnect"
        );
        assert!(matches!(*ctx.conn.peek(), ConnState::Disconnected));
    });

    // And a connection that came back another way ends the loop rather
    // than being closed and replaced by one of its own.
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

/// The loop is a *loop*. A phone coming out of a tunnel finds a tailnet
/// that is not up yet, and the attempt that finally works is rarely the
/// first one — a loop that gave up on a refused connection would leave the
/// app disconnected with nothing left to bring it back but the user
/// noticing. And a phone with no chat open has nothing to replay, so it
/// must not ask the server to load one.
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

    // The first attempt goes out before any rung of the ramp, and it is
    // refused.
    app.settle_until(Duration::from_secs(15), |ctx| {
        matches!(*ctx.conn.peek(), ConnState::Failed(_))
    });
    app.run(|ctx| {
        assert!(
            ctx.client.peek().is_none(),
            "a connection that was refused was kept anyway"
        );
    });

    // The tailnet comes up while the first rung is sleeping.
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
    // NAMED RATHER THAN COUNTED, and the difference is one method: a
    // connection that comes up now asks `config/read` what a new chat
    // would run on ([`learn_default_model`]), which is a question about
    // the SERVER and not about a session. What this assertion has always
    // been about is the other kind.
    assert!(
        !server
            .methods()
            .iter()
            .any(|method| method == "session/load"),
        "a reconnect with no chat open asked the server to replay one: {:?}",
        server.methods()
    );
}

/// …AND THE FIRST OF THOSE ATTEMPTS COSTS NOTHING TO WAIT FOR.
///
/// A budget shorter than the ramp's first rung is the assertion. Under the
/// old order — sleep, then guards, then attempt — this connection could not
/// have come up in under two seconds no matter how fast the server
/// answered, and the banner would have said "Connection lost" for all of
/// it. A loopback goose answers the handshake in single-digit milliseconds
/// (`establish` is marked and reports about 2 ms here), so a one-second
/// budget is three orders of magnitude of slack against the thing being
/// measured and half a rung away from the thing being refuted.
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

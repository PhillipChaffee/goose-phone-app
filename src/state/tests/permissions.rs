use super::*;

#[test]
fn an_ask_is_written_down_under_a_name_the_reader_will_recognise() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    app.run(|ctx| {
        ctx.chats
            .sessions
            .clone()
            .set(vec![session("s2", Some("Nightly standup"))]);
    });
    pump_events(
        &app,
        vec![
            ask(
                1,
                "s1",
                json!({"toolCallId": "t1", "title": "shell: uname -a"}),
            ),
            ask(2, "s2", json!({"toolCallId": "t2"})),
            ask(3, "s3", json!({"toolCallId": "t3"})),
        ],
    );

    let named: Vec<(String, String)> = app
        .journal()
        .into_iter()
        .map(|r| (r.tool_call_id, r.session_title))
        .collect();
    assert_eq!(
        named,
        vec![
            ("t1".to_owned(), "Deploy".to_owned()),
            ("t2".to_owned(), "Nightly standup".to_owned()),
            ("t3".to_owned(), "s3".to_owned()),
        ]
    );
    assert!(
        app.journal()
            .iter()
            .all(crate::ask_journal::AskRecord::is_open),
        "an ask that has just arrived is open, not already lost"
    );

    let queued: Vec<String> = app.run(|ctx| {
        ctx.chats
            .goose_pending_permissions
            .peek()
            .iter()
            .map(|p| p.tool_call.tool_call_id.clone())
            .collect()
    });
    assert_eq!(queued, ["t1", "t2", "t3"]);
}

#[test]
fn an_ask_the_app_was_killed_on_is_reported_at_the_next_launch() {
    let stranded = crate::ask_journal::AskRecord::open(
        "s1".to_owned(),
        "Deploy".to_owned(),
        "t1".to_owned(),
        "shell: uname -a".to_owned(),
        now_secs() - 60,
    );
    let app = App::mount_over(&vec![stranded]);
    let journal = app.journal();
    assert_eq!(journal.len(), 1, "the stranded ask was dropped at launch");
    assert_eq!(journal[0].title, "shell: uname -a");
    assert!(
        matches!(
            journal[0].state,
            crate::ask_journal::AskState::Lost {
                cause: crate::ask_journal::LostCause::AppEnded,
                ..
            }
        ),
        "an ask left open by a killed process is still being called open, so the \
         round it belonged to is lost in silence"
    );

    let settled = app.journal();
    drop(app);
    let again = App::mount_over(&settled);
    assert_eq!(
        again.journal(),
        settled,
        "a second launch re-dated the loss"
    );
}

#[test]
fn an_ask_with_no_title_falls_back_to_its_tool_and_then_to_a_sentence() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            ask(
                1,
                "s1",
                json!({"toolCallId": "t1", "title": "shell: uname -a"}),
            ),
            ask(
                2,
                "s1",
                json!({"toolCallId": "t2",
                       "_meta": {"goose": {"toolCall": {"toolName": "developer__shell"}}}}),
            ),
            ask(3, "s1", json!({"toolCallId": "t3"})),
        ],
    );
    let titles: Vec<String> = app.journal().into_iter().map(|r| r.title).collect();
    assert_eq!(
        titles,
        ["shell: uname -a", "developer__shell", "Run a tool"],
        "a card with no name on it says nothing about what was lost"
    );
}

#[test]
fn an_ask_the_agent_takes_back_leaves_nothing_behind() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            ask(1, "s1", json!({"toolCallId": "t1", "title": "one"})),
            ask(2, "s1", json!({"toolCallId": "t2", "title": "two"})),
            AcpEvent::RequestCancelled {
                request_id: json!(1),
            },
        ],
    );
    let left: Vec<String> = app.journal().into_iter().map(|r| r.tool_call_id).collect();
    assert_eq!(left, ["t2"], "the withdrawn ask is still being reported");
    let queued: Vec<String> = app.run(|ctx| {
        ctx.chats
            .goose_pending_permissions
            .peek()
            .iter()
            .map(|p| p.tool_call.tool_call_id.clone())
            .collect()
    });
    assert_eq!(queued, ["t2"], "a withdrawn ask is still on screen");
}

#[test]
fn a_dropped_connection_is_recorded_as_a_lost_round() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    app.run(|ctx| {
        ctx.want_connected.clone().set(true);
        ctx.chats
            .running_sessions
            .clone()
            .set(std::iter::once("s1".to_owned()).collect());
        ctx.chats.chat.clone().write().running = true;
    });
    pump_events(
        &app,
        vec![
            ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
            AcpEvent::Disconnected {
                reason: "socket closed".to_owned(),
                cause: DisconnectCause::Transport,
            },
        ],
    );

    let journal = app.journal();
    assert_eq!(journal.len(), 1);
    assert!(
        journal[0].is_unreported_loss(),
        "the round was destroyed and the journal still calls the ask open"
    );
    assert!(matches!(
        journal[0].state,
        crate::ask_journal::AskState::Lost {
            cause: crate::ask_journal::LostCause::Connection,
            ..
        }
    ));
    app.run(|ctx| {
        assert!(
            ctx.chats.goose_pending_permissions.peek().is_empty(),
            "an unanswerable ask is still on screen"
        );
        assert!(ctx.client.peek().is_none());
        assert!(
            !ctx.chats.chat.peek().running,
            "the spinner outlived the socket"
        );
        assert!(ctx.chats.running_sessions.peek().is_empty());
        match &*ctx.conn.peek() {
            ConnState::Failed(message) => {
                assert_eq!(message, "Connection lost: socket closed");
            }
            _ => panic!("a dropped connection did not report itself"),
        }
    });
}

#[test]
fn a_disconnect_the_user_asked_for_narrates_nothing() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
            AcpEvent::Disconnected {
                reason: "closed by client".to_owned(),
                cause: DisconnectCause::Local,
            },
        ],
    );
    assert!(
        app.journal().is_empty(),
        "pressing Disconnect left a lost-round card behind it"
    );
    app.run(|ctx| {
        assert!(matches!(*ctx.conn.peek(), ConnState::Disconnected));
    });
}

#[test]
fn a_socket_a_reconnect_replaced_says_nothing_about_the_one_that_took_over() {
    let mut app = App::mount();
    let server = serve(happy);
    let _events = app.attach(&server);
    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            server_url: server.base_url.clone(),
            ..Settings::default()
        });
        ctx.want_connected.clone().set(true);
        ctx.conn.clone().set(ConnState::Connected {
            agent: "goose".to_owned(),
        });
    });

    pump_events(
        &app,
        vec![AcpEvent::Disconnected {
            reason: "closed by client".to_owned(),
            cause: DisconnectCause::Local,
        }],
    );
    app.settle();

    app.run(|ctx| {
        assert!(
            ctx.client.peek().is_some(),
            "the socket that was replaced took the replacement's client with it"
        );
        assert!(
            ctx.conn.peek().is_connected(),
            "the badge says Connection lost over a connection that is up"
        );
    });
    assert!(
        server.traffic().is_empty(),
        "a dialler was armed against a connection that had already come \
         up: {:?}",
        server.traffic()
    );
}

#[test]
fn connecting_over_a_live_connection_leaves_one_connection_and_no_dialler() {
    let mut app = App::mount();
    let first = serve(happy);
    let second = serve(happy);
    assert!(app.dial(&first), "the first goose refused the handshake");
    assert!(app.dial(&second), "the second goose refused the handshake");
    app.settle();

    app.run(|ctx| {
        assert!(
            ctx.conn.peek().is_connected(),
            "two presses of Connect left the app reporting a lost connection"
        );
        assert!(
            ctx.client.peek().is_some(),
            "two presses of Connect left the app with nothing to send over"
        );
    });
    assert!(
        first.methods().is_empty(),
        "the first server was still being talked to: {:?}",
        first.methods()
    );
    assert!(second.methods().is_empty());
    for server in [&first, &second] {
        let frames = server.log();
        assert_eq!(frames.len(), 1, "unexpected traffic: {frames:?}");
        assert_eq!(frames[0]["method"], "initialize");
    }
}

#[test]
fn abandoning_a_dead_sessions_asks_leaves_the_verdict_to_the_pump() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
            ask(2, "s2", json!({"toolCallId": "t2", "title": "write"})),
        ],
    );
    app.run(|ctx| abandon_pending_permissions(ctx, "s1"));

    let queued: Vec<String> = app.run(|ctx| {
        ctx.chats
            .goose_pending_permissions
            .peek()
            .iter()
            .map(|p| p.tool_call.tool_call_id.clone())
            .collect()
    });
    assert_eq!(queued, ["t2"], "another session's ask was dropped with it");
    assert!(
        app.journal()
            .iter()
            .all(crate::ask_journal::AskRecord::is_open),
        "the abandon path decided a round was lost, which is not its call"
    );
}

#[test]
fn answering_an_ask_clears_it_from_the_queue_and_the_journal() {
    let mut app = App::mount();
    let server = serve(happy);
    let _events = app.attach(&server);
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
            ask(1, "s1", json!({"toolCallId": "t2", "title": "shell again"})),
            ask(2, "s1", json!({"toolCallId": "t3", "title": "write"})),
        ],
    );
    app.run(|ctx| {
        answer_permission(
            ctx,
            &LivePermission::capture(ctx, &json!(1)),
            Some("allow_once".to_owned()),
        );
    });
    app.settle();

    let queued: Vec<String> = app.run(|ctx| {
        ctx.chats
            .goose_pending_permissions
            .peek()
            .iter()
            .map(|p| p.tool_call.tool_call_id.clone())
            .collect()
    });
    assert_eq!(queued, ["t3"]);
    let left: Vec<String> = app.journal().into_iter().map(|r| r.tool_call_id).collect();
    assert_eq!(left, ["t3"], "an answered ask is still reported as pending");
}

#[test]
fn a_dismissed_loss_stops_being_reported() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
            AcpEvent::Disconnected {
                reason: "socket closed".to_owned(),
                cause: DisconnectCause::Transport,
            },
        ],
    );
    assert_eq!(
        crate::ask_journal::loss_count(&app.journal(), "s1"),
        1,
        "the loss was never reported in the first place"
    );

    app.run(|ctx| dismiss_lost_ask(ctx, &ctx.journal_key("s1", "t1".into())));
    assert_eq!(
        crate::ask_journal::loss_count(&app.journal(), "s1"),
        0,
        "a dismissed card came straight back"
    );
    assert_eq!(
        app.journal().len(),
        1,
        "the entry was deleted, so the next sighting of this ask would \
         undo the dismissal"
    );
}

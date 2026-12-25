use super::*;

// ---------------------------------------------------------- sending, and
// what a turn leaves behind

/// What the reader is told when a turn ends. An ordinary ending is silence
/// — the transcript is the answer — and every other ending is a sentence,
/// because a turn that stopped for a reason nobody named looks exactly like
/// one that finished.
#[test]
fn how_a_turn_ended_is_reported_only_when_it_was_not_ordinary() {
    let mut app = App::mount();
    let server = serve(happy);
    let _events = app.attach(&server);
    app.open_chat("s1", "Deploy");

    // An empty composer sends nothing. goose answers `invalid_params` to a
    // turn with no content in it, and the transport refuses it one step
    // earlier, so a message drawn into the transcript here would sit there
    // permanently over a turn that was never started.
    app.run(|ctx| {
        assert!(
            !send_prompt(ctx, String::new(), &[]),
            "an empty message was handed to the transport"
        );
        assert!(ctx.chats.chat.peek().items.is_empty());
    });

    for (stop, said) in [
        ("end_turn", None),
        ("cancelled", None),
        ("max_tokens", Some("Stopped: max tokens reached")),
        ("refusal", Some("The agent declined to continue")),
        ("recursion_limit", Some("Turn ended: recursion_limit")),
    ] {
        app.run(|ctx| {
            ctx.toast.clone().set(None);
            assert!(
                send_prompt(ctx, stop.to_owned(), &[]),
                "the send never reached the transport"
            );
            assert!(
                ctx.chats.chat.peek().running,
                "the composer never showed the turn as running"
            );
            assert!(ctx.chats.running_sessions.peek().contains("s1"));
        });
        app.settle_until(Duration::from_secs(5), |ctx| !ctx.chats.chat.peek().running);
        assert_eq!(
            app.toast().as_deref(),
            said,
            "a turn that ended `{stop}` was reported wrongly"
        );
        app.run(|ctx| {
            assert!(
                ctx.chats.running_sessions.peek().is_empty(),
                "the chats list still shows a turn in flight for `{stop}`"
            );
        });
    }
    assert_eq!(server.count("session/prompt"), 5);
}

/// A send that died on the wire. The message did reach the transcript, so
/// it stays — it may well have arrived, and a bubble the reader can see and
/// re-send beats a photo that is simply gone — and the files go back into
/// the tray they were picked into, which is the only place they can come
/// back to.
#[test]
fn a_send_that_died_on_the_wire_puts_the_photos_back_in_the_composer() {
    fn broken(method: &str, params: &Value) -> Reply {
        if method == "session/prompt" {
            return rpc_error(-32000, "provider is unreachable");
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let server = serve(broken);
    let _events = app.attach(&server);
    app.open_chat("s1", "Deploy");

    app.run(|ctx| {
        assert!(send_prompt(
            ctx,
            "look at this".to_owned(),
            &[pending("roof.jpg")]
        ));
    });
    app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
    assert_eq!(
        app.toast().as_deref(),
        Some("Prompt failed: provider is unreachable — its attachments are back in the composer"),
        "the toast has to say what went wrong AND where the files went"
    );
    app.run(|ctx| {
        let back: Vec<String> = ctx
            .chats
            .attachments
            .peek()
            .iter()
            .map(|f| f.record.name.clone())
            .collect();
        assert_eq!(
            back,
            ["roof.jpg"],
            "a send that never landed ate the photo it was carrying"
        );
        assert!(
            !ctx.chats.chat.peek().running,
            "the turn that failed is still spinning"
        );
    });
    assert_eq!(
        app.items(),
        ["user:look at this:[roof.jpg]"],
        "the message was taken back out of the transcript"
    );
    assert_eq!(server.count("session/prompt"), 1);
}

/// The turn is over and the socket is still there, so every ask this
/// session left open is answered "cancelled" — on the wire, not merely off
/// the screen — and the journal stops reporting them, because they got a
/// reply. Another chat's ask is another turn's, and is left alone.
#[test]
fn a_turn_that_ended_cleanly_answers_the_asks_it_left_behind() {
    let mut app = App::mount();
    let server = serve(happy);
    let _events = app.attach(&server);
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
            ask(2, "s1", json!({"toolCallId": "t2", "title": "write"})),
            ask(
                3,
                "s2",
                json!({"toolCallId": "t3", "title": "another chat"}),
            ),
        ],
    );

    app.run(|ctx| assert!(send_prompt(ctx, "end_turn".to_owned(), &[])));
    app.settle_until(Duration::from_secs(5), |ctx| {
        ctx.chats.goose_pending_permissions.peek().len() == 1
    });
    app.settle();
    assert_eq!(
        server.answers(),
        vec![
            json!({"outcome": {"outcome": "cancelled"}}),
            json!({"outcome": {"outcome": "cancelled"}})
        ],
        "the asks the turn left open went off the screen without an answer \
         reaching goose, so the agent is still parked on them"
    );
    app.run(|ctx| {
        let queued: Vec<String> = ctx
            .chats
            .goose_pending_permissions
            .peek()
            .iter()
            .map(|p| p.tool_call.tool_call_id.clone())
            .collect();
        assert_eq!(
            queued,
            ["t3"],
            "another chat's ask was answered with this turn's"
        );
    });
    let open: Vec<String> = app
        .journal()
        .into_iter()
        .filter(crate::ask_journal::AskRecord::is_open)
        .map(|r| r.tool_call_id)
        .collect();
    assert_eq!(
        open,
        ["t3"],
        "an ask that got a reply is still being reported as pending"
    );
}

/// The other side of that fork. `respond_permission` over a dead transport
/// pushes a command into a channel whose receiver is gone: it looks like an
/// answer and is not one. So the queue is dropped instead — this session's
/// only — and the verdict is deliberately left to the pump, which is the
/// one place that can tell a dropped tailnet from a press of Disconnect.
#[test]
fn a_turn_that_lost_its_socket_drops_its_asks_without_pretending_to_answer() {
    fn dies(method: &str, params: &Value) -> Reply {
        if method == "session/prompt" {
            return hang_up();
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let server = serve(dies);
    let _events = app.attach(&server);
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
            ask(2, "s2", json!({"toolCallId": "t2", "title": "write"})),
        ],
    );

    app.run(|ctx| assert!(send_prompt(ctx, "go".to_owned(), &[])));
    app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
    assert_eq!(
        app.toast().as_deref(),
        Some("Prompt failed: connection closed")
    );
    app.run(|ctx| {
        let queued: Vec<String> = ctx
            .chats
            .goose_pending_permissions
            .peek()
            .iter()
            .map(|p| p.tool_call.tool_call_id.clone())
            .collect();
        assert_eq!(
            queued,
            ["t2"],
            "another chat's ask was dropped along with this one's"
        );
    });
    assert!(
        app.journal()
            .iter()
            .all(crate::ask_journal::AskRecord::is_open),
        "the abandon path called a round lost, which is the pump's decision \
         and not its own"
    );
    assert_eq!(server.count("session/prompt"), 1);
}

/// Stop answers the open asks BEFORE it cancels. The frames travel in
/// order, so the parked run unparks and then observes the cancel; the other
/// way round the cancel lands on a run that is still waiting to be told
/// what to do, and the turn never ends at all.
#[test]
fn stopping_a_turn_answers_the_open_asks_before_it_cancels() {
    let mut app = App::mount();
    let server = serve(happy);
    let _events = app.attach(&server);
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
            ask(
                2,
                "s2",
                json!({"toolCallId": "t2", "title": "another chat"}),
            ),
        ],
    );

    app.run(stop_turn);
    app.settle();
    assert_eq!(
        server.traffic(),
        ["answer", "session/cancel"],
        "the cancel went out first, so it reached a run still parked on an ask"
    );
    assert_eq!(
        server.params("session/cancel", 0),
        json!({"sessionId": "s1"})
    );
    app.run(|ctx| {
        let queued: Vec<String> = ctx
            .chats
            .goose_pending_permissions
            .peek()
            .iter()
            .map(|p| p.tool_call.tool_call_id.clone())
            .collect();
        assert_eq!(queued, ["t2"], "Stop swallowed another chat's ask");
    });
}

/// Allow and Deny have to reach goose, not just the screen. The modal
/// coming down is the whole of the feedback, so an answer that never left
/// the phone looks exactly like one that worked — and the agent stays
/// parked forever.
#[test]
fn answering_an_ask_reaches_goose_and_not_just_the_screen() {
    let mut app = App::mount();
    let server = serve(happy);
    let _events = app.attach(&server);
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
            ask(2, "s1", json!({"toolCallId": "t2", "title": "write"})),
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
    assert_eq!(
        server.answers(),
        vec![json!({"outcome": {"outcome": "selected", "optionId": "allow_once"}})],
        "Allow took the modal off the screen without telling goose"
    );
}

/// The mode and model chips. The agent applies the change and answers with
/// the full option set, so what comes back is what the picker shows — but
/// an answer with nothing in it is goose saying nothing, not goose saying
/// "no options", and emptying the sheet on it would leave a control with no
/// values mid-conversation.
#[test]
fn switching_a_session_option_takes_the_answer_the_agent_gives_back() {
    fn picky(method: &str, params: &Value) -> Reply {
        if method == "session/set_config_option" {
            return match params.get("value").and_then(Value::as_str) {
                Some("boom") => rpc_error(-32602, "no such mode"),
                Some("quiet") => ok(json!({})),
                _ => happy(method, params),
            };
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let server = serve(picky);
    let _events = app.attach(&server);
    app.open_chat("s1", "Deploy");
    app.run(|ctx| {
        ctx.chats
            .config_options
            .clone()
            .set(serde_json::from_value(json!([wire_option("mode", "auto")])).unwrap());
    });

    app.run(|ctx| set_config_option(ctx, "mode", "chat"));
    app.settle();
    assert_eq!(
        server.params("session/set_config_option", 0),
        json!({"sessionId": "s1", "configId": "mode", "type": "id", "value": "chat"}),
        "goose routes the option by id and takes the value flattened beside it"
    );
    app.run(|ctx| {
        assert_eq!(
            ctx.chats.config_options.peek()[0].current_value.as_deref(),
            Some("chat"),
            "the picker still shows the value the tap replaced"
        );
    });

    app.run(|ctx| set_config_option(ctx, "mode", "quiet"));
    app.settle();
    app.run(|ctx| {
        assert_eq!(
            ctx.chats.config_options.peek().len(),
            1,
            "an answer with no options in it emptied the picker"
        );
    });

    app.run(|ctx| set_config_option(ctx, "mode", "boom"));
    app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
    assert_eq!(
        app.toast().as_deref(),
        Some("Could not switch: no such mode")
    );
    app.run(|ctx| {
        assert_eq!(
            ctx.chats.config_options.peek()[0].current_value.as_deref(),
            Some("chat"),
            "a switch the agent refused was drawn as though it had taken"
        );
    });

    // The sheet can be reached with no chat open — the option set outlives
    // the conversation it arrived with — and there is then no session for
    // the agent to apply anything to.
    let before = server.count("session/set_config_option");
    app.run(|ctx| {
        ctx.chats.chat.clone().set(ChatState::default());
        set_config_option(ctx, "mode", "chat");
    });
    app.settle();
    assert_eq!(
        server.count("session/set_config_option"),
        before,
        "a config change went out naming no session at all"
    );
}

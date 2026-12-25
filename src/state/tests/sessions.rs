use super::*;

/// A `session/load` takes as long as the transcript is — the server
/// replays the whole thing before it answers — and the reader can walk
/// into another chat while it does. An answer that lands in a chat nobody
/// is looking at has to write nothing at all: not the spinner, not the
/// options, and above all not a failure about a session that is no longer
/// on screen.
#[test]
fn a_replay_that_answers_after_the_reader_moved_on_writes_nothing() {
    fn dawdles(method: &str, params: &Value) -> Reply {
        if method == "session/load"
            && params.get("sessionId").and_then(Value::as_str) == Some("slow")
        {
            return (
                Duration::from_millis(400),
                Err(json!({"code": -32000, "message": "too late to matter"})),
            );
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let server = serve(dawdles);
    let _events = app.attach(&server);

    let slow: SessionInfo =
        serde_json::from_value(json!({"sessionId": "slow", "cwd": "/srv"})).unwrap();
    app.run(|ctx| open_session(ctx, slow));
    app.settle_until(Duration::from_millis(80), |_| false);
    let quick: SessionInfo =
        serde_json::from_value(json!({"sessionId": "quick", "cwd": "/srv"})).unwrap();
    app.run(|ctx| open_session(ctx, quick));
    app.settle_until(Duration::from_millis(900), |_| false);

    assert_eq!(
        app.toast(),
        None,
        "a chat the reader had already left reported its own failure over the \
         one they are now reading"
    );
    app.run(|ctx| {
        assert_eq!(ctx.chats.chat.peek().session_id.as_deref(), Some("quick"));
        assert!(!ctx.chats.chat.peek().loading());
    });
    assert_eq!(server.count("session/load"), 2);

    // The same rule one function over, for the reload a reconnect runs.
    app.run(|ctx| {
        let ctx = *ctx;
        spawn_forever(async move {
            reload_chat(&ctx, "slow".to_owned(), "/srv".to_owned()).await;
        });
    });
    app.settle_until(Duration::from_millis(80), |_| false);
    app.run(|ctx| {
        ctx.chats.chat.clone().set(ChatState {
            session_id: Some("quick".to_owned()),
            replay: Some(ReplayStatus::Loading),
            ..ChatState::default()
        });
    });
    app.settle_until(Duration::from_millis(900), |_| false);
    assert_eq!(app.toast(), None, "the same failure, one function over");
    app.run(|ctx| {
        assert!(
            ctx.chats.chat.peek().loading(),
            "a reload belonging to a chat the reader had left took down the \
             spinner of the chat that replaced it"
        );
    });
}

/// A reload that the server refuses still empties the transcript — the
/// replay is what refills it and there is no half measure — so the failure
/// has to be said out loud, and what this device knows about the photos in
/// it has to be kept for the replay that will bring them back.
#[test]
fn refused_session_reload_reports_error_and_preserves_replay_attachments() {
    fn refuses(method: &str, params: &Value) -> Reply {
        if method == "session/load" {
            return rpc_error(-32602, "unknown session id");
        }
        happy(method, params)
    }
    let app = App::mount();
    let server = serve(refuses);
    let _events = app.attach(&server);
    app.run(|ctx| {
        ctx.chats.chat.clone().set(ChatState {
            session_id: Some("s1".to_owned()),
            cwd: "/srv".to_owned(),
            items: vec![ChatItem::User {
                text: "look".to_owned(),
                attachments: vec![crate::attach::Attachment {
                    name: "roof.jpg".to_owned(),
                    mime: "image/jpeg".to_owned(),
                    size: 3,
                    thumb: "THUMB".to_owned(),
                }],
            }],
            ..ChatState::default()
        });
    });
    app.drive(|ctx| async move { reload_chat(&ctx, "s1".to_owned(), "/srv".to_owned()).await });

    assert_eq!(
        app.toast().as_deref(),
        Some("Failed to reload session: unknown session id"),
        "a replay that never happened left the chat blank and said nothing"
    );
    app.run(|ctx| {
        let chat = ctx.chats.chat.peek();
        assert!(
            !chat.loading(),
            "the chat is stuck showing a replay that is not coming"
        );
        let carried: Vec<&str> = chat.attach_replay.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            carried,
            ["roof.jpg"],
            "the replay has nothing left to give the photo its name back with"
        );
    });
}

// -------------------------------------------------------- the chats list

/// Paging. goose binds a cursor to the filters it was minted under, so the
/// only cursor that may go out is the one the last page answered with —
/// and "Load more" over a list that is already whole must ask for nothing,
/// rather than silently re-fetching page one on top of itself.
#[test]
fn the_chats_list_pages_from_the_cursor_the_server_minted() {
    fn paged(method: &str, params: &Value) -> Reply {
        if method == "session/list" {
            return match params.get("cursor").and_then(Value::as_str) {
                None => {
                    ok(json!({"sessions": [{"sessionId": "chat_1"}], "nextCursor": "cursor-1"}))
                }
                Some("cursor-1") => {
                    ok(json!({"sessions": [{"sessionId": "chat_2"}], "nextCursor": null}))
                }
                Some(_) => rpc_error(-32602, "session list cursor does not match filters"),
            };
        }
        happy(method, params)
    }
    let app = App::mount();
    let server = serve(paged);
    let _events = app.attach(&server);

    app.drive(|ctx| async move { refresh_sessions(&ctx, false).await });
    app.run(|ctx| {
        assert_eq!(ids(&ctx.chats.sessions.peek()), ["chat_1"]);
        assert!(
            ctx.chats.sessions_next.peek().is_some(),
            "the server offered another page and \"Load more\" is not armed"
        );
        assert!(
            !*ctx.chats.sessions_loading.peek(),
            "the spinner outlived the page"
        );
        assert_eq!(
            *ctx.chats.session_list_generation.peek(),
            1,
            "the fetch never claimed the list"
        );
    });
    assert_eq!(
        server.params("session/list", 0),
        json!({"_meta": {
            "types": ["user", "scheduled", "acp"],
            "goose": {"includeLastMessageSnippet": true},
        }}),
        "page one went out with a cursor on it, or asking for the wrong kinds"
    );

    app.drive(|ctx| async move { refresh_sessions(&ctx, true).await });
    app.run(|ctx| {
        assert_eq!(
            ids(&ctx.chats.sessions.peek()),
            ["chat_1", "chat_2"],
            "\"Load more\" replaced the list instead of adding to it"
        );
        assert_eq!(
            *ctx.chats.sessions_next.peek(),
            None,
            "the last page still offers one after it"
        );
    });
    assert_eq!(
        server.params("session/list", 1).get("cursor"),
        Some(&json!("cursor-1")),
        "the next page was asked for without the cursor that names it"
    );

    // The list is whole, so there is nothing left to ask for.
    app.drive(|ctx| async move { refresh_sessions(&ctx, true).await });
    assert_eq!(
        server.count("session/list"),
        2,
        "\"Load more\" over a complete list re-fetched page one"
    );
}

/// The three ways a `session/list` ends other than well, and what each one
/// is allowed to touch.
#[test]
fn a_list_that_fails_or_answers_late_leaves_the_chats_on_screen_alone() {
    /// Keyed on the search box: `boom` fails at once, `late` fails slowly,
    /// and the empty search answers slowly.
    fn contrary(method: &str, params: &Value) -> Reply {
        if method != "session/list" {
            return happy(method, params);
        }
        match params.pointer("/_meta/query").and_then(Value::as_str) {
            Some("boom") => rpc_error(-32000, "the session store is unavailable"),
            Some(_) => (
                Duration::from_millis(120),
                Err(json!({"code": -32000, "message": "too late to matter"})),
            ),
            None => (
                Duration::from_millis(120),
                Ok(json!({"sessions": [{"sessionId": "stale"}],
                          "nextCursor": "cursor-of-a-search-nobody-is-running"})),
            ),
        }
    }
    let mut app = App::mount();
    let server = serve(contrary);
    let _events = app.attach(&server);
    app.run(|ctx| {
        ctx.chats
            .sessions
            .clone()
            .set(vec![session("chat_1", Some("Deploy"))]);
        ctx.chats.sessions_query.clone().set("boom".to_owned());
    });

    // A failure over a list you can still read is a toast, and the rows
    // stay put underneath it. `-32601` would be too: `session/list` is base
    // ACP, so a server that cannot answer it is broken rather than one with
    // a feature switched off.
    app.drive(|ctx| async move { refresh_sessions(&ctx, false).await });
    assert_eq!(
        app.toast().as_deref(),
        Some("Failed to list sessions: the session store is unavailable")
    );
    app.run(|ctx| {
        assert_eq!(
            ids(&ctx.chats.sessions.peek()),
            ["chat_1"],
            "a failed refresh emptied the list the reader was looking at"
        );
        assert!(!*ctx.chats.sessions_loading.peek());
    });

    // A page that answers after a newer fetch has claimed the list writes
    // nowhere: not the rows, not the cursor, and not the spinner — that one
    // belongs to the fetch which superseded it and is still running.
    app.run(|ctx| {
        ctx.chats.sessions_query.clone().set(String::new());
        ctx.toast.clone().set(None);
        let ctx = *ctx;
        spawn_forever(async move { refresh_sessions(&ctx, false).await });
    });
    app.settle_until(Duration::from_secs(2), |ctx| {
        *ctx.chats.sessions_loading.peek()
    });
    app.run(|ctx| ctx.chats.session_list_generation.clone().set(99));
    app.settle_until(Duration::from_millis(500), |_| false);
    app.run(|ctx| {
        assert_eq!(
            ids(&ctx.chats.sessions.peek()),
            ["chat_1"],
            "a superseded page landed in the list under another search's rows"
        );
        assert_eq!(
            *ctx.chats.sessions_next.peek(),
            None,
            "and re-armed \"Load more\" with a cursor minted under filters \
             nobody is looking at any more"
        );
        assert!(
            *ctx.chats.sessions_loading.peek(),
            "the superseded fetch took down a spinner belonging to the fetch \
             that replaced it"
        );
    });

    // And the same for a failure that arrives late: the fetch that
    // superseded it will report its own, and two sentences about one list
    // is one more than there is news.
    app.run(|ctx| {
        ctx.chats.sessions_query.clone().set("late".to_owned());
        ctx.chats.session_list_generation.clone().set(0);
        let ctx = *ctx;
        spawn_forever(async move { refresh_sessions(&ctx, false).await });
    });
    app.settle_until(Duration::from_secs(2), |ctx| {
        *ctx.chats.session_list_generation.peek() == 1
    });
    app.run(|ctx| ctx.chats.session_list_generation.clone().set(99));
    app.settle_until(Duration::from_millis(500), |_| false);
    assert_eq!(
        app.toast(),
        None,
        "a superseded failure was reported over a list it no longer says anything about"
    );
}

/// A rename the server agreed to has to reach both places the name is
/// shown — the bar over the open chat and the row in the list — because a
/// refetch of the list would take the reader's scroll position with it. And
/// the title goes out trimmed: the sheet leaves whatever was typed.
#[test]
fn a_rename_the_server_agreed_to_reaches_both_the_row_and_the_bar() {
    fn picky(method: &str, params: &Value) -> Reply {
        if method == "_goose/unstable/session/rename"
            && params.get("title").and_then(Value::as_str) == Some("no")
        {
            return rpc_error(-32000, "titles are immutable here");
        }
        happy(method, params)
    }
    let app = App::mount();
    let server = serve(picky);
    let _events = app.attach(&server);
    app.run(|ctx| {
        ctx.chats.sessions.clone().set(vec![
            session("s1", Some("quick question")),
            session("s2", None),
        ]);
    });
    app.open_chat("s1", "quick question");

    app.drive(|ctx| async move { rename_session(&ctx, "s1", "  Tailscale cert rotation  ").await });
    assert_eq!(
        server.params("_goose/unstable/session/rename", 0),
        json!({"sessionId": "s1", "title": "Tailscale cert rotation"}),
        "the title went out with the whitespace the sheet left on it"
    );
    app.run(|ctx| {
        let titles: Vec<Option<String>> = ctx
            .chats
            .sessions
            .peek()
            .iter()
            .map(|s| s.title.clone())
            .collect();
        assert_eq!(
            titles,
            vec![Some("Tailscale cert rotation".to_owned()), None],
            "the rename reached the wrong row, or every row"
        );
        assert_eq!(
            ctx.chats.chat.peek().title,
            "Tailscale cert rotation",
            "the bar over the chat being renamed still shows the old name"
        );
    });

    // A rename the server refused changes nothing on screen.
    app.drive(|ctx| async move { rename_session(&ctx, "s1", "no").await });
    assert_eq!(
        app.toast().as_deref(),
        Some("Rename failed: titles are immutable here")
    );
    app.run(|ctx| {
        assert_eq!(
            ctx.chats.sessions.peek()[0].title.as_deref(),
            Some("Tailscale cert rotation"),
            "the row shows a name the server refused"
        );
    });
}

// -------------------------------------------------- opening and creating

/// Opening a chat replays its history and takes the agent's option set off
/// the reply, which is the only place a `session/load` carries one. A
/// replay the server cannot do has to end the spinner and say why, or the
/// chat sits under "Loading…" for the rest of the session.
#[test]
fn opening_a_chat_replays_it_and_takes_the_agents_options_off_the_reply() {
    fn picky(method: &str, params: &Value) -> Reply {
        if method == "session/load"
            && params.get("sessionId").and_then(Value::as_str) == Some("gone")
        {
            return rpc_error(-32602, "no such session");
        }
        happy(method, params)
    }
    let mut app = App::mount();
    let server = serve(picky);
    let _events = app.attach(&server);

    let info: SessionInfo = serde_json::from_value(
        json!({"sessionId": "s2", "title": "Nightly standup", "cwd": "/srv/work"}),
    )
    .unwrap();
    app.run(|ctx| open_session(ctx, info));
    app.settle_until(Duration::from_secs(5), |ctx| {
        !ctx.chats.chat.peek().loading()
    });
    assert_eq!(
        server.params("session/load", 0),
        json!({"sessionId": "s2", "cwd": "/srv/work", "mcpServers": []}),
        "the replay went out against the wrong directory"
    );
    assert_eq!(app.toast(), None, "a replay that worked reported itself");
    app.run(|ctx| {
        assert_eq!(
            ctx.chats.config_options.peek()[0].config_id,
            "model",
            "the picker is empty over a session whose load listed its models"
        );
    });

    let missing: SessionInfo =
        serde_json::from_value(json!({"sessionId": "gone", "cwd": "/srv/work"})).unwrap();
    app.run(|ctx| open_session(ctx, missing));
    app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
    assert_eq!(
        app.toast().as_deref(),
        Some("Failed to load session: no such session")
    );
    app.run(|ctx| {
        assert!(
            !ctx.chats.chat.peek().loading(),
            "the chat is stuck on a replay that will never arrive"
        );
    });
}

/// A replay can fill the transcript while the server still owes the
/// session/load reply. Only that reply can mark the history complete.
#[test]
fn replay_folds_the_transcript_before_session_load_completes() {
    let mut app = App::mount();
    // The usual script can only answer requests. This server also pushes
    // history over the same socket before it answers.
    let listener = tokio_rt()
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let server = Server {
        base_url: format!("http://{}", listener.local_addr().unwrap()),
        frames: Arc::default(),
    };
    let (ack, mut wait_for_ack) = tokio::sync::oneshot::channel();
    tokio_rt().spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(socket).await.unwrap();
        while let Some(Ok(message)) = ws.next().await {
            let Message::Text(text) = message else {
                continue;
            };
            let request: Value = serde_json::from_str(&text).unwrap();
            let (Some(method), Some(id)) = (request["method"].as_str(), request.get("id")) else {
                continue;
            };
            let params = &request["params"];
            if method == "session/load" {
                let update = json!({
                    "jsonrpc": "2.0", "method": "session/update",
                    "params": {"sessionId": params["sessionId"], "update": {
                        "sessionUpdate": "agent_message_chunk",
                        "content": {"type": "text", "text": "The roof is fine."}
                    }}
                });
                ws.send(Message::Text(update.to_string().into()))
                    .await
                    .unwrap();
                if (&mut wait_for_ack).await.is_err() {
                    return;
                }
            }
            let result = happy(method, params).1.unwrap();
            let reply = json!({"jsonrpc": "2.0", "id": id, "result": result});
            ws.send(Message::Text(reply.to_string().into()))
                .await
                .unwrap();
        }
    });

    assert!(app.dial(&server));
    app.run(|ctx| open_session(ctx, session("chat_1", Some("Roof"))));
    app.settle_until(Duration::from_secs(5), |ctx| {
        !ctx.chats.chat.peek().items.is_empty()
    });
    assert_eq!(app.items(), ["assistant:-:The roof is fine."]);
    assert!(app.run(|ctx| ctx.chats.chat.peek().loading()));

    ack.send(()).unwrap();
    app.settle_until(Duration::from_secs(5), |ctx| {
        !ctx.chats.chat.peek().loading()
    });
    assert!(app.run(|ctx| ctx.chats.chat.peek().replay == Some(ReplayStatus::Complete)));
    assert_eq!(app.items(), ["assistant:-:The roof is fine."]);
}

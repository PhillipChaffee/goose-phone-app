use super::*;

// ---------------------------------------- opening, sending, and offline

/// Walking into a different conversation. The draft, the attachment tray
/// and the transcript all belong to the chat that was open, and carrying
/// any of them across is how a photo picked for one chat ends up in
/// another chat's next message.
#[test]
fn opening_a_different_chat_leaves_the_last_ones_draft_and_tray_behind() {
    let app = App::mount();
    app.run(|ctx| {
        ctx.chats.chat.clone().set(ChatState {
            session_id: Some("s1".to_owned()),
            title: "Deploy".to_owned(),
            items: vec![ChatItem::User {
                text: "look".to_owned(),
                attachments: vec![crate::attach::Attachment {
                    name: "roof.jpg".to_owned(),
                    ..crate::attach::Attachment::default()
                }],
            }],
            ..ChatState::default()
        });
        ctx.chats.chat_draft.clone().set("half typed".to_owned());
        ctx.chats
            .attachments
            .clone()
            .set(vec![crate::attach::PendingAttachment {
                record: crate::attach::Attachment::default(),
                data: "QUJD".to_owned(),
                text: None,
            }]);
        ctx.chats
            .running_sessions
            .clone()
            .set(std::iter::once("s2".to_owned()).collect());
        ctx.chats.usage.clone().set(Some((10, 100)));

        open_session(ctx, session("s2", None));

        let chat = ctx.chats.chat.peek();
        assert!(matches!(*ctx.screen.peek(), Screen::Chat));
        assert_eq!(chat.session_id.as_deref(), Some("s2"));
        assert_eq!(
            chat.title, "s2",
            "a session goose never named is shown by its id, not blank"
        );
        assert_eq!(chat.cwd, "/", "a session with no cwd still has one");
        assert!(
            chat.items.is_empty(),
            "the last chat's transcript is still on screen"
        );
        assert!(
            chat.loading(),
            "the replay is under way and nothing says so"
        );
        assert!(chat.running, "a session with a turn in flight opened idle");
        assert!(
            chat.attach_replay.is_empty(),
            "another conversation's photos are waiting to be adopted here"
        );
        assert_eq!(
            *ctx.chats.chat_draft.peek(),
            "",
            "half a message followed the reader out"
        );
        assert!(
            ctx.chats.attachments.peek().is_empty(),
            "the tray followed too"
        );
        assert_eq!(
            *ctx.chats.usage.peek(),
            None,
            "the old chat's context meter is still up"
        );
    });
}

/// Backing out of a chat and going straight back in used to replay it from
/// scratch; since #309 it does not replay at all. So the transcript keeps
/// itself rather than being wiped and rebuilt — photos, scroll position and
/// all — and so does what was being typed, because the conversation never
/// changed.
#[test]
fn reopening_the_same_chat_keeps_what_was_typed_and_what_was_sent() {
    let app = App::mount();
    app.run(|ctx| {
        ctx.chats.chat.clone().set(ChatState {
            session_id: Some("s3".to_owned()),
            title: "Roof".to_owned(),
            cwd: "/srv/app".to_owned(),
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
        ctx.chats.chat_draft.clone().set("keep me".to_owned());
        // The gesture this is about is performed from a list, and on the
        // phone that list is a screen of its own.
        ctx.screen.clone().set(Screen::Sessions);

        let info: SessionInfo =
            serde_json::from_value(json!({"sessionId": "s3", "title": "Roof", "cwd": "/srv/app"}))
                .unwrap();
        open_session(ctx, info);

        let chat = ctx.chats.chat.peek();
        assert!(
            matches!(*ctx.screen.peek(), Screen::Chat),
            "the row that was clicked did not open the chat it names"
        );
        assert_eq!(
            transcript(&chat.items),
            ["user:look:[roof.jpg]"],
            "the conversation on screen was thrown away and asked for again"
        );
        assert!(
            !chat.loading(),
            "the spinner went up over a transcript that never left, and the \
             composer is disabled while it is"
        );
        assert_eq!(chat.title, "Roof");
        assert_eq!(chat.cwd, "/srv/app");
        assert_eq!(
            *ctx.chats.chat_draft.peek(),
            "keep me",
            "leaving a chat and coming back ate what was being written"
        );
    });
}

/// …AND THE SKIP REACHES THE SOCKET, which is the whole point of it: the
/// saving is a round trip, not a signal write.
///
/// The replay is folded in by hand between the two opens because the mock
/// server answers `session/load` without pushing any history — and goose
/// replays as live-shaped `session/update` notifications, so a hand-folded
/// chunk is the same thing arriving the same way.
#[test]
fn reopening_the_open_chat_asks_the_server_for_nothing() {
    let mut app = App::mount();
    let server = serve(happy);
    let _events = app.attach(&server);
    let info = session("chat_7", Some("Roof"));

    app.run(|ctx| open_session(ctx, info.clone()));
    app.settle_until(Duration::from_secs(5), |ctx| {
        !ctx.chats.chat.peek().loading()
    });
    pump_events(
        &app,
        vec![notify(
            "chat_7",
            json!({"sessionUpdate": "agent_message_chunk",
                   "content": {"type": "text", "text": "the roof is fine"}}),
        )],
    );
    assert_eq!(
        server.methods(),
        ["session/load"],
        "the first open is the one that has to pay"
    );

    app.run(|ctx| open_session(ctx, info.clone()));
    app.settle();
    assert_eq!(
        server.methods(),
        ["session/load"],
        "a re-click went back over the tailnet for a transcript that was \
         already on screen: {:?}",
        server.methods()
    );
    assert_eq!(
        app.items(),
        ["assistant:-:the roof is fine"],
        "the transcript was cleared even though nothing was fetched to \
         replace it"
    );
}

/// A chat with nothing in it yet is asked for again, and that clause of the
/// guard is the difference between a retry and a dead row.
///
/// Opening a chat while disconnected leaves the id in place, the items
/// empty and a toast telling the reader to go and connect. If the guard
/// were "the same id" they would come back, click the same row, and watch
/// it do nothing for ever.
#[test]
fn a_chat_whose_replay_never_landed_is_asked_for_again() {
    let mut app = App::mount();
    app.run(|ctx| open_session(ctx, session("s2", Some("Nightly standup"))));
    app.drain();
    assert_eq!(
        app.toast().as_deref(),
        Some("Not connected — reconnect in Settings"),
        "the offline open is the setup for this test and it did not happen"
    );
    app.run(|ctx| {
        assert!(!ctx.chats.chat.peek().loading(), "the spinner is still up");
        open_session(ctx, session("s2", Some("Nightly standup")));
        assert!(
            ctx.chats.chat.peek().loading(),
            "the second try was refused, so the only way back into an empty \
             chat is to open a different one first"
        );
    });
}

/// And a replay that is still running restarts rather than being skipped —
/// with the photos' names carried across the wipe it does, because that
/// path still ends in a replay that cannot name them.
#[test]
fn reopening_a_chat_mid_replay_restarts_it_and_keeps_the_photos() {
    let app = App::mount();
    app.run(|ctx| {
        ctx.chats.chat.clone().set(ChatState {
            session_id: Some("s3".to_owned()),
            replay: Some(ReplayStatus::Loading),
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
        ctx.chats.chat_draft.clone().set("keep me".to_owned());

        open_session(ctx, session("s3", Some("Roof")));

        let chat = ctx.chats.chat.peek();
        assert!(chat.items.is_empty(), "the restarted replay will double up");
        assert!(chat.loading());
        let carried: Vec<&str> = chat.attach_replay.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            carried,
            ["roof.jpg"],
            "the replay has nothing to give the photo its name back with"
        );
        assert_eq!(
            *ctx.chats.chat_draft.peek(),
            "keep me",
            "the conversation did not change, so the draft should not have"
        );
    });
}

/// Opening a chat with no connection has to end the spinner and say why.
/// The load runs on a task of its own, so the arm that answers this is
/// reached only after the scheduler gets a turn — which is exactly the
/// half of the function a test that never drains would miss.
#[test]
fn opening_chat_offline_stops_loading_and_prompts_reconnect() {
    let mut app = App::mount();
    app.run(|ctx| open_session(ctx, session("s2", Some("Nightly standup"))));
    assert!(app.run(|ctx| ctx.chats.chat.peek().loading()));
    assert_eq!(app.toast(), None, "nothing has been tried yet");

    app.drain();
    assert_eq!(
        app.toast().as_deref(),
        Some("Not connected — reconnect in Settings")
    );
    assert!(
        !app.run(|ctx| ctx.chats.chat.peek().loading()),
        "the chat is stuck showing a replay that will never arrive"
    );
}

/// The working directory is a path on the *server*, and goose refuses a
/// relative one. Catching it here is the difference between a sentence
/// naming the Settings field and an RPC error nobody can act on.
#[test]
fn a_new_chat_needs_an_absolute_working_directory_before_anything_is_sent() {
    let mut app = App::mount();
    for bad in ["", "   ", "work/goose", "~/work"] {
        app.run(|ctx| {
            ctx.toast.clone().set(None);
            ctx.settings.clone().set(Settings {
                working_dir: bad.to_owned(),
                ..Settings::default()
            });
            start_chat(ctx);
        });
        let toast = app.toast();
        assert_eq!(
            toast.as_deref(),
            Some("Set an absolute working directory (a path on the server) in Settings first"),
            "`{bad}` was accepted as a working directory"
        );
        assert!(
            matches!(app.run(|ctx| *ctx.screen.peek()), Screen::Settings),
            "a refused new chat navigated anyway"
        );
    }

    // An absolute one gets as far as the transport, and stops there.
    app.run(|ctx| {
        ctx.toast.clone().set(None);
        ctx.settings.clone().set(Settings {
            working_dir: "  /srv/work  ".to_owned(),
            ..Settings::default()
        });
        start_chat_with_metadata(ctx, String::new(), json!({"recipeId": "standup"}));
    });
    assert_eq!(app.toast(), None, "the request has not been made yet");
    app.drain();
    assert_eq!(
        app.toast().as_deref(),
        Some("Not connected — reconnect in Settings")
    );
}

/// A send that could not be handed to the transport must report false and
/// leave the composer alone — the caller clears the draft and the tray on
/// a `true`, so a wrong answer here is a message and its photos deleted
/// without ever being sent.
#[test]
fn a_send_that_cannot_reach_the_transport_keeps_the_message() {
    let app = App::mount();
    app.run(|ctx| {
        // No chat open at all: nothing to send into, and nothing to say
        // about it either.
        assert!(!send_prompt(ctx, "hello".to_owned(), &[]));
        assert_eq!(*ctx.toast.peek(), None);
        assert!(ctx.chats.chat.peek().items.is_empty());
    });

    app.open_chat("s1", "Deploy");
    app.run(|ctx| {
        assert!(!send_prompt(ctx, "hello".to_owned(), &[]));
        assert_eq!(
            ctx.toast.peek().as_deref(),
            Some("Not connected — reconnect in Settings")
        );
        assert!(
            ctx.chats.chat.peek().items.is_empty(),
            "the message was drawn into the transcript as though it had been sent"
        );
        assert!(
            !ctx.chats.chat.peek().running,
            "a turn that never started is spinning"
        );
    });
}

/// Stop answers the open asks "cancelled" first, over a live socket. With
/// no socket there is nothing to answer into, so it does nothing — and
/// doing nothing has to include not quietly emptying the queue, or an ask
/// still blocking the agent would vanish off the screen.
#[test]
fn stopping_a_turn_with_no_socket_does_not_swallow_the_open_asks() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"}))],
    );
    app.run(|ctx| {
        stop_turn(ctx);
        assert_eq!(
            ctx.chats.goose_pending_permissions.peek().len(),
            1,
            "the ask was dropped unanswered"
        );
    });

    // And with no chat open there is not even a session to cancel.
    app.run(|ctx| {
        ctx.chats.chat.clone().set(ChatState::default());
        stop_turn(ctx);
        assert_eq!(ctx.chats.goose_pending_permissions.peek().len(), 1);
    });
}

/// Every route out of this module that needs the transport has to fail
/// closed: no spinner left up, no row rewritten, no picker changed, and
/// above all no transcript emptied for a replay that is never coming.
#[test]
fn nothing_pretends_to_have_reached_a_server_that_is_not_there() {
    let app = App::mount();
    app.run(|ctx| {
        ctx.chats
            .sessions
            .clone()
            .set(vec![session("s1", Some("old name"))]);
        ctx.chats.chat.clone().set(ChatState {
            session_id: Some("s1".to_owned()),
            title: "old name".to_owned(),
            items: vec![ChatItem::Assistant {
                message_id: None,
                text: "yesterday's answer".to_owned(),
            }],
            ..ChatState::default()
        });
        ctx.chats
            .config_options
            .clone()
            .set(serde_json::from_value(json!([{"id": "mode", "name": "Mode"}])).unwrap());

        // A list refresh with no client must not arm the spinner it will
        // never take back down.
        refresh_sessions(ctx, false).now_or_never().unwrap();
        assert!(
            !*ctx.chats.sessions_loading.peek(),
            "an offline refresh left a spinner up"
        );
        assert_eq!(
            *ctx.chats.session_list_generation.peek(),
            0,
            "it claimed the list anyway"
        );

        // A rename that never reached the server must not rewrite the row.
        rename_session(ctx, "s1", "  ").now_or_never().unwrap();
        rename_session(ctx, "s1", "new name")
            .now_or_never()
            .unwrap();
        assert_eq!(
            ctx.chats.sessions.peek()[0].title.as_deref(),
            Some("old name"),
            "the row shows a name the server never agreed to"
        );
        assert_eq!(ctx.chats.chat.peek().title, "old name");

        // A reload must not clear the transcript it cannot replace.
        reload_chat(ctx, "s1".to_owned(), "/srv".to_owned())
            .now_or_never()
            .unwrap();
        assert_eq!(
            transcript(&ctx.chats.chat.peek().items),
            ["assistant:-:yesterday's answer"],
            "an offline reload blanked the chat and left it blank"
        );
        assert!(!ctx.chats.chat.peek().loading());

        // And a tap on the mode chip must not redraw it as though it took.
        set_config_option(ctx, "mode", "chat");
        assert_eq!(ctx.chats.config_options.peek()[0].config_id, "mode");
        assert_eq!(ctx.chats.config_options.peek().len(), 1);
    });
}

/// Typing in the search box retires the page after this one the instant
/// the query changes: goose ties a cursor to the filters it was minted
/// under and rejects a mismatched pair outright, so a "Load more" left
/// armed across a new search is an `invalid_params` waiting to happen.
/// A search that is not actually different must leave it alone, or every
/// space bar throws away the list you are reading.
#[test]
fn changing_the_search_retires_the_page_that_belonged_to_the_last_one() {
    let app = App::mount();
    app.run(|ctx| {
        let armed = SessionQuery::new(&SessionKind::ALL, Some("deploy"))
            .next_page(&page(&["chat_1"], Some("cursor-of-deploy")));
        assert!(armed.is_some(), "the fixture never armed the button");

        ctx.chats.sessions_query.clone().set("deploy".to_owned());
        ctx.chats.sessions_next.clone().set(armed.clone());

        search_sessions(ctx, "  deploy ".to_owned())
            .now_or_never()
            .unwrap();
        assert_eq!(
            *ctx.chats.sessions_next.peek(),
            armed,
            "a trailing space threw away the page the reader was about to ask for"
        );

        search_sessions(ctx, "rollback".to_owned())
            .now_or_never()
            .unwrap();
        assert_eq!(*ctx.chats.sessions_query.peek(), "rollback");
        assert_eq!(
            *ctx.chats.sessions_next.peek(),
            None,
            "\"Load more\" is still armed with the previous search's cursor"
        );
    });
}

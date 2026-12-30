use super::*;

#[test]
fn settings_saved_before_the_code_tab_existed_keep_their_server() {
    let old = json!({
        "server_url": "https://brain.tailnet.ts.net",
        "secret_key": "hunter2",
        "fingerprint": "AA:BB",
        "working_dir": "/srv/work"
    });
    let parsed: Settings = serde_json::from_value(old).expect(
        "settings written by a build without the code-agent fields no longer parse, so \
         every upgrading user is handed a blank Settings screen",
    );
    assert_eq!(parsed.server_url, "https://brain.tailnet.ts.net");
    assert_eq!(parsed.secret_key, "hunter2");
    assert_eq!(parsed.working_dir, "/srv/work");
    let fresh = Settings::default();
    assert_eq!(parsed.code_server_url, fresh.code_server_url);
    assert_eq!(parsed.code_password, fresh.code_password);

    assert!(serde_json::from_str::<Settings>("{}").unwrap() == fresh);
}

#[test]
fn a_cached_transcript_from_before_attachments_still_parses() {
    let old = json!([
        {"User": {"text": "have a look at this"}},
        {"Assistant": {"message_id": "m1", "text": "looking"}}
    ]);
    let items: Vec<ChatItem> = serde_json::from_value(old).expect(
        "a transcript cached before messages carried attachments no longer parses, so the \
         whole on-device cache is discarded",
    );
    assert_eq!(
        transcript(&items),
        ["user:have a look at this:[]", "assistant:m1:looking"]
    );
}

#[test]
fn a_malformed_fingerprint_refuses_the_connection_rather_than_dropping_the_pin() {
    let pinned = Settings {
        server_url: "https://brain.tailnet.ts.net".to_owned(),
        secret_key: "hunter2".to_owned(),
        fingerprint: "AA:".to_owned() + &"BB:".repeat(30) + "CC",
        ..Settings::default()
    };
    let cfg = connect_config(&pinned).expect("a 32-byte colon-separated fingerprint parses");
    assert_eq!(cfg.base_url, "https://brain.tailnet.ts.net");
    assert_eq!(cfg.secret, "hunter2");
    assert_eq!(
        cfg.fingerprint.map(|fp| fp[0]),
        Some(0xAA),
        "the pin reached the connect config"
    );

    let unpinned = Settings {
        fingerprint: "   ".to_owned(),
        ..Settings::default()
    };
    assert_eq!(
        connect_config(&unpinned).unwrap().fingerprint,
        None,
        "a blank fingerprint box means no pin, not a broken one"
    );

    let broken = Settings {
        fingerprint: "not-a-fingerprint".to_owned(),
        ..Settings::default()
    };
    let err = connect_config(&broken)
        .expect_err("a fingerprint that is not 32 hex bytes was accepted and thrown away");
    assert!(
        err.contains("32 hex bytes"),
        "the error has to name the format the box wants: {err}"
    );
}

#[test]
fn the_app_opens_disconnected_on_settings() {
    let app = App::mount();
    app.run(|ctx| {
        assert!(matches!(*ctx.screen.peek(), Screen::Settings));
        assert!(matches!(*ctx.tab.peek(), Tab::Home));
        assert!(matches!(*ctx.conn.peek(), ConnState::Disconnected));
        assert!(!ctx.conn.peek().is_connected());
        assert!(!*ctx.want_connected.peek(), "nothing is dialling out yet");
        assert!(ctx.client.peek().is_none());
        assert!(!*ctx.drawer_open.peek());
        assert!(
            *ctx.code.diff_wrap.peek(),
            "the review screen soft-wraps until somebody turns it off"
        );
    });
}

#[test]
fn a_toast_says_the_most_recent_thing() {
    let app = App::mount();
    assert_eq!(app.toast(), None, "nothing has gone wrong yet");
    app.run(|ctx| show_toast(ctx, "Failed to list sessions"));
    assert_eq!(app.toast().as_deref(), Some("Failed to list sessions"));
    app.run(|ctx| show_toast(ctx, format!("Rename failed: {}", "timed out")));
    assert_eq!(app.toast().as_deref(), Some("Rename failed: timed out"));
}

#[test]
fn disconnecting_stops_the_app_wanting_to_be_connected() {
    let app = App::mount();
    app.run(|ctx| {
        ctx.want_connected.clone().set(true);
        disconnect(ctx);
        assert!(
            !*ctx.want_connected.peek(),
            "Disconnect left the app still trying to reconnect"
        );
    });
}

#[test]
fn an_unusable_server_address_fails_the_connection_rather_than_hanging() {
    let app = App::mount();
    app.run(|ctx| {
        ctx.settings.clone().set(Settings {
            server_url: String::new(),
            ..Settings::default()
        });
        let connected = connect_goose(ctx)
            .now_or_never()
            .expect("a blank address is refused before any socket is opened");
        assert!(!connected);
        match &*ctx.conn.peek() {
            ConnState::Failed(message) => assert!(
                message.contains("empty"),
                "the Settings screen has to say what is wrong with the address: {message}"
            ),
            _ => panic!("a blank server address did not fail the connection"),
        }
        assert!(!*ctx.want_connected.peek(), "nothing to reconnect to");

        ctx.settings.clone().set(Settings {
            server_url: "https://brain.tailnet.ts.net".to_owned(),
            fingerprint: "nonsense".to_owned(),
            ..Settings::default()
        });
        assert!(!connect_goose(ctx)
            .now_or_never()
            .expect("a bad pin is refused without opening a socket"));
        match &*ctx.conn.peek() {
            ConnState::Failed(message) => assert!(message.contains("32 hex bytes")),
            _ => panic!("a malformed pin did not fail the connection"),
        }
    });
}

#[test]
fn a_feature_load_keeps_its_spinner_and_its_failure_in_step() {
    let app = App::mount();
    app.run(|ctx| {
        let empty: Signal<RemoteList<u8>> = Signal::new_in_scope(RemoteList::new(), ScopeId::ROOT);
        load_remote(
            ctx,
            empty,
            std::future::ready(Err(AcpError::Timeout)),
            std::convert::identity,
        )
        .now_or_never()
        .expect("a ready fetch settles without an executor");
        assert_eq!(empty.peek().inline_error.as_deref(), Some("timed out"));
        assert!(!empty.peek().loading(), "the spinner outlived the failure");
        assert_eq!(
            *ctx.toast.peek(),
            None,
            "a failure kept on screen was ALSO toasted, so the reader is told twice \
             and one of the two disappears"
        );

        let slot: Signal<RemoteList<u8>> = Signal::new_in_scope(RemoteList::new(), ScopeId::ROOT);
        load_remote(
            ctx,
            slot,
            std::future::ready(Ok(vec![1, 2, 3])),
            std::convert::identity,
        )
        .now_or_never()
        .unwrap();
        assert_eq!(slot.peek().items, vec![1, 2, 3]);
        assert!(!slot.peek().loading(), "the spinner outlived the response");
        assert_eq!(*ctx.toast.peek(), None, "a success is not worth a sentence");

        load_remote(
            ctx,
            slot,
            std::future::ready(Err(AcpError::Timeout)),
            std::convert::identity,
        )
        .now_or_never()
        .unwrap();
        assert_eq!(slot.peek().items, vec![1, 2, 3], "the list is still there");
        assert!(slot.peek().inline_error.is_none());
        assert_eq!(ctx.toast.peek().as_deref(), Some("timed out"));
    });
}

#[test]
fn a_toast_clears_itself_and_the_older_ones_timer_does_not_clear_it() {
    let mut app = App::mount();
    app.run(|ctx| show_toast(ctx, "Failed to list sessions"));
    app.settle_until(Duration::from_secs(3), |_| false);
    assert_eq!(
        app.toast().as_deref(),
        Some("Failed to list sessions"),
        "the toast went away well before its four seconds"
    );

    app.run(|ctx| show_toast(ctx, "Rename failed: timed out"));
    app.settle_until(Duration::from_secs(2), |_| false);
    assert_eq!(
        app.toast().as_deref(),
        Some("Rename failed: timed out"),
        "the previous toast's timer cleared the one that replaced it"
    );

    app.settle_until(Duration::from_secs(10), |ctx| ctx.toast.peek().is_none());
    assert_eq!(app.toast(), None, "the toast never cleared itself");
}

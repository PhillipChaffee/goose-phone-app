use super::*;

// -------------------------------------------------------- pure helpers

/// The `serde(default)` on `Settings` is the difference between an upgrade
/// that keeps your server and one that silently forgets it: the storage
/// layer falls back to `Default` on a parse error, so a settings blob
/// written before the Code tab existed would take the goose URL, the
/// secret and the pin down with it.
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
    // The absent fields fall back to the same values a first launch has —
    // compared against `Default` rather than against "" because a debug
    // build may have been seeded with `GOOSE_DEV_*`.
    let fresh = Settings::default();
    assert_eq!(parsed.code_server_url, fresh.code_server_url);
    assert_eq!(parsed.code_password, fresh.code_password);

    // And the degenerate case the storage layer can hand back.
    assert!(serde_json::from_str::<Settings>("{}").unwrap() == fresh);
}

/// The same rule one level down, for the Code tab's on-device transcript
/// cache. Without the default on `attachments`, one cached chat written by
/// an older build fails to parse and the whole cache goes with it — which
/// is the offline-readable transcript, gone.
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

/// The pin travels or the connection is refused; it never quietly becomes
/// "no pin". A `?` dropped from the fingerprint line would connect to a
/// server whose certificate nobody checked.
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

// ------------------------------------------- lifecycle, toasts, loading

/// The state the window opens in. "Connecting is an explicit user action"
/// is a promise about a phone on somebody else's network: a launch that
/// landed on Chats, or one that dialled out on its own, would reach for
/// the tailnet before anyone asked it to.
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

/// A toast says the newest thing, not the first thing. Two failures in
/// quick succession that left the older sentence up would report a problem
/// the reader has already moved past.
#[test]
fn a_toast_says_the_most_recent_thing() {
    let app = App::mount();
    assert_eq!(app.toast(), None, "nothing has gone wrong yet");
    app.run(|ctx| show_toast(ctx, "Failed to list sessions"));
    assert_eq!(app.toast().as_deref(), Some("Failed to list sessions"));
    app.run(|ctx| show_toast(ctx, format!("Rename failed: {}", "timed out")));
    assert_eq!(app.toast().as_deref(), Some("Rename failed: timed out"));
}

/// Disconnect has to take the *intent* down with the socket. The reconnect
/// loop and the pump's `Disconnected` arm both read `want_connected`, so a
/// disconnect that left it set would have the phone dialling back out
/// every thirty seconds after the user asked it to stop.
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

/// A server address that cannot be dialled is reported on the Settings
/// screen rather than swallowed, and it must not leave the app believing
/// it is connected — `want_connected` is what arms the reconnect loop, and
/// arming it here would retry a URL that can never work.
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

        // And the other refusal, one step earlier: the pin is unreadable,
        // so the connection is not attempted at all.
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

/// The shared fetch-into-a-list helper, driven through all three of its
/// endings. Every feature screen goes through it, so a mistake here is the
/// same mistake on five screens at once.
#[test]
fn a_feature_load_keeps_its_spinner_and_its_failure_in_step() {
    let app = App::mount();
    app.run(|ctx| {
        // A failure over nothing stays on screen: a toast would fade and
        // leave a blank page with no explanation on it. So it must not
        // toast — checked while nothing has toasted yet, which is the only
        // moment the absence can be told apart from a stale sentence.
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

        // A failure over a list you can still read is a toast, and the
        // rows stay put underneath it.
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

/// A toast takes itself off the screen, and the timer that does it belongs
/// to the toast that armed it. Without cancellation, the older
/// toast's timer wipes whatever is on screen when it fires — so a failure
/// reported three seconds after another one is shown for one second and
/// then silently withdrawn.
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

    // Armed a second before the first one's timer fires, and still on
    // screen a second after it.
    app.run(|ctx| show_toast(ctx, "Rename failed: timed out"));
    app.settle_until(Duration::from_secs(2), |_| false);
    assert_eq!(
        app.toast().as_deref(),
        Some("Rename failed: timed out"),
        "the previous toast's timer cleared the one that replaced it"
    );

    // And it does eventually go, which is the other half of the rule.
    app.settle_until(Duration::from_secs(10), |ctx| ctx.toast.peek().is_none());
    assert_eq!(app.toast(), None, "the toast never cleared itself");
}

use std::{sync::mpsc, time::Duration};

use crate::support::Journey;

#[test]
fn returning_while_a_review_write_is_queued_keeps_the_latest_mark() {
    reopen_while_queued(false);
}

#[test]
fn a_queued_review_write_cannot_replace_a_cache_detected_as_unreadable() {
    reopen_while_queued(true);
}

#[expect(
    clippy::expect_used,
    reason = "A queued write must leave the damaged bytes intact"
)]
fn reopen_while_queued(damage: bool) {
    let mut app = Journey::goose();
    let manager = app.manager();
    let password = "OPENCODE_SERVER_PASSWORD value";
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text(password, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    app.tap("", "Diff");
    assert!(app.wait_for("0 of 2 files reviewed"));
    let path = app.account_path("code_cache");

    // Freeze the writer with the unreviewed version on disk. Closing the
    // release sender also unblocks the writer if an assertion unwinds.
    let (entered, parked) = mpsc::channel();
    let (release, held) = mpsc::channel();
    let timeout = Duration::from_secs(20);
    crate::code::cache::queue_cache_write(
        format!("hold-review-write-{damage}"),
        Box::new(move || {
            let _ = entered.send(());
            let _ = held.recv_timeout(timeout);
        }),
    );
    assert!(parked.recv_timeout(timeout).is_ok());
    app.tap("lib.rs", "Mark reviewed");
    assert!(app.wait_for("1 of 2 files reviewed"));
    app.visit_root("Settings");
    app.type_text(password, "synthetic-b");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Second chat"));
    let damaged = b"incomplete cache";
    if damage {
        std::fs::write(&path, damaged).expect("damage scoped cache");
    }
    app.visit_root("Settings");
    app.tap("", "Use a different account for Code");
    app.tap("", "Local account 1");
    app.type_text(password, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Quickstart"));
    if !damage {
        app.tap("", "Quickstart");
        assert!(app.wait_for_bubble("A-only"));
        app.tap("", "Diff");
        assert!(app.wait_for("1 of 2 files reviewed"));
    }
    assert!(release.send(()).is_ok());
    crate::code::drain_cache_writes();
    if damage {
        assert_eq!(std::fs::read(path).expect("read damaged cache"), damaged);
    }
    drop(app);
}

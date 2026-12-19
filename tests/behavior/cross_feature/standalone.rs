use super::{Journey, KEY, URL};
use crate::support::Manager;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Endpoint {
    Absent,
    Unreachable,
    Live,
}

#[test]
fn standalone_backends_keep_credentials_separate() {
    use Endpoint::{Absent, Live, Unreachable};

    for (goose, code) in [
        (Live, Absent),
        (Absent, Live),
        (Live, Unreachable),
        (Unreachable, Live),
        (Live, Live),
    ] {
        let mut app = Journey::goose_accounts();
        let manager = app.manager_for_account_a();
        let nowhere = "http://127.0.0.1:1";
        if goose != Absent {
            let url = app.url();
            app.type_text(URL, if goose == Live { &url } else { nowhere });
            app.type_text(KEY, "synthetic-b");
            app.type_text("/home/you/projects", "/demo");
        }
        if code != Absent {
            app.type_text(
                "https://brain.tailnet-name.ts.net:4300",
                if code == Live { manager.url() } else { nowhere },
            );
            app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-a");
        }
        app.tap("", "Save & Connect");
        if goose == Live {
            goose_turn(&mut app);
        } else {
            if goose == Unreachable {
                assert!(app
                    .connection_message("error-box")
                    .starts_with("connection failed:"));
            }
            assert!(app.calls("B/initialize").is_empty());
        }
        if code == Live {
            if goose != Absent {
                app.visit_root("Code");
            }
            code_turn(&mut app, &manager);
        } else {
            if code == Unreachable {
                app.visit_root("Code");
                assert!(app.wait_for("error"));
            }
            assert_eq!(manager.requests(), 0);
        }
        assert_eq!(
            manager.calls("invalid credentials"),
            0,
            "{goose:?}, {code:?}"
        );
        drop(app);
    }
}

fn goose_turn(app: &mut Journey) {
    assert!(app.wait_for("B chat"));
    app.tap("", "B chat");
    assert!(app.wait_for_history("B-only"));
    app.round_trip();
    let mut next = app.hold("B/next-chunk");
    app.type_text("Message goose…", "B turn");
    app.tap("", "Send");
    app.received(&mut next);
    assert!(app.wait_for("Allow once"));
    next.release();
    assert!(app.wait_for_history("B next chunk"));
    app.tap("", "Allow once");
    app.round_trip();
    assert_eq!(app.calls("B/session/prompt").len(), 1);
    assert_eq!(app.calls("B/decision").len(), 1);
    assert_eq!(app.visible_count("", "Stop"), 0);
}

fn code_turn(app: &mut Journey, manager: &Manager) {
    assert!(app.wait_for("Quickstart"));
    let mut stream = manager.hold("GET /chat/notes-1/event");
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    app.received(&mut stream);
    let route = "POST /chat/notes-1/session/ses_1/prompt_async";
    let mut prompt = manager.hold(route);
    app.type_text("Message the code agent…", "Code turn");
    app.tap("", "Send");
    assert_eq!(app.received(&mut prompt)["parts"][0]["text"], "Code turn");
    prompt.release();
    stream.release_http(concat!(
        "data: {\"type\":\"message.part.updated\",\"properties\":{\"part\":",
        "{\"id\":\"prt_2\",\"sessionID\":\"ses_1\",\"messageID\":\"msg_2\",",
        "\"type\":\"text\",\"text\":\"Code reply\"}}}\n\n",
        "data: {\"type\":\"session.idle\",\"properties\":{\"sessionID\":\"ses_1\"}}\n\n"
    ));
    assert!(app.wait_for_history("Code reply"));
    assert_eq!(manager.calls(route), 1);
    assert_eq!(app.visible_count("", "Stop"), 0);
}

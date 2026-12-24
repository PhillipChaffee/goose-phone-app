use super::*;

// -----------------------------------------------------------------------
// Against a real server.
//
// Everything above seeds the list by hand, which leaves the one thing this
// screen does on arrival — fetch — outside the suite entirely. `AcpClient`
// has no constructor but `connect`, so the only way to drive it is to put a
// server in front of it: a plain-`ws://` JSON-RPC listener on a loopback
// port. `ws_url` only reaches for TLS on an `https://` base, so `http://`
// here means no certificate and no fingerprint.

use crate::serverkit::Harness;

/// One configured extension and one config goose could not load, in the
/// shape `config/extensions/list` answers with.
fn wire(method: &str, _params: &Value) -> Value {
    assert_eq!(method, "_goose/unstable/config/extensions/list");
    json!({
        "extensions": [entry(mail())],
        "warnings": ["failed to load extension 'jira': invalid url"],
    })
}

/// A connection change must refresh the list without waiting for a pull.
#[test]
fn a_screen_opened_before_connecting_fills_itself_in_when_the_socket_comes_up() {
    let mut live = Harness::screen(|| rsx! { super::ExtensionsView {} });
    live.settle();
    let before = live.markup();
    assert!(
        before.contains("Not connected. Extensions live on the goose server"),
        "the screen did not start disconnected, so what follows proves \
         nothing about the connection arriving"
    );
    assert!(
        !before.contains("Mail imap"),
        "the list was already full before anything was connected"
    );

    live.connect(|method, params| crate::serverkit::ok(wire(method, params)));
    let after = live.markup();
    assert!(
        after.contains("<div class=\"session-title\">Mail imap</div>"),
        "the connection came up under an open Extensions screen and \
         nothing fetched, so the list stays empty and the add button above \
         it is the only live control on a screen that knows nothing"
    );
    assert!(
        after.contains("failed to load extension &#39;jira&#39;"),
        "the warnings goose reported alongside the list never reached the \
         screen, so an extension it could not parse is invisible — and \
         they are set from inside the same fetch, so this is the fetch \
         half-landing rather than the banner being wrong"
    );
    assert!(
        !after.contains("No extensions configured yet."),
        "the screen is claiming the server has nothing configured while \
         showing a row it just fetched"
    );
}

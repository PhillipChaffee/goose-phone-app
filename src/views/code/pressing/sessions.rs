use super::*;

// ------------------------------------------------------- the chat list

/// Opening the Code tab with a server already saved connects to it,
/// without being asked and without a Retry first.
///
/// That is a `use_hook` on first render, and it is the whole of what makes
/// the tab usable after a cold start: without it the list sits on the
/// offline arm — "set the code server URL in Settings" — over a URL that
/// is already set, and nothing on the screen would ever change.
///
/// The saved base here cannot be turned into a request, so the round trip
/// ends where `code_connect` ends it: the badge and the error box, which
/// is the state a reader would see with a gateway that has moved.
#[test]
fn a_saved_server_is_dialled_the_first_time_the_tab_is_opened() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut settings = ctx.settings;
            settings.set(Settings {
                code_server_url: "code-plane".to_owned(),
                code_password: "secret".to_owned(),
                ..Settings::default()
            });
        },
        sessions_probe,
    );
    assert!(
        screen.markup().contains("conn-label\">offline<"),
        "nothing has been dialled yet, so the badge cannot claim otherwise"
    );

    screen.settle();
    let html = screen.markup();
    assert!(
        html.contains("conn-label\">error<"),
        "the tab never dialled the server it already has saved, so a cold \
             start leaves it offline for ever: {html:.400}"
    );
    assert!(
        html.contains("error-box"),
        "a failed connection has to say what failed: {html:.400}"
    );
    assert!(
        !html.contains("Set the code server URL and password in Settings"),
        "a configured server that could not be reached is not an \
             unconfigured one"
    );
}

/// The one way out of the Code tab on a phone. Nothing else in this view
/// opens the drawer, so a handler that stopped writing the signal would
/// strand the reader on a tab with no navigation at all.
#[test]
fn the_lists_menu_button_opens_the_drawer() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_list, sessions_probe);
    assert!(
        screen.markup().contains("|false|new:0"),
        "the drawer is open before anything was pressed"
    );

    screen.press("class=\"icon-btn menu\"");
    let said = screen.markup();
    assert!(
        said.contains("|true|new:0"),
        "the menu button no longer opens the drawer, which is the only way \
             off this tab: {said:.400}",
    );
}

/// Retry has to ASK AGAIN, not merely repaint. A handler that cleared the
/// error without redialling would leave the tab looking recovered and
/// still holding no client, which is worse than the failure it replaced.
///
/// The proof is that the message CHANGES: the seeded failure is one the
/// app could not have produced from the settings it has, and the one that
/// replaces it is `build_client`'s own verdict on an empty URL.
#[test]
fn retry_dials_again_rather_than_only_clearing_the_message() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut conn = ctx.code_conn;
            conn.set(ConnState::Failed("tls handshake failed".to_owned()));
        },
        sessions_probe,
    );
    assert!(
        screen.markup().contains("tls handshake failed"),
        "the seeded failure is what the retry is being offered for"
    );

    screen.press("class=\"btn primary grow\"");
    screen.settle();
    let html = screen.markup();
    assert!(
        html.contains("code server URL is empty"),
        "Retry did not reach `code_connect` — the box still shows the old \
             failure rather than this attempt's: {html:.400}"
    );
    assert!(
        !html.contains("tls handshake failed"),
        "the previous failure survived a fresh attempt: {html:.400}"
    );
}

/// The only route to the draft screen from the list.
#[test]
fn the_fab_leaves_the_list_for_the_draft_screen() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_list, sessions_probe);
    assert!(
        screen.markup().contains("probe\">list|"),
        "starts on the list"
    );

    screen.press("class=\"fab\"");
    let said = screen.markup();
    assert!(
        said.contains("probe\">new|"),
        "the FAB is the only way to start a session and it went nowhere: \
             {said:.400}",
    );
}

/// Tapping a row opens THAT row's chat — the whole tile is the target
/// (design rule 9), and what it opens is the session the row names rather
/// than whatever was last open.
#[test]
fn a_row_opens_the_session_it_names() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_list, sessions_probe);

    screen.press("Tidy the audit");
    let html = screen.markup();
    assert!(
        html.contains("probe\">chat|"),
        "a tap on a row did not open its chat: {html:.400}"
    );
    assert!(
        html.contains("open:Tidy the audit|"),
        "the second row opened the first row's session: {html:.400}"
    );
}

/// Deleting a session takes the container and the branch with it and there
/// is no undo, so the row action asks first — and Cancel has to mean
/// cancel.
#[test]
fn deleting_from_the_list_asks_first_and_cancel_backs_out() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_list, sessions_probe);
    assert!(
        !screen.markup().contains("Delete this session?"),
        "the confirm is up before the row action was pressed"
    );

    screen.press_in("Rotate the cert", "Delete");
    let asked = screen.markup();
    assert!(
        asked.contains("Delete this session?"),
        "a destructive row action with no confirmation behind it: {asked:.400}"
    );
    assert!(
        asked.contains("any work on the branch that has not been pushed goes with them"),
        "the confirm has to say what else goes: {asked:.400}"
    );

    screen.press("class=\"btn secondary\"");
    let after = screen.markup();
    assert!(
        !after.contains("Delete this session?"),
        "Cancel left the confirm on screen: {after:.400}"
    );
    assert!(
        after.contains("Rotate the cert"),
        "Cancel took the row away anyway: {after:.400}"
    );
}

/// Confirming closes the sheet and asks the server. It must NOT take the
/// row off the list on its own — the manager purges the container and the
/// workspace, and a row that vanished before that answered would report a
/// deletion that had not happened.
#[test]
fn confirming_a_delete_hands_it_to_the_server_and_keeps_the_row() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            seed_list(ctx);
            stub_client(ctx);
        },
        sessions_probe,
    );

    screen.press_in("Rotate the cert", "Delete");
    screen.press("class=\"btn danger\"");
    let html = screen.markup();
    assert!(
        !html.contains("Delete this session?"),
        "the confirm stayed up after it was answered: {html:.400}"
    );
    assert!(
        html.contains("Rotate the cert"),
        "the row was removed locally rather than by the server's answer: \
             {html:.400}"
    );
}

/// The two answers a card offers, and the reason the card can offer them
/// at all: they stop the click, so approving does not also open the chat.
///
/// That `stop_propagation` is one line with nothing else holding it in
/// place, and losing it would send the reader into a conversation they did
/// not ask for every time they cleared an ask from the list.
#[test]
fn approving_from_a_card_answers_the_ask_without_opening_the_chat() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_list_with_ask, sessions_probe);
    assert!(
        screen
            .markup()
            .contains("Approve or deny Write to src/main.rs"),
        "the card starts parked on the first ask"
    );

    screen.press("class=\"btn small primary\"");
    let html = screen.markup();
    assert!(
        html.contains("Approve or deny Run cargo test"),
        "answering the front of the queue did not move the card on to the \
             next ask: {html:.400}"
    );
    assert!(
        !html.contains("more waiting"),
        "one ask left is not a backlog: {html:.400}"
    );
    assert!(
        html.contains("probe\">list|"),
        "the answer's click reached the row underneath it, so clearing an \
             ask also navigated: {html:.400}"
    );
}

/// Deny is the other half, and it is a different string on the wire — a
/// handler that sent `once` for both would read as working right up until
/// the agent did the thing you refused.
#[test]
fn denying_from_a_card_also_takes_the_ask_off_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_list_with_ask, sessions_probe);

    screen.press("class=\"btn small danger-outline\"");
    let html = screen.markup();
    assert!(
        html.contains("Approve or deny Run cargo test"),
        "Deny left the answered ask on the card: {html:.400}"
    );
    assert!(
        html.contains("probe\">list|"),
        "Deny navigated into the chat as well as answering: {html:.400}"
    );
}

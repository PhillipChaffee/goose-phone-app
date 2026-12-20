use super::*;

// -----------------------------------------------------------------------
// The list.

/// A goose without the extensions plane must not be offered a way to add
/// one. The empty state, the FAB and the retry-shaped copy all belong to a
/// server that has this feature; showing them on one that does not is an
/// invitation to press a button whose call the server has never heard of.
#[test]
fn a_server_without_the_feature_is_told_apart_from_one_with_nothing_in_it() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut list = ctx.extensions.list;
        list.write().status = crate::state::ListStatus::Unsupported;
    }
    let html = render_seeded(seed, list_view);
    assert!(
        html.contains("This goose server does not offer extensions."),
        "an unsupported server said nothing about why the screen is blank: {}",
        head(&html)
    );
    assert!(
        !html.contains("Add extension"),
        "the add button is on screen for a server with no extensions plane, \
         so pressing it opens a sheet whose Connect can only ever fail"
    );
    assert!(
        !html.contains("No extensions configured yet."),
        "an unsupported server is being described as an empty one, which \
         reads as 'add your first' rather than 'this server cannot'"
    );
}

/// Disconnected, the list is empty for a reason that has nothing to do with
/// the server's config — so it says where to fix it, and the add button is
/// dead rather than merely disappointing.
#[test]
fn disconnected_says_where_to_connect_and_cannot_open_the_add_sheet() {
    let html = render(list_view);
    assert!(
        html.contains("Not connected. Extensions live on the goose server"),
        "a disconnected Extensions screen is blank with no explanation: {}",
        head(&html)
    );
    assert!(
        html.contains("class=\"fab\" disabled=true"),
        "the add button is live while disconnected, so the credential form \
         opens onto a Connect that cannot reach anything: {}",
        head(&html)
    );
    assert!(
        !html.contains("No extensions configured yet."),
        "an offline phone is claiming the server has no extensions \
         configured, which it has no way of knowing"
    );
}

/// The connected-and-genuinely-empty arm, which is the only one entitled to
/// that sentence.
#[test]
fn connected_empty_extension_list_shows_empty_message_and_allows_add() {
    let html = render_seeded(connect, list_view);
    assert!(
        html.contains("No extensions configured yet."),
        "a connected server with an empty list left the screen blank: {}",
        head(&html)
    );
    assert!(
        !html.contains("Not connected."),
        "the offline copy is on screen while connected"
    );
    assert!(
        !html.contains("class=\"fab\" disabled=true"),
        "the add button is disabled while connected, so an extension can \
         never be added at all"
    );
}

/// A fetch in flight must not be reported as an answer. "No extensions
/// configured yet" during the first load is a lie the user acts on — it is
/// the moment they would tap Add and create a duplicate.
#[test]
fn a_list_still_loading_does_not_claim_the_server_is_empty() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut list = ctx.extensions.list;
        list.write().begin();
    }
    let html = render_seeded(seed, list_view);
    assert!(
        !html.contains("No extensions configured yet."),
        "the empty state is shown while the first fetch is still running: {}",
        head(&html)
    );
    assert!(
        html.contains("data-refreshing=\"true\""),
        "the pull-to-refresh control has no way to know a fetch is in \
         flight, so it will never show the spinner: {}",
        head(&html)
    );
}

/// goose drops an extension it could not parse and carries on, so the
/// extension is simply absent from the list. The banner is the only place a
/// phone user could ever learn that something is missing.
#[test]
fn a_config_goose_could_not_load_is_named_on_screen() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut warnings = ctx.extensions.warnings;
        warnings.set(vec![
            "failed to load extension 'jira': invalid url".to_owned()
        ]);
    }
    let html = render_seeded(seed, list_view);
    assert!(
        html.contains("class=\"banner\">failed to load extension &#39;jira&#39;"),
        "goose's own complaint about a config it could not load never \
         reached the screen, so the missing extension is invisible: {}",
        head(&html)
    );
}

/// A failure over a list you can still read is normally a toast — but an
/// allowlist that did not stick is not news to miss because you were
/// looking at the keyboard, so it stays on screen.
#[test]
fn a_failure_worth_keeping_stays_on_the_list() {
    fn seed(ctx: &AppCtx) {
        connect(ctx);
        let mut list = ctx.extensions.list;
        list.write().inline_error = Some("Todoist came back without its allowlist.".to_owned());
    }
    let html = render_seeded(seed, list_view);
    assert!(
        html.contains("<p class=\"error-box\">Todoist came back without its allowlist.</p>"),
        "the sticky failure is not on the list, so the one message that \
         must survive a glance away has been dropped: {}",
        head(&html)
    );
}

/// The row is the screen. It carries the state as a dot AND a word, the
/// kind in words rather than in goose's enum, the allowlist, and goose's
/// own description underneath.
#[test]
fn a_row_carries_the_state_the_kind_and_what_it_may_call() {
    fn seed(ctx: &AppCtx) {
        show(ctx, vec![entry(mail())]);
    }
    let html = render_seeded(seed, list_view);
    assert!(
        html.contains("<div class=\"session-title\">Mail imap</div>"),
        "the row is titled with a raw config key rather than a readable \
         name: {}",
        head(&html)
    );
    assert!(
        html.contains("<span class=\"dot on\"></span>"),
        "an enabled extension has no on dot, so a scroll down the list \
         cannot answer which ones are live: {}",
        head(&html)
    );
    assert!(
        html.contains("<span>On · Local command</span>"),
        "the row's meta line is missing its state or is leaking goose's \
         transport enum instead of words: {}",
        head(&html)
    );
    assert!(
        html.contains("list_mailboxes, get_emails_content</span>"),
        "the allowlist — the point of the row — is not on it: {}",
        head(&html)
    );
    assert!(
        html.contains("<div class=\"session-quote\">Mail the agent can read</div>"),
        "goose's own description of the extension never reached the row"
    );
}

/// An empty allowlist means EVERY tool the MCP server publishes is
/// callable. It gets the danger class and it says so in words — a blank
/// where the tools go would read as "none", which is the opposite.
#[test]
fn an_extension_with_no_allowlist_is_flagged_rather_than_left_blank() {
    fn seed(ctx: &AppCtx) {
        show(ctx, vec![entry(stdio("wide-open", "uvx", &[], &[], &[]))]);
    }
    let html = render_seeded(seed, list_view);
    assert!(
        html.contains("class=\"ext-tools unrestricted\""),
        "an extension that can call every tool its server publishes is \
         painted like a restricted one: {}",
        head(&html)
    );
    assert!(
        html.contains("every tool this server publishes"),
        "the row leaves the tools line blank for the one case where blank \
         means everything: {}",
        head(&html)
    );
}

/// A toggle in flight is the most recent true thing about the row, and it
/// belongs to ONE row: the tray was opened on a single extension, and
/// colouring the rest busy would report a change nobody asked for.
#[test]
fn only_the_row_whose_toggle_is_in_flight_goes_busy() {
    fn seed(ctx: &AppCtx) {
        show(ctx, vec![entry(mail())]);
        let mut toggle = ctx.extensions.toggle;
        toggle.set(Some(Toggle {
            key: "mail-imap".to_owned(),
            failed: false,
        }));
    }
    fn other_row(ctx: &AppCtx) {
        show(ctx, vec![entry(mail())]);
        let mut toggle = ctx.extensions.toggle;
        toggle.set(Some(Toggle {
            key: "todoist".to_owned(),
            failed: false,
        }));
    }
    let mine = render_seeded(seed, list_view);
    assert!(
        mine.contains("<span class=\"dot busy\"></span>")
            && mine.contains("<span>Switching… · Local command</span>"),
        "the row whose toggle is in flight is still showing the server's \
         last answer, so a tap on Disable looks like it did nothing: {}",
        head(&mine)
    );
    let theirs = render_seeded(other_row, list_view);
    assert!(
        theirs.contains("<span>On · Local command</span>"),
        "a toggle on a DIFFERENT extension turned this row busy, so one \
         tap reports a change on every row in the list: {}",
        head(&theirs)
    );
}

/// The toast that reported the failure fades. The dot does not — otherwise
/// a failed enable ends with a row that looks exactly like one nobody ever
/// touched.
#[test]
fn a_failed_toggle_leaves_the_row_saying_so_after_the_toast_is_gone() {
    fn seed(ctx: &AppCtx) {
        show(ctx, vec![entry(mail())]);
        let mut toggle = ctx.extensions.toggle;
        toggle.set(Some(Toggle {
            key: "mail-imap".to_owned(),
            failed: true,
        }));
    }
    let html = render_seeded(seed, list_view);
    assert!(
        html.contains("<span class=\"dot err\"></span>"),
        "a failed toggle left no mark on the row: {}",
        head(&html)
    );
    assert!(
        html.contains("<span>Failed · Local command</span>"),
        "the failure is a colour and nothing else, which design rule 8 \
         exists to stop: {}",
        head(&html)
    );
}

/// `set-enabled` addresses an extension by its config key. An extension the
/// server stored without one has nothing the call could name, so it gets no
/// control at all rather than a button that always fails.
#[test]
fn an_extension_with_no_config_key_is_offered_no_control() {
    fn with_key(ctx: &AppCtx) {
        show(ctx, vec![entry(mail())]);
    }
    fn without_key(ctx: &AppCtx) {
        let mut row = entry(mail());
        row.config_key = None;
        show(ctx, vec![row]);
    }
    let addressable = render_seeded(with_key, list_view);
    assert!(
        addressable.contains("title=\"Disable\""),
        "an enabled extension the server can address offers no way to \
         switch it off: {}",
        head(&addressable)
    );
    let orphan = render_seeded(without_key, list_view);
    assert!(
        !orphan.contains("session-actions"),
        "a row goose gave no config key still shows a toggle, and pressing \
         it can only ever produce an error: {}",
        head(&orphan)
    );
}

/// Disabled reads Enable, not Disable. One inverted boolean here offers the
/// user the action they have already taken.
#[test]
fn a_disabled_extension_offers_the_opposite_word() {
    fn seed(ctx: &AppCtx) {
        let mut row = entry(mail());
        row.enabled = false;
        show(ctx, vec![row]);
    }
    let html = render_seeded(seed, list_view);
    assert!(
        html.contains("title=\"Enable\"") && !html.contains("title=\"Disable\""),
        "a switched-off extension is offering Disable: {}",
        head(&html)
    );
    assert!(
        html.contains("<span>Off · Local command</span>"),
        "a switched-off extension is described as On: {}",
        head(&html)
    );
}

/// On the desktop the list stays beside the pane, so the row it opened
/// wears the highlight — and only while the pane is actually showing
/// something. A row that kept the mark after the back chevron made the two
/// columns say opposite things at once.
#[test]
fn the_row_is_marked_only_while_the_pane_beside_it_is_open() {
    fn open(ctx: &AppCtx) {
        show(ctx, vec![entry(mail())]);
        let mut tab = ctx.tab;
        tab.set(Tab::Extensions);
        let mut showing = ctx.extensions.open;
        showing.set(Some("mail-imap".to_owned()));
        let mut screen = ctx.extensions.screen;
        screen.set(Screen::Detail);
    }
    fn back_at_the_list(ctx: &AppCtx) {
        show(ctx, vec![entry(mail())]);
        let mut tab = ctx.tab;
        tab.set(Tab::Extensions);
        // The name outlives the screen that set it, which is the whole
        // reason the mark cannot be read off it alone.
        let mut showing = ctx.extensions.open;
        showing.set(Some("mail-imap".to_owned()));
    }
    let showing = render_seeded(open, list_view);
    assert!(
        showing.contains("class=\"session-item on\""),
        "the row the detail pane is showing is not marked, so the desktop's \
         two columns give no clue which one they are about: {}",
        head(&showing)
    );
    let closed = render_seeded(back_at_the_list, list_view);
    assert!(
        !closed.contains("session-item on"),
        "a row kept the highlight after the pane closed, so the list claims \
         to be showing something the pane says is not open: {}",
        head(&closed)
    );
}

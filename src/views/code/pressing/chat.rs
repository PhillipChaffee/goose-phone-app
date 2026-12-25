use super::*;

fn seed_chat_no_session(ctx: &AppCtx) {
    stub_client(ctx);
    open_chat(ctx);
    let mut chat = ctx.code.chat;
    chat.write().session_id = None;
    chat.write().session_list_empty = true;
}

fn seed_running_chat(ctx: &AppCtx) {
    seed_chat(ctx);
    let mut chat = ctx.code.chat;
    chat.write().turn_in_progress = true;
}

/// The chat screen before a chat has been opened on it: the manager's
/// record has not landed, so there is no id to act on.
fn seed_unopened_chat(ctx: &AppCtx) {
    stub_client(ctx);
    ctx.code.screen.clone().set(CodeScreen::ChatDetail);
}

// -------------------------------------------------------- the chat screen

/// The composer's round trip: what is typed reaches the draft, sending
/// puts it in the transcript, and the field is emptied so the next message
/// does not start with the last one.
#[test]
fn sending_moves_the_draft_into_the_transcript_and_empties_the_field() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);

    screen.type_into("class=\"input\"", "rotate the certificate");
    let said = screen.markup();
    assert!(
        said.contains("value=\"rotate the certificate\""),
        "what was typed never reached the draft: {said:.400}",
    );

    screen.press("title=\"Send\"");
    let html = screen.markup();
    assert!(
        !html.contains("value=\"rotate the certificate\""),
        "the field kept the message it had just sent, so the next one \
             would start with it: {html:.400}"
    );
    assert!(
        html.contains("rotate the certificate"),
        "the sent message is not in the transcript: {html:.400}"
    );
}

/// Return sends and Shift-Return writes a line, which is the difference
/// between a composer and a form field. Getting it backwards sends half a
/// paragraph to an agent.
#[test]
fn return_sends_and_shift_return_does_not() {
    let _alone = alone();
    let mut sent = Pressable::mount(seed_chat, chat_probe);
    sent.type_into("class=\"input\"", "ship it");
    sent.enter("class=\"input\"", Modifiers::empty());
    let said = sent.markup();
    assert!(
        !said.contains("value=\"ship it\""),
        "Return did not send: {said:.400}",
    );

    let mut kept = Pressable::mount(seed_chat, chat_probe);
    kept.type_into("class=\"input\"", "ship it");
    kept.enter("class=\"input\"", Modifiers::SHIFT);
    let said = kept.markup();
    assert!(
        said.contains("value=\"ship it\""),
        "Shift-Return sent the draft instead of writing a new line into \
             it: {said:.400}",
    );
}

/// Send with nothing to send does nothing at all — no empty bubble in the
/// transcript, no request, no toast.
#[test]
fn an_empty_composer_sends_nothing() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);
    let before = screen.markup();

    screen.press("title=\"Send\"");
    assert_eq!(
        screen.markup(),
        before,
        "pressing Send on an empty composer changed the screen, so \
             something was sent"
    );
}

/// A send that never left keeps what you typed. The request is answered
/// long after the handler returns, so the draft is cleared on the way
/// out — and only when there was a way out.
#[test]
fn disconnected_code_send_reports_connection_error_and_keeps_draft() {
    let _alone = alone();
    let mut screen = Pressable::mount(open_chat, chat_probe);

    screen.type_into("class=\"input\"", "rotate the certificate");
    screen.press("title=\"Send\"");
    let html = screen.markup();
    assert!(
        html.contains("Code server not connected"),
        "a send that went nowhere said nothing: {html:.400}"
    );
    assert!(
        html.contains("value=\"rotate the certificate\""),
        "the draft was thrown away by a send that never happened: \
             {html:.400}"
    );
}

/// Going back re-reads the list. The rows and the asks are one statement
/// about it — refreshing half is how a chat that had gone quiet came back
/// showing a fresh timestamp and no sign that it was blocked.
#[test]
fn the_back_arrow_leaves_for_the_list_and_re_reads_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);

    screen.press("class=\"icon-btn back\"");
    let said = screen.markup();
    assert!(
        said.contains("probe\">list|"),
        "the back arrow did not leave the chat: {said:.400}",
    );

    screen.settle();
    let said = screen.markup();
    assert!(
        said.contains("Failed to list code chats"),
        "leaving the chat did not ask the manager for the list again, so \
             the rows behind it stay as stale as they were: {said:.400}",
    );
}

/// The chat's own way to start another one.
#[test]
fn the_chat_offers_the_draft_screen_too() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);

    screen.press("title=\"New session\"");
    let said = screen.markup();
    assert!(
        said.contains("probe\">new|"),
        "the chat's plus button went nowhere: {said:.400}",
    );
}

/// The overflow is the only way to delete the chat you are in, and it
/// asks before it does. Answering yes leaves for the list, because the
/// screen you were on is about to stop existing.
#[test]
fn the_overflow_is_the_only_way_to_delete_the_open_chat() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);
    assert!(
        !screen.markup().contains("Delete session"),
        "the menu is open before it was asked for"
    );

    screen.press("title=\"More\"");
    let said = screen.markup();
    assert!(
        said.contains("Delete session"),
        "the overflow button did not open the menu: {said:.400}",
    );

    screen.press("class=\"setting-row danger\"");
    let asked = screen.markup();
    assert!(
        asked.contains("Delete this session?"),
        "the menu deleted the chat without asking: {asked:.400}"
    );
    assert!(
        !asked.contains("Delete session"),
        "the menu stayed up behind its own confirm: {asked:.400}"
    );

    screen.press("class=\"btn danger\"");
    let said = screen.markup();
    assert!(
        said.contains("probe\">list|"),
        "confirming the delete left the reader on a chat that is being \
             purged: {said:.400}",
    );
}

/// A tap beside the overflow menu closes it without picking anything.
#[test]
fn a_tap_beside_the_overflow_menu_closes_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);

    screen.press("title=\"More\"");
    screen.press("class=\"modal-backdrop\"");
    let html = screen.markup();
    assert!(
        !html.contains("Delete session"),
        "the menu survived a tap beside it: {html:.400}"
    );
    assert!(
        !html.contains("Delete this session?"),
        "closing the menu also armed the confirm: {html:.400}"
    );
}

/// A confirm the reader backs out of leaves the chat where it was.
#[test]
fn cancelling_the_chats_delete_leaves_the_chat_open() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);

    screen.press("title=\"More\"");
    screen.press("class=\"setting-row danger\"");
    screen.press("class=\"btn secondary\"");
    let html = screen.markup();
    assert!(
        !html.contains("Delete this session?"),
        "Cancel left the confirm up: {html:.400}"
    );
    assert!(
        html.contains("probe\">chat|"),
        "Cancel walked away from the chat anyway: {html:.400}"
    );
}

/// A chat with no id yet cannot be deleted, and the screen must not walk
/// away as though it had been. The guard is a `let ... else` that runs
/// BEFORE the navigation, and swapping those two lines would leave the
/// reader on the list with the chat still there.
#[test]
fn deleting_a_chat_that_was_never_opened_deletes_nothing() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_unopened_chat, chat_probe);

    screen.press("title=\"More\"");
    screen.press("class=\"setting-row danger\"");
    screen.press("class=\"btn danger\"");
    let html = screen.markup();
    assert!(
        html.contains("probe\">chat|"),
        "a delete that could not name a chat navigated anyway: {html:.400}"
    );
    assert!(
        !html.contains("Delete this session?"),
        "the confirm stayed up: {html:.400}"
    );
}

/// The review chip navigates first and fetches after — waking a container
/// can take the better part of a minute, and a chip that does nothing
/// visible for that long reads as broken.
#[test]
fn the_review_chip_opens_the_review_screen() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);

    screen.press("title=\"Review the session");
    let said = screen.markup();
    assert!(
        said.contains("probe\">diff|"),
        "the Diff chip did not open the review: {said:.400}",
    );
}

/// A chat whose container has never been prompted has no session, so
/// there is no working tree to read. That is said out loud rather than
/// opening an empty review.
#[test]
fn the_review_chip_says_when_there_is_nothing_to_review_yet() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat_no_session, chat_probe);

    screen.press("title=\"Review the session");
    let html = screen.markup();
    assert!(
        html.contains("No changes yet \u{2014} the chat has no session"),
        "an unreviewable chat opened a blank review instead of saying \
             why: {html:.400}"
    );
    assert!(
        html.contains("probe\">chat|"),
        "and it navigated there as well: {html:.400}"
    );
}

/// The pull-request chip opens the screen AND asks GitHub. The manager
/// answers that from its own credential, so it works on a chat that is
/// fast asleep — which is exactly why the request is worth making on the
/// tap rather than waiting for a wake.
#[test]
fn the_pull_request_chip_opens_the_screen_and_asks_github() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);
    assert!(
        screen.markup().contains("pulls:</p>"),
        "nothing has been asked of GitHub yet"
    );

    screen.press("title=\"Pull requests from this branch\"");
    let said = screen.markup();
    assert!(
        said.contains("probe\">pulls|"),
        "the chip did not open the screen: {said:.400}",
    );

    screen.settle();
    let said = screen.markup();
    assert!(
        !said.contains("pulls:</p>"),
        "the screen was opened without asking GitHub anything, so it would \
             sit on an empty branch for ever: {said:.400}",
    );
}

/// The settings chip opens the sheet it summarises, and a pick in it
/// reaches the chip. The chip is the only place the model is visible from
/// the composer, so the two disagreeing is the whole failure.
#[test]
fn the_settings_chip_opens_the_sheet_and_a_pick_comes_back_to_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);
    assert!(
        screen.markup().contains("chip-model\">Default<"),
        "nothing names this chat's model yet"
    );

    screen.press("title=\"Session settings\"");
    let sheet = screen.markup();
    assert!(
        sheet.contains("<h2>Session settings</h2>"),
        "the chip did not open its sheet: {sheet:.400}"
    );
    assert!(
        sheet.contains("code agent \u{b7} applies from your next message"),
        "the sheet does not say which backend it is about: {sheet:.400}"
    );

    screen.press("Model");
    let said = screen.markup();
    assert!(
        said.contains("Claude Sonnet 4.5"),
        "the Model row does not drill into the catalogue: {said:.400}",
    );

    screen.press("Claude Sonnet 4.5");
    let said = screen.markup();
    assert!(
        said.contains("chip-model\">Claude Sonnet 4.5<"),
        "the picked model never reached the composer's chip: {said:.400}",
    );

    screen.press("Thinking effort");
    screen.press("Low");
    let said = screen.markup();
    assert!(
        said.contains("chip-effort\">Low<"),
        "the picked thinking effort never reached the chip, which is the \
             one place it is visible at a glance: {said:.400}",
    );

    screen.press("class=\"modal-backdrop\"");
    let said = screen.markup();
    assert!(
        !said.contains("<h2>Session settings</h2>"),
        "a tap beside the sheet left it up: {said:.400}",
    );
}

/// The mode chip is the one setting you change mid-conversation, and the
/// picker is the only way to.
#[test]
fn the_mode_chip_opens_its_picker_and_a_pick_renames_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);
    assert!(
        screen.markup().contains("chip-label\">Build<"),
        "the chip resolves to the agent a turn naming none runs as"
    );

    screen.press("title=\"Mode\"");
    let said = screen.markup();
    assert!(
        said.contains("Select mode"),
        "the mode chip did not open its picker: {said:.400}",
    );

    screen.press("Plan");
    let html = screen.markup();
    assert!(
        html.contains("chip-label\">Plan<"),
        "the picked agent never reached the chip: {html:.400}"
    );
    assert!(
        !html.contains("Select mode"),
        "the picker stayed open over the choice it took: {html:.400}"
    );
}

/// A tap beside the mode picker closes it and changes nothing. This sheet
/// has no Cancel row either, so the backdrop is the only way to look at
/// the list and decide against it.
#[test]
fn a_tap_beside_the_mode_picker_leaves_the_agent_alone() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_chat, chat_probe);

    screen.press("title=\"Mode\"");
    screen.press("class=\"modal-backdrop\"");
    let html = screen.markup();
    assert!(
        !html.contains("Select mode"),
        "the picker survived a tap beside it: {html:.400}"
    );
    assert!(
        html.contains("chip-label\">Build<"),
        "closing the picker changed the agent anyway: {html:.400}"
    );
}

/// Stop does not pretend. `running` is cleared by the server's answer, so
/// an abort that never left has to leave the turn where it was and say
/// why — otherwise the transcript stops streaming on screen while the
/// agent carries on.
#[test]
fn stop_reports_a_failure_rather_than_pretending_the_turn_ended() {
    let _alone = alone();
    let mut screen = Pressable::mount(seed_running_chat, chat_probe);
    assert!(
        screen.markup().contains("class=\"typing\""),
        "a running turn shows the dots"
    );

    screen.press("title=\"Stop\"");
    screen.settle();
    let html = screen.markup();
    assert!(
        html.contains("Stop failed:"),
        "an abort that never reached the server said nothing: {html:.400}"
    );
    assert!(
        html.contains("class=\"typing\""),
        "the turn was reported as stopped by a request that failed: \
             {html:.400}"
    );
}
